import { randomBytes, randomUUID } from 'node:crypto';
import { pathToFileURL } from 'node:url';
import { isDeepStrictEqual, parseArgs } from 'node:util';

const UPLOAD_LIMIT = 100;
const DOWNLOAD_LIMIT = 200;
const MAX_PAGES = 1000;
const usage = '用法：设置 IPASTE_API_KEY 后运行 node verify.mjs --url URL [--allow-write]';

// Only local, constant diagnostics may cross the CLI boundary.
class CheckFailure extends Error {}
const diagnostic = error => error instanceof CheckFailure ? error.message : '网络、超时或响应解析异常';
function check(condition, message) {
  if (!condition) throw new CheckFailure(message);
}

function options(args, env) {
  let values;
  try {
    ({ values } = parseArgs({ args, options: {
      url: { type: 'string', multiple: true },
      'allow-write': { type: 'boolean' },
    } }));
  } catch {
    throw new CheckFailure(usage);
  }
  check(values.url?.length === 1 && /^[!-~]+$/.test(env.IPASTE_API_KEY ?? ''), usage);
  return { base: serviceAddress(values.url[0]), key: env.IPASTE_API_KEY, write: values['allow-write'] === true };
}

function serviceAddress(address) {
  const raw = address.trim();
  // Match cloud/client.rs: reject repaired authorities, including empty userinfo.
  const parts = /^https?:\/\/([^@\\/?#]+)(?:\/[^\\?#]*)?$/i.exec(raw);
  check(parts && !/\p{Cc}/u.test(raw),
    '请填写服务基址，例如 https://sync.example.com/team');
  let url;
  try {
    url = new URL(raw);
  } catch {
    throw new CheckFailure('无效的服务地址');
  }
  // URL would silently turn 127.1, integer IPs and escaped names into loopback.
  const literal = parts[1].replace(/:\d*$/, '').toLowerCase();
  const local = literal === url.hostname && ['localhost', '127.0.0.1', '[::1]'].includes(literal);
  check(url.protocol === 'https:' || local, '远程服务请使用 HTTPS');
  return url.href.replace(/\/+$/, '');
}

const object = value => value !== null && typeof value === 'object' && !Array.isArray(value);
const fields = (value, ...names) => object(value) && Object.keys(value).length === names.length &&
  names.every(name => Object.hasOwn(value, name));
const text = value => typeof value === 'string';
const identifier = value => text(value) && value.trim().length > 0;
const entityId = value => identifier(value) && Buffer.byteLength(value) <= 256 && !/\p{Cc}/u.test(value);
const version = value => Number.isSafeInteger(value) && value >= 0;
const revision = value => version(value) && value > 0;
const nullable = validate => value => value === null || validate(value);
function timestamp(value) {
  if (!text(value) || !/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}(?:Z|\+00:00)$/.test(value)) return false;
  const date = new Date(value);
  return Number.isFinite(date.valueOf()) && date.toISOString() === value.replace(/\+00:00$/, 'Z');
}

const common = { sortOrder: Number.isSafeInteger, createdAt: timestamp, updatedAt: timestamp };
const schemas = {
  category: { ...common, name: identifier, color: text },
  categoryItem: {
    ...common, categoryId: entityId, clipSnapshotId: entityId,
    clipType: type => ['text', 'link', 'color', 'html'].includes(type),
    contentHash: identifier, displayName: nullable(text), previewText: text, text,
    isPinned: value => typeof value === 'boolean', pinOrder: nullable(Number.isSafeInteger),
  },
};

function validateChange(change) {
  check(object(change) && revision(change.revision) && entityId(change.id) &&
    (change.entity === 'category' || change.entity === 'categoryItem'), '无效的服务端变化');
  if (change.action === 'delete') {
    check(fields(change, 'revision', 'entity', 'action', 'id'), '删除事件应省略 data');
    return;
  }
  const schema = schemas[change.entity];
  check(change.action === 'upsert' && fields(change, 'revision', 'entity', 'action', 'id', 'data') &&
    fields(change.data, ...Object.keys(schema)) &&
    Object.entries(schema).every(([key, validate]) => validate(change.data[key])), '无效的 upsert 数据体');
}

function validatePage(page, request) {
  check(fields(page, 'ok', 'workspaceId', 'cursor', 'acknowledged', 'changes', 'conflicts', 'hasMore') &&
    page.ok === true && page.workspaceId === request.workspaceId && version(page.cursor) &&
    typeof page.hasMore === 'boolean' && Array.isArray(page.changes) && page.changes.length <= DOWNLOAD_LIMIT &&
    Array.isArray(page.acknowledged) && Array.isArray(page.conflicts), '无效的 sync 响应或下行超限');
  const remaining = new Set(request.changes.map(op => op.operationId));
  for (const ack of page.acknowledged) {
    check(fields(ack, 'operationId', 'revision') && remaining.delete(ack.operationId) && revision(ack.revision), '无效或重复的 ack');
  }
  for (const conflict of page.conflicts) {
    check(fields(conflict, 'operationId', 'current') && remaining.delete(conflict.operationId), '无效或重复的 conflict');
    validateChange(conflict.current);
  }
  check(remaining.size === 0, '操作未被 ack 或 conflict 覆盖');
  let last = request.cursor;
  for (const change of page.changes) {
    validateChange(change);
    check(change.revision > last, 'feed 版本未严格递增');
    last = change.revision;
  }
  check(page.cursor === last && (!page.hasMore || last > request.cursor), '游标越界或分页没有进展');
}

async function readJson(response, limit) {
  check(/^application\/json(?:\s*;|$)/i.test(response.headers.get('content-type')), '接口未返回 application/json');
  const chunks = [];
  let bytes = 0;
  for await (const chunk of response.body) {
    bytes += chunk.length;
    check(bytes <= limit, '响应超过客户端大小限制');
    chunks.push(chunk);
  }
  return JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(Buffer.concat(chunks)));
}

