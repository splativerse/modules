"""Disk policy for Planet's online cache. No model, GPU or viewer required."""
from collections import defaultdict
from contextlib import contextmanager, nullcontext
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import tempfile
import time

MIB = 1024**2
NAMESPACE = re.compile(r'(cpu|gpu)-[0-9a-f]{20}')
KEY = re.compile(r'[0-9a-f]{64}')


# Saved sizes use MiB, just like their environment overrides.
SETTINGS = {
    'limit': ('SPLATIVERSE_TERRAIN_CACHE_MIB', 8192, 1),
    'reserve': ('SPLATIVERSE_TERRAIN_FREE_MIB', 20480, 0),
    'target': ('SPLATIVERSE_TERRAIN_LOW_PERCENT', 80, 1),
    'ram': ('SPLATIVERSE_TERRAIN_RAM_MIB', 6144, 1),
    'vram': ('SPLATIVERSE_TERRAIN_VRAM_MIB', 4608, 1),
}
USAGE = 'Use cache config, cache get KEY, cache set limit 8GiB reserve 20GiB target 80 ram 6GiB vram 4608MiB, or cache unset KEY.'


def checked(key, value):
    if type(value) is not int or value < SETTINGS[key][2] or (key == 'target' and value > 99):
        raise ValueError(f'Invalid cache {key}. {USAGE}')
    return value


def parse_setting(key, text):
    if key not in SETTINGS:
        raise ValueError(USAGE)
    pattern = r'([0-9]+)%?' if key == 'target' else r'([0-9]+)(MiB|GiB)?'
    match = re.fullmatch(pattern, text, re.I)
    if not match:
        raise ValueError(f'Expected an integer percentage or a size in MiB or GiB. {USAGE}')
    factor = 1024 if text.lower().endswith('gib') else 1
    return checked(key, int(match[1]) * factor)


def read_settings(path):
    try:
        if path.is_symlink():
            raise ValueError('Unsafe settings file')
        saved = json.loads(path.read_bytes())
        if not isinstance(saved, dict) or saved.keys() - SETTINGS.keys():
            raise ValueError('Unknown settings')
        return {key: checked(key, value) for key, value in saved.items()}
    except FileNotFoundError:
        return {}
    except ValueError as error:
        raise ValueError('Invalid terrain cache settings. Use cache reset to restore defaults.') from error


def effective(saved):
    values, sources = {}, {}
    for key, (var, default, _) in SETTINGS.items():
        if var in os.environ:
            try:
                values[key] = checked(key, int(os.environ[var]))
            except ValueError as error:
                raise ValueError('Invalid ' + var) from error
            sources[key] = var
        else:
            values[key] = saved.get(key, default)
            sources[key] = 'saved' if key in saved else 'default'
    return values, sources


def limits(root):
    return budgets(root)[0]


def budgets(root):
    values, _ = effective(read_settings(root / '.limits.json'))
    disk = values['limit'] * MIB, values['reserve'] * MIB, values['target']
    return disk, values['ram'], values['vram']


def configure(root, action, args):
    path = root / '.limits.json'
    if action in ('get', 'unset') and (len(args) != 1 or args[0] not in SETTINGS):
        raise ValueError(USAGE)
    writing = action not in ('config', 'get')
    # An atomic replacement lets readers inspect defaults even before a cache exists.
    with locked(root / '.limits.lock') if writing else nullcontext():
        saved = {} if action == 'reset' and not args else read_settings(path)
        if action == 'set':
            if not args or len(args) % 2 or len(set(args[::2])) != len(args) // 2:
                raise ValueError(USAGE)
            for key, text in zip(args[::2], args[1::2]):
                saved[key] = parse_setting(key, text)
        elif action in ('reset', 'unset') and len(args) == 1 and args[0] in SETTINGS:
            saved.pop(args[0], None)
        elif action != 'get' and args:
            raise ValueError(USAGE)
        values, sources = effective(saved)
        if writing:
            # Serialize read-modify-write across sessions. Workers see a complete policy.
            with tempfile.NamedTemporaryFile(dir=root, delete=False, mode='w') as tmp:
                json.dump(saved, tmp, sort_keys=True)
            os.replace(tmp.name, path)
    parts = []
    for key, value in values.items():
        unit = '%' if key == 'target' else ' MiB'
        source = sources[key]
        if key in saved and source != 'saved':
            source += f' overrides saved {saved[key]}{unit}'
        parts.append(f'{key} {value}{unit} ({source})')
    summary = 'Terrain cache ' + ', '.join(parts) + '.'
    details = dict(quotaBytes=values['limit'] * MIB, reserveBytes=values['reserve'] * MIB,
                   lowPercent=values['target'], ramBytes=values['ram'] * MIB,
                   vramBytes=values['vram'] * MIB, sources=sources, saved=saved)
    if args and len(args) <= 2:
        key = args[0]
        unit = '%' if key == 'target' else 'MiB'
        source = sources[key]
        prop = dict(key='cache.' + key, scope='cache', value=f'{values[key]}{unit}',
                    saved=f'{saved[key]}{unit}' if key in saved else None,
                    source='environment' if source == SETTINGS[key][0] else source)
        details['property'] = prop
        summary = f"cache.{key} = {prop['value']} ({source})"
        if prop['source'] == 'environment' and prop['saved'] is not None:
            summary += f", saved {prop['saved']}"
    return dict(summary=summary, details=details)


