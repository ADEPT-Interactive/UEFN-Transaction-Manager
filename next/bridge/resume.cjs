const {verifyPayload,receiptMatches,readReady}=require('./payload.cjs')
// Transitional host only. The native pair has no dependency on Node.
// An external host must retain the approved receipt digest independently.
const fs=require('node:fs')
const path=require('node:path')
const {createHash,randomBytes}=require('node:crypto')
const exec=require('node:util').promisify(require('node:child_process').execFile)
const digest=b=>createHash('sha256').update(b).digest('hex')
function read(file){
  const s=fs.lstatSync(file)
  if(!s.isFile() || s.size>64*1024*1024)throw Error('Unexpected file')
  return fs.readFileSync(file)
}
function append(file,data){
  const fd=fs.openSync(file,'wx',0o600)
  try{fs.writeFileSync(fd,data);fs.fsyncSync(fd)}finally{fs.closeSync(fd)}
  if(!read(file).equals(data))throw Error('Incomplete receipt')
}
// The renderer supplies project preferences, never a path or a fallback choice.
// Keep the grammar in sync with utm::verse::validate_filename.
function targetName(raw){
  const {config}=JSON.parse(raw)
  if(!config||Array.isArray(config)||typeof config!=='object')throw Error('Invalid project settings')
  const name=Object.hasOwn(config,'targetVerseFileName')?config.targetVerseFileName:'managed_transactions.verse'
  if(typeof name!=='string'||name.length>255||/[^a-zA-Z0-9_.]/.test(name)||
    !/^[a-z_][a-z0-9_]*\.verse$/i.test(name)||/^(?:con|prn|aux|nul|com[1-9]|lpt[1-9]|adept_stat_card_key)\./i.test(name))
    throw Error('Choose a managed Verse filename in project settings')
  return name
}
function resolveSource(project,content,raw,allowMissing=false){
  const filename=targetName(raw)
  const base=path.dirname(fs.realpathSync.native(project))
  const selected=content||path.join(base,'Content')
  const dir=fs.realpathSync.native(selected)
  if(!path.isAbsolute(selected)||path.resolve(selected)!==dir)throw Error('Unexpected content alias')
  const relative=path.relative(base,dir)
  if(path.isAbsolute(relative)||!/^Content$|^Plugins[\\/][A-Za-z0-9_-]+[\\/]Content$/i.test(relative))throw Error('Unexpected content root')
  const source=path.join(dir,filename)
  const stat=fs.lstatSync(source,{throwIfNoEntry:false})
  if(!stat&&allowMissing)return null
  if(!stat?.isFile()||stat.nlink!==1||stat.size>16*1024*1024||fs.realpathSync.native(source)!==source)throw Error('Unexpected source')
  return source
}
function accept({root,project,content,lane,pin},proof){
  if(proof.launch!=='reviewed')throw Error('Review required')
  const bytes=Buffer.from(JSON.stringify({format:'utm.route.2',project:fs.realpathSync.native(project),source:resolveSource(project,content,read(path.join(root,'export','preferences.json'))),
    descriptor:digest(read(project)),lane,pin,generation:proof.generation,snapshot:proof.snapshot,verse:proof.verse,savedBinding:proof.savedBinding}))
  append(path.join(root,'accepted.json'),bytes)
  return digest(bytes)
}
// The normal retained host exits once the native renderer acknowledges the reviewed
// project. A failed or interrupted launch never clears its opening marker.
function startIndependent(gui,args,env,cwd){
  const child=require('node:child_process').spawn(gui,args,{env,cwd,detached:true,stdio:['ignore','pipe','ignore']})
  const result=readReady(child).finally(()=>child.unref())
  result.child=child
  return result
}
async function resume({root,project,content,legacy,pin,lane,receiptPin,unchanged,onWindow,beforeLaunch,detached=false}){
  const fallback={launch:'legacy',reason:'verification_failed'}
  const journal=path.join(root,'journal'),stage=path.join(root,'sidecar')
  const snapshot=path.join(journal,'native.snapshot')
  const prefs=path.join(root,'export','preferences.json')
  let source
  const gui=path.join(stage,'utm-desktop.exe')
  const marker=path.join(root,'opening.json')
  try{
    if(!['windows-installed','windows-portable'].includes(lane)||!project.toLowerCase().endsWith('.uefnproject'))return fallback
    const receipt=read(path.join(root,'accepted.json'))
    if(digest(receipt)!==receiptPin)return fallback
    const row=JSON.parse(receipt)
    source=resolveSource(project,content,read(prefs))
    if(row.format!=='utm.route.2'||row.source!==source||row.project!==fs.realpathSync.native(project)||row.pin!==pin||row.lane!==lane)return fallback
    function check(){
      const bytes=read(path.join(stage,'manifest.json'))
      if(digest(bytes)!==pin||fs.existsSync(path.join(journal,'rollback.json')))throw Error('Revoked')
      const manifest=JSON.parse(bytes)
      if(manifest.lane!==lane||manifest.arch!=='x86_64'||manifest.format!=='utm.native.2')throw Error('Wrong channel')
      verifyPayload(stage,manifest,true)
      if(digest(read(project))!==row.descriptor||digest(read(snapshot))!==row.snapshot||digest(read(source))!==row.verse)throw Error('Changed project')
    }
    check()
    if(fs.existsSync(marker)||await unchanged()!==true)return fallback
    if(Object.hasOwn(row,'savedBinding')&&typeof row.savedBinding!=='boolean')return fallback
    const choice=typeof row.savedBinding==='boolean'?['--saved-binding',row.generation]:[]
    const state=JSON.parse((await exec(path.join(stage,'utm.exe'),['handoff','verify',journal,source,prefs,legacy,...choice],
      {cwd:stage,windowsHide:true,timeout:20000,maxBuffer:8192})).stdout)
    if(state.state!=='reopened'||state.generation!==row.generation||state.savedBinding!==row.savedBinding||await unchanged()!==true)return fallback
    const challenge=randomBytes(32).toString('hex')
    const lock=Buffer.from(JSON.stringify({challenge,receiptPin}))
    append(marker,lock)
    check()
    const env={...process.env,UTM_HANDOFF_NONCE:challenge,UTM_REVIEWED_SNAPSHOT:row.snapshot}
    const args=[project,'--resume-handoff',snapshot]
    if(beforeLaunch){await beforeLaunch();check()}
    const child=detached?startIndependent(gui,args,env,stage):exec(gui,args,{cwd:stage,maxBuffer:2048,env})
    const pid=child.child.pid
    const [{stdout}]=await Promise.all([child,onWindow?.(pid)])
    if(!receiptMatches(stdout,{pid,challenge,loaded:true})||!read(marker).equals(lock))return fallback
    fs.unlinkSync(marker)
    return {launch:'native',pid}
  }catch{return fallback}
}
module.exports={accept,resume,resolveSource,targetName}
