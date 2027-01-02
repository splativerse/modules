// Generate independent controls for cold seeks on another water world.
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { mkdirSync, writeFileSync } from 'node:fs'
import { execFile } from 'node:child_process'
import { promisify } from 'node:util'
import assert from 'node:assert/strict'
const [root,out]=process.argv.slice(2)
const git = async (...args) => (await promisify(execFile)('git',['-C',root,...args],{encoding:'utf8'})).stdout.trim()
assert.equal(await git('status','--porcelain','-uno'),'')
assert.equal(await git('rev-parse','HEAD'),
             'e282acb91f6776d5a86b5d99fc41ed8848dd174c')
const { climate, circulation, createFlow }=await import(pathToFileURL(resolve(root,'atmos/src/flow.js')))
const { history }=await import(pathToFileURL(resolve(root,'planet/src/waves.js')))
const params={...climate,...circulation, seed:311, radiusKm:4200, temperature:17,
              humidity:63, pressure:910, jet:-0.7, bands:1.5, eddies:9, spin:0.8, projectionPct:20}
const flow=createFlow(params)
const past=history(createFlow(params),'fluid')
mkdirSync(out)
for (const tick of [0,23,24,31,32,1000001,24]) {
  const air = flow('fluid',tick).data
  const day = Math.floor(tick/8)*8
  const a = flow('analytic',Math.max(0,day-8)).data
  const b = flow('analytic',day).data
  const daily = a.map((v,i)=>v+(b[i]-v)*((tick-day)/8))
  const velocity = data=>Buffer.from(data.filter((_,i)=>i%9<3).buffer)
  const fields=[Buffer.from(air.buffer),velocity(daily),...past(tick).map(f=>velocity(f??new Float32Array(air.length)))]
  writeFileSync(resolve(out,tick+'.bin'),Buffer.concat(fields))
}
