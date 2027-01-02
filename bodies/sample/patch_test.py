"""Exercise registration, opt-in evaluation and failure states without a GPU."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

sample, system = sys.argv[1:]
selected = ['biosphere', 'lithos', 'plantae', 'botanist', 'materia']
stones, growth, roots, finish = keys = [
    'lithos.fragments', 'plantae.flower-height', 'botanist.established', 'materia.ground-roughness']


def run(modules, *args, data=None, error=None):
    cmd = [sample, *('--with=' + name for name in modules), *args]
    result = subprocess.run(cmd, input=data, capture_output=True, timeout=12)
    if error:
        assert result.returncode and error in result.stderr.decode() and not result.stdout, result
        return
    result.check_returncode()
    return json.loads(result.stdout)


def query(modules, *, sterile=False, radius=0.5, seed=17305, body='p2'):
    options = ['--set', body + '.biosphere-fraction=0'] if sterile else []
    world = subprocess.check_output([system, str(seed), '--with', 'climate', '--with', 'biosphere', *options])
    anchor = dict(id='site', kind='scene', parent=body, asset='survey/reference',
                  latitude=0, longitude=30, height=2)
    return run(modules, 'site', '0', '0', '0', '0', str(radius), body,
               data=world + json.dumps(anchor).encode())['targets'][0]


with tempfile.TemporaryDirectory() as temp:
    probe = Path(temp) / 'terrain'
    probe.write_bytes(Path(__file__).with_name('terrain_fixture.py').read_bytes())
    probe.chmod(0o700)
    os.environ.update(SPLATIVERSE_TERRAIN_PROBE=str(probe), PROBE_RESULT='exposed')
    names = {e['name'] for e in run(selected, '--schema')['extensions']}
    assert all(name + '.patch' in names for name in selected[1:])
    run(['biosphere', 'botanist'], '--schema', error='requires plantae.flower-height')
    run(['plantae'], '--schema', error='requires bodies.soil-moisture')
    run(['lithos', 'lithos'], '--schema', error='duplicate')
    base = query(['biosphere'])
    assert set(keys).isdisjoint(base)
    site = query(selected)
    assert all(site[k]['status'] == 'available' for k in keys), [site[k].get('none') for k in keys]
    assert site == query(selected[::-1])
    assert all(site[k] == v for k, v in base.items())
    assert query(['lithos'])[stones] == site[stones]
    assert query(['biosphere', 'materia'])[finish] == site[finish]
    assert query(['biosphere', 'plantae'])[growth] == site[growth]
    assert query(['biosphere', 'plantae', 'botanist'])[roots]['patch']['inputs']['obstacles'] == []
    dry = query(selected[:-1])
    assert finish not in dry and all(site[k] == dry[k] for k in keys[:-1])
    fragments = site[stones]['patch']['decisions']
    assert site[roots]['patch']['inputs']['obstacles'] == [
        [r['x'], r['y'], r['radius_m']] for r in fragments if r['admitted']]
    # Selecting Planet adds substrate evidence without reseeding the trials.
    os.environ.pop("SPLATIVERSE_PLANET_PROFILE", None)
    combo = selected + ['planet']
    schema = run(combo, '--schema')
    lithos = next(e for e in schema['extensions'] if e['name']=='lithos.patch')
    assert any(r['kind']=='planet.surface' and r['name']=='dry-materials' for r in lithos['requires'])
    local = query(combo)
    survey = local['planet.surface']['patch']
    patch = local[stones]['patch']
    weights = survey['dryMaterials']
    assert weights == patch['inputs']['materials'] and sum(weights)==255 and weights[3]==0
    assert 'planet.surface' in patch['reads']
    assert abs(patch['rockShare'] - patch['inputs']['mineral'] * sum(weights[:2])/255) < 1e-12
    assert [r['id'] for r in patch['decisions']] == [r['id'] for r in fragments]
    assert local[roots]['patch']['inputs']['obstacles'] == [
        [r['x'],r['y'],r['radius_m']] for r in patch['decisions'] if r['admitted']]
    for k in [stones, roots]:
        rows = site[k]['patch']['decisions']
        assert len({r['id'] for r in rows}) == len(rows) and all(isinstance(r['id'], str) for r in rows)
        assert site[k]['value'] == sum(r['admitted'] for r in rows)
    sterile = query(selected, sterile=True)
    assert sterile[stones] == site[stones] and sterile['life.cover']['value'] == [0, 0]
    assert sterile[roots]['status'] == sterile[growth]['status'] == 'inapplicable'
    frozen = query(selected, seed=10, body='p13')
    assert all(frozen[k]['status'] == 'inapplicable' for k in keys)
    outside = query(selected, radius=4)
    assert all(outside[k]['status'] == 'unsupported' for k in keys)
    os.environ['SPLATIVERSE_TERRAIN_PROBE'] = ''
    run(['lithos'], '--schema', error='requires bodies.shore-fragment-area')
    assert query(['biosphere', 'materia'])[finish]['status'] == 'missing'
