"""Cross-check clipped ground observations against a wider enumeration."""
from collections import Counter
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile

sample, system = sys.argv[1:]
selected = ['biosphere','lithos','plantae','botanist','ground-window']
world = subprocess.check_output([system, '17305', '--with', 'climate', '--with', 'biosphere'])


def query(lat, lon, east, radius, profile=selected, data=world):
    anchor = dict(id='site', kind='scene', parent='p2', asset='survey/reference',
                  latitude=lat, longitude=lon, height=2)
    args = [sample, *('--with='+m for m in profile), 'site', str(east), '0', '0', '0', str(radius), 'p2']
    response = json.loads(subprocess.check_output(args, input=data+json.dumps(anchor).encode(), timeout=15))
    return response['targets'][0]['ground.occupied']


with tempfile.TemporaryDirectory() as temp:
    probe = Path(temp) / 'terrain'
    probe.write_bytes(Path(__file__).with_name('terrain_fixture.py').read_bytes())
    probe.chmod(0o700)
    os.environ.update(SPLATIVERSE_TERRAIN_PROBE=str(probe), PROBE_RESULT='plain')
    for lat,lon in [(0,30),(45,90),(math.degrees(math.atan(1/math.sqrt(2))),45)]:
        answer = query(lat,lon,0,2)
        assert answer['status']=='available', answer
        rows = answer['patch']['decisions']
        print(lat,lon,len(rows),Counter(r['kind'] for r in rows),Counter(r['reason'] for r in rows),
              {r['owner'][0] for r in rows},answer['patch']['plots'])
        assert len({r['id'] for r in rows}) == len(rows)
        assert answer['value'] == sum(r['admitted'] for r in rows) > 0
        assert all(r['reason'] != 'patch_edge' for r in rows)
        assert len({r['owner'][0] for r in rows}) == {30:1, 90:2, 45:3}[lon]
        accepted = [r for r in rows if r['admitted']]
        assert all(math.dist(a['body_m'],b['body_m']) > a['radius_m'] + b['radius_m']
                   for i,a in enumerate(accepted) for b in accepted[:i])
        def clipped(east, profile):
            # Each invocation starts a fresh sampler with no page cache.
            small = query(lat,lon,east,.95,profile)
            assert small['status']=='available', small
            centre = small['patch']['centre_m']
            expected = [r for r in rows if math.dist(r['body_m'],centre)<=.95]
            assert expected and expected == small['patch']['decisions']
            return {r['id'] for r in expected}
        west, east = clipped(-.35,selected), clipped(.35,selected)
        assert west & east and west-east and east-west
        # Drop both windows, request an unrelated disk, then return in
        # reverse order with reversed provider selection.
        assert query(0, 10, 0, .5)['status']=='available'
        assert east == clipped(.35,selected[::-1])
        assert west == clipped(-.35,selected[::-1])

    assert query(0,30,0,3)['status']=='unsupported'
    stones = query(0,30,0,1,['lithos','ground-window'])['patch']['decisions']
    assert stones and all(r['kind']=='stone' for r in stones)
    sterile = subprocess.check_output([system,'17305','--with','climate','--with','biosphere',
                                       '--set','p2.biosphere-fraction=0'])
    assert query(0,30,0,1,data=sterile)['patch']['decisions'] == stones
    combined = query(0,30,0,1)['patch']['decisions']
    assert [r for r in combined if r['kind']=='stone'] == stones
    assert any(r['kind']=='flower' and r['admitted'] for r in combined)
    # Exercise a real crossing footprint independent of survey edges.
    assert any(r['admitted'] and min(*r['uv'],1-r['uv'][0],1-r['uv'][1])*1.2 < r['radius_m']
               for r in combined)
