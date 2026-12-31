// Only for a functioning legacy host. No new renderer privilege.
const fs=require('node:fs')
function namespace(content){
  const normalized=content.trim().replace(/\\/g,'/').replace(/\/+/g,'/').replace(/\/$/,'').toLowerCase()
  let hash=2166136261
  for(const c of normalized)hash=Math.imul(hash^c.charCodeAt(0),16777619)
  return 'uefn_entitlement_project_'+(hash>>>0).toString(16).padStart(8,'0')
}
const names=['config','entitlements','bundles','storefrontMembership','offerDisplayGroups','retiredVerseKeys','dismissedWarnings']
function check(wc,origin){
  const u=new URL(wc.getURL())
  if(u.protocol!=='http:'||u.hostname!=='127.0.0.1'||u.origin!==origin)throw Error('Unexpected dashboard origin')
}
async function capture(wc,origin,content){
  check(wc,origin)
  const keys=names.map(n=>namespace(content)+':'+n)
  const result=await wc.executeJavaScript('({root:sessionStorage.getItem("uem_content_root"),values:'+JSON.stringify(keys)+'.map(k=>localStorage.getItem(k))})')
  check(wc,origin)
  if(!result.root||fs.realpathSync.native(content)!==fs.realpathSync.native(result.root))throw Error('Project changed')
  const data={}
  for(const [i,name] of names.entries())if(result.values[i]!==null)data[name]=JSON.parse(result.values[i])
  if(!data.config||!Array.isArray(data.entitlements)||!Array.isArray(data.bundles)||!data.storefrontMembership)throw Error('Incomplete project draft')
  const raw=JSON.stringify(data)
  if(Buffer.byteLength(raw)>16*1024*1024)throw Error('Draft too large')
  return raw
}
async function exportDraft(wc,origin,content,destination){
  const raw=await capture(wc,origin,content)
  if(raw!==await capture(wc,origin,content))throw Error('Draft changed during export')
  const fd=fs.openSync(destination,'wx',0o600)
  try{fs.writeFileSync(fd,raw);fs.fsyncSync(fd)}finally{fs.closeSync(fd)}
  if(fs.readFileSync(destination,'utf8')!==raw)throw Error('Backup verification failed')
}
module.exports={namespace,exportDraft,capture}
