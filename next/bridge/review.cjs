const {verifyPayload,receiptMatches}=require('./payload.cjs')
// Runs only in the retained legacy main process. The pin must come from the
// trusted host, never the payload, project, renderer, journal or download URL.
const fs = require('node:fs')
const path = require('node:path')
const {execFile} = require('node:child_process')
const {promisify} = require('node:util')
const {randomBytes, createHash} = require('node:crypto')
const exec = promisify(execFile)
const digest = data => createHash('sha256').update(data).digest('hex')
function read(file) {
  const stat = fs.lstatSync(file)
  if (!stat.isFile() || stat.size > 64*1024*1024) throw Error('Unexpected handoff file')
  return fs.readFileSync(file)
}
async function review({stage, journal, source, prefs, legacy, pin, lane, confirm, onBinding, onWindow}) {
  const fallback = {launch:'legacy'}
  if (!['windows-portable','windows-installed'].includes(lane)) return fallback
  const snapshot = path.join(journal,'native.snapshot')
  const gui = path.join(stage,'utm-desktop.exe')
  const cli = path.join(stage,'utm.exe')
  let bindingChoice
  const check = async (ask = false) => {
    const bytes = read(path.join(stage,'manifest.json'))
    if (digest(bytes)!==pin) throw Error('Untrusted release')
    const manifest = JSON.parse(bytes)
    if (manifest.lane!==lane || manifest.format!=='utm.native.2' || manifest.arch!=='x86_64') throw Error('Wrong channel')
    verifyPayload(stage,manifest,true)
    const verify=async()=>JSON.parse((await exec(cli,['handoff','verify',journal,source,prefs,legacy,
      ...(bindingChoice?['--saved-binding',bindingChoice.generation]:[])],
      {cwd:stage,windowsHide:true,timeout:20000,maxBuffer:8192})).stdout)
    let receipt=await verify()
    if(ask&&receipt.state==='review'&&typeof receipt.savedBinding==='boolean'&&
      /^[0-9a-f]{64}$/.test(receipt.generation)&&onBinding){
      if(await onBinding(receipt.savedBinding,receipt.displayedBinding)!==true)throw Error('Choice declined')
      bindingChoice={generation:receipt.generation,savedBinding:receipt.savedBinding}
      // Confirmation cannot turn a changed document into the one reviewed.
      return await check()
    }
    if(receipt.state!=='reopened'||receipt.launch!=='legacy'||receipt.savedBinding!==bindingChoice?.savedBinding||
       (bindingChoice&&receipt.generation!==bindingChoice.generation))throw Error('Review unresolved')
    return {generation:receipt.generation,snapshot:digest(read(snapshot)),verse:digest(read(source)),savedBinding:receipt.savedBinding}
  }
  try {
    const before = await check(true)
    const challenge = randomBytes(32).toString('hex')
    const child = exec(gui,[snapshot,'--review-handoff'],{
      cwd:stage,env:{...process.env,UTM_HANDOFF_NONCE:challenge},maxBuffer:2048
    })
    const pid = child.child.pid
    const [{stdout}] = await Promise.all([child,onWindow?.(pid)])
    // A review that never opened can also exit with status zero. Only classify
    // the user's explicit, challenge-bound return as a cancellation.
    if (receiptMatches(stdout,{pid,challenge,cancelled:true})) return {...fallback,reason:'cancelled'}
    if (!receiptMatches(stdout,{pid,challenge,snapshot:before.snapshot,verse:before.verse}) ||
        JSON.stringify(await check())!==JSON.stringify(before)) return fallback
    if (await confirm()!==true || JSON.stringify(await check())!==JSON.stringify(before)) return fallback
    // One review session only. No autorun or persisted launch preference.
    return {launch:'reviewed',...before}
  } catch {
    return fallback
  }
}
module.exports = {review}
