"""Check Rust assets against the Latentverse graph and optional local Studies fixtures."""
import argparse
from collections import Counter
import hashlib
from itertools import combinations
import json
from pathlib import Path
import re
import subprocess
import tempfile
import zipfile


def read(path):
    return json.loads(path.read_text())


# Keep exclusions visible even if both the sampler and the pack omit them.
KERNELS = dict(plantae='plantae', botanist='claims', lithos='surface', atmos='volume',
               planet='planet', hydros='hydros', orbis='field', astra='field',
               nebulae='field', cosmos='field', sonus='acoustics')
REFERENCE_ONLY = {'animalia': 'acoustics'}
NO_ENGINE = {'geologist', 'small'}


def check_names(label, names, expected):
    counts = Counter(names)
    found = counts.keys()
    duplicates = sorted(n for n, count in counts.items() if count > 1)
    if found != expected or duplicates:
        raise ValueError(f"{label}: missing {sorted(expected - found)}, "
                         f"unexpected {sorted(found - expected)}, duplicates {duplicates}")


def check_catalogue(studies):
    kernels = KERNELS | REFERENCE_ONLY
    ids = re.findall(r"""\bid:\s*['"]([^'"]+)['"]""", (studies / 'studies.js').read_text())
    check_names('Studies catalogue', ids, kernels.keys() | NO_ENGINE)
    for label, path in [('CLI', 'cli/modules.mjs'), ('Vulkan', 'vulkan/compare.mjs')]:
        script = f'import {{modules}} from "./{path}"; console.log(JSON.stringify(Object.keys(modules)))'
        names = json.loads(subprocess.check_output(['node', '--input-type=module', '-e', script], cwd=studies))
        check_names(label, names, kernels.keys())
    cases = read(studies / 'vulkan/build/engine/index.json')
    check_names('engine fixtures', {case['module'] for case in cases}, kernels.keys())
    for case in cases:
        if case['kernel'] != kernels[case['module']]:
            raise ValueError(f"Unexpected fixture kernel: {case}")
    paths = Counter(case['path'] for case in cases)
    for owner in KERNELS:
        path = 'plantae/stand' if owner == 'plantae' else owner
        if paths[path] != 1:
            raise ValueError(f"Regenerate the default engine fixtures for {path}")
        recipe = read(studies / 'vulkan/build/engine' / path / 'case.json')
        if (recipe['version'], recipe['module'], recipe['kernel']) != (1, owner, kernels[owner]):
            raise ValueError(f"Stale fixture for {path}")


def graph(sample, *selectors):
    data = json.loads(subprocess.check_output([sample, *('--with=' + s for s in selectors), '--schema']))
    # Compare before indexing. A dict would silently collapse a duplicate
    # provider or stage, and a stale extension can outlive its forms.
    offers = [p for p in data['capabilities'] if p['provider'].endswith('.compute')]
    owners = [p['provider'] for p in offers]
    check_names('compute providers', owners, set(owners))
    check_names('compute extensions', [e['name'] for e in data['extensions']
                                       if e['name'].endswith('.compute')], set(owners))
    caps = {}
    for offer in offers:
        fields = {f['name']: f['fields'] for f in offer['forms']}
        check_names(offer['provider'] + ' forms', [f['name'] for f in offer['forms']], fields.keys())
        caps[offer['provider']] = fields
    return caps


def verify_selection(sample, caps):
    def select(*names):
        selected = graph(sample, *('shader-' + name.removesuffix('.compute') for name in names))
        if selected != {name: caps[name] for name in names}:
            raise ValueError(f'Unexpected compute registration for {names}: {sorted(selected)}')

    select()
    for name in caps:
        select(name)
    # Shared binaries must retain separate owners in either selection order.
    for first, second in combinations(caps, 2):
        select(first, second)
        select(second, first)
    for selectors, reason in [
        (('shader-unknown',), b'Unknown shader provider'),
        (('shader-lithos', 'shader-unknown'), b'Unknown shader provider'),
        (('shader-atmos', 'shader-atmos'), b'duplicate sample profile'),
        (('shaders', 'shader-atmos'), b'Select shaders or individual shader providers'),
    ]:
        bad = subprocess.run([sample, *('--with=' + s for s in selectors), '--schema'], capture_output=True)
        if not bad.returncode or bad.stdout or reason not in bad.stderr:
            raise ValueError(f'Expected rejection without a partial schema for {selectors}')


