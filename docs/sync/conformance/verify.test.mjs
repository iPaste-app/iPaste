import assert from 'node:assert/strict';
import { test } from 'node:test';
import { main } from './verify.mjs';

const origin = 'https://sync.invalid';
const key = 'private-key';
const workspaceId = 'private-workspace';
const sensitive = 'private-content';
const ok = json => Response.json(json);
const error = (status, code) => Response.json({ ok: false, error: { code, message: sensitive } }, { status });
const health = {
  ok: true, service: 'ipaste-cloud', protocolVersion: 1, workspaceId,
  capabilities: { incrementalSync: true },
};
const page = (changes = [], fields = {}) => ({
  ok: true, workspaceId, cursor: changes.at(-1)?.revision ?? 0, acknowledged: [],
  conflicts: [], changes, hasMore: false, ...fields,
});
const tombstone = revision => ({ revision, id: `id-${revision}`, entity: 'category', action: 'delete' });
const date = '2026-01-01T01:02:03.004Z';
const item = {
  revision: 1, id: 'item', entity: 'categoryItem', action: 'upsert', data: {
    categoryId: 'category', clipSnapshotId: 'clip', clipType: 'text', contentHash: 'client-hash',
    displayName: null, previewText: sensitive, text: sensitive, sortOrder: 0,
    createdAt: date, updatedAt: date, isPinned: false, pinOrder: null,
  },
};

// A finite transcript, not a server: every request consumes exactly one fixture.
async function run({ url = origin, args, write = false, env = { IPASTE_API_KEY: key }, steps = [], replace = {} } = {}) {
  const calls = [];
  const log = [];
  const denied = () => error(401, 'UNAUTHORIZED');
  const transcript = [denied, denied, () => ok(health), denied, denied,
    () => error(409, 'WORKSPACE_MISMATCH'), ...steps];
  async function fetchImpl(url, init) {
    const body = init.body && JSON.parse(init.body);
    const i = calls.length;
    calls.push({ url, ...init, body });
    return (replace[i] ?? transcript[i])(body);
  }
  const exit = await main(args ?? ['--url', url, ...(write ? ['--allow-write'] : [])], env, fetchImpl,
    message => log.push(message));
  const output = log.join('\n');
  for (const secret of [key, workspaceId, sensitive, origin]) assert(!output.includes(secret));
  for (const call of calls) {
    assert.equal(call.redirect, 'error');
    assert.equal(call.credentials, 'omit');
    assert(call.signal instanceof AbortSignal);
    if (!call.body) continue;
    assert.deepEqual(Object.keys(call.body).sort(), ['changes', 'cursor', 'deviceId', 'workspaceId']);
    assert(call.body.changes.length <= 100);
    assert(Number.isSafeInteger(call.body.cursor) && call.body.cursor >= 0);
    for (const op of call.body.changes) {
      assert(op.operationId && op.id);
      assert(Number.isSafeInteger(op.baseRevision) && op.baseRevision >= 0);
      if (op.action === 'delete') assert(!('data' in op));
      else {
        assert(!('id' in op.data || 'syncState' in op.data));
        if (op.entity === 'categoryItem') assert.deepEqual(Object.keys(op.data).sort(), Object.keys(item.data).sort());
      }
    }
  }
  return { exit, output, calls, bodies: calls.slice(6).map(c => c.body) };
}

test('CLI rejects unsafe origins, missing credentials and ambiguous options before fetch', async () => {
  for (const url of ['http://sync.invalid', 'http://localhost.invalid', 'http://127.0.0.1.invalid', 'http://192.168.0.1',
    'http://127.1/team', 'http://2130706433', 'http://0x7f000001', 'http://127.0.0.2/team',
    'http://%6cocalhost', 'http://[0:0:0:0:0:0:0:1]/app', 'http://localhost.', 'http://[::2]', 'http://[::ffff:127.0.0.1]', 'http://localhost@sync.invalid', 'ftp://localhost',
    'https://user:pass@sync.invalid', 'https://@sync.invalid/path', 'https:///sync.invalid', `${origin}/te\nam`, `${origin}/a?`, `${origin}/a#`, 'https://sync.invalid\\@other.invalid/path', `${origin}?key`, `${origin}#hash`, 'https://host:99999']) {
    const result = await run({ url, write: true });
    assert.equal(result.exit, 1);
    assert.equal(result.calls.length, 0);
  }
  for (const options of [{ env: {} }, { env: { IPASTE_API_KEY: 'a\nb' } }, { env: { IPASTE_API_KEY: '密钥' } }, { args: [] },
    { args: ['--url', origin, '--url', origin] }, { args: ['--url', origin, '--key', key] }]) {
    const result = await run(options);
    assert.equal(result.exit, 1);
    assert.equal(result.calls.length, 0);
  }
});

