// Called only after checking the external manifest pin. The manifest supplies
// digests, never paths. A loadable DLL is executable code and must match too.
const fs=require('node:fs'),path=require('node:path')
const {createHash}=require('node:crypto')
function verifyPayload(folder,manifest,staged=false){
  const loader='WebView2Loader.dll'
  const files=['utm.exe','utm-desktop.exe']
  if(manifest.loader==='dynamic')files.push(loader)
  else if(manifest.loader!=='linked'||fs.existsSync(path.join(folder,loader)))throw Error('Unexpected loader')
  if(!fs.lstatSync(folder).isDirectory()||Object.keys(manifest.files).length!==files.length)throw Error('Invalid payload')
  const allowed=new Set([...files,...(staged?['manifest.json','staged.json']:['native.json'])])
  const actual=fs.readdirSync(folder)
  if(actual.length!==allowed.size||actual.some(name=>!allowed.has(name)))throw Error('Unexpected payload content')
  for(const name of actual){
    const s=fs.lstatSync(path.join(folder,name))
    if(!s.isFile()||s.nlink!==1)throw Error('Invalid payload link')
  }
  for(const name of files){
    const file=path.join(folder,name)
    const declared=manifest.files[name]
    const attrs=fs.lstatSync(file)
    if(!attrs.isFile()||attrs.size===0||attrs.size>64*1024*1024||attrs.size!==declared?.size)throw Error('Invalid payload member')
    if(createHash('sha256').update(fs.readFileSync(file)).digest('hex')!==declared.sha256)throw Error('Unexpected payload digest')
  }
}
// Match one complete receipt from the pinned native process. Native output is
// a compact, single JSON record. Never treat a quiet exit as a user choice.
function receiptMatches(stdout,expected){
  if(typeof stdout!=='string'||Buffer.byteLength(stdout)>2048||!Number.isSafeInteger(expected.pid)||
     expected.pid<1||!/^[a-f0-9]{64}$/.test(expected.challenge))return false
  try{
    const text=stdout.trim()
    const actual=JSON.parse(text)
    // A second record, ambiguous duplicate key, or mixed action is invalid.
    return actual!==null&&typeof actual==='object'&&!Array.isArray(actual)&&JSON.stringify(actual)===text&&
      Object.keys(actual).length===Object.keys(expected).length&&
      Object.entries(expected).every(([k,v])=>Object.hasOwn(actual,k)&&actual[k]===v)
  }catch{return false}
}
// A detached Studio can outlive the retained host. Consume exactly one line.
// A complete receipt can span multiple pipe reads, including between CR and LF.
function readReady(child,timeout=45000){
  return new Promise((resolve,reject)=>{
    let buffer=''
    const fail=()=>reject(Error('Missing native readiness acknowledgment'))
    const timer=setTimeout(fail,timeout)
    timer.unref()
    child.once('exit',fail)
    child.once('error',fail)
    const pipe=child.stdout
    pipe.once('error',fail)
    pipe.once('end',fail)
    pipe.once('close',fail)
    pipe.setEncoding('utf8')
    pipe.on('data',chunk=>{
      buffer+=chunk
      if(Buffer.byteLength(buffer)>2048)return fail()
      if(buffer.includes('\n')){
        if(!/^[^\r\n]+\r?\n$/.test(buffer))return fail()
        resolve({stdout:buffer})
      }
    })
    pipe.once('close',()=>clearTimeout(timer))
  }).finally(()=>child.stdout.destroy())
}
module.exports={verifyPayload,receiptMatches,readReady}
