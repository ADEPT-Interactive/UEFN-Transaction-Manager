const {review}=require('../bridge/review.cjs')
const {promisify}=require('node:util')
const exec=promisify(require('node:child_process').execFile)
const path=require('node:path')
const fs=require('node:fs')
const assert=require('node:assert/strict')
const [stage,journal,source,prefs,legacy,pin,capture]=process.argv.slice(2)
const lane='windows-portable'
async function onWindow(pid){
  const args=['-NoProfile','-File',path.resolve('tests/reopen.ps1'),path.join(stage,'utm-desktop.exe'),
    path.join(journal,'native.snapshot'),source,capture,String(pid)]
  try {await exec('pwsh',args,{timeout:20000})} catch(e){console.error(e.stderr);throw e}
}
async function run(){
 const args={stage,journal,source,prefs,legacy,pin,lane,onWindow}
 let prompts=0
 const confirm=()=>{prompts++;return true}
 for (const extra of [{pin:'0'.repeat(64)},{lane:'windows-installed'}]){
   assert.equal((await review({...args,...extra,confirm})).launch,'legacy')
 }
 assert.equal(prompts,0)
 assert.equal((await review({...args,confirm})).launch,'reviewed')
 assert.equal(prompts,1)
 assert.equal((await review({...args,confirm:()=>{prompts++;return false}})).launch,'legacy')
 assert.equal(prompts,2)
 const original=fs.readFileSync(prefs)
 try {
   assert.equal((await review({...args,confirm:()=>{prompts++;fs.appendFileSync(prefs,' ');return true}})).launch,'legacy')
   assert.equal(prompts,3)
 }finally{fs.writeFileSync(prefs,original)}
 console.log('Native window proof matched. Bad pin, wrong channel, declined review and changed preferences refused.')
}
run().catch(e=>{console.error(e);process.exitCode=1})