test('read-only by default, including on literal local HTTP; checks both Bearer boundaries', async () => {
  for (const url of [origin, 'http://localhost:8080', 'http://127.0.0.1', 'http://[::1]:8080',
    'https://sync.invalid:8443/tenant/ipaste', 'http://[::1]:8080/gateway', 'http://localhost/team%20one']) {
    const result = await run({ url: `${url}///`, steps: [() => ok(page([item], { hasMore: true })),
      () => ok(page([tombstone(3)]))] });
    assert.equal(result.exit, 0, result.output);
    assert.deepEqual(result.bodies.map(b => b.cursor), [0, 1]);
    result.calls.forEach((call, i) => {
      assert.equal(call.url, `${url}/api/v1/${i < 3 ? 'health' : 'sync'}`);
      assert.equal(call.method, i < 3 ? 'GET' : 'POST');
      const token = call.headers.Authorization;
      if (i === 0 || i === 3) assert.equal(token, undefined);
      else if (i === 1 || i === 4) {
        assert.match(token, /^Bearer .+/);
        assert.notEqual(token, `Bearer ${key}`);
      } else assert.equal(token, `Bearer ${key}`);
      if (i >= 3) {
        assert.deepEqual(call.body.changes, []);
        assert.equal(call.body.workspaceId === workspaceId, i !== 5);
      }
    });
  }
});

test('URL normalization retains path prefixes and only permits loopback HTTP', async () => {
  for (const [url, base] of [
    ['  HTTPS://SYNC.INVALID:443/team one/a/../b///  ', origin + '/team%20one/b'],
    ['http://127.0.0.1:8080/team/', 'http://127.0.0.1:8080/team'],
    ['http://LOCALHOST:80/app', 'http://localhost/app'],
    ['http://[::1]/app/', 'http://[::1]/app'],
  ]) {
    const result = await run({ url, steps: [() => ok(page())] });
    assert.equal(result.exit, 0, result.output);
    assert.equal(result.calls[2].url, base + '/api/v1/health');
    assert.equal(result.calls.at(-1).url, base + '/api/v1/sync');
  }
});

test('auth, redirects, HTTP errors, health and network failures are fatal and redacted', async () => {
  for (const [i, respond] of [
    [0, () => ok(health)], [1, () => ok(health)], [3, () => ok(page())], [4, () => ok(page())],
    [0, () => new Response(null, { status: 302, headers: { Location: origin } })],
    [1, () => Response.json({ ok: false, error: sensitive }, { status: 401 })],
    [2, () => { throw new Error(`${origin} ${sensitive} ${key}`); }], [2, () => new Response(sensitive)],
    [2, () => ok({ ...health, error: sensitive })], [2, () => ok({ ...health, workspaceId: 'x'.repeat(65536) })],
    [2, () => ok({ ...health, protocolVersion: '1' })], [2, () => ok({ ...health, service: 'other' })],
    [2, () => ok({ ...health, capabilities: { incrementalSync: false } })],
    [5, () => error(409, 'OTHER')], [5, () => error(400, 'WORKSPACE_MISMATCH')],
  ]) {
    const result = await run({ replace: { [i]: respond }, write: true });
    assert.equal(result.exit, 1);
    assert.equal(result.calls.length, i + 1);
  }
});

test('write guard stops at the first nonempty, tombstone-only or ambiguous page', async () => {
  for (const first of [page([item]), page([tombstone(1)]), page([item], { hasMore: true }),
    page([], { cursor: 1 }), page([], { hasMore: true }), page([], { acknowledged: [{}] })]) {
    const result = await run({ write: true, steps: [() => ok(first)] });
    assert.equal(result.exit, 1);
    assert.deepEqual(result.bodies.map(b => b.changes), [[]]);
  }
});