def dispatch(studies, directory, entry):
    # Only use locally generated cases from the same checkout as the runner.
    owner, kernel = entry['owner'], entry['kernel']
    runner = studies / 'vulkan/build/kernel'
    case = runner.parent / 'engine' / owner
    if owner == 'plantae':
        case /= 'stand'
    recipe = read(case / 'case.json')
    source = case / 'input.bin'
    assert source.stat().st_size == recipe['inputBytes']
    if owner == 'planet':
        cells = recipe['stats']['width'] * recipe['stats']['height']
        assert recipe['inputBytes'] == (5 + cells * 9) * 4
        assert recipe['outputFloats'] == cells * 2
    if owner == 'plantae':
        actual = json.loads(subprocess.check_output([runner, '--plantae', directory, source]))
        assert actual['checkedVertices'] > 0
        assert all(actual[k] == v for k, v in recipe['expected'].items())
        return actual

    import numpy as np
    words = recipe['outputFloats']
    args = [words, recipe['scratch'], *recipe['groups']]
    result = subprocess.check_output([runner, directory / (kernel + '.comp.spv'), source, *map(str, args)])
    actual = np.frombuffer(result, dtype='<f4').astype(float)
    expected = np.fromfile(case / 'reference.bin', dtype='<f4').astype(float)
    assert actual.size == expected.size == words
    delta = abs(actual - expected)
    error = float(delta.max())
    norm = float(np.sqrt((expected ** 2).sum()))
    relative = float(np.sqrt((delta ** 2).sum())) / norm if norm else None
    if kernel == 'field':
        columns = delta.reshape(-1, 22)
        assert not columns[:, 10:].any()
        assert (columns[:, :10] < 1e-5 * (1 + abs(expected.reshape(-1, 22)[:, :10]))).all()
    if kernel == 'claims':
        assert error == 0
    if kernel == 'planet':
        assert error < 1e-4, (owner, error)
    assert error < 1e-5 or (relative is not None and relative < 1e-4), (owner, error, relative)
    return dict(floats=words, maxAbs=error, relativeL2=relative)


