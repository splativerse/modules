"""Check Rust assets against the Latentverse graph and optional local Studies fixtures."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile


def read(path):
    return json.loads(path.read_text())


def graph(sample, *selectors):
    data = json.loads(subprocess.check_output([sample, *('--with=' + s for s in selectors), '--schema']))
    extensions = {e['name'] for e in data['extensions']}
    caps = {p['provider']: {f['name']: f['fields'] for f in p['forms']}
            for p in data['capabilities'] if p['provider'].endswith('.compute')}
    assert caps.keys() <= extensions
    return caps


def dispatch(studies, directory, entry):
    # Only use locally generated cases from the same checkout as the runner.
    owner, kernel = entry['owner'], entry['kernel']
    runner = studies / 'vulkan/build/kernel'
    case = runner.parent / 'engine' / owner
    if owner == 'plantae':
        case /= 'stand'
    recipe = read(case / 'case.json')
    source = case / 'input.bin'
    assert recipe['version'] == 1 and recipe['kernel'] == kernel
    assert source.stat().st_size == recipe['inputBytes']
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
    assert error < 1e-5 or (relative is not None and relative < 1e-4), (owner, error, relative)
    return dict(floats=words, maxAbs=error, relativeL2=relative)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('sample', type=Path)
    cli.add_argument('pack', type=Path)
    cli.add_argument('--dispatch', type=Path, help='Studies checkout containing trusted engine fixtures')
    args = cli.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        directory = Path(tmp) / 'stages'
        subprocess.run([args.pack, 'export', directory], check=True)
        index = read(directory / 'index.json')
        all_caps = graph(args.sample, 'shaders')
        assert len(all_caps) == len(index['providers']) == 10 and not graph(args.sample)
        subset = graph(args.sample, 'shader-plantae', 'shader-atmos')
        assert subset == {k: all_caps[k] for k in ('plantae.compute', 'atmos.compute')}
        bad = subprocess.run([args.sample, '--with=shader-unknown', '--schema'], capture_output=True)
        assert bad.returncode and b'Unknown shader provider' in bad.stderr
        for entry in index['providers']:
            name = entry['owner']
            forms = {'compute': [index['format'], entry['kernel'], entry['output']]}
            for stage in entry['stages']:
                code = (directory / (stage['name'] + '.comp.spv')).read_bytes()
                assert len(code) == stage['bytes']
                digest = hashlib.sha256(code).hexdigest()
                assert digest == stage['sha256']
                forms['spirv.' + stage['name']] = [stage['target'], digest]
            assert forms == all_caps[name + '.compute']
            result = dispatch(args.dispatch, directory, entry) if args.dispatch else None
            print(json.dumps(dict(provider=name, registered=True, dispatch=result)), flush=True)


if __name__ == '__main__':
    main()
