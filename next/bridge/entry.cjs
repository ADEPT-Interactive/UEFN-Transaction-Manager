// Retained 4.x compatibility host. Native UTM has no dependency on this module.
// All authority comes from the already authenticated project and the host's embedded release pin.
const fs=require('node:fs'),path=require('node:path')
const {createHash}=require('node:crypto')
const {choose}=require('./host.cjs')
const {resolveSource,targetName}=require('./resume.cjs')
const {capture}=require('./export.cjs')
const {verifyPayload}=require('./payload.cjs')
const digest=b=>createHash('sha256').update(b).digest('hex')
const sessions=new WeakSet()
function directory(parent,name){
  if(!path.isAbsolute(parent)||!fs.lstatSync(parent).isDirectory())throw Error('Unsafe parent')
  const dir=path.join(parent,name)
  if(!fs.existsSync(dir))fs.mkdirSync(dir,{mode:0o700})
  if(!fs.lstatSync(dir).isDirectory()||fs.realpathSync.native(dir)!==dir)throw Error('Invalid private directory')
  return dir
}
function recoveries(userData,project,release,source,prefs){
  const main=directory(userData,'utm5-recovery')
  const key=digest(JSON.stringify([project,release,digest(fs.readFileSync(project)),source,digest(fs.readFileSync(source)),digest(prefs)]))
  const family=directory(main,key.slice(0,32))
  const generation=fs.readdirSync(family).filter(k=>/^[0-9]{5}$/.test(k)).sort().at(-1)
  return {family,generation,root:path.join(family,generation||'00001')}
}
function nextGeneration({family,generation}){
  const next=Number(generation||0)+1
  if(next>99999)throw Error('Recovery limit')
  return path.join(family,String(next).padStart(5,'0'))
}
async function loaded(wc,origin,content,stillCurrent){
  const pause=()=>new Promise(r=>setTimeout(r,260))
  const until=Date.now()+30000
  let prev
  while(Date.now()<until&&stillCurrent()){
    if(new URL(wc.getURL()).origin!==origin)throw Error('Project changed')
    if(await wc.executeJavaScript('document.documentElement.dataset.utmCatalogReady==="loaded"')){
      const prefs=await capture(wc,origin,content)
      if(prefs===prev && stillCurrent())return prefs
      prev=prefs
    }
    await pause()
  }
  return null
}
// 4.6.1 creates a fresh loopback origin on each start. A saved filename
// is not guaranteed to be available in that origin's localStorage. Offer
// only generated siblings from this already-verified project's Content.
const settingsFor=name=>JSON.stringify({config:{targetVerseFileName:name}})
function isGenerated(project,content,name){
  let fd
  try{
    const file=resolveSource(project,content,settingsFor(name))
    fd=fs.openSync(file,'r')
    const b=Buffer.alloc(1024),len=fs.readSync(fd,b,0,b.length,0)
    const prefix=b.toString('utf8',0,len).replace(/^\uFEFF/,'').replaceAll('\r\n','\n')
    return prefix.startsWith('# '+name+'\n# Generated and managed by ADEPT Interactive UEFN Transaction Manager.')&&
      prefix.includes('\n# UEFN_ENTITLEMENT_MANAGER_DATA_BEGIN\n')
  }catch{return false}
  finally{if(fd!==undefined)fs.closeSync(fd)}
}
async function chooseTarget({target,project,content,dialog}){
  const def='managed_transactions.verse'
  const fallback={filename:null,review:true}
  try{
    // Validate the directory before listing. Do not follow shortcuts or junctions.
    resolveSource(project,content,settingsFor(def),true)
    const names=fs.readdirSync(content,{withFileTypes:true}).filter(f=>f.isFile()&&f.name.toLowerCase().endsWith('.verse')&&f.name!==def)
    const matches=[]
    for(const f of names){
      if(isGenerated(project,content,f.name))matches.push(f.name)
      if(matches.length===2)break
    }
    if(!matches.length)return fallback
    const multi=matches.length>1
    const label=multi?'Choose a file…':matches[0]
    const buttons=['Continue in 4.x',label]
    if(isGenerated(project,content,def))buttons.push(def)
    const {response}=await dialog.showMessageBox(target,{type:'question',title:'UEFN Transaction Manager',
      message:'Which catalog should UTM review?',detail:path.basename(project)+'\n\nThis project uses a custom Verse filename. Choose a generated file for this session. Nothing will be written to the project.',
      buttons,cancelId:0,defaultId:0,noLink:true})
    if(!response)return {filename:null,review:false}
    let filename=buttons[response]
    if(multi&&response===1){
      const pick=await dialog.showOpenDialog(target,{defaultPath:content,properties:['openFile'],filters:[{name:'Managed Verse',extensions:['verse']}]})
      if(pick.canceled||pick.filePaths.length!==1)return {filename:null,review:false}
      const file=pick.filePaths[0]
      if(path.dirname(file)!==content)return {filename:null,review:false}
      filename=path.basename(file)
    }
    if(!isGenerated(project,content,filename))throw Error('The selected catalog changed')
    return {filename,review:true}
  }catch{return {filename:null,review:false}}
}
function dashboardURL(url,choice){
  if(!choice.filename)return url
  const u=new URL(url),h=new URLSearchParams(u.hash.slice(1))
  if(u.protocol!=='http:'||u.hostname!=='127.0.0.1'||!h.has('verseFile'))throw Error('Unexpected dashboard address')
  h.set('verseFile',targetName(settingsFor(choice.filename)))
  u.hash=h.toString()
  return u.href
}
async function offer({target,descriptor,content,origin,legacy,lane,pin,userData,stillCurrent,stopBridge,finish,dialog,expectedTarget}){
  if(sessions.has(target))return
  sessions.add(target)
  let released=false
  const wc=target.webContents
  const prompt=async(message,buttons,detail='')=>{
    if(target.isDestroyed())throw Error('No window')
    target.setEnabled(true)
    const choice=await dialog.showMessageBox(target,{type:'question',title:'UEFN Transaction Manager',message,detail,
      buttons,cancelId:0,defaultId:0,noLink:true})
    if(choice.response>0&&!released)target.setEnabled(false)
    return choice.response
  }
  try{
    const folder=path.join(path.dirname(legacy),'native')
    const manifest=fs.readFileSync(path.join(folder,'native.json'))
    if(digest(manifest)!==pin)throw Error('Package pin failed')
    const config=JSON.parse(manifest)
    if(config.lane!==lane||config.format!=='utm.native.2'||config.arch!=='x86_64')throw Error('Wrong channel')
    verifyPayload(folder,config)
    const project=fs.realpathSync.native(descriptor)
    if(!stillCurrent()||!project.toLowerCase().endsWith('.uefnproject')||!fs.lstatSync(project).isFile())return
    // The legacy dashboard remains fully usable for new projects and unsaved drafts.
    const prefs=await loaded(wc,origin,content,stillCurrent)
    if(!prefs||!stillCurrent())return
    if(expectedTarget&&targetName(prefs)!==expectedTarget){
      await prompt('The selected catalog did not open',['Continue in 4.x'],'Review the target Verse filename in Settings. UTM kept the current project in 4.x.')
      return
    }
    const source=resolveSource(project,content,prefs,true)
    if(!source)return
    const dir=fs.realpathSync.native(userData)
    const group=recoveries(dir,project,pin,source,prefs)
    const info=message=>{
      if(message==='A previous transfer did not finish')return path.basename(project)+'  /  '+path.basename(source)+'\n\nUTM could not confirm the last launch. Close any other UTM window for this project before editing. UTM kept the recovery files. Revoke approval to start a fresh review next time.'
      if(message.startsWith('Review'))return path.basename(project)+'  /  '+path.basename(source)+'\n\nKeep your 4.x project and settings. UTM 5 opens a read-only backup. Check the catalog and open Verse studio to compare generated code, then return here.'
      return path.basename(project)+'  /  '+path.basename(source)+'\n\nUTM 4.x will close when UTM 5 acknowledges the project. This approval is limited to the reviewed build, files and settings. Keep choosing 4.x at startup or revoke access here.'
    }
    const args={wc,origin,project,content,root:group.root,legacy,packageDir:folder,lane,pin,userData:dir,detached:true,
      ask:async(message,buttons,choice)=>{
        if(!stillCurrent()||await capture(wc,origin,content)!==prefs)return 0
        const setting=v=>v==null?'unspecified':v?'on':'off'
        if(choice)return prompt(message,buttons,path.basename(project)+'  /  '+path.basename(source)+
          '\n\nThe All Offers button binding differs. The 4.x dashboard shows '+setting(choice.displayed)+
          ' and the saved file has it '+setting(choice.saved)+'. Only the saved setting reproduces the whole file exactly.'+
          '\n\nReview a read-only copy using the saved setting. UTM keeps the original 4.x settings and project files.')
        return prompt(message,buttons,info(message))
      },
      beforeLaunch:async()=>{
        if(!stillCurrent()||await capture(wc,origin,content)!==prefs)throw Error('Draft changed')
        // Stop only the bridge session this legacy instance owns. It cannot edit a
        // project after transferring ownership to the native process.
        await stopBridge()
        released=true
        target.hide()
      }}
    let result=await choose(args)
    if(result.reason==='unapproved'){
      const retry=await prompt('Keep using 4.x or start a fresh review?',['Stay in 4.x','New review'],
        'No active approval is available. Existing recovery files will remain untouched.')
      if(retry===1)result=await choose({...args,root:nextGeneration(group)})
    }
    if(result.launch==='native')return
    if(result.reason==='revoked'){
      await prompt('Approval revoked',['Continue in 4.x'],'UTM kept the original files and recovery copy.')
    }else if(released||result.reason==='review_failed'||result.reason==='verification_failed'){
      await prompt('UTM 5 could not verify this transfer',[released?'Close':'Continue in 4.x'],
        'UTM kept the recovery files. Check the project, settings and generated Verse before retrying. '+(released?'Check for another open UTM window before reopening 4.x.':'If this continues, revoke approval on the next launch and review a new copy.'))
    }
  } catch {
    if(!target.isDestroyed())await prompt('The transfer was stopped',['Close'],'No automatic switch was made. Keep the original files and reopen UTM if needed.').catch(()=>{})
  } finally {
    sessions.delete(target)
    if(released&&!target.isDestroyed())await finish()
    else if(!target.isDestroyed())target.setEnabled(true)
  }
}
module.exports={offer,recoveries,nextGeneration,loaded,chooseTarget,dashboardURL}

