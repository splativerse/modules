// Prepare the immutable survey alongside the ordinary body offer. Node,
// Studies and Torch are generation tools, never dependencies of a live page.
import { createHash } from 'node:crypto'
import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, writeFileSync, rmSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { parseArgs } from 'node:util'
import { endianness } from 'node:os'

const digest = (...parts) => parts.reduce((h, p) => h.update(p), createHash('sha256')).digest()
const read = path => JSON.parse(readFileSync(path))
const script = (root, name) => join(root, 'planet/scripts/diffusion', name)

// Only a complete, verified pair is reusable. Keep the original files in
// place until a replacement succeeds, including after an interrupted write.
export function reusable(cached, manifest, size, modelHash) {
  if (!existsSync(cached) || !existsSync(manifest)) return false
  let meta
  try {
    meta = read(manifest)
  } catch (error) {
    if (error instanceof SyntaxError) return false
    throw error
  }
  if (meta?.modelHash !== modelHash) return false
  const bytes = readFileSync(cached)
  return bytes.length === size && meta.sha256 === digest(bytes).toString('hex')
}

export async function pack(root, modelSha256, cube, site, shelfPct, output) {
  const { terrainId, seed } = read(cube.guide)
  const global = readFileSync(cube.cached)
  if (global.length !== 6 * 2 * 128 ** 2 * 4 || endianness() !== 'LE') throw Error('Invalid cube or host byte order')
  const planes = [global]
  let axes = null
  if (site) {
    const g = read(site.guide)
    if (g.terrainId !== terrainId || g.seed !== seed || g.x !== -512 || g.y !== -512 ||
        !g.axes || g.pixels !== g.params.radiusKm * 1000 * Math.PI / 2 / 90)
      throw Error('Need a centred 90 m prediction for the same terrain')
    axes = g.axes
    const bytes = readFileSync(site.cached)
    if (bytes.length !== 1024 ** 2 * 4) throw Error('Invalid 90 m raster')
    const raw = new Float32Array(bytes.buffer, bytes.byteOffset, 1024 ** 2)
    const { drainage, fans, maxShift } = await import(pathToFileURL(script(root, 'drainage.js')))
    if (maxShift !== 30) throw Error('Unsupported fan displacement')
    const routes = drainage(raw, 1024)
    const { weight } = fans(raw, 1024, routes, seed)
    console.log({ mouths: routes.mouths.length, fanPixels: weight.reduce((n, w) => n + (w > 0), 0) })
    planes.push(bytes, Buffer.from(weight.buffer))
  }
  const header = { version: 1, terrainId, seed, modelSha256, axes, shelfPct: site ? shelfPct : 0 }
  const data = Buffer.concat([Buffer.from(JSON.stringify(header) + '\n'), ...planes])
  const checksum = digest(data)
  writeFileSync(output, Buffer.concat([data, checksum]), { flag: 'wx' })
  console.log({ output, digest: checksum.toString('hex'), ...header })
}

