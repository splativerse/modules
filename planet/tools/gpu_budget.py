"""Run a Studies generator under a producer-local Torch allocation limit."""
from pathlib import Path
import runpy
import sys

MIB = 1024**2


def configure(cuda, budget, reserve, need):
    free, total = cuda.mem_get_info(0)
    cap = min(budget * MIB, free - reserve * MIB, total)
    if cap < need * MIB:
        print(f'GPU job needs {need} MiB, available {free // MIB} MiB, '
              f'reserve {reserve} MiB, budget {budget} MiB', flush=True)
        raise SystemExit(75)
    cuda.set_per_process_memory_fraction(cap / total, 0)


if __name__ == '__main__':
    import torch
    budget, reserve = map(int, sys.argv[1:3])
    script = Path(sys.argv[3]).resolve()
    sys.argv = sys.argv[3:]
    sys.path[0] = str(script.parent)
    try:
        configure(torch.cuda, budget, reserve, 768 if script.name == 'cube.py' else 4096)
        runpy.run_path(str(script), run_name='__main__')
    except torch.cuda.OutOfMemoryError:
        raise SystemExit(75)
