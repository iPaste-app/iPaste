"""Check the local v1 example transcript against OpenAPI and its final replay."""

import json
from pathlib import Path

import yaml
from jsonschema import Draft202012Validator
from openapi_spec_validator import validate

HERE = Path(__file__).resolve().parent


def check(condition, message):
    if not condition:
        raise ValueError(message)


def read_examples(spec, message, files):
    media = message['content']['application/json']
    # Preserve the document root for local #/components/schemas/... references.
    schema = {**media['schema'], 'components': spec['components']}
    validator = Draft202012Validator(schema, format_checker=Draft202012Validator.FORMAT_CHECKER)
    result = {}
    for name, example in media['examples'].items():
        path = (HERE.parent / example['externalValue']).resolve()
        check(path.parent == HERE and path not in files, f'Unexpected example path: {path}')
        files.add(path)
        body = json.loads(path.read_text(encoding='utf-8'))
        error = next(validator.iter_errors(body), None)
        if error:
            raise ValueError(f'{path.name} {error.json_path}: {error.message}')
        result[name] = body
    return result


def check_page(name, request, page, workspace, history):
    check(request['workspaceId'] == page['workspaceId'] == workspace, f'{name}: workspace')
    operations = {op['operationId']: op for op in request['changes']}
    results = page['acknowledged'] + page['conflicts']
    check(len(operations) == len(request['changes']), f'{name}: repeated operation ID')
    check(sorted(operations) == sorted(r['operationId'] for r in results), f'{name}: coverage')

    start, end = request['cursor'], page['cursor']
    expected = [event for rev, event in history.items() if start < rev <= end]
    check(page['changes'] == expected, f'{name}: skipped or altered event')
    check(end == (expected[-1]['revision'] if expected else start), f'{name}: cursor')
    for ack in page['acknowledged']:
        op = operations[ack['operationId']]
        event = {k: v for k, v in op.items() if k not in ('baseRevision', 'operationId')}
        rev = ack['revision']
        check(history.get(rev) == dict(event, revision=rev), f'{name}: ack does not match replay')
        check(rev <= end or page['hasMore'], f'{name}: missing continuation')
    for conflict in page['conflicts']:
        current = conflict['current']
        check(history.get(current['revision']) == current, f'{name}: current not in replay')


def main():
    spec = yaml.safe_load((HERE.parent / 'openapi.yaml').read_text(encoding='utf-8'))
    validate(spec)
    files = set()
    health = spec['paths']['/api/v1/health']['get']
    sync = spec['paths']['/api/v1/sync']['post']
    ready = read_examples(spec, health['responses']['200'], files)['ready']
    requests = read_examples(spec, sync['requestBody'], files)
    pages = read_examples(spec, sync['responses']['200'], files)
    errors = read_examples(spec, sync['responses']['409'], files)
    check(files == set(HERE.glob('*.json')), 'Unreferenced JSON example')
    check(requests.keys() == pages.keys(), 'Unpaired sync examples')
    codes = {body['error']['code'] for body in errors.values()}
    check(codes == {'CURSOR_EXPIRED', 'WORKSPACE_MISMATCH'}, 'Incomplete 409 examples')

    replay = pages['replay']['changes']
    history = {event['revision']: event for event in replay}
    check(list(history) == sorted(event['revision'] for event in replay), 'Replay order')
    check(requests['replay']['cursor'] == 0 and not pages['replay']['hasMore'], 'Incomplete replay')
    check(pages['create']['cursor'] == requests['pull']['cursor'], 'Continuation cursor')
    for name, request in requests.items():
        check_page(name, request, pages[name], ready['workspaceId'], history)
    print(f'OK: OpenAPI, {len(files)} JSON examples, {len(pages)} sync pairs, {len(history)} revisions')


if __name__ == '__main__':
    main()