function client({ base, key }, fetchImpl) {
  async function request(body, token = key) {
    const headers = { Accept: 'application/json' };
    if (token !== null) headers.Authorization = `Bearer ${token}`;
    if (body) headers['Content-Type'] = 'application/json';
    const response = await fetchImpl(`${base}/api/v1/${body ? 'sync' : 'health'}`, {
      method: body ? 'POST' : 'GET', headers, body: body && JSON.stringify(body),
      redirect: 'error', credentials: 'omit', signal: AbortSignal.timeout(body ? 30000 : 8000),
    });
    check(!response.redirected && (response.status < 300 || response.status >= 400), '拒绝重定向');
    const json = await readJson(response, body && response.status === 200 ? 16 * 1024 * 1024 : 64 * 1024);
    check(object(json), '响应不是 JSON 对象');
    if (response.status !== 200) {
      check(fields(json, 'ok', 'error') && json.ok === false && fields(json.error, 'code', 'message') &&
        identifier(json.error.code) && identifier(json.error.message), '错误响应格式不符');
    }
    return { status: response.status, json };
  }

  async function probe(body) {
    for (const token of [null, randomUUID()]) {
      const { status } = await request(body, token);
      check(status === 401 || status === 403, '接口未拒绝缺失或错误的 Bearer 凭据');
    }
  }

  async function connect(deviceId) {
    await probe();
    const { status, json } = await request();
    check(status === 200 && fields(json, 'ok', 'service', 'protocolVersion', 'workspaceId', 'capabilities') &&
      fields(json.capabilities, 'incrementalSync') && json.ok === true && json.service === 'ipaste-cloud' &&
      json.protocolVersion === 1 && identifier(json.workspaceId) &&
      json.capabilities.incrementalSync === true,
      'health 鉴权、服务标识、协议版本或能力不符');
    const workspaceId = json.workspaceId;
    const empty = { workspaceId, deviceId, cursor: 0, changes: [] };
    await probe(empty);
    const mismatch = await request({ ...empty, workspaceId: randomUUID() });
    check(mismatch.status === 409 && mismatch.json.error.code === 'WORKSPACE_MISMATCH',
      '未正确拒绝错误的工作空间');
    return workspaceId;
  }

  return { connect, request };
}