@contextmanager
def locked(path, blocking=True):
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, 'a') as handle:
        fcntl.flock(handle, fcntl.LOCK_EX | (0 if blocking else fcntl.LOCK_NB))
        yield


def history(root, events=()):
    with locked(root / '.history.lock'):
        path = root / '.history.json'
        try:
            data = json.loads(path.read_text()) if path.exists() else {'counts': {}, 'recent': []}
            if (not isinstance(data['counts'], dict) or not isinstance(data['recent'], list)
                    or any(type(n) is not int or n < 0 for n in data['counts'].values())):
                raise ValueError('Invalid history')
        except (ValueError, KeyError, TypeError):
            # Statistics are disposable. Never infer pin ownership from them.
            data = {'counts': {}, 'recent': []}
            events = [('damage', 'history'), *events]
        for kind, name in events:
            data['counts'][kind] = data['counts'].get(kind, 0) + 1
            if kind != 'hits':
                data['recent'].append([int(time.time()), kind, name])
        if events:
            data['recent'] = data['recent'][-64:]
            with tempfile.NamedTemporaryFile(dir=root, delete=False, mode='w') as tmp:
                json.dump(data, tmp)
            os.replace(tmp.name, path)
        return data


def children(folder):
    if folder.is_symlink() or not folder.is_dir():
        return []
    return [p for p in folder.iterdir() if not p.is_symlink()]


def pins(root, clean=False):
    if any((root / name).is_symlink() for name in ('.manual', '.saved', '.live')):
        raise ValueError('Unsafe terrain pin directory')
    protected = {path.name for path in children(root / '.manual')
                 if KEY.fullmatch(path.name) and path.is_file()}
    for path in children(root / '.saved'):
        if KEY.fullmatch(path.name) and path.is_file():
            with path.open('rb') as f:
                # Read one byte past the largest four-field checkpoint.
                value = f.read(260)
            if not re.fullmatch(rb'[0-9a-f]{64}(?:/[0-9a-f]{64}){0,3}', value):
                raise ValueError('Invalid saved terrain pin. Eviction suspended.')
            protected.update(value.decode('ascii').split('/'))
    for folder in children(root / '.live'):
        if not re.fullmatch('[0-9a-f]{32}', folder.name) or not folder.is_dir():
            continue
        lease = folder / 'owner'
        if lease.is_symlink() or not lease.exists():
            continue
        try:
            with locked(lease, False):
                # An unlocked lease belongs to an exited or crashed terminal.
                if clean:
                    for p in children(folder):
                        if KEY.fullmatch(p.name) and p.is_file():
                            p.unlink()
                    if list(folder.iterdir()) == [lease]:
                        lease.unlink()
                        folder.rmdir()
        except BlockingIOError:
            protected.update(p.name for p in children(folder) if KEY.fullmatch(p.name))
    return protected


def read_index(path):
    with path.open('rb') as f:
        digest = f.read(65).decode('ascii', 'replace')
    return digest if KEY.fullmatch(digest) else None


def size(path):
    try:
        st = path.stat()
        return max(st.st_size, st.st_blocks * 512)
    except FileNotFoundError:
        return 0


