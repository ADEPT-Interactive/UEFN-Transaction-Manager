const {verifyPayload}=require('./payload.cjs')
// Legacy main-process adapter. No renderer IPC, installation or feed access.
const {exportDraft,capture}=require('./export.cjs')
const {review}=require('./review.cjs')
const {resolveSource}=require('./resume.cjs')
const fs=require('node:fs')
const path=require('node:path')
const {createHash}=require('node:crypto')
const exec=require('node:util').promisify(require('node:child_process').execFile)
const digest=b=>createHash('sha256').update(b).digest('hex')
async function transition({wc,origin,project,content,legacy,root,packageDir,lane,pin,confirm,onBinding,onWindow}){
  const journal=path.join(root,'journal')
  const prefs=path.join(root,'export','preferences.json')
  const stage=path.join(root,'sidecar')
  const manifest=path.join(packageDir,'native.json')
  const bytes=fs.readFileSync(manifest)
  if(digest(bytes)!==pin) throw Error('Unexpected native manifest')
  const info=JSON.parse(bytes)
  if(!['windows-installed','windows-portable'].includes(lane)||info.lane!==lane||
     info.arch!=='x86_64'||info.format!=='utm.native.2') throw Error('Wrong package')
  const cli=path.join(packageDir,'utm.exe')
  verifyPayload(packageDir,info)
  fs.mkdirSync(root,{mode:0o700})
  fs.mkdirSync(path.dirname(prefs),{mode:0o700})
  await exportDraft(wc,origin,content,prefs)
  const source=resolveSource(project,content,fs.readFileSync(prefs))
  const options={cwd:root,windowsHide:true,timeout:20000,maxBuffer:8192}
  await exec(cli,['handoff','stage-client',stage,lane,legacy,manifest,pin],options)
  await exec(path.join(stage,'utm.exe'),['handoff','prepare',journal,source,prefs,legacy],options)
  const unchanged=async()=>await capture(wc,origin,content)===fs.readFileSync(prefs,'utf8')
  const result=await review({stage,journal,source,prefs,legacy,pin,lane,onWindow,
    onBinding:async(saved,displayed)=>await unchanged() && await onBinding?.(saved,displayed)===true && await unchanged(),
    confirm:async()=>await unchanged() && await confirm()===true && await unchanged()})
  return await unchanged()?result:{launch:'legacy'}
}
module.exports={transition}