def check_parcel(studies, directory, archive):
    """Cross-check one locally exported Mixed coast parcel through Atmos."""
    import numpy as np
    with zipfile.ZipFile(archive) as packet:
        meta = json.loads(packet.read('manifest.json'))
        data = packet.read('parcel.bin')
    if (meta['tool'], meta['version'], meta['kernel']) != ('Planet Lab splats', 1, 'volume.comp'):
        raise ValueError('Expected a Planet Lab v1 volume export')
    part = meta['parts']['parcel']
    grid = part['n']
    floats = np.frombuffer(data, dtype='<f4').astype(float)
    if not (meta['headerFloats'] == 24 and len(floats) == 24 + 10 * part['count']
            and floats[1] == grid == 96 and np.isfinite(floats).all() and (floats[5:8] > 0).all()):
        raise ValueError('Expected the 96 cubed Mixed coast fixture')
    source = directory / 'parcel.bin'
    source.write_bytes(data)
    words = grid ** 3
    groups = [(n + 63) // 64 for n in (part['count'], words)]
    assert groups == part['groups']
    output = subprocess.check_output([studies / 'vulkan/build/kernel', directory / 'volume.comp.spv',
                                      source, *map(str, [words, words, *groups])])
    density = np.frombuffer(output, dtype='<f4').astype(float)
    assert len(density) == words and np.isfinite(density).all() and density.min() >= 0
    expected = floats[33::10].sum()  # Last channel is integrated extinction in m².
    assert expected > 0
    error = abs(density.sum() * np.prod(floats[5:8]) / expected - 1)
    assert error < 1e-4, error
    return dict(gaussians=part['count'], cells=words, relativeExtinctionError=error)


def verify_stages(directory, index, caps, studies=None):
    # Check the entire handoff before running even one kernel. Rebuilding
    # only looks can leave the sampler linked to an older Rust archive.
    providers = index['providers']
    kernels = KERNELS.copy()
    if not studies and not any(e['owner'] == 'planet' for e in providers):
        del kernels['planet']  # Registration-only check of an older pack.
    check_names('shader owners', [e['owner'] for e in providers], kernels.keys())
    expected = {entry['owner'] + '.compute' for entry in providers}
    check_names('sampler providers', caps.keys(), expected)
    for entry in providers:
        name = entry['owner']
        if entry['kernel'] != kernels[name] or not entry['stages']:
            raise ValueError(f"{name}: expected compiled stages for {kernels[name]}")
        stages = [s['name'] for s in entry['stages']]
        expected_stages = set(stages)
        if studies:
            parent = studies / 'plantae' if name == 'plantae' else studies
            expected_stages = ({p.stem for p in (parent / 'vulkan').glob('*.comp')}
                               if name == 'plantae' else {entry['kernel']})
        check_names(name + ' stages', stages, expected_stages)
        forms = {'compute': [index['format'], entry['kernel'], entry['output']]}
        for stage in entry['stages']:
            filename = stage['name'] + '.comp.spv'
            code = (directory / filename).read_bytes()
            digest = hashlib.sha256(code).hexdigest()
            if len(code) != stage['bytes'] or digest != stage['sha256']:
                raise ValueError(f"{name}: corrupt export {filename}")
            forms['spirv.' + stage['name']] = [stage['target'], digest]
        actual = caps[name + '.compute']
        if forms != actual:
            changed = sorted(k for k in forms.keys() | actual.keys() if forms.get(k) != actual.get(k))
            raise ValueError(f"{name}: sampler and pack differ on {changed}. Rebuild sample and looks together.")
        if studies:
            for stage in entry['stages']:
                path = parent / 'vulkan/build' / (stage['name'] + '.comp.spv')
                if hashlib.sha256(path.read_bytes()).hexdigest() != stage['sha256']:
                    raise ValueError(f"{name}: pack differs from {path}. Rebuild both from the same sources and compiler.")


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('sample', type=Path)
    cli.add_argument('pack', type=Path)
    mode = cli.add_mutually_exclusive_group()
    mode.add_argument('--studies', type=Path, help='Check trusted Studies catalogue, fixtures and binaries without a GPU')
    mode.add_argument('--dispatch', type=Path, help='Also execute one trusted Studies fixture per provider')
    cli.add_argument('--parcel', type=Path, help='With --dispatch, test a trusted Mixed coast cloud ZIP through Atmos')
    args = cli.parse_args()
    if args.parcel and not args.dispatch:
        cli.error('--parcel requires --dispatch')
    reference = args.studies or args.dispatch
    if reference:
        check_catalogue(reference)
    with tempfile.TemporaryDirectory() as tmp:
        directory = Path(tmp) / 'stages'
        subprocess.run([args.pack, 'export', directory], check=True)
        index = read(directory / 'index.json')
        all_caps = graph(args.sample, 'shaders')
        verify_stages(directory, index, all_caps, reference)
        verify_selection(args.sample, all_caps)
        for entry in index['providers']:
            name = entry['owner']
            result = dispatch(args.dispatch, directory, entry) if args.dispatch else None
            if name == 'atmos' and args.parcel:
                result['planetParcel'] = check_parcel(args.dispatch, directory, args.parcel)
            print(json.dumps(dict(provider=name, registered=True, dispatch=result)), flush=True)


if __name__ == '__main__':
    main()
