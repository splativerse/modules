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


def query(lat, lon, east, radius, profile=selected, data=world, reserve=None):
    anchor = dict(id='site', kind='scene', parent='p2', asset='survey/reference',
                  latitude=lat, longitude=lon, height=2)
    if reserve is not None:
        anchor["ground-radius"] = reserve
    args = [sample, *('--with='+m for m in profile), 'site', str(east), '0', '0', '0', str(radius), 'p2']
    response = json.loads(subprocess.check_output(args, input=data+json.dumps(anchor).encode(), timeout=15))
    key = 'ground.occupied' if 'ground-window' in profile else 'ground.layers'
    return response['targets'][0][key]


def clipped(lat, lon, rows, east, profile):
    # Each invocation starts a fresh sampler with no page cache.
    small = query(lat,lon,east,.95,profile)
    assert small['status']=='available', small['status']
    centre = small['patch']['centre_m']
    expected = [r for r in rows if math.dist(r['body_m'],centre)<=.95]
    assert expected and expected == small['patch']['decisions']
    return {r['id'] for r in expected}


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
        west, east = clipped(lat,lon,rows,-.35,selected), clipped(lat,lon,rows,.35,selected)
        assert west & east and west-east and east-west
        # Drop both windows, request an unrelated disk, then return in
        # reverse order with reversed provider selection.
        assert query(0, 10, 0, .5)['status']=='available'
        assert east == clipped(lat,lon,rows,.35,selected[::-1])
        assert west == clipped(lat,lon,rows,-.35,selected[::-1])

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

    # Hold the established layer fixed as the short layer is introduced.
    layers = selected[:-1]+['ground-layers']
    founders = selected[:-1]+['ground-founders']
    for lat,lon in [(0,30),(45,90),(math.degrees(math.atan(1/math.sqrt(2))),45)]:
        full = query(lat,lon,0,2,layers)['patch']
        rows = full['decisions']
        coarse = query(lat,lon,0,2,founders)['patch']
        assert [r for r in rows if r['kind']!='short'] == coarse['decisions']
        assert full['support_m'] == 1.25 and coarse['support_m'] == .60
        accepted = [r for r in rows if r['admitted']]
        assert {r['kind'] for r in accepted} == {'stone','tuft','flower','short'}
        assert math.isclose(full['occupied_m2'],sum(math.pi*r['radius_m']**2 for r in accepted))
        assert all(math.dist(a['body_m'],b['body_m']) > a['radius_m']+b['radius_m']
                   for i,a in enumerate(accepted) for b in accepted[:i])
        assert 0 < full['neighbour_visits'] < full['examined']**2
        west, east = clipped(lat,lon,rows,-.35,layers), clipped(lat,lon,rows,.35,layers)
        assert west & east and west-east and east-west
        assert clipped(lat,lon,rows,.35,layers[::-1]) == east and clipped(lat,lon,rows,-.35,layers[::-1]) == west

        # Independently check local shade against every admitted tuft.
        # The inner disk has the entire crown neighbourhood in this result.
        tufts = [r for r in accepted if r['kind']=='tuft']
        cross = False
        for r in rows:
            if r['kind']!='short' or r['reason'] not in ('admitted','local_shade','short_priority'):
                continue
            if math.dist(r['body_m'],full['centre_m']) > 1.55:
                continue
            candidates = []
            for t in tufts:
                d = math.dist(t['body_m'],r['body_m'])
                radius = min(.45,t['crown_radius_m'])
                if d < radius and t['height_m'] > r['height_m']:
                    candidates.append((-.72*(1-(d/radius)**2),t['id'],t['owner']))
            shade,source,owner = min(candidates,default=(0,None,None))
            assert r.get('shaded_by') == source and math.isclose(r['shade'],-shade)
            assert math.isclose(r['probability'],r['open_probability']*(.35+.65*(1-r['canopy'])*(1+shade)))
            assert (r['draw'] >= r['probability']) == (r['reason']=='local_shade')
            if source and owner != r['owner'] and r['reason']=='local_shade' and (lon==30 or owner[0]!=r['owner'][0]):
                cross = True
        assert cross

    base = query(0,30,0,2,layers)['patch']
    assert any(r['reason']=='canopy_shade' for r in base['decisions'])
    cleared = query(0,30,0,2,layers,reserve=25)['patch']
    assert not cleared['generators']
    assert not cleared['decisions'] and not cleared['examined'] and not cleared['neighbour_visits']
    assert cleared['skipped'] == base['examined'] == sum(c['skipped'] for c in cleared['cleared'])
    partial = query(0,30,0,2,layers,reserve=.4)['patch']
    assert partial['exclusions'][0]['id']=='site'
    assert len(partial['decisions'])==len(base['decisions'])
    removed = set()
    for before,after in zip(base['decisions'],partial['decisions']):
        assert before['id']==after['id']
        d = math.dist(before['body_m'],base['centre_m'])
        hit = d <= .4 + before['radius_m']
        assert hit == (after['reason']=='authored_exclusion')
        if hit:
            assert after['excluded_by']=='site' and not after['admitted']
            if before['admitted']:
                removed.add(before['kind'])
        if d > .5 + base['support_m']:
            assert before==after
    assert removed
    geology = ['lithos','ground-layers']
    assert query(0,30,0,1,layers,sterile)['patch']['decisions'] == query(0,30,0,1,geology)['patch']['decisions']
    community = ['biosphere','community','lithos','plantae','ground-layers']
    assert query(0,30,0,1,community,sterile)['patch']['decisions'] == query(0,30,0,1,geology)['patch']['decisions']
    community_disk = query(45,90,0,2,community)['patch']
    assert clipped(45,90,community_disk['decisions'],.35,community[::-1])
    assert query(0,30,0,2,community,reserve=25)['patch']['decisions'] == []
    sward = layers + ['sward']
    assert query(0,30,0,1,sward,sterile)['patch']['decisions'] == query(0,30,0,1,geology)['patch']['decisions']
    stand = query(45,90,0,2,sward)['patch']
    assert clipped(45,90,stand['decisions'],.35,sward[::-1])
    assert query(0,30,0,2,sward,reserve=25)['patch']['decisions'] == []
    os.environ['PLAIN_GRADE'] = '.55'
    slope = query(0,30,0,2,layers)['patch']
    def stones(patch):
        return sum(r['admitted'] and r['kind']=='stone' for r in patch['decisions'])
    assert stones(slope)>stones(base)
    os.environ['PLAIN_HEIGHT_M'] = '6200'
    frozen = query(0,30,0,2,layers)['patch']
    assert frozen['decisions'] == query(0,30,0,2,geology)['patch']['decisions']
    assert query(0,30,0,2,sward)['patch']['decisions'] == frozen['decisions']
    assert stones(frozen) and all(s['inputs']['liquid']==0 for s in frozen['surveys'])
    assert query(0,30,0,2,community)["patch"]["decisions"] == frozen["decisions"]