test('invalid feed, unsafe versions, invalid data, bad cursors and oversized pages fail', async () => {
  const malformed = [page([], { extra: sensitive }), page([{ ...item, operationId: 'id' }]), page([], { workspaceId: 'other' }), page([], { hasMore: 0 }), page([], { cursor: -1 }),
    page([tombstone(1), tombstone(1)]), page([tombstone(2), tombstone(1)]), page([item], { cursor: 2 }),
    page([{ ...tombstone(1), data: null }]), page([{ ...item, entity: 'history' }]),
    page(Array.from({ length: 201 }, (_, i) => tombstone(i + 1))),
    ...[0, -1, 1.5, 2 ** 53, '1'].map(n => page([tombstone(n)])),
    page([{ ...item, id: '1'.repeat(257) }]), page([{ ...tombstone(1), id: 'incorrect\tid' }]),
    ...[{ categoryId: '长'.repeat(86) }, { clipSnapshotId: '\u0000' }, { id: 'id' }, { clipType: 'file' }, { syncState: 'local' }, { clipSnapshotId: undefined }, { displayName: 1 },
      { pinOrder: false }, { createdAt: '2026-02-30T00:00:00.000Z' }, { updatedAt: '2026-01-01T00:00:00Z' }]
      .map(fields => page([{ ...item, data: { ...item.data, ...fields } }])),
  ];
  for (const response of malformed) {
    const result = await run({ steps: [() => ok(response)] });
    assert.equal(result.exit, 1);
    assert.equal(result.bodies.length, 1);
  }
});

test('expired cursor restarts at zero once; replay cannot lose observed tombstones', async () => {
  const expired = () => error(409, 'CURSOR_EXPIRED');
  const first = () => ok(page([tombstone(1)], { hasMore: true }));
  const success = await run({ steps: [first, expired, () => ok(page([tombstone(1), tombstone(2)]))] });
  assert.equal(success.exit, 0);
  assert.deepEqual(success.bodies.map(b => b.cursor), [0, 1, 0]);
  for (const steps of [[expired], [first, expired, () => ok(page([tombstone(2)]))], [first, expired, first, expired]]) {
    const result = await run({ steps });
    assert.equal(result.exit, 1);
    assert.equal(result.bodies.length, steps.length);
  }
});

// Fixed revision numbers make skipped pages, stale bases and incorrect retries observable.
const change = ({ id, entity, action, data }, revision) =>
  ({ id, entity, action, ...(data && { data }), revision });
const ack = ({ operationId }, revision) => ({ operationId, revision });
const conflict = ({ operationId }, current) => ({ operationId, current });
function writeTranscript() {
  const feed = [];
  return {
    empty: () => ok(page()),
    create: ({ changes: [parent] }) => {
      feed.push(change(parent, 1));
      return ok(page(feed, { acknowledged: [ack(parent, 1)] }));
    },
    retry: ({ changes: [retry] }) => ok(page([], { cursor: 1, acknowledged: [ack(retry, 1)] })),
    reuse: () => error(422, 'OPERATION_ID_REUSED'),
    rollback: () => ok(page([], { cursor: 1 })),
    upload: ({ changes }) => {
      feed.push(...changes.map((op, i) => change(op, i + 2)));
      return ok(page(feed.slice(1), { acknowledged: changes.map((op, i) => ack(op, i + 2)).reverse() }));
    },
    pull: () => ok(page(feed.slice(1))),
    winner: ({ changes: [edit] }) => {
      feed.push(change(edit, 102));
      return ok(page([feed[101]], { acknowledged: [ack(edit, 102)] }));
    },
    loser: ({ changes: [edit] }) => ok(page([feed[101]], { conflicts: [conflict(edit, feed[101])] })),
    mixed: ({ changes: [pin, stale, duplicate] }) => {
      feed.push(change(pin, 103));
      return ok(page([feed[102]], { acknowledged: [ack(pin, 103)],
        conflicts: [conflict(duplicate, feed[1]), conflict(stale, feed[101])] }));
    },
    removeItem: ({ changes: [del] }) => {
      feed.push(change(del, 104));
      return ok(page([feed[103]], { acknowledged: [ack(del, 104)] }));
    },
    reviveItem: ({ changes: [revive] }) => ok(page([], { cursor: 104, conflicts: [conflict(revive, feed[103])] })),
    cascade: ({ changes: [del] }) => {
      const children = feed.slice(1, 101).filter(c => c.id !== feed[2].id);
      feed.push(change(del, 105), ...children.map(({ entity, id }, i) => ({ entity, id, action: 'delete', revision: 106 + i })));
      return ok(page(feed.slice(104), { acknowledged: [ack(del, 105)] }));
    },
    reviveParent: ({ changes }) => ok(page([], { cursor: 204, conflicts: changes.map(op => conflict(op, feed[104])) })),
    conflictRetry: ({ changes: [duplicate, stale] }) => ok(page([], { cursor: 204,
      conflicts: [conflict(duplicate, feed[1]), conflict(stale, feed[101])] })),
    delayed: () => ok(page(feed.slice(1, 201), { hasMore: true })),
    more: () => ok(page(feed.slice(201))),
    replay: () => ok(page(feed.slice(0, 200), { hasMore: true })),
    last: () => ok(page(feed.slice(200))),
  };
}

