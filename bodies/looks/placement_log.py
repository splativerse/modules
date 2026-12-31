"""Reconcile a focused Ray whereami with the same local surface worker."""
import argparse
import base64
from collections import Counter
import hashlib
import json
from pathlib import Path
import struct
import tempfile
import subprocess

REJECTED = {'B': 'ray-budget', 'C': 'authored-clearing', 'W': 'unsupported-surface'}
DRAW = {'m': 'mesh', 's': 'splats', 'b': 'both', 'n': 'no-primary-submission'}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def decode(reply, buf):
    at = 4
    for _ in range(struct.unpack_from('<I', buf)[0]):
        n = buf[at]
        key = buf[at + 1:at + 1 + n].decode()
        at += 1 + n
        model, secondary, x, z, scale, turn = struct.unpack_from('<BBffff', buf, at)
        at += 18
        form, variant = reply['models'][model]
        yield key, dict(form=form, variant=variant, secondary=bool(secondary),
                        nominalXZ=[x, z], scale=scale, turn=turn)
    require(at == len(buf), 'Unexpected trailing record data')


def compare_reservation(worker, resource, query, scene, records):
    # Replay only the selected page. Keep every other declared reservation.
    manifest = json.loads(resource.read_text())
    targets = [r for r in manifest['catalogue'] if r.get('kind') == 'scene'
               and r.get('id') == scene and r.get('parent') == manifest['body']
               and 'ground-radius' in r]
    require(len(targets) == 1, 'Expected one named geographic ground reservation')
    radius = targets[0].pop('ground-radius')
    manifest['groundReservations'] -= 1
    if not manifest['groundReservations']:
        del manifest['groundReservations']
    with tempfile.TemporaryDirectory() as tmp:
        alternate = Path(tmp) / 'surface.json'
        alternate.write_text(json.dumps(manifest))
        before = replay(worker, alternate, query)
    prior = dict(decode(before, base64.b64decode(before['records'], validate=True)))
    for key, members in before.get('standGroups', {}).items():
        prior[key]['members'] = members
    for key, form in before['detail']['workerOmitted'] + before['detail'].get('workerTapered', []):
        prior[key] = dict(form=form)
    # These are net consequences, including secondary effects such as
    # neighbour release and delivery budget refill around the boundary.
    changes = {}
    for key in sorted(prior.keys() | records.keys()):
        if key not in records:
            changes[key] = 'removed'
        elif key not in prior:
            changes[key] = 'added'
        elif prior[key]['form'] != records[key]['form']:
            changes[key] = 'changed-form'
        elif ('variant' in prior[key]) != ('variant' in records[key]):
            changes[key] = 'budget-shift'
        elif any(records[key][k] != v for k, v in prior[key].items()):
            changes[key] = 'changed-placement'
    return dict(scene=scene, radiusM=radius, counts=Counter(changes.values()), changes=changes)


def replay(worker, resource, query):
    reply = json.loads(subprocess.check_output(
        [worker, '--surface-worker', resource], text=True, input=json.dumps(query) + '\n'))
    require('error' not in reply, reply.get('error'))
    require(reply['home'] == query['home'], 'Unexpected worker page')
    return reply


def reconcile(camera, worker, resource, report=None, scene=None):
    page = camera['terrain']['surfaceStream']
    audit = page['audit']
    require('draw' in audit and audit['frame'] == camera['lastRecordedFrame'],
            'No matching submitted frame. Wait for the page and request whereami again.')
    query = dict(audit['request'], placementAudit=True)
    reply = replay(worker, resource, query)
    buf = base64.b64decode(reply['records'], validate=True)
    require(page['home'] == reply['home'] == query['home'] and
            audit['models'] == reply['models'] and
            hashlib.sha256(buf).hexdigest() == audit['recordsSha256'],
            'Worker replay changed. Refusing to join placements.')
    detail = reply['detail']
    dropped = detail.pop('workerOmitted')
    tapered = detail.pop('workerTapered', [])
    require(detail == page['detail'] and len(tapered) == detail.get('tapered', 0) and
            len(dropped) + len(tapered) == detail['admitted'] - detail['supplied'],
            'Worker detail counts or registered providers changed')
    count, = struct.unpack_from('<I', buf)
    require(len(audit['decisions']) == len(audit['draw']) == page['supplied'] == count,
            'Incomplete audit')
    records = {}
    for i, (key, row) in enumerate(decode(reply, buf)):
        decision, draw = audit['decisions'][i], audit['draw'][i]
        require(key not in records and (draw == '-') == (decision != 'A'), 'Invalid placement join')
        status = REJECTED[decision] if draw == '-' else DRAW[draw.lower()]
        records[key] = dict(row, status=status, rayTree=draw.isupper())
    require(audit['decisions'].count('A') == page['accepted'], 'Inconsistent record totals')
    groups = page['selection']['groups']
    draw = audit['draw']
    for name, actual in [('meshes', sum(c in 'mb' for c in draw.lower())),
                         ('splats', sum(c in 'sb' for c in draw.lower())),
                         ('rayTree', sum(c.isupper() for c in draw))]:
        require(actual == sum(g[name] for g in groups), 'Draw totals changed for ' + name)
    grouped = set()
    for key, members in reply.get('standGroups', {}).items():
        require(records[key]['form'] == 'ground-stand' and len(members) >= 2, 'Invalid stand')
        for member in members:
            require(member not in grouped and member not in records, 'Duplicate stand root')
            grouped.add(member)
        records[key]['members'] = members
    for key, form in tapered:
        require(key not in records, 'Worker reported duplicate thinning')
        records[key] = dict(form=form, secondary=True, status='worker-taper')
    for key, form in dropped:
        require(key not in records, 'Worker reported duplicate omission')
        records[key] = dict(form=form, secondary=True, status='worker-budget')
    if report is not None:
        report['traversal'] = reply.get('traversal')
        if scene:
            report['reservation'] = compare_reservation(worker, resource, query, scene, records)
    return records


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('camera', type=Path)
    parser.add_argument('resource', type=Path)
    parser.add_argument('--worker', required=True, type=Path)
    parser.add_argument('--log', type=Path, help='new JSONL file with every returned ID and outcome')
    parser.add_argument('--id', action='append', default=[], help='look up a requested ID')
    parser.add_argument('--without', metavar='SCENE', help='also replay without this scene’s ground radius')
    args = parser.parse_args()
    camera = json.loads(args.camera.read_text())
    page = camera['terrain']['surfaceStream']
    report = {}
    records = reconcile(camera, args.worker, args.resource, report, args.without)
    changes = report.get('reservation', {}).pop('changes', {})
    def describe(key):
        if key not in records:
            for group, record in records.items():
                if key in record.get('members', ()):
                    return dict(record, representedBy=group)
        row = records.get(key, {'status': 'unknown-on-this-page'})
        return dict(row, scene=args.without, effect=changes[key]) if key in changes else row
    context = dict(home=page['home'], frame=page['audit']['frame'], digest=page['digest'])
    if args.log:
        with args.log.open('x') as log:
            for key in sorted(records.keys() | changes.keys()):
                print(json.dumps(dict(context, id=key, **describe(key))), file=log)
    print(json.dumps(dict(context, **report, detail=page['detail'], secondaryLimit=page['audit']['secondaryLimit'],
                         outcomes=Counter(r['status'] for r in records.values()),
                         requested={k: describe(k) for k in args.id})))


if __name__ == '__main__':
    main()
