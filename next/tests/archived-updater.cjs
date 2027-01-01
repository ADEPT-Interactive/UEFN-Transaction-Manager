// Executed instead of window/IPC registration, only inside a disposable copy of
// an authenticated archive. The archived UpdateManager, distribution detector,
// Electron session, downloader and signature policy all remain in the bundle.
module.exports=async function probe(UpdateManager,distribution,root){
  const {app,session}=require('electron')
  const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path')
  const {createHash}=require('node:crypto')
  const cfg=JSON.parse(fs.readFileSync(path.join(__dirname,'test.json'),'utf8'))
  const home=fs.realpathSync.native(process.env.LOCALAPPDATA)
  const save=x=>fs.writeFileSync(path.join(home,'observed.json'),JSON.stringify(x),{flag:'wx'})
  const inside=p=>{
    const name=path.relative(home,fs.realpathSync.native(p))
    assert(!path.isAbsolute(name)&&!name.startsWith('..'))
    return name
  }
  const trace=[],reasons=[],refused=[]
  let step='isolation'
  const start=Date.now()
  let last=''
  // The bootstrap omits the real window and has no repaint timer of its own.
  // Sample only coarse progress and never collect URLs or request headers.
  const progress=value=>{
    if(value!==last){
      fs.appendFileSync(path.join(home,'progress.txt'),(Date.now()-start)+' '+value+'\n')
      last=value
    }
  }
  try {
    assert(fs.existsSync(path.join(home,'DISPOSABLE-UTM-TEST')))
    assert.equal(process.env.USERPROFILE,home)
    assert.equal(process.env.APPDATA,home)
    assert(app.isPackaged)
    assert.equal(app.getVersion(),cfg.from)
    assert.equal(distribution,cfg.lane)
    assert.match(cfg.url,/^http:\/\/127\.0\.0\.1:\d+\/$/)
    await app.whenReady()
    inside(app.getPath('userData'))
    inside(app.getPath('temp'))
    for(const s of [session.defaultSession,session.fromPartition('electron-updater',{cache:false})]){
      s.webRequest.onBeforeRequest((request,continueRequest)=>{
        const cancel=!request.url.startsWith(cfg.url)
        if(cancel)refused.push('denied')
        continueRequest({cancel})
      })
    }
    step='initialize'
    const manager=new UpdateManager(app.getVersion(),app.isPackaged,process.platform,distribution,root,process.execPath,
      state=>{if(trace.at(-1)!==state.status)trace.push(state.status)},line=>{
        // Retain only known reason codes. No path, arbitrary server text, or user data.
        for(const [pattern,reason] of [[/checksum mismatch/i,'digest'],[/SHA-?256|hash does not match/i,'portable digest'],[/not signed|signature|publisher/i,'publisher']]){
          if(pattern.test(line)&&!reasons.includes(reason))reasons.push(reason)
        }
      })
    manager.initialize()
    let downloaded
    if(manager.isPortable()){
      if(cfg.from==='4.3.2'){
        // This archive inlines the manifest and feed lookup in each method.
        assert.equal(typeof manager.feedRoot,'undefined')
        assert.equal(process.env.UEM_PORTABLE_UPDATE_MANIFEST_URL,undefined)
        assert.equal(process.env.UEM_UPDATE_TEST_URL,undefined)
      }else{
        assert.equal(manager.feedRoot(),cfg.url)
      }
    }else{
      assert.equal(manager.updater.autoDownload,false)
      assert.equal(manager.updater.autoInstallOnAppQuit,false)
      assert.equal(manager.updater.allowPrerelease,false)
      assert.equal(manager.updater.allowDowngrade,false)
      assert.equal(manager.updater.app.baseCachePath,home)
      manager.updater.once('update-downloaded',e=>{downloaded=e.downloadedFile})
      manager.updater.on('error',e=>{
        if(['ERR_CHECKSUM_MISMATCH','ERR_UPDATER_INVALID_SIGNATURE'].includes(e.code))reasons.push(e.code)
      })
    }
    setInterval(()=>{
      const current=manager.getState()
      progress(current.status+' '+Math.floor((current.progress||0)/10)*10)
    },100)
    step='available'
    const offered=await manager.check(false)
    assert.equal(offered.status,'available')
    assert.equal(offered.availableVersion,cfg.to)
    assert.equal(manager.getState().distributionMode,distribution)
    assert.equal(downloaded,undefined)
    step='download'
    // Keep the archive's real uncaughtException and unhandledRejection
    // handlers. This monitor neither catches nor resolves exceptions.
    if(cfg.case==='interrupt'){
      const marker=path.join(home,'response-closed')
      let mismatch=false
      process.on('uncaughtExceptionMonitor',error=>{
        mismatch=error?.message==='net::ERR_CONTENT_LENGTH_MISMATCH' && fs.existsSync(marker)
      })
      app.on('will-quit',()=>{
        if(!mismatch || downloaded || refused.length || trace.includes('downloaded'))return
        const state=manager.getState()
        save({...cfg,url:undefined,states:trace,reasons,status:state.status,progress:state.progress,
             deliberateFault:true,atQuit:true,fatalShutdown:'net::ERR_CONTENT_LENGTH_MISMATCH'})
      })
    }
    const answer=await manager.download()
    const status=manager.getState()
    assert.equal(status.currentVersion,cfg.from)
    assert.equal(status.availableVersion,cfg.to)
    assert.deepEqual(refused,[])
    const evidence={...cfg,url:undefined,electron:process.versions.electron,chrome:process.versions.chrome,
      node:process.versions.node,states:trace,reasons,status:status.status}
    if(cfg.case==='interrupt'){
      assert(fs.existsSync(path.join(home,'response-closed')))
      assert.equal(status.status,'error')
      assert.equal(answer.success,false)
      assert.equal(downloaded,undefined)
      if(manager.isPortable())assert.equal(manager.portableReady,null)
      evidence.deliberateFault=true
      evidence.atQuit=false
    }else if(cfg.case==='ok'){
      step='verify downloaded file'
      assert.equal(answer.success,true)
      assert.equal(status.status,'downloaded')
      assert.equal(status.progress,100)
      if(manager.isPortable()){
        const ready=manager.portableReady
        inside(ready.inspection.root)
        inside(ready.inspection.executablePath)
        assert.equal(ready.inspection.marker.schemaVersion,1)
        assert.equal(ready.inspection.marker.version,cfg.to)
        evidence.files=ready.inspection.files.length
        downloaded=ready.archivePath
      }
      inside(downloaded)
      evidence.bytes=fs.statSync(downloaded).size
      const hash=createHash('sha256')
      for await(const part of fs.createReadStream(downloaded))hash.update(part)
      evidence.digest=hash.digest('hex')
      assert.equal(evidence.digest,cfg.sha256)
      manager.dismiss()
      assert.equal(manager.getState().dismissed,true)
    }else{
      step='verify refusal'
      assert.equal(answer.success,false)
      assert.equal(status.status,'error')
      assert.equal(downloaded,undefined)
      assert(!trace.includes('downloaded'))
      if(manager.isPortable())assert.equal(manager.portableReady,null)
      else assert(reasons.includes(cfg.case==='publisher'?'ERR_UPDATER_INVALID_SIGNATURE':'ERR_CHECKSUM_MISMATCH'))
    }
    save(evidence)
    app.exit(0)
  }catch(err){
    save({step,states:trace,reasons,denied:refused.length,code:err.code,at:String(err.stack).split('\n').filter(l=>l.includes('archived-updater.cjs:')).map(l=>l.split('archived-updater.cjs:')[1]).slice(0,2)})
    app.exit(2)
  }
}