test('multi-device writes, concurrent edits, mixed conflicts, stale deletes, cascade and paginated replay', async () => {
  const result = await run({ write: true, steps: Object.values(writeTranscript()) });
  assert.equal(result.exit, 0, result.output);
  const { bodies } = result;
  assert.deepEqual(bodies.map(b => b.cursor), [0, 0, 1, 1, 1, 1, 1, 101, 101, 102, 103, 104, 104, 204, 204, 1, 201, 0, 200]);
  const ops = Object.fromEntries(Object.keys(writeTranscript()).map((name, i) => [name, bodies[i].changes]));
  assert.deepEqual(ops.create, ops.retry);
  assert.notEqual(bodies[1].deviceId, bodies[2].deviceId);
  assert.equal(ops.create[0].operationId, ops.reuse[1].operationId);
  assert.notDeepEqual(ops.create[0].data, ops.reuse[1].data);
  assert.notEqual(JSON.stringify(ops.create), JSON.stringify(ops.retry));
  assert.deepEqual(ops.conflictRetry, [ops.mixed[2], ops.mixed[1]]);
  assert.equal(ops.upload.length, 100);
  assert(ops.upload.every(op => op.baseRevision === 0 && op.data.categoryId === ops.create[0].id));
  assert.notEqual(bodies[7].deviceId, bodies[8].deviceId);
  assert.equal(ops.winner[0].baseRevision, ops.loser[0].baseRevision);
  assert.equal(ops.mixed[2].data.contentHash, ops.upload[0].data.contentHash);
  assert.notEqual(ops.mixed[2].id, ops.upload[0].id);
  assert.equal(ops.removeItem[0].baseRevision, 3);
  assert.equal(ops.cascade[0].baseRevision, 1);
  assert(bodies.slice(15).every(body => body.changes.length === 0));
});

test('wrong write semantics fail even with well-formed envelopes', async () => {
  for (const [name, corrupt, reason] of [
    ['create', p => { p.acknowledged = []; }, /覆盖/],
    ['create', p => { p.acknowledged.push(p.acknowledged[0]); }, /重复/],
    ['create', p => { p.acknowledged[0].revision = 2 ** 53; }, /ack/],
    ['create', p => { p.changes = []; p.cursor = 0; }, /本设备/],
    ['retry', p => { p.acknowledged[0].revision = 2; }, /重试/],
    ['reuse', () => {}, /复用/],
    ['rollback', p => { p.changes = [tombstone(2)]; p.cursor = 2; }, /部分写入/],
    ['upload', p => { p.changes[0].data.contentHash = 'recomputed'; }, /本设备/],
    ['upload', p => {
      const [first, second] = p.changes;
      for (const field of ['id', 'data']) [first[field], second[field]] = [second[field], first[field]];
      [p.acknowledged[99].revision, p.acknowledged[98].revision] = [3, 2];
    }, /顺序/],
    ['loser', p => { p.acknowledged = [ack(p.conflicts[0], 102)]; p.conflicts = []; }, /分配/],
    ['mixed', p => { p.conflicts[0].current.id = 'wrong'; }, /current/],
    ['mixed', p => { p.conflicts[0].operationId = p.acknowledged[0].operationId; }, /重复/],
    ['reviveItem', p => { p.conflicts[0].current = item; }, /current/],
    ['cascade', p => { p.changes.splice(1, 1); }, /子项墓碑/],
    ['reviveParent', p => { p.conflicts[1].current = tombstone(105); }, /current/],
    ['conflictRetry', p => { p.conflicts[0].current = tombstone(105); }, /current/],
    ['delayed', p => { p.hasMore = false; }, /跨页/],
    ['last', p => { p.changes.shift(); }, /重放/],
  ]) {
    const transcript = writeTranscript();
    const index = Object.keys(transcript).indexOf(name);
    const steps = Object.values(transcript).slice(0, index + 1);
    const original = steps[index];
    steps[index] = async body => {
      const payload = await original(body).json();
      corrupt(payload);
      return ok(payload);
    };
    steps.push(() => ok(page())); // clean recovery scan
    const result = await run({ write: true, steps });
    assert.equal(result.exit, 1);
    assert.match(result.output, reason);
  }
});

