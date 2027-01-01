// Main process only. Never accept a trust directory or package pin from the renderer.
// Windows DPAPI protects against copying or editing a ticket, not a hostile process
// with the same Windows identity. The signed host still supplies the release pin.
const fs=require('node:fs'),path=require('node:path')
const {createHash,randomBytes}=require('node:crypto')
const {execFile}=require('node:child_process')
const digest=b=>createHash('sha256').update(b).digest('hex')
const real=p=>fs.realpathSync.native(p)
function read(p){
  const s=fs.lstatSync(p)
  if(!s.isFile()||s.size>16384)throw Error('Invalid authorization file')
  return fs.readFileSync(p)
}
function binding(cfg){
  const {project,lane,pin,legacy,root}=cfg
  if(!['windows-installed','windows-portable'].includes(lane)||!/^[a-f0-9]{64}$/.test(pin))throw Error('Invalid package')
  return {format:'utm.authorization.1',project:real(project),lane,pin,legacy:real(legacy),root:real(root)}
}
function location(dir,cfg){
  if(!path.isAbsolute(dir)||!fs.lstatSync(dir).isDirectory()||real(dir)!==path.resolve(dir))throw Error('Unsafe trust directory')
  const id=digest(JSON.stringify(binding(cfg)))
  return path.join(dir,id+'.dpapi')
}
function protect(data,unseal){
  if(process.platform!=='win32')throw Error('Windows protection required')
  const shell=path.join(process.env.SystemRoot,'System32','WindowsPowerShell','v1.0','powershell.exe')
  const action=unseal?'Unprotect':'Protect'
  const script="$ErrorActionPreference='Stop';Add-Type -AssemblyName System.Security;$b=[Convert]::FromBase64String([Console]::In.ReadToEnd());$out=[Security.Cryptography.ProtectedData]::"+action+"($b,[Text.Encoding]::UTF8.GetBytes('UTM route v1'),[Security.Cryptography.DataProtectionScope]::CurrentUser);[Console]::Write([Convert]::ToBase64String($out))"
  return new Promise((resolve,reject)=>{
    const child=execFile(shell,['-NoProfile','-NonInteractive','-Command',script],{windowsHide:true,timeout:12000,maxBuffer:32768},(e,out)=>{
      if(e||!out)return reject(Error('Windows could not protect or reopen authorization'))
      resolve(Buffer.from(out,'base64'))
    })
    child.stdin.on('error',reject)
    child.stdin.end(data.toString('base64'))
  })
}
function journal(cfg){return path.join(cfg.root,'journal','rollback.json')}
function exclusive(p,b){
  const fd=fs.openSync(p,'wx',0o600)
  try{fs.writeFileSync(fd,b);fs.fsyncSync(fd)}finally{fs.closeSync(fd)}
}
async function reopen(dir,cfg){
  try{
    const file=location(dir,cfg)
    if(fs.existsSync(file+'.revoked')||fs.existsSync(journal(cfg)))return null
    const sealed=read(file)
    const ticket=JSON.parse((await protect(sealed,true)).toString())
    if(JSON.stringify(ticket.binding)!==JSON.stringify(binding(cfg)))return null
    const receipt=read(path.join(cfg.root,'accepted.json'))
    if(ticket.receiptPin!==digest(receipt)||fs.existsSync(file+'.revoked')||fs.existsSync(journal(cfg)))return null
    return ticket.receiptPin
  }catch{return null}
}
async function persist(dir,cfg,receiptPin){
  const file=location(dir,cfg)
  const receipt=read(path.join(cfg.root,'accepted.json'))
  if(!receiptPin||receiptPin!==digest(receipt)||fs.existsSync(file+'.revoked')||fs.existsSync(journal(cfg)))throw Error('Invalid or revoked approval')
  if(fs.existsSync(file)){
    if(await reopen(dir,cfg)===receiptPin)return
    throw Error('Refusing to replace authorization')
  }
  const sealed=await protect(Buffer.from(JSON.stringify({binding:binding(cfg),receiptPin})),false)
  const tmp=file+'.'+randomBytes(16).toString('hex')
  exclusive(tmp,sealed)
  try{fs.linkSync(tmp,file)}finally{fs.unlinkSync(tmp)}
  if(await reopen(dir,cfg)!==receiptPin)throw Error('Authorization failed verification')
}
function revoke(dir,cfg){
  const marker=location(dir,cfg)+'.revoked'
  if(!fs.existsSync(marker))exclusive(marker,Buffer.from('legacy'))
}
async function launch(dir,cfg){
  const receiptPin=await reopen(dir,cfg)
  if(!receiptPin)return {launch:'legacy',reason:'verification_failed'}
  return require('./resume.cjs').resume({...cfg,receiptPin,unchanged:async()=>await cfg.unchanged() && await reopen(dir,cfg)===receiptPin})
}
module.exports={persist,reopen,revoke,launch}
