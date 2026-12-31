"""Reconcile a focused Ray whereami with the same local surface worker."""
import argparse
import base64
from collections import Counter
import hashlib
import json
from pathlib import Path
import struct
import subprocess

REJECTED = {'B': 'ray-budget', 'C': 'authored-clearing', 'W': 'unsupported-surface'}
DRAW = {'m': 'mesh', 's': 'splats', 'b': 'both', 'n': 'no-primary-submission'}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def reconcile(camera, worker, resource):
    page = camera['terrain']['surfaceStream']
    audit = page['audit']
    require('draw' in audit and audit['frame'] == camera['lastRecordedFrame'],
            'No matching submitted frame. Wait for the page and request whereami again.')
    query = dict(audit['request'], placementAudit=True)
    reply = json.loads(subprocess.check_output(
        [worker, '--surface-worker', resource], text=True, input=json.dumps(query) + '\n'))
    require('error' not in reply, reply.get('error'))
    buf = base64.b64decode(reply['records'], validate=True)
    require(page['home'] == reply['home'] == query['home'] and
            audit['models'] == reply['models'] and
            hashlib.sha256(buf).hexdigest() == audit['recordsSha256'],
            'Worker replay changed. Refusing to join placements.')
    detail = reply['detail']
    dropped = detail.pop('workerOmitted')
    require(detail == page['detail'] and len(dropped) == detail['admitted'] - detail['supplied'],
            'Worker detail counts or registered providers changed')
    count, = struct.unpack_from('<I', buf)
    require(len(audit['decisions']) == len(audit['draw']) == page['supplied'] == count,
            'Incomplete audit')
    records = {}
    at = 4
    for decision, draw in zip(audit['decisions'], audit['draw']):
        n = buf[at]
        key = buf[at + 1:at + 1 + n].decode()
        at += 1 + n
        model, secondary, x, z, scale, turn = struct.unpack_from('<BBffff', buf, at)
        at += 18
        require(key not in records and (draw == '-') == (decision != 'A'), 'Invalid placement join')
        form, variant = reply['models'][model]
        status = REJECTED[decision] if draw == '-' else DRAW[draw.lower()]
        records[key] = dict(form=form, variant=variant, secondary=bool(secondary),
                            nominalXZ=[x, z], scale=scale, turn=turn, status=status,
                            rayTree=draw.isupper())
    require(at == len(buf) and audit['decisions'].count('A') == page['accepted'],
            'Inconsistent record totals')
    groups = page['selection']['groups']
    draw = audit['draw']
    for name, actual in [('meshes', sum(c in 'mb' for c in draw.lower())),
                         ('splats', sum(c in 'sb' for c in draw.lower())),
                         ('rayTree', sum(c.isupper() for c in draw))]:
        require(actual == sum(g[name] for g in groups), 'Draw totals changed for ' + name)
    for key, form in dropped:
        require(key not in records, 'Worker reported duplicate omission')
        records[key] = dict(form=form, secondary=True, status='worker-budget')
    return records


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('camera', type=Path)
    parser.add_argument('resource', type=Path)
    parser.add_argument('--worker', required=True, type=Path)
    parser.add_argument('--log', type=Path, help='new JSONL file with every returned ID and outcome')
    parser.add_argument('--id', action='append', default=[], help='look up a requested ID')
    args = parser.parse_args()
    camera = json.loads(args.camera.read_text())
    page = camera['terrain']['surfaceStream']
    records = reconcile(camera, args.worker, args.resource)
    context = dict(home=page['home'], frame=page['audit']['frame'], digest=page['digest'])
    if args.log:
        with args.log.open('x') as log:
            for key, row in records.items():
                print(json.dumps(dict(context, id=key, **row)), file=log)
    print(json.dumps(dict(context, detail=page['detail'], secondaryLimit=page['audit']['secondaryLimit'],
                         outcomes=Counter(r['status'] for r in records.values()),
                         requested={k: records.get(k, {'status': 'unknown-on-this-page'}) for k in args.id})))


if __name__ == '__main__':
    main()
