"""One background Planet producer. A request replaces the previous destination."""
import fcntl
import hashlib
import json
import math
import os
from pathlib import Path
import re
import select
import signal
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cache_store as store

GENERATOR = Path(__file__).with_name("diffusion.mjs")
STAGES = ('global', 'local', 'neighbor', 'side', 'diagonal')
SPECULATIVE = STAGES[2:]


def verify(path, request, stage):
    # A valid digest alone cannot detect an index swapped with a neighbour.
    with path.open('rb') as survey:
        data = survey.read(10 * 1024**2)
    end = data.find(b'\n', 0, 4096)
    local = stage != 'global'
    count = 12 * 128**2 + (2 * 1024**2 if local else 0)
    if end < 0 or len(data) != end + 1 + 4 * count + 32:
        raise ValueError("invalid terrain size")
    meta = json.loads(data[:end])
    height = request['height']
    if (meta['version'] != 1 or meta['seed'] != height['recipe']['landSeed']
            or meta['terrainId'] != height['terrain'].split('/', 3)[3].removesuffix('/geologic-v1')
            or meta['shelfPct'] != (20 if local else 0)
            or not re.fullmatch('[a-f0-9]{64}', meta['modelSha256'])
            or (meta['axes'] is not None) != local):
        raise ValueError("incompatible terrain prediction")
    if local:
        if not any(math.dist(up, meta['axes'][2]) < 1e-9 for up in request[stage + 'Guides']):
            raise ValueError("wrong terrain footprint")
    digest = hashlib.sha256(memoryview(data)[:-32]).digest()
    if data[-32:] != digest:
        raise ValueError("terrain checksum mismatch")
    return digest.hex()


def publish(cache, request, stage, path):
    digest = verify(path, request, stage)
    # Only the index changes. Old scene IDs keep resolving to immutable files.
    path.replace(cache / (digest + '.survey'))
    index = path.with_suffix('.index')
    index.write_text(digest)
    index.replace(cache / request[stage])
    return digest


def latest(session):
    try:
        request = json.loads((session / 'request.json').read_text())
    except FileNotFoundError:
        return None
    if not isinstance(request, dict) or 'global' not in request:
        raise ValueError("missing terrain request")
    for key in STAGES:
        if key in request and not re.fullmatch('[a-f0-9]{64}', str(request[key])):
            raise ValueError("invalid terrain request")
    return request


def ready(cache, request, stage):
    try:
        with (cache / request[stage]).open('rb') as index:
            digest = index.read(65).decode('ascii')
        if re.fullmatch('[a-f0-9]{64}', digest):
            if verify(cache / (digest + '.survey'), request, stage) == digest:
                return digest
    except (OSError, ValueError, KeyError, TypeError, IndexError):
        pass
    return None


def wanted(current, original, stage):
    if stage in SPECULATIVE:
        # Keep a promoted cell, or a still relevant neighbour if only
        # the order of the incident cells changed.
        return current.get('local') == original[stage] or (
            current.get('local') == original['local'] and
            any(current.get(s) == original[stage] for s in SPECULATIVE))
    return current.get(stage) == original[stage]


def resident_kib(pid):
    # Sum of RSS for Node and its children, including shared pages.
    try:
        base = Path('/proc') / str(pid)
        children = (base / 'task' / str(pid) / 'children').read_text().split()
        rss = int((base / 'statm').read_text().split()[1]) * os.sysconf('SC_PAGE_SIZE') // 1024
        return rss + sum(resident_kib(child) for child in children)
    except (OSError, IndexError):
        return 0


class MemoryPressure(RuntimeError):
    """Current policy cannot admit or finish a cold job."""


def available_mib():
    # Linux reports reclaimable file pages in MemAvailable. Also respect
    # any tighter memory.max on the process's cgroup v2 hierarchy.
    available = None
    try:
        for line in Path('/proc/meminfo').read_text().splitlines():
            if line.startswith('MemAvailable:'):
                available = int(line.split()[1]) // 1024
        root = Path('/sys/fs/cgroup')
        for entry in Path('/proc/self/cgroup').read_text().splitlines():
            if not entry.startswith('0::/'):
                continue
            path = root / entry[4:]
            if '..' in path.parts:
                path = root
            while path.is_relative_to(root):
                bound = path / 'memory.max'
                if bound.is_file() and (limit := bound.read_text().strip()) != 'max':
                    space = (int(limit) - int((path / 'memory.current').read_text())) // store.MIB
                    available = space if available is None else min(available, space)
                path = path.parent
    except (OSError, ValueError, IndexError):
        pass
    return available