function synchronizer(request, workspaceId, write) {
  // Submit operations once. Continuation pages are pulls, not repeated writes.
  return async function sync(deviceId, start = 0, operations = [], known = []) {
    check(write || !operations.length, '当前为只读模式');
    check(operations.length <= UPLOAD_LIMIT, '上行超限');
    let cursor = start;
    let pending = operations;
    let result;
    let feed = [];
    let expired;
    for (let i = 0; i < MAX_PAGES; i++) {
      const body = { workspaceId, deviceId, cursor, changes: pending };
      const { status, json } = await request(body);
      if (status === 409 && json.error.code === 'CURSOR_EXPIRED') {
        check(cursor > 0 && !expired, '初始游标失效或反复过期');
        expired = { cursor, tombstones: [...known, ...feed].filter(c => c.action === 'delete') };
        pending = [];
        feed = [];
        cursor = 0;
        continue;
      }
      check(status === 200, 'sync 请求失败');
      validatePage(json, body);
      if (pending.length || !operations.length) {
        result ??= { acknowledged: json.acknowledged, conflicts: json.conflicts };
      }
      pending = [];
      // In read-only mode we only need tombstones for an expiry check, not private content.
      feed.push(...(write ? json.changes : json.changes.filter(c => c.action === 'delete')));
      cursor = json.cursor;
      if (!json.hasMore) {
        if (expired) {
          const replay = new Map(feed.map(change => [change.revision, change]));
          check(cursor >= expired.cursor && expired.tombstones.every(change =>
            isDeepStrictEqual(replay.get(change.revision), change)), '游标过期后重放回退或遗漏墓碑');
          // Replay before retrying a rejected write. Never resubmit an accepted batch.
          if (!result) {
            pending = operations;
            continue;
          }
        }
        return { ...result, cursor, changes: expired ? feed.filter(c => c.revision > start) : feed };
      }
    }
    throw new CheckFailure('超过分页安全上限');
  };
}

const upsert = (entity, data, id = randomUUID(), baseRevision = 0) =>
  ({ operationId: randomUUID(), entity, action: 'upsert', id, baseRevision, data });
const remove = ({ entity, id, revision }) =>
  ({ operationId: randomUUID(), entity, action: 'delete', id, baseRevision: revision });
const event = ({ entity, action, id, data }, revision) =>
  ({ revision, entity, action, id, ...(action === 'upsert' && { data }) });

function fixtures() {
  const now = new Date().toISOString();
  const dates = { createdAt: now, updatedAt: now };
  const parent = upsert('category', {
    ...dates, name: `iPaste-${randomUUID()}`, color: '#3377CC', sortOrder: 0,
  });
  const item = sortOrder => upsert('categoryItem', {
    ...dates, sortOrder, categoryId: parent.id, clipSnapshotId: randomUUID(), clipType: 'text',
    // Intentionally independent of text: the server must preserve the client's hash.
    contentHash: randomBytes(32).toString('hex'), displayName: null, isPinned: false, pinOrder: null,
    previewText: `iPaste ${sortOrder}`, text: `iPaste ${sortOrder}`,
  });
  const items = Array.from({ length: UPLOAD_LIMIT }, (_, i) => item(i));
  const duplicate = upsert('categoryItem', { ...items[0].data, clipSnapshotId: randomUUID() });
  return { parent, items, duplicate, orphan: item(items.length), canary: item(items.length + 1) };
}

function checkConflicts({ acknowledged, conflicts }, rejected, acceptedCount) {
  check(acknowledged.length === acceptedCount && conflicts.length === rejected.length,
    'ack 与 conflict 分配不符');
  for (const [op, current] of rejected) {
    const conflict = conflicts.find(c => c.operationId === op.operationId);
    check(isDeepStrictEqual(conflict?.current, current), '冲突未返回预期的 current');
  }
}