test('lost write response: cleanup deletes only generated IDs, checks replay and remains a failure', async () => {
  let created;
  const unrelated = { ...item, entity: 'category', id: 'other', revision: 2 };
  const result = await run({ write: true, steps: [
    () => ok(page()),
    ({ changes: [op] }) => {
      created = change(op, 1);
      unrelated.data = { ...op.data, name: sensitive };
      throw new Error(`${sensitive} ${key}`);
    },
    () => ok(page([created, unrelated])),
    ({ changes: [op] }) => ok(page([change(op, 3)], { acknowledged: [ack(op, 3)] })),
    () => ok(page([created, unrelated, { ...tombstone(3), id: created.id }])),
  ] });
  assert.equal(result.exit, 1);
  assert.match(result.output, /网络/);
  assert.deepEqual(result.bodies.map(b => b.changes.length), [0, 1, 0, 1, 0]);
  const [del] = result.bodies[3].changes;
  assert.equal(del.action, 'delete');
  assert.equal(del.id, created.id);
  assert.equal(del.baseRevision, 1);
});

test('cleanup refuses to cascade over an unknown child', async () => {
  let root;
  const result = await run({ write: true, steps: [
    () => ok(page()),
    ({ changes: [op] }) => { root = change(op, 1); return ok(page([root])); },
    () => ok(page([root, { ...item, revision: 2, data: { ...item.data, categoryId: root.id } }])),
  ] });
  assert.equal(result.exit, 1);
  assert.match(result.output, /无法确认清理/);
  assert.equal(result.bodies.length, 3);
});

test('ack ahead of the first page cannot advance the cursor or cause an upload retry', async () => {
  const transcript = writeTranscript();
  const { upload } = transcript;
  let tail;
  transcript.upload = async body => {
    const { acknowledged, changes } = await upload(body).json();
    tail = changes.slice(1);
    return ok(page(changes.slice(0, 1), { acknowledged, hasMore: true }));
  };
  const steps = Object.values(transcript);
  const index = steps.indexOf(transcript.upload);
  steps.splice(index + 1, 0, () => ok(page(tail)));
  const result = await run({ write: true, steps });
  assert.equal(result.exit, 0, result.output);
  assert.equal(result.bodies[index + 1].cursor, 2);
  assert.deepEqual(result.bodies[index + 1].changes, []);
});

test('expiration before a write: drain replay, then retry the exact pending batch', async () => {
  const transcript = writeTranscript();
  const steps = Object.values(transcript);
  const index = steps.indexOf(transcript.reviveParent);
  steps.splice(index, 0, () => error(409, 'CURSOR_EXPIRED'), transcript.replay, transcript.last);
  const result = await run({ write: true, steps });
  assert.equal(result.exit, 0, result.output);
  const [first, replay, more, retry] = result.bodies.slice(index);
  assert.deepEqual([replay.cursor, more.cursor], [0, 200]);
  assert.deepEqual([...replay.changes, ...more.changes], []);
  assert.deepEqual(first, retry);
});

test('expiration during pagination: keep the ack and do not repeat the committed batch', async () => {
  const transcript = writeTranscript();
  const { cascade } = transcript;
  transcript.cascade = async body => {
    const { acknowledged, changes } = await cascade(body).json();
    return ok(page(changes.slice(0, 1), { acknowledged, hasMore: true }));
  };
  const steps = Object.values(transcript);
  const index = steps.indexOf(transcript.cascade) + 1;
  steps.splice(index, 0, () => error(409, 'CURSOR_EXPIRED'), transcript.replay, transcript.last);
  const result = await run({ write: true, steps });
  assert.equal(result.exit, 0, result.output);
  const pulls = result.bodies.slice(index, index + 3);
  assert.deepEqual(pulls.map(b => b.cursor), [105, 0, 200]);
  assert(pulls.every(b => b.changes.length === 0));
});
