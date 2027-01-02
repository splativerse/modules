// Independent atmospheric and hydrological fixtures for the terrain corridor.
import { promisify } from 'node:util'
import { execFile } from 'node:child_process'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { createHash } from 'node:crypto'
import assert from 'node:assert/strict'

const [root, reference, output] = process.argv.slice(2)
if (!output) throw Error('usage: node fields.mjs STUDIES REFERENCE NEW_OUTPUT')
const git = async (...args) => (await promisify(execFile)('git', ['-C', root, ...args], { encoding: 'utf8' })).stdout.trim()
const revision = await git('rev-parse', 'HEAD')
assert.equal(revision, 'e282acb91f6776d5a86b5d99fc41ed8848dd174c')
assert.equal(await git('status', '--porcelain', '-uno'), '')
const load = (name) => import(pathToFileURL(resolve(root, 'planet/src', name + '.js')))
const { labPreset } = await load('catalogue')
const { experiment } = await load('model')
const { packet } = await load('packet')
const { coast } = JSON.parse(readFileSync(resolve(reference, 'reference.json')))
const params = { ...labPreset('Mixed coast'), seed: 1729, tick: 64, site: 152, layer: 'waves' }
assert.equal(params.landSeed, 12)
assert.equal(params.left, 'dry')
assert.equal(params.right, 'mixed')
const model = experiment(params)
mkdirSync(output)
function direction(lat, lon) {
  const a = lat * Math.PI / 180, b = lon * Math.PI / 180
  return [Math.cos(a)*Math.cos(b), Math.sin(a), Math.cos(a)*Math.sin(b)]
}
const points = [
  ['start', coast.latitude, 44.5], ['east', coast.latitude, 45.08],
  ['west', coast.latitude, 44.994], ['shore', coast.latitude, 45],
  ['nearby-sea', coast.latitude, 43], ['off-axis', 23, -118],
]
const results = []
for (const tick of [64, 65, 64]) {
  const pair = model.frame(tick)
  const zip = packet({ ...params, tick }, pair, model.source)
  const sha = createHash('sha256').update(zip).digest('hex')
  const sides = pair.map(({ field, sites, parcelAt, count }) => {
    const { id, seed, xyz, kind, baseM, topM, tau, veil } = sites.find(s => s.id === 152)
    const controls = points.map(([label, lat, lon], i) => {
      const xyz = direction(lat,lon)
      const { local, kind, seed, baseM, topM, tau, veil } = parcelAt(1000+i,xyz)
      return {label,lat,lon,xyz,local,kind,seed,baseM,topM,tau,veil,sea:field.waves?.sample(...xyz) ?? null}
    })
    return { mask:field.boundary.mask, count, parcel:{id,seed,xyz,kind,baseM,topM,tau,veil}, controls }
  })
  const summary = {tick,sha,sides}
  if (results.length===2) {
    assert.deepEqual(summary,results[0])
    console.log('Tick 64 after seek reproduces both sides and the complete field packet')
    break
  }
  // Supply unpacked controls to cargo without a dependency on a ZIP reader.
  const dir = resolve(output, String(tick))
  mkdirSync(dir)
  const observations = pair.map(({field,sites},i) => {
    const side = i ? 'right' : 'left'
    for (const [name,data] of [[side+'-surface',field.boundary.data],[side+'-upper',field.upper.data],
                               [side+'-waves',field.waves?.data]]) {
      if (data) writeFileSync(resolve(dir,name+'.f32'),data)
    }
    return {sites:sites.map(({id,seed,xyz,kind,baseM,topM,tau,veil,local,recipe}) =>
      ({id,seed,xyz,kind,baseM,topM,tau,veil,spread:recipe?.params.outflow?.spread,groundM:local.heightKm*1000}))}
  })
  writeFileSync(resolve(dir,'fluid.f32'),pair[1].field.data)
  writeFileSync(resolve(dir,'manifest.json'),JSON.stringify({sides:observations}))
  results.push(summary)
  writeFileSync(resolve(output,'fields-'+tick+'.zip'),zip)
  console.log(tick,sha,sides.map(s=>s.count),sides[1].parcel)
}
assert.notEqual(results[0].sha,results[1].sha)
writeFileSync(resolve(output,'controls.json'),JSON.stringify({revision,results},null,2))