def admit(stage, ram, vram):
    # Sampled peaks include Node and the child runner. Keep more room
    # for unrequested neighbours than for the requested destination.
    need = 2304 if stage == 'global' else 4096
    gpu_need = 768 if stage == 'global' else 4096
    if ram < need:
        raise MemoryPressure(f'{stage} needs {need} MiB RAM, cache.ram is {ram} MiB')
    if os.environ.get('SPLATIVERSE_TERRAIN_GPU') and vram < gpu_need:
        raise MemoryPressure(f'{stage} needs {gpu_need} MiB VRAM, cache.vram is {vram} MiB')
    available = available_mib()
    margin = 2048 if stage in SPECULATIVE else 512
    if available is not None and available < need + margin:
        raise MemoryPressure(f'{stage} needs {need + margin} MiB available RAM, found {available} MiB')


def produce(root, session, cache, request, stage, stopped):
    key = request[stage]
    height = request['height']
    start = time.monotonic()
    _, ram, vram = store.budgets(cache.parent)
    with tempfile.TemporaryDirectory(dir=cache) as tmp:
        survey = Path(tmp) / 'next.survey'
        source = Path(tmp) / 'planet.height'
        source.write_text(json.dumps(height))
        args = ['node', str(GENERATOR), '--studies', str(root), '--height', str(source),
                '--cache', str(cache / 'fields'), '--out', str(survey), '--scratch', tmp]
        if gpu := os.environ.get('SPLATIVERSE_TERRAIN_GPU'):
            args.extend(['--device', 'cuda', '--python', gpu, '--gpu-budget', str(vram),
                         '--gpu-reserve', '2048' if stage in SPECULATIVE else '512'])
        if stage != 'global':
            site = request[{'local': 'site', 'neighbor': 'nextSite'}.get(stage, stage + 'Site')]
            args.append('--site=' + ','.join(map(str, site)))
        print('Preparing', stage, key, flush=True)
        peak = 0
        with subprocess.Popen(args, start_new_session=True) as proc:
            try:
                while proc.poll() is None:
                    peak = max(peak, resident_kib(proc.pid))
                    if peak > ram * 1024:
                        raise MemoryPressure(f'Producer exceeded cache.ram ({ram} MiB)')
                    if stopped(0.25):
                        return
                    current = latest(session)
                    if not current or not wanted(current, request, stage):
                        print('Superseded', key, flush=True)
                        return
                if proc.returncode == 75:
                    raise MemoryPressure('Insufficient free VRAM or Torch allocation budget')
                if proc.returncode:
                    raise RuntimeError(f'generator exited {proc.returncode}')
                digest = publish(cache, request, stage, survey)
                print('Ready', stage, key, round(time.monotonic()-start, 2), 's, peak', peak, 'KiB', flush=True)
                return digest
            finally:
                if proc.poll() is None:
                    try:
                        os.killpg(proc.pid, signal.SIGTERM)
                        proc.wait(timeout=3)
                    except subprocess.TimeoutExpired:
                        os.killpg(proc.pid, signal.SIGKILL)
                    except ProcessLookupError:
                        pass


def bindings(request, results):
    """Exact bindings required from a rebuilt scene. Never offer partial coverage."""
    keys = [s for s in STAGES if s in request]
    if not keys or any(s not in results for s in keys):
        return {}
    charts = keys[1:] or keys
    expected = {s: request[s] for s in keys}
    expected['selected'] = 'joined' if len(charts) > 1 else charts[0]
    for s in charts:
        key = s if s in SPECULATIVE else 'selected'
        expected[key + 'Digest'] = results[s]['digest']
    return expected


def report(session, request, state, results, **detail):
    data = dict(requestId=request.get('requestId'), state=state, results=results,
                device='gpu' if os.environ.get('SPLATIVERSE_TERRAIN_GPU') else 'cpu', **detail)
    tmp = session / 'status.tmp'
    tmp.write_text(json.dumps(data))
    tmp.replace(session / 'status.json')


def hit(cache, root_dir, request, stage, results):
    digest = ready(cache, request, stage)
    if digest is None:
        return False
    results[stage] = dict(digest=digest, origin='cached')
    store.note_access(cache, digest, stage)
    store.history(root_dir, [('hits', digest)])
    return True