def inventory(root):
    # Only known artifact names are candidates. Count other files inside a
    # namespace (including scratch and runtime caches) against its allowance.
    groups = defaultdict(list)
    total = 0
    current = {}
    for space in children(root):
        match = NAMESPACE.fullmatch(space.name)
        if not match or not space.is_dir():
            continue
        stamp = space / '.used'
        device = match[1]
        # Prefer explicit launch times. Pruning changes directory mtimes.
        marked = stamp.is_file()
        when = (stamp if marked else space).stat().st_mtime_ns
        current[device] = max(current.get(device, ()), (marked, when, space.name))
        for base, dirs, files in os.walk(space):
            folder = Path(base)
            for name in files:
                path = folder / name
                if path.is_symlink() or not path.is_file():
                    continue
                total += size(path)
                if folder == space:
                    if KEY.fullmatch(name):
                        digest = read_index(path)
                        groups[space, 'survey', digest or 'bad-' + name].append(path)
                    elif path.suffix == '.survey' and KEY.fullmatch(path.stem):
                        groups[space, 'survey', path.stem].append(path)
                elif folder == space / 'fields' and path.suffix in ('.json', '.f32') and KEY.fullmatch(path.stem):
                    groups[space, 'raw', path.stem].append(path)
    return total, groups, {name for _, _, name in current.values()}


def note_access(cache, digest, stage, published=False):
    path = cache / (digest + '.survey')
    marker = cache / (digest + '.speculative')
    if stage in ('global', 'local'):
        try:
            os.utime(path, follow_symlinks=False)
        except FileNotFoundError:
            return
        marker.unlink(missing_ok=True)
    elif published and not marker.is_symlink():
        marker.touch()


def raw_files(space):
    # The packer only replaces an existing raw pair when validation failed.
    # Observe atomic replacements without re-reading any raster or running JS twice.
    return {p.stem: p.stat().st_ino for p in children(space / 'fields')
            if p.suffix == '.f32' and KEY.fullmatch(p.stem)}


def trim(root, reserve=0, manual=False, protect=(), speculative=False, policy=None):
    """Caller owns producer.lock. Hold the eviction barrier only for culling."""
    limit, floor, percent = policy or limits(root)
    total, groups, current = inventory(root)
    free = shutil.disk_usage(root).free
    target = limit * percent // 100
    if not manual and total + reserve <= limit and free >= floor + reserve:
        return True, 0
    if reserve > limit:
        return False, 0
    need = max(total - min(target, limit - reserve), floor + reserve - free, 0)
    if not need:
        return True, 0
    removed = 0
    events = []
    with locked(root / '.eviction.lock'):
        safe = pins(root, clean=True) | set(protect)
        victims = []
        for (space, kind, key), files in groups.items():
            if kind == 'survey' and key in safe:
                continue
            marker = space / (key + '.speculative')
            prefetch = kind == 'survey' and marker.is_file() and not marker.is_symlink()
            if speculative and not prefetch:
                continue
            rank = 0 if prefetch else 1 if space.name not in current else 2
            age = max(p.stat().st_mtime_ns for p in files)
            if kind == 'raw':
                age = max(age, *(p.stat().st_atime_ns for p in files))
            victims.append((rank, age, key, files + ([marker] if prefetch else [])))
        # Avoid destroying useful data for an impossible reservation.
        minimum = max(total + reserve - limit, floor + reserve - free)
        if reserve and sum(size(p) for *_, files in victims for p in files) < minimum:
            return False, 0
        for _, _, key, files in sorted(victims):
            if removed >= need and shutil.disk_usage(root).free >= floor + reserve:
                break
            for path in files:
                removed += size(path)
                path.unlink(missing_ok=True)
            events.append(('evictions', key))
    if events:
        history(root, events)
    available = total - removed + reserve <= limit and shutil.disk_usage(root).free >= floor + reserve
    return available, removed