async function main() {
  const { values: a } = parseArgs({ options: Object.fromEntries(
    ['studies', 'height', 'model', 'python', 'site', 'cache', 'out', 'shelf', 'device', 'scratch', 'gpu-budget', 'gpu-reserve'].map(k => [k, { type: 'string' }])) })
  const shelf = Number(a.shelf ?? 20)
  if (!a.studies || !a.height || !a.cache || !a.out || !Number.isInteger(shelf) || shelf < 0 || shelf > 100)
    throw Error('Use --studies ROOT --height planet.height --cache DIR --out NEW_FILE [--site LAT,LON] [--shelf 0..100] [--model GGUF] [--python EXE] [--device cpu|cuda]')
  if (existsSync(a.out)) throw Error('Use a new output file')
  const root = resolve(a.studies)
  const work = join(root, 'out/diffusion')
  const model = a.model ?? join(work, 'terrain-q8.gguf')
  const python = a.python ?? join(work, 'venv/bin/python')
  const device = a.device ?? 'cpu'
  if (!['cpu', 'cuda'].includes(device)) throw Error('Expected --device cpu or cuda')
  const modelHash = digest(readFileSync(model)).toString('hex')
  const survey = read(a.height)
  const recipe = { ...survey.recipe }
  delete recipe.reliefModel
  if (recipe.detailPct !== 0 || !survey.terrain?.includes('/planet-plates-v1/'))
    throw Error('Expected a body-derived plate survey')
  const saved = { tool: 'Planet Lab', version: 1,
    params: { world: 'Snow line', geology: 'plates', medium: 'water', right: 'mixed', ...recipe } }
  if (a.site !== undefined) {
    const coords = a.site.split(',').map(v => v.trim() ? Number(v) : NaN)
    const [lat, lon] = coords.map(d => d * Math.PI / 180)
    if (coords.length !== 2 || !coords.every(Number.isFinite) || Math.abs(lat) > Math.PI / 2 || Math.abs(lon) > Math.PI)
      throw Error('Expected latitude,longitude in degrees')
    const { project, pages } = await import(pathToFileURL(join(root, 'planet/src/cube.js')))
    const up = [Math.cos(lat) * Math.sin(lon), Math.sin(lat), Math.cos(lat) * Math.cos(lon)]
    const normal = up.map(Math.abs)
    const axis = normal.indexOf(Math.max(...normal))
    saved.review = project(up, 2 * axis + Number(up[axis] < 0), pages)
  }
  mkdirSync(a.cache, { recursive: true })
  const dir = mkdtempSync(join(a.scratch ?? a.cache, 'request-'))
  try {
    await prepare(dir)
  } catch (error) {
    if (error.status !== 75) throw error
    process.exitCode = 75
  } finally {
    // Only this request's private staging files. Cached fields are siblings.
    rmSync(dir, { recursive: true, force: true })
  }
  async function prepare(dir) {
    const planet = join(dir, 'planet.json')
    writeFileSync(planet, JSON.stringify(saved))
    const env = { ...process.env, HF_HUB_OFFLINE: '1', OPENBLAS_NUM_THREADS: '1', PYTHONDONTWRITEBYTECODE: '1',
      MPLCONFIGDIR: resolve(a.cache, 'mpl'), NUMBA_CACHE_DIR: resolve(a.cache, 'numba') }
    // Include the actual Python pipeline implementation and installed numerical runtime.
    const runtime = execFileSync(python, ['-c', [
      'import sys, importlib.metadata as m, hashlib, pathlib',
      'print(sys.version, [m.version(x) for x in ("torch", "numpy", "gguf")])',
      ...(device === 'cuda' ? ['import torch', 'print(torch.version.hip, torch.version.cuda, torch.cuda.get_device_properties(0))'] : []),
      'root = pathlib.Path(sys.argv[1])',
      'for p in sorted(root.rglob("*.py")): print(p.relative_to(root), hashlib.sha256(p.read_bytes()).hexdigest())',
    ].join('\n'), join(work, 'terrain-diffusion/terrain_diffusion')], { env })
    const run = (exe, name, ...args) => execFileSync(exe, [script(root, name), ...args], { env, stdio: 'inherit' })
    function generate(local) {
      const key = local ? 'saved' : 'cube'
      const guide = join(dir, key + '.json')
      const generator = local ? 'generate.py' : 'cube.py'
      run(process.execPath, local ? 'guide.js' : 'cube-guide.js', ...(local ? ['saved'] : []), guide, planet)
      const g = read(guide)
      if (!survey.terrain.includes('/' + g.terrainId + '/') || g.seed !== recipe.landSeed)
        throw Error('Planet Lab guide differs from body recipe')
      const hash = digest(modelHash, device, runtime, ...['generate.py', 'weights.py', generator].map(p => readFileSync(script(root, p))),
        JSON.stringify([g.terrainId, g.axes, g.i, g.j, g.x, g.y, g.values])).toString('hex')
      const cached = join(a.cache, hash + '.f32')
      const manifest = join(a.cache, hash + '.json')
      const size = (local ? 1024 ** 2 : 12 * 128 ** 2) * 4
      if (!reusable(cached, manifest, size, modelHash)) {
        if (existsSync(cached)) console.warn('Repairing invalid raw terrain prediction', cached)
        const raw = join(dir, key + '.tmp')
        const backend = device === 'cpu' ? [] : local ? ['full', device] : [device]
        if (device === 'cuda' && a['gpu-budget']) {
          // The allocating process sees the selected GPU even behind a
          // launcher that changes visibility. Keep policy out of raw keys.
          const guard = fileURLToPath(new URL('gpu_budget.py', import.meta.url))
          execFileSync(python, [guard, a['gpu-budget'], a['gpu-reserve'] ?? '512',
            script(root, generator), model, guide, raw, ...backend], { env, stdio: 'inherit' })
        } else run(python, generator, model, guide, raw, ...backend)
        if (!local) run(process.execPath, 'check-cube.js', guide, raw)
        const bytes = readFileSync(raw)
        if (bytes.length !== size) throw Error('Incomplete prediction')
        const meta = join(dir, key + '.meta')
        writeFileSync(meta, JSON.stringify({ sha256: digest(bytes).toString('hex'), modelHash, guide: g }))
        renameSync(meta, manifest)
        renameSync(raw, cached)
      } else {
        console.log('Reusing', cached)
      }
      return { guide, cached }
    }
    const cube = generate(false)
    const local = saved.review && generate(true)
    await pack(root, modelHash, cube, local, shelf, a.out)
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) await main()