function checkBatch(result, accepted, rejected = [], cascade = []) {
  checkConflicts(result, rejected, accepted.length);
  const { acknowledged, changes } = result;
  const remaining = new Map(changes.map(c => [c.revision, c]));
  const applied = accepted.map(op => {
    const ack = acknowledged.find(a => a.operationId === op.operationId);
    const change = remaining.get(ack?.revision);
    check(change && isDeepStrictEqual(change, event(op, ack.revision)), 'feed 遗漏或改写了本设备操作');
    remaining.delete(ack.revision);
    return change;
  });
  check(applied.every((c, i) => !i || c.revision > applied[i - 1].revision), '批次没有按请求顺序提交');
  const children = new Set(cascade.map(child => child.id));
  for (const change of remaining.values()) {
    check(change.entity === 'categoryItem' && change.action === 'delete' && children.delete(change.id),
      'feed 包含额外变化');
  }
  check(children.size === 0, '分类删除遗漏子项墓碑');
  return applied;
}

async function raceEdits(sync, devices, cursor, history, parent, original) {
  // Wait for BOTH requests even on failure: cleanup must not race an outstanding write.
  const edits = devices.map((_, i) => upsert('category', {
    ...parent.data, name: `iPaste ${i}`, updatedAt: new Date().toISOString(),
  }, parent.id, original.revision));
  const results = await Promise.allSettled(devices.map((device, i) => sync(device, cursor, [edits[i]], history)));
  const responses = results.map(result => {
    if (result.status === 'rejected') throw result.reason;
    return result.value;
  });
  const winner = responses.findIndex(r => r.acknowledged.length === 1);
  check(winner !== -1, '并发更新没有成功者');
  const [current] = checkBatch(responses[winner], [edits[winner]]);
  const loser = responses[1 - winner];
  check(isDeepStrictEqual(loser.changes, [current]), '并发更新未串行可见');
  checkConflicts(loser, [[edits[1 - winner], current]], 0);
  return current;
}

async function exercise(sync, request, workspaceId, a, { parent, items, duplicate, orphan, canary }) {
  const b = randomUUID();
  const history = [];
  const head = () => history.at(-1)?.revision ?? 0;
  async function batch(device, accepted, rejected = [], cascade = []) {
    const ops = [...accepted, ...rejected.map(([op]) => op)];
    const result = await sync(device, head(), ops, history);
    const applied = checkBatch(result, accepted, rejected, cascade);
    history.push(...result.changes);
    return applied;
  }

  const [original] = await batch(a, [parent]);
  const reordered = { ...parent, data: Object.fromEntries(Object.entries(parent.data).reverse()) };
  const retry = await sync(b, head(), [reordered], history);
  check(retry.acknowledged[0]?.revision === original.revision && retry.changes.length === 0,
    '跨设备重试没有复用原 ack 或产生了重复变化');
  const altered = { ...parent, data: { ...parent.data, name: 'iPaste changed' } };
  const reused = await request({ workspaceId, deviceId: a, cursor: head(), changes: [canary, altered] });
  check([400, 422].includes(reused.status) &&
    !['WORKSPACE_MISMATCH', 'CURSOR_EXPIRED'].includes(reused.json.error.code),
    '复用 operationId 修改内容未被明确拒绝');
  const afterFailure = await sync(a, head(), [], history);
  check(afterFailure.changes.length === 0, '拒绝批次后仍有部分写入');

  const children = await batch(a, items);
  const peer = await sync(b, original.revision, [], history);
  check(isDeepStrictEqual(peer.changes, history.slice(1)), '第二台设备增量不一致');

  const current = await raceEdits(sync, [a, b], head(), history, parent, original);
  history.push(current);

  const stale = upsert('category', parent.data, parent.id, original.revision);
  const pin = upsert('categoryItem', {
    ...items[1].data, displayName: 'Pinned', isPinned: true, pinOrder: 1, updatedAt: new Date().toISOString(),
  }, items[1].id, children[1].revision);
  await batch(b, [pin], [[stale, current], [duplicate, children[0]]]);
  const [deleted] = await batch(a, [remove(children[1])]); // stale delete wins
  const revive = upsert('categoryItem', pin.data, pin.id, deleted.revision);
  await batch(b, [], [[revive, deleted]]);
  const [tombstone] = await batch(a, [remove(original)], [], children.filter(child => child.id !== pin.id));
  const recreate = upsert('category', parent.data, parent.id, tombstone.revision);
  await batch(b, [], [[recreate, tombstone], [orphan, tombstone]]);

  // Idempotent conflicts must keep their original current, even after a cascade.
  await batch(a, [], [[duplicate, children[0]], [stale, current]]);
  const delayed = await sync(randomUUID(), original.revision, [], history);
  check(isDeepStrictEqual(delayed.changes, history.slice(1)), '跨页增量遗漏、重复或改写变化');
  const replay = await sync(b, 0, [], history);
  check(isDeepStrictEqual(replay.changes, history), '从 0 重放不一致或遗漏墓碑');
}