def serve(root, session, cache, stopped):
    # Sessions sharing a cache also share a single cold inference budget.
    last = active = waiting = deferred = None
    root_dir = cache.parent if store.NAMESPACE.fullmatch(cache.name) else cache
    with (root_dir / 'producer.lock').open('a') as lock:
        while not stopped(0.2):
            request = stage = None
            try:
                request = latest(session)
                if not request:
                    continue
                if request == last:
                    if deferred is None or deferred == store.budgets(root_dir):
                        continue
                    # Restart the visit through all stages, including later polls.
                    active = last = None
                deferred = None
                if request != active:
                    active, results, waiting = request, {}, None
                for stage in STAGES:
                    if stage not in request or stage in results:
                        continue
                    # Readers can use immutable surveys even while a different
                    # terminal owns the producer. Never rehash hits on each poll.
                    if waiting is None and hit(cache, root_dir, request, stage, results):
                        continue
                    try:
                        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    except BlockingIOError:
                        if waiting != stage:
                            report(session, request, 'waiting', results, stage=stage)
                            waiting = stage
                        break
                    try:
                        waiting = None
                        if latest(session) != request or stopped(0):
                            break
                        # Another producer may have finished while we waited.
                        if hit(cache, root_dir, request, stage, results):
                            continue
                        key = request[stage]
                        repair = (cache / key).exists()
                        if repair:
                            store.history(root_dir, [('damage', key)])
                        # Allow space for the new fields, manifests, packing
                        # and temporary guides before starting Node or Torch.
                        reserve = (12 if stage == 'global' else 32) * store.MIB
                        keep = {v['digest'] for v in results.values()}
                        policy = store.budgets(root_dir)
                        admit(stage, *policy[1:])
                        ok, _ = store.trim(root_dir, reserve, protect=keep, speculative=stage in SPECULATIVE,
                                           policy=policy[0])
                        if not ok:
                            deferred = policy
                            report(session, request, 'deferred', results, stage=stage,
                                   error='Terrain quota or free-space reserve. Keeping the selected terrain.')
                            last = request
                            break
                        # All terminals append to this namespace log. Bound
                        # its growth between jobs while owning the producer lock.
                        log = cache / 'worker.log'
                        if (not log.is_symlink() and log.is_file()
                                and log.stat().st_nlink == 1 and log.stat().st_size > store.MIB):
                            with log.open('r+b') as stream:
                                stream.seek(-store.MIB // 4, os.SEEK_END)
                                recent = stream.read()
                                stream.seek(0)
                                stream.write(recent)
                                stream.truncate()
                        report(session, request, 'preparing', results, stage=stage)
                        raw = store.raw_files(cache)
                        digest = produce(root, session, cache, request, stage, stopped)
                        if digest:
                            replaced = [name for name, inode in store.raw_files(cache).items()
                                        if name in raw and raw[name] != inode]
                            events = [(kind, name) for name in replaced for kind in ('damage', 'repairs')]
                            results[stage] = dict(digest=digest, origin='published')
                            store.note_access(cache, digest, stage, published=True)
                            events.append(('repairs' if repair else 'publications', digest))
                            store.history(root_dir, events)
                            keep.add(digest)
                            store.trim(root_dir, protect=keep)
                        break  # yield between jobs, including before prefetch
                    finally:
                        fcntl.flock(lock, fcntl.LOCK_UN)
                else:
                    report(session, request, 'ready', results, bindings=bindings(request, results))
                    last = request
            except MemoryPressure as error:
                last, deferred = request, policy
                print('Terrain memory deferred', error, flush=True)
                report(session, request, 'deferred', results, stage=stage,
                       error=f'{error}. Keeping the selected terrain.')
            except (OSError, ValueError, RuntimeError, KeyError, TypeError, IndexError) as error:
                print('Terrain preparation failed', error, flush=True)
                deferred = None
                # Retry only on a new visit, even if the graph keys are identical.
                last = request
                if request:
                    try:
                        report(session, request, 'failed', results, stage=stage, error=str(error)[:256])
                    except OSError as exc:
                        print('Terrain status unavailable', exc, flush=True)


if __name__ == '__main__':
    root, parent = sys.argv[1:]
    session = Path(os.environ['SPLATIVERSE_TERRAIN_SESSION'])
    cache = Path(os.environ['SPLATIVERSE_TERRAIN_CACHE'])
    try:
        fd = os.pidfd_open(int(parent))
        os.nice(10)
        cpus = sorted(os.sched_getaffinity(0))
        os.sched_setaffinity(0, cpus[-min(6, max(1, len(cpus)//2)):])
        try:
            with store.locked(cache.parent / 'producer.lock', False):
                with store.locked(cache.parent / '.eviction.lock'):
                    store.pins(cache.parent, clean=True)
                store.trim(cache.parent)
        except BlockingIOError:
            pass
        except (OSError, ValueError) as error:
            print('Terrain maintenance failed', error, flush=True)
        serve(Path(root), session, cache, lambda timeout: bool(select.select([fd], [], [], timeout)[0]))
    finally:
        for name in ('request.json', 'status.tmp', 'status.json'):
            (session / name).unlink(missing_ok=True)
        try:
            session.rmdir()
        except OSError:
            pass