def damaged(kind, key, files):
    try:
        if kind == 'raw':
            pair = {p.suffix: p for p in files}
            data = pair['.f32']
            if data.stat().st_size not in (12*128**2*4, 1024**2*4) or pair['.json'].stat().st_size > 8*MIB:
                return True
            meta = json.loads(pair['.json'].read_bytes())
            return (not KEY.fullmatch(meta['modelHash']) or
                    meta['sha256'] != hashlib.sha256(data.read_bytes()).hexdigest())
        survey = next(p for p in files if p.suffix == '.survey')
        with survey.open('rb') as f:
            data = f.read(10*MIB)
        end = data.index(b'\n', 0, 4096)
        meta = json.loads(data[:end])
        expected = 4*(12*128**2 + (2*1024**2 if meta['axes'] is not None else 0))
        return (meta['version'] != 1 or not KEY.fullmatch(meta['modelSha256']) or
                meta['shelfPct'] != (20 if meta['axes'] is not None else 0) or len(data) != end + 1 + expected + 32 or
                key != data[-32:].hex() or key != hashlib.sha256(memoryview(data)[:-32]).hexdigest())
    except (OSError, ValueError, KeyError, TypeError, StopIteration):
        return True


def manual_pin(root, action, digest):
    if not KEY.fullmatch(digest):
        raise ValueError('Use the full 64-character survey digest.')
    with locked(root / '.eviction.lock'):
        marker = root / '.manual' / digest
        if marker.parent.is_symlink():
            raise ValueError('Unsafe manual pin directory')
        if action == 'pin':
            if not any(NAMESPACE.fullmatch(p.name) and (p / (digest + '.survey')).is_file()
                       for p in children(root)):
                raise ValueError('No cached survey with that digest.')
            marker.parent.mkdir(exist_ok=True)
            if not marker.exists():
                marker.touch(exist_ok=False)
        else:
            marker.unlink(missing_ok=True)
    return dict(summary=f'Terrain manual {action} {digest}', details=dict(action=action, digest=digest))


def command(root, action, *args):
    if action in ('config', 'get'):
        return configure(root, action, args)
    root.mkdir(parents=True, exist_ok=True)
    if action in ('set', 'unset', 'reset'):
        return configure(root, action, args)
    if action in ('pin', 'unpin') and len(args) == 1:
        return manual_pin(root, action, args[0])
    limit, floor, percent = limits(root)
    if args or action not in ('status', 'verify', 'prune'):
        raise ValueError('Use cache status, cache verify or cache prune.')
    freed = 0
    bad = []
    try:
        with locked(root / 'producer.lock', False):
            if action == 'prune':
                _, freed = trim(root, manual=True)
            total, groups, _ = inventory(root)
            if action == 'verify':
                bad = [f'{s.name}/{k}' for (s, kind, k), files in groups.items() if damaged(kind, k, files)]
    except BlockingIOError:
        if action != 'status':
            raise ValueError('Terrain producer busy. Retry after the current job.')
        total, groups, _ = inventory(root)
    with locked(root / '.eviction.lock'):
        safe = pins(root)
    if action == 'verify':
        present = {k for (_, kind, k) in groups if kind == 'survey'}
        bad.extend('missing/' + k for k in sorted(safe - present))
    protected = sum(size(p) for (_, kind, k), files in groups.items()
                    if kind == 'survey' and k in safe for p in files)
    stats = history(root, [('damage', name) for name in bad])
    free = shutil.disk_usage(root).free
    raw = sum(size(p) for (_, kind, _), paths in groups.items() if kind == 'raw' for p in paths)
    packed = sum(size(p) for (_, kind, _), paths in groups.items() if kind == 'survey' for p in paths)
    info = dict(rawBytes=raw, surveyBytes=packed, otherBytes=total-raw-packed, usedBytes=total, quotaBytes=limit, freeBytes=free, reserveBytes=floor,
                lowPercent=percent, pinnedBytes=protected, releasedBytes=freed, **stats)
    summary = (f'Terrain {total/MIB:.1f} of {limit//MIB} MiB, {protected/MIB:.1f} MiB pinned. '
               f'Free {free/MIB:.0f} MiB, reserve {floor//MIB} MiB, target {percent}%. '
               + ', '.join(f'{k} {stats["counts"].get(k,0)}' for k in ('hits','damage','repairs','evictions')))
    if action == 'verify':
        info.update(checked=len(groups) + len(safe - present), damaged=len(bad), examples=bad[:16])
        summary += f". Checked {info['checked']} entries, {len(bad)} damaged."
    if action == 'prune':
        summary += f'. Released {freed/MIB:.1f} MiB.'
    if action == 'prune' and total > limit * percent // 100:
        summary += ' Protected or unmanaged files keep usage above target.'
    if total > limit or free < floor:
        summary += ' Storage pressure remains.'
    return dict(summary=summary, details=info)
