import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { reusable } from '../tools/diffusion.mjs'

const dir = mkdtempSync(join(tmpdir(), 'planet-raw-'))
try {
  const raw = join(dir, 'field.f32')
  const meta = join(dir, 'field.json')
  const valid = () => reusable(raw, meta, 4, 'model')
  assert.equal(valid(), false)
  const bytes = Buffer.alloc(4)
  writeFileSync(raw, bytes)
  assert.equal(valid(), false)
  writeFileSync(meta, '{')
  assert.equal(valid(), false)
  const sha256 = createHash('sha256').update(bytes).digest('hex')
  writeFileSync(meta, JSON.stringify({ sha256, modelHash: 'model' }))
  assert.equal(valid(), true)
  assert.equal(reusable(raw, meta, 4, 'other'), false)
  assert.equal(reusable(raw, meta, 8, 'model'), false)
  writeFileSync(raw, Buffer.alloc(4, 1))
  assert.equal(valid(), false)
} finally {
  rmSync(dir, { recursive: true, force: true })
}
