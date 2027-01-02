// Read the Rust mesh in face, row, column order. Studies independently
// chooses the neighbours, queue order, ocean outlets and cell areas.
import { readFileSync } from 'node:fs'
import { endianness } from 'node:os'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'

const [root, n, radius] = process.argv.slice(2)
const { basins } = await import(pathToFileURL(resolve(root, 'planet/src/basins.js')))
const bytes = readFileSync(0)
const size = 6 * n * n
if (endianness() !== 'LE' || bytes.length !== size * 24) throw Error('bad routing fixture')
const height = new Float32Array(bytes.buffer, bytes.byteOffset, size)
const receiver = new Int32Array(bytes.buffer, bytes.byteOffset + 4 * size, size)
const outlet = new Uint32Array(bytes.buffer, bytes.byteOffset + 8 * size, size)
const spill = new Float32Array(bytes.buffer, bytes.byteOffset + 12 * size, size)
const area = new Float64Array(bytes.buffer, bytes.byteOffset + 16 * size, size)
let cursor = 0
const expected = basins(() => height[cursor++], Number(radius), Number(n), true)
let error = 0, land = 0, crossings = 0
for (let i = 0; i < size; ++i) {
  if (receiver[i] !== expected.receiver[i] || outlet[i] !== expected.outlet[i] ||
      spill[i] !== expected.spillM[i]) throw Error('route mismatch at cell ' + i)
  error = Math.max(error, Math.abs(area[i] - expected.areaM2[i]) / Math.max(1, expected.areaM2[i]))
  if (receiver[i] >= 0) {
    ++land
    if (Math.floor(i / (n * n)) !== Math.floor(receiver[i] / (n * n))) ++crossings
  }
}
if (!(error < 1e-9 && crossings && land < size)) throw Error('invalid coverage or area ' + error)
console.log({ size, land, crossings, maximumRelativeAreaError: error })