// Even a lost or malformed response may have committed. Never take deletion targets
// from another workspace, from conflict.current, or from arbitrary feed entries.
async function cleanup(sync, device, { parent, items, duplicate, orphan, canary }) {
  const owned = new Set([...items, duplicate, orphan, canary].map(op => op.id));
  async function live() {
    const { changes, cursor } = await sync(device);
    const latest = new Map(changes.map(c => [`${c.entity}:${c.id}`, c]));
    const active = [...latest.values()].filter(c => c.action === 'upsert');
    const children = active.filter(c => c.entity === 'categoryItem' && c.data.categoryId === parent.id);
    check(children.every(c => owned.has(c.id)), '发现其他条目，已跳过级联删除');
    const root = active.find(c => c.entity === 'category' && c.id === parent.id);
    return { cursor, targets: root ? [...children, root] : children };
  }
  let { cursor, targets } = await live();
  if (!targets.length) return;
  while (targets.length) {
    const ops = targets.splice(0, UPLOAD_LIMIT).map(remove);
    ({ cursor } = await sync(device, cursor, ops));
  }
  check(!(await live()).targets.length, '仍有未清理的数据');
}

async function verify(config, fetchImpl) {
  const a = randomUUID();
  const { connect, request } = client(config, fetchImpl);
  const workspaceId = await connect(a);
  const sync = synchronizer(request, workspaceId, config.write);
  if (!config.write) {
    await sync(a);
    return;
  }

  const empty = { workspaceId, deviceId: a, cursor: 0, changes: [] };
  const { status, json } = await request(empty);
  check(status === 200, '无法确认工作空间为空');
  validatePage(json, empty);
  check(json.cursor === 0 && !json.hasMore && json.changes.length === 0, '请使用全新的专用空空间');
  const data = fixtures();
  try {
    await exercise(sync, request, workspaceId, a, data);
  } catch (error) {
    // On success the deletion tests and final replay already verified cleanup.
    try {
      await cleanup(sync, a, data);
    } catch {
      throw new CheckFailure(`${diagnostic(error)}；无法确认清理完成，请检查并销毁专用测试空间`);
    }
    throw error;
  }
}

export async function main(args, env, fetchImpl, log) {
  try {
    const config = options(args, env);
    await verify(config, fetchImpl);
    log(config.write ? 'v1 读写验证通过，已确认删除测试数据' : 'v1 只读验证通过');
    return 0;
  } catch (error) {
    log(`验证失败：${diagnostic(error)}`);
    return 1;
  }
}

if (import.meta.main ?? (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href)) {
  process.exitCode = await main(process.argv.slice(2), process.env, globalThis.fetch, console.error);
}
