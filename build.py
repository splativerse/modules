"""Build graph executables and print the resulting host manifest location."""
import argparse
import json
from pathlib import Path
import subprocess
import sys


ROOT = Path(__file__).resolve().parent


def build(source, dest, jobs, *settings, targets=()):
    subprocess.run(['cmake', '-S', source, '-B', dest, *settings], check=True, stdout=sys.stderr)
    cmd = ['cmake', '--build', dest, '--parallel', str(jobs)]
    if targets:
        cmd.extend(['--target', *targets])
    subprocess.run(cmd, check=True, stdout=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--latentverse', required=True, type=Path, help='independent graph checkout')
    parser.add_argument('--with-life', action='store_true', help='link the optional living cover providers')
    parser.add_argument('--with-patch', action='store_true', help='link the opt-in Rust patch providers')
    parser.add_argument('--studies', type=Path, help='embed native compute shaders from a Studies checkout')
    parser.add_argument('--out', type=Path, help='build directory (default build/live or build/bare)')
    parser.add_argument('--jobs', type=int, default=4)
    args = parser.parse_args()
    engine = args.latentverse.resolve()
    if not (engine / 'graph.h').is_file() or args.jobs < 1:
        parser.error('provide a Latentverse source tree and a positive job count')
    if args.studies:
        if not (args.studies / 'vulkan/ENGINE.md').is_file():
            parser.error('provide a Studies checkout with native Vulkan stages')
        args.with_patch = True
    variant = ('live' if args.with_life else 'bare') + ('-patch' if args.with_patch else '')
    if args.studies:
        variant += '-shaders'
    out = (args.out or ROOT / 'build' / variant).resolve()
    build(engine, out / 'latentverse', args.jobs, targets=['scene'])
    life = ROOT / 'life' if args.with_life else ''
    build(ROOT / 'bodies', out / 'bodies', args.jobs, f'-DLATENTVERSE:PATH={engine}',
          f'-DLIFE:PATH={life}', '-DBODIES_PATCH_LIBRARY:FILEPATH=',
          f'-DSPLAT_STUDIES:PATH={args.studies.resolve() if args.studies else ""}',
          f'-DBODIES_NATIVE_PATCH:BOOL={int(args.with_patch)}', '-DBODIES_TESTS=ON')
    graphs = {
        'latentverse.scene': {'executable': 'latentverse/scene'},
        'bodies.atlas': {'executable': 'bodies/bin/atlas', 'world': str(ROOT / 'bodies/atlas/example.jsonl')},
        'bodies.sample': {'executable': 'bodies/bin/sample'},
    }
    for entry in graphs.values():
        if not (out / entry['executable']).is_file():
            parser.error(f"missing {entry['executable']}, check Qt 6 Core and rebuild in a fresh directory")
    manifest = out / 'graphs.json'
    tools = dict(source=str(ROOT / 'bodies'), bin='bodies/bin')
    if args.with_patch:
        library = {'win32': 'planet_height.dll', 'darwin': 'libplanet_height.dylib'}.get(
            sys.platform, 'libplanet_height.so')
        height = Path(tools['bin']) / library
        if not (out / height).is_file():
            parser.error(f'missing signed terrain provider {out / height}')
        tools['heightProvider'] = str(height)
    manifest.write_text(json.dumps(dict(format='splat.installations/1', graphs=graphs,
                                        bodyTools=tools), indent=2) + '\n')
    print(manifest)


if __name__ == '__main__':
    main()
