"""Check an authored attachment, a physical survey and profile rollback together."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--splat', type=Path, required=True, help='application launcher')
    parser.add_argument('--terrain', type=Path, required=True, help='wind_fetch executable')
    parser.add_argument('--adapter', type=Path, default=ROOT / 'target/release/scene-attach')
    parser.add_argument('--build', type=Path, default=ROOT / 'build/live-patch')
    parser.add_argument('--json', action='store_true', help='print the full verified sample')
    args = parser.parse_args()
    build = args.build.resolve()
    binaries = build / 'bodies/bin'
    attachment = ROOT / 'structures/examples/marker/attachment.json'
    marker = json.loads(attachment.read_text())
    frame, host = marker['scene']['id'], marker['scene']['parent']
    with tempfile.TemporaryDirectory() as directory:
        env = dict(os.environ, SPLATIVERSE_SETTINGS=directory,
                   SPLATIVERSE_TERRAIN_PROBE=str(args.terrain.resolve()),
                   SPLATIVERSE_INSTALLATIONS=str(build / 'graphs.json'),
                   SPLATIVERSE_ATTACHMENT=str(attachment), SPLATIVERSE_SAMPLE=str(binaries / 'sample'))

        def run(*command, data=None):
            return subprocess.check_output(command, env=env, input=data, timeout=30)

        splat = args.splat.resolve()
        catalogue = run(binaries / 'system', str(marker['seed']), '--with', 'climate', '--with', 'biosphere')
        world = Path(directory) / 'world.jsonl'
        world.write_bytes(run(args.adapter.resolve(), '--graph', data=catalogue))
        profile = Path(directory) / 'pin.json'
        selection = ['--profile', profile, '--world', world]
        query = [splat, 'graph', *selection, '--sample', frame, '4', '0', '0', '0', '0.5', host]
        run(splat, 'module', 'pin', '--profile', ROOT / 'patch/profile.json', '--world', world, '--output', profile)
        before = run(*query)
        run(splat, 'module', 'disable', 'bodies.materia', *selection)
        off = json.loads(run(*query))
        run(splat, 'module', 'rollback', *selection)
        if run(*query) != before:
            raise SystemExit('Pinned replay changed')
        report = json.loads(before)
        if report['asset'] != marker['scene']['asset']:
            raise SystemExit('Unexpected attached asset')
        site = report['targets'][0]
        ground = site.pop('materia.ground-roughness')
        if report != off:
            raise SystemExit('Disabling Materia changed other observations')
        for observation in (ground, site['lithos.fragments'], site['plantae.flower-height'], site['botanist.established']):
            if observation['status'] != 'available':
                raise SystemExit(f"{observation['provider']} unavailable · {observation.get('none')}")
        if args.json:
            print(before.decode().rstrip())
            return
        decisions = site['botanist.established']['patch']['decisions']
        print(f"{host} · 4 m east of {frame} · {site['lithos.fragments']['value']} stone(s)")
        for row in decisions:
            if row['admitted']:
                form = 'flower' if row['flower'] else 'tuft'
                height = site['plantae.flower-height']['patch']['growth'][form + '_height_m']
                print(f"{form} {row['id']} · {height:.3f} m · draw {row['draw']:.3f} < {row['probability']:.3f}")
        print(f"Ground roughness {ground['patch']['finish']['source_roughness']} → {ground['value']:.4f}")
        print(f"Other observations unchanged · replay matched {len(before):,} bytes")


if __name__ == '__main__':
    main()
