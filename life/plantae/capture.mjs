// Optional offline reference capture. Neither Life nor the renderer imports Three.js.
import { strict as assert } from 'node:assert'
import { createHash } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const [root, mode = '--check'] = process.argv.slice(2)
if (!root || !['--check', '--write'].includes(mode)) {
  throw Error('Usage: node plantae/capture.mjs PLANTAE_SOURCE [--check | --write]')
}
const file = name => resolve(root, 'src', name + '.js')
const load = name => import(pathToFileURL(file(name)))
const { defaults, fields, studies, world, genes, spectra, pigments, validate } = await load('model')
const { grow } = await load('grow')
const { meshPlant, dispose } = await load('mesh')
const { arrayJSON, restore, layout } = await load('array')
const { stand } = await load('stand')
const { litter } = await load('litter')
const hash = value => createHash('sha256').update(value).digest('hex')
const revision = ['model', 'grow', 'array', 'season', 'stand', 'mesh', 'organs', 'litter']
const fingerprint = Object.fromEntries(revision.map(k => [k, hash(readFileSync(file(k)))]))
const recipe = name => ({ ...defaults, ...studies[name][0] })
const catalog = {
  version: 1, seed: 1729, sources: fingerprint,
  three: JSON.parse(readFileSync(resolve(root, 'node_modules/three/package.json'))).version,
  defaults,
  scopes: {
    host: ['tilt', 'orbit'], site: [...Object.keys(world), 'latitude'],
    lineage: [...Object.keys(genes), 'deciduous', 'retention'], individual: ['dieback'],
  },
  fields: Object.fromEntries(Object.entries(fields).map(([key, f]) => [key, f.items
    ? { items: f.items }
    : { min: f.min, max: f.max, unit: f.unit.trim(), logarithmic: f.log }])),
  spectra, pigments,
  studies: Object.fromEntries(Object.entries(studies).map(([name, [overrides, axes]]) =>
    [name, { overrides, axes }])),
}
assert.equal(Object.keys(studies).length, 23)
assert.equal(Object.keys(fields).length, 24)
assert.deepEqual(Object.values(catalog.scopes).flat().sort(), Object.keys(fields).sort())
assert.deepEqual(Object.keys(fields).sort(), Object.keys(defaults).sort())
const print = x => JSON.stringify(x, null, 2) + '\n'
function save(name, content) {
  const path = new URL(name, import.meta.url)
  if (mode === '--write') writeFileSync(path, content)
  else if (readFileSync(path, 'utf8') !== content) throw Error('Reference changed: ' + name)
}
const meshes = (plant, preview) => {
  const group = meshPlant(plant, preview)
  try {
    return Object.fromEntries(group.children.map(({ name, geometry }) => {
      for (const attr of Object.values(geometry.attributes)) assert(attr.array.every(Number.isFinite))
      return [name, geometry.index.count / 3]
    }))
  } finally { dispose(group) }
}
function specimen(study, seed, patch = {}) {
  const params = { ...recipe(study), ...patch }
  validate(seed, params)
  const plant = grow(seed, params)
  const { axes, leaves, organs, env, condition } = plant
  const orders = [0, 0, 0, 0]
  for (const [index, axis] of axes.entries()) {
    assert(axis.parent >= -1 && axis.parent < index)
    if (axis.parent >= 0) assert(axes[axis.parent].pts[axis.node].equals(axis.pts[0]))
    orders[axis.order]++
  }
  for (const item of [...leaves, ...organs]) assert(axes[item.parent].pts[item.node].equals(item.origin))
  const axis = axes.at(-1)
  const leaf = leaves[0]
  return {
    study, seed, patch, condition, orders, blades: leaves.length, organs: organs.length,
    reach: env.reach, energy: env.energy, daylight: env.season.daylight,
    lastTip: axis.pts.at(-1).toArray(),
    firstBlade: leaf ? [leaf.parent, leaf.node, leaf.len, leaf.half, leaf.bend, leaf.twist] : null,
    firstBud: organs[0]?.origin.toArray() ?? null,
    full: meshes(plant, false), preview: meshes(plant, true),
  }
}
const seed = catalog.seed
const cases = Object.keys(studies).map(name => specimen(name, seed))
for (const extension of fields.extension.items)
  for (const reproduction of fields.reproduction.items)
    cases.push(specimen('Meadow blooms', seed, { extension, reproduction }))
