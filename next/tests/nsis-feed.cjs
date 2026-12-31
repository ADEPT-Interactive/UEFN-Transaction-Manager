// Run from next with the exact offline tool lock used by the archived host. No installation.
// node tests/nsis-feed.cjs <assembly.json> <tagged npm ci folder>
const assert=require('node:assert/strict'),fs=require('node:fs'),http=require('node:http'),os=require('node:os'),path=require('node:path')
const {createHash}=require('node:crypto')
const {execFileSync}=require('node:child_process')
const [artifact,kit]=process.argv.slice(2)
const read=p=>fs.readFileSync(p,'utf8')
const dir=path.dirname(path.resolve(artifact)), meta=JSON.parse(read(artifact))
const pkg=path.join(dir,meta.name), yml=read(path.join(dir,'latest.yml'))
const pin=f=>createHash('sha256').update(fs.readFileSync(f)).digest('hex')
assert.equal(meta.lane,'windows-installed')
assert(meta.testOnly&&!meta.publicUpdateEnabled&&dir.startsWith(path.resolve('target')+path.sep))
assert.equal(pin(pkg),meta.sha256)
assert.equal(meta.hostBase,'6f5d504dcd8bba5c438b82d014b314b11f49ae01')
const compare=execFileSync('git',['show',meta.hostBase+':package-lock.json'],{encoding:'utf8',maxBuffer:4e6})
assert.equal(compare.replaceAll('\r\n','\n'),read(path.join(kit,'package-lock.json')).replaceAll('\r\n','\n'))
const legacy=require('node:module').createRequire(path.resolve(kit,'package.json'))
const {NsisUpdater}=legacy('electron-updater/out/NsisUpdater')
const {ElectronHttpExecutor}=legacy('electron-updater/out/electronHttpExecutor')
assert.equal(legacy('electron-updater/package.json').version,'6.8.9')
const temp=fs.mkdtempSync(path.join(os.tmpdir(),'utm-nsis-local-'))
const priorTag='add0f1f7de4f288897981c9fcfd709113f3adeb1'
const prior=JSON.parse(execFileSync('git',['show',priorTag+':package-lock.json'],{encoding:'utf8',maxBuffer:4e6}))
assert.deepEqual(prior.packages['node_modules/electron-updater'],JSON.parse(compare).packages['node_modules/electron-updater'])
const cases=['mismatch','missing','unsigned-with-publisher','ok','skip-from-4.6.0','no-downgrade']
let mode,hits=[],served=''
const server=http.createServer((req,res)=>{
  const name=req.url.split('?')[0]
  hits.push(name)
  if(name==='/latest.yml')res.end(served)
  else if(name==='/'+meta.name&&mode!=='missing'){
    res.setHeader('content-length',meta.bytes)
    fs.createReadStream(pkg).pipe(res)
  } else res.writeHead(404).end()
})
async function run(){
  await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve))
  const url='http://127.0.0.1:'+server.address().port+'/'
  class LocalRequests extends ElectronHttpExecutor{
    createRequest(options,callback){
      assert.equal(options.hostname,'127.0.0.1')
      assert.equal(Number(options.port),server.address().port)
      assert.equal(options.protocol,'http:')
      return http.request(options,callback)
    }
  }
  for(mode of cases){
    hits=[]
    const base=path.join(temp,mode)
    fs.mkdirSync(base)
    const app={name:'UEFN Transaction Manager',version:mode==='no-downgrade'?'5.0.1':mode==='skip-from-4.6.0'?'4.6.0':'4.6.1',
      isPackaged:true,userDataPath:base,baseCachePath:base,appUpdateConfigPath:path.join(base,'app-update.yml'),
      whenReady:async()=>{},onQuit(){throw Error('Unexpected quit listener')},quit(){throw Error('Unexpected app quit')}}
    const config='provider: generic\nurl: '+url+'\nupdaterCacheDirName: uefn-entitlement-manager-updater\n'
    fs.writeFileSync(app.appUpdateConfigPath,config+(mode==='unsigned-with-publisher'?'publisherName: UTM Disposable Test Publisher\n':''))
    served=mode==='mismatch'?yml.replaceAll(meta.sha512,Buffer.alloc(64,3).toString('base64')):yml
    const updater=new NsisUpdater(null,app)
    Object.assign(updater,{httpExecutor:new LocalRequests(),autoDownload:false,autoInstallOnAppQuit:false,
      autoRunAppAfterInstall:true,allowPrerelease:false,allowDowngrade:false,logger:null})
    const ready=[]
    updater.on('update-downloaded',r=>ready.push(r.downloadedFile))
    const info=await updater.checkForUpdates()
    assert.equal(info.updateInfo.version,meta.distributionVersion)
    assert.deepEqual(hits,['/latest.yml'])
    if(mode==='no-downgrade'){assert.equal(info.isUpdateAvailable,false);console.log(mode,'prevented');continue}
    assert(info.isUpdateAvailable&&!info.downloadPromise)
    if(mode==='ok'||mode==='skip-from-4.6.0'){
      const [down]=await updater.downloadUpdate()
      assert.deepEqual(ready,[down])
      assert.equal(pin(down),meta.sha256)
      assert(down.startsWith(base+path.sep)&&hits.includes('/'+meta.name))
      console.log('Verified private NSIS delivery for app version',app.version,'using 4.6.1 lock and shared electron-updater 6.8.9 on Node HTTP',meta.bytes,meta.sha256)
    }else{
      await assert.rejects(updater.downloadUpdate(),e=>{
        console.log(mode,'returned',e.code||e.message.slice(0,74))
        return mode==='mismatch'?/checksum|sha512/i.test(String(e)):mode==='missing'?/404/.test(String(e)):e.code==='ERR_UPDATER_INVALID_SIGNATURE'
      })
      assert(!ready.length)
      assert(!fs.readdirSync(base,{recursive:true}).some(x=>x.endsWith(meta.name)))
    }
  }
}
run().finally(()=>{server.close();fs.rmSync(temp,{recursive:true,force:true})}).catch(e=>{console.error(e);process.exitCode=1})
