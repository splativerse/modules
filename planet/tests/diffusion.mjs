// Independent Planet Lab oracle for a generated body and a fixed survey.
import { readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
const [root, height, survey, output] = process.argv.slice(2)
if (!output) throw Error('Use STUDIES planet.height SURVEY OUTPUT')
const load = name => import(pathToFileURL(resolve(root, 'planet', name + '.js')))
const { direction } = await load('src/cube')
const { preset } = await load('src/model')
const { tileSource } = await load('src/tiles')
const { cubePatch } = await load('scripts/diffusion/cube-patch')
const { terrainPatch } = await load('scripts/diffusion/patch')
const { owner, recipe } = JSON.parse(readFileSync(height))
const params = { ...preset('Snow line'), ...recipe, right: 'mixed', medium: 'water', geology: 'plates' }
const data = readFileSync(survey)
const end = data.indexOf(10)
const header = JSON.parse(data.subarray(0, end))
const floats = new Float32Array(Uint8Array.from(data.subarray(end + 1, -32)).buffer)
const cube = cubePatch(header, floats.subarray(0, 12 * 128 ** 2), 'cube', params.radiusKm * 1000)
const globe = tileSource(params, cube)
const points = []
const add = (up, sampler) => points.push([up, sampler.ground(up)])
for (let face = 0; face < 6; face++)
  for (let z = 0; z <= 16; z++)
    for (let x = 0; x <= 16; x++) add(direction(face, x, z, 16), globe)
if (header.axes) {
  const pixels = params.radiusKm * 1000 * Math.PI / 2 / 90
  const region = terrainPatch({ ...header, pixels, x: -512, y: -512 }, floats.subarray(12 * 128 ** 2, 12 * 128 ** 2 + 1024 ** 2), 'area')
  const fans = region.estuaries()
  const source = tileSource(params, !header.shelfPct ? region.signed : {
    ...fans,
    elevation(up, h) {
      const a = region.signed.elevation(up, h)
      return a + (fans.elevation(up, h) - a) * header.shelfPct / 100
    },
  })
  for (let y = 1; y < 1023; y += 13) {
    for (let x = 1; x < 1023; x += 13) {
      const scale = 90 / (params.radiusKm * 1000)
      const a = Math.tan((x - 511.25) * scale), b = Math.tan((511.5 - y) * scale)
      const [e, n, c] = header.axes
      add(c.map((v, i) => (v + e[i] * a + n[i] * b) / Math.hypot(a, b, 1)), source)
    }
  }
}
writeFileSync(output, JSON.stringify({ owner, recipe, points }))