for (const s of [0, 1, 2, 3, 4, 4294967295]) cases.push(specimen('Meadow blooms', s))
for (const latitude of [-90, -45, 0, 45, 90])
  for (const orbit of [0, 90, 180, 270])
    cases.push(specimen('Seasons & tilt', seed, { latitude, orbit, deciduous: 100 }))
for (const retention of [0, 100])
  for (const dieback of [0, 50, 100])
    cases.push(specimen('Dieback & retention', seed, { dieback, retention }))
for (const spectrum of fields.spectrum.items)
  for (const pigment of fields.pigment.items)
    cases.push(specimen('Alien suns', seed, { spectrum, pigment }))
const arrays = []
function sweep(study, axes, n) {
  const state = { seed, base: recipe(study), axes, n }
  const { cells } = layout(state)
  const { rows } = arrayJSON(state)
  assert.equal(cells.length, n ** axes.length)
  assert.deepEqual(restore(arrayJSON(state)), state)
  const coords = cells.map(({ row, col, params }) => {
    validate(seed, params)
    assert.deepEqual(rows[row][col], params)
    return [row, col, ...axes.map(key => params[key])]
  })
  arrays.push({ study, axes, n, height: rows.length, width: rows[0].length,
    count: cells.length, first: coords[0], last: coords.at(-1), sha256: hash(JSON.stringify(coords)) })
}
for (const [study, [, axes]] of Object.entries(studies)) sweep(study, axes, axes.length === 2 ? 8 : 4)
sweep('Growth forms', ['habit', 'forks', 'spread'], 5)
sweep('Growth forms', Object.keys(genes).slice(0, 6), 3)
sweep('Growth forms', Object.keys(world), 2)
const communities = []
for (const study of ['Prairie grass', 'Desert rosette', 'Meadow blooms']) {
  for (const mode of ['Stand', 'Mixed']) for (const shelter of [false, true]) {
    const { members, cover, delta } = stand(seed, { ...recipe(study), deciduous: 72, orbit: 183 }, mode, shelter)
    communities.push({ study, seed, patch: { deciduous: 72, orbit: 183 }, mode, shelter, cover, delta,
      members: members.map(m => {
        const g = grow(m.seed, m.params, m.site)
        return { seed: m.seed, x: m.x, z: m.z, site: m.site, axes: g.axes.length, blades: g.leaves.length }
      }) })
  }
}
const debris = []
for (const study of ['Meadow blooms', 'Dieback & retention', 'Kelp bed']) {
  const plant = grow(seed, recipe(study))
  for (const [years, decay, woodDecay] of [[0, true, 1], [1, true, 1], [100, true, 1], [100, false, 1], [100, true, 0]]) {
    const { pools, fallen } = litter(plant, years, decay, woodDecay)
    for (const p of pools) {
      const expected = p.initial + years * p.input
      assert(Math.abs(expected - p.surface - p.buried - p.decayed) < 1e-10 * Math.max(1, expected))
    }
    debris.push({ study, seed, years, decay, woodDecay, pools, blades: fallen.leaves.length, axes: fallen.axes.length })
  }
}
save('catalog.json', print(catalog))
for (const [name, records] of Object.entries({ specimens: cases, arrays, communities, debris })) {
  save(name + '.jsonl', records.map(x => JSON.stringify(x)).join('\n') + '\n')
}
console.log(mode, cases.length, 'specimens,', arrays.length, 'arrays,', communities.length, 'stands,', debris.length, 'litter cases')
