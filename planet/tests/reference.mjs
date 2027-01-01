// Run against a checkout of Studies. No Studies code is loaded by the provider.
import { execFile } from 'node:child_process'
import { promisify } from 'node:util'
import { endianness } from 'node:os'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { mkdirSync, writeFileSync } from 'node:fs'
const [root, out] = process.argv.slice(2)
if (!out) throw Error('usage: node reference.mjs STUDIES NEW_DIRECTORY')
if (endianness() !== 'LE') throw Error('reference export requires little endian')
const git = async (...args) => (await promisify(execFile)('git', ['-C', root, ...args])).stdout.trim()
const revision = await git('rev-parse', 'HEAD')
if (await git('status', '--porcelain', '-uno')) throw Error('use a clean Studies checkout')
if (revision !== 'e282acb91f6776d5a86b5d99fc41ed8848dd174c') throw Error('unexpected Studies revision')
const load = (file) => import(pathToFileURL(resolve(root, 'planet/src', file + '.js')))
const { labPreset } = await load('catalogue')
const { direction } = await load('cube')
const { plateGeography } = await load('inputs')
const { coastHeights } = await load('region')
const params = { ...labPreset('Mixed coast'), seed: 1729, tick: 64, site: 152 }
const { layers, wet, heightKm } = plateGeography(params)
const { sea, graph, sediment, gorges } = layers
// Ask the independent surface sampler to classify the same plate reading.
// Disable dated water overlays and the tile height floor for this comparison.
const { surfaceFields } = await load('surface')
const dry = surfaceFields(
  params,
  { terrain: { sample: (z, y, x) => ({ geology: layers.sample([x, y, z], 0) }) } },
  'plate-observation',
  (_, pt) => pt.geology.height,
  () => null,
  { vents: [], impacts: [], gorges: [] },
  () => null,
).sampler()
mkdirSync(out)
const write = (key, bytes) => writeFileSync(resolve(out, key), bytes)
write(
  'coast.i16',
  Int16Array.from(coastHeights(), (m) => Math.round(m * 20)),
)
write('receiver.i32', graph.receiver)
write('rock.f32', graph.heightM)
write('erosion.f32', sediment.change)
write('wet.u8', wet)
write('boundary.f32', heightKm)
const sites = []
function sample(up, footprint = 0) {
  const g = layers.sample(up, footprint)
  sites.push({
    up,
    footprint,
    plate: g.plate,
    rock: g.rock,
    delta: g.delta,
    height: g.height,
    incision: g.incisionM,
    uplift: g.upliftM,
    orogen: g.orogenM,
    subsidence: g.subsidenceM,
    fill: g.fillM,
    margin: g.marginM,
    loose: g.looseM,
    dryMaterials: footprint === 0 ? dry(up).weights : undefined,
  })
  return g.height
}
for (const reach of gorges) sample(reach.up)
for (let i = 0; i < 1024; i++) {
  const y = 1 - (i + 0.5) / 512,
    r = Math.sqrt(1 - y * y)
  const up = [r * Math.cos(i * 2.39996323), y, r * Math.sin(i * 2.39996323)]
  for (const footprint of [0, 18, 500, 12000, 14000]) sample(up, footprint)
}
// Follow +Z east onto +X. Seek a dry-to-wet crossing along the common edge.
const edge = (z) => direction(4, 1, z, 1)
let last = sample(edge(0)),
  coast
for (let i = 1; i <= 512; i++) {
  const h = sample(edge(i / 512))
  if ((h > 0) !== (last > 0) && i > 64 && i < 448 && !coast) {
    let lo = (i - 1) / 512,
      hi = i / 512
    for (let j = 0; j < 30; j++) {
      const mid = (lo + hi) / 2
      if ((sample(edge(mid)) > 0) === (last > 0)) lo = mid
      else hi = mid
    }
    const up = edge((lo + hi) / 2)
    coast = { up, latitude: (Math.asin(up[1]) * 180) / Math.PI, longitude: 45, z: (lo + hi) / 2 }
  }
  last = h
}
if (!coast) throw Error('No coast on selected seam')
console.log({ sea, coast, gorges: gorges.length })
write('reference.json', JSON.stringify({ revision, params, sea, sites, coast }))
const { tileSource } = await load('tiles')
const source = tileSource(params)
// Point heights on the finished surface include a 1 cm dry-side floor.
// Filtered plate observations above are a different observable.
const probes = [...sites.filter((site) => site.footprint === 0), coast].map(({ up }) => ({
  up,
  height: source.ground(up),
}))
write('probes.json', JSON.stringify(probes))
const pages = []
for (const level of [0, 4, 9, 16]) {
  const n = 65536 / 2 ** level
  const z = Math.floor(coast.z * n)
  for (const [face, x] of [
    [4, n - 1],
    [0, 0],
  ]) {
    const { heightM } = source.tile(face, x, z, level, null)
    const file = `face-${face}-level-${level}.f32`
    write(file, heightM)
    pages.push({ face, x, z, level, file })
  }
}
write('pages.json', JSON.stringify({ terrainId: source.terrainId, pages }))
