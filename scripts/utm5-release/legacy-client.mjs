// Exercise the unedited TypeScript files from the local tags, with a simulated
// transport and an injected Electron adapter. Never invoke a real updater or installer.
import assert from 'node:assert/strict'
import {EventEmitter} from 'node:events'
import {createHash} from 'node:crypto'
import * as fs from 'node:fs'
import {registerHooks} from 'node:module'
import os from 'node:os'
import path from 'node:path'
import {pathToFileURL} from 'node:url'

assert.equal(process.versions.node.split('.')[0], '26')
assert.equal(process.permission.has('child'),false)
assert.equal(process.permission.has('net'),false)
assert.equal(process.permission.has('addons'),false)
const root=fs.realpathSync.native(process.cwd())
assert.equal(fs.realpathSync.native(os.tmpdir()),root)
assert.match(path.basename(root),/^utm-tag-check-/)
const {versions,proposal,stable,archive}=JSON.parse(fs.readFileSync('trial.json','utf8'))
const digest=b=>createHash('sha256').update(b).digest('hex')
const expected=Buffer.from('Inert transfer. No setup or client in this test.')
const marker=path.join(root,'portable.json')
const results=[]
registerHooks({
  resolve(specifier,context,next) {
    // The class accepts a test updater explicitly. A missing injection must fail.
    if (specifier==='electron-updater')
      return {url:'data:text/javascript,export%20default%20%7B%7D',shortCircuit:true}
    if (['../src/services/update.js','./portableUpdate.js'].includes(specifier))
      return next(specifier.slice(0,-3)+'.ts',context)
    return next(specifier,context)
  }
})
for(const {version,tree} of versions) {
  assert.match(tree,/^[a-f0-9]{64}$/)
  const load=file=>import(pathToFileURL(path.join(root,tree,file)))
  const {UpdateManager}=await load('electron/updateManager.ts')
  const api=await load('electron/portableUpdate.ts')
  const {detectDistributionMode}=await load('electron/distributionMode.ts')
  const {shouldOfferUpdate}=await load('src/services/update.ts')
  const exe=path.join(root,api.portableExecutableName)
  assert.equal(api.portableExecutableName,'UEFN Transaction Manager.exe')
  assert.equal(detectDistributionMode(exe),'installed')
  for(const candidate of [{version},{version:'4.0.0'},{version:proposal+'-rc.1'},
                          {version:proposal,isDraft:true},{version:proposal,isPrerelease:true}])
    assert.equal(shouldOfferUpdate(version,candidate),false)
  const info={version:proposal,releaseName:'UTM'}
  let offers=0,attempts=0
  const actions=[]
  const installedApi=Object.assign(new EventEmitter(),{
    async checkForUpdates() {
      offers++
      this.emit('update-available',info)
      return {updateInfo:info}
    },
    async downloadUpdate(){
      if(!attempts++)throw Error('interrupted simulated transport')
      this.emit('download-progress',{percent:43})
      this.emit('update-downloaded',info)
    },
    quitAndInstall(silent,relaunch){actions.push(['install-intent',silent,relaunch])}
  })
  const states=[],diagnostics=[]
  const make=(adapter)=>new UpdateManager(version,true,'win32',detectDistributionMode(exe),root,exe,
    row=>states.push(row),message=>diagnostics.push(message),adapter)
  const client=make(installedApi)
  client.initialize()
  for(const key of ['autoDownload','autoInstallOnAppQuit','allowPrerelease','allowDowngrade'])
    assert.equal(installedApi[key],false)
  assert.equal(installedApi.autoRunAppAfterInstall,true)
  assert.equal((await client.download()).success,false)
  const first=await Promise.all([client.check(false),client.check(false)])
  assert.equal(offers,1)
  for(const row of first)assert.equal(row.availableVersion,proposal)
  assert.equal(client.getState().distributionMode,'installed')
  client.dismiss()
  assert.equal((await client.check(false)).dismissed,true)
  assert.equal((await client.check(true)).dismissed,false)
  assert.equal((await client.download()).success,false)
  assert.equal(client.getState().status,'error')
  const stop=async()=>{actions.push('stop')}
  assert.equal((await client.install(false,false,stop)).success,false)
  assert.equal((await client.check(true)).status,'available')
  assert.equal((await client.download()).success,true)
  assert.equal(client.getState().status,'downloaded')
  assert(states.some(row=>row.status==='downloading'&&row.progress===43))
  assert.equal((await client.install(false,true,stop)).success,false)
  assert.equal((await client.install(false,false,async()=>{throw Error('busy')})).success,false)
  assert.deepEqual(actions,[])
  assert.equal((await client.install(false,false,stop)).success,true)
  assert.deepEqual(actions,['stop',['install-intent',false,true]])

  const data={distribution:'portable',version,schemaVersion:1,managedFiles:['portable.json']}
  fs.writeFileSync(marker,JSON.stringify({...data,schemaVersion:2}),{flag:'wx'})
  assert.equal(detectDistributionMode(exe),'installed')
  fs.writeFileSync(marker,JSON.stringify(data))
  assert.equal(detectDistributionMode(exe),'portable')
  const body={version:proposal,filename:archive,path:archive,sha256:digest(expected),size:expected.length}
  const requests=[]
  let reply=body
  globalThis.fetch=async(url)=>{
    requests.push(String(url))
    if(String(url).endsWith('.json'))return new Response(JSON.stringify(reply))
    // Transfer exactly the right number of bytes, but the wrong contents.
    return new Response(Buffer.alloc(expected.length,0x5a))
  }
  const portable=make(Object.freeze({}))
  portable.initialize()
  assert.equal((await portable.check(false)).status,'available')
  assert.equal(portable.getState().distributionMode,'portable')
  assert.equal((await portable.download()).success,false)
  assert.equal(portable.getState().status,'error')
  assert(diagnostics.some(row=>row.includes('SHA-256 does not match')))
  assert.equal((await portable.install(false,false,stop)).success,false)
  assert.deepEqual(requests,[stable+'portable-latest.json',stable+archive])
  assert(!fs.readdirSync(root).some(name=>name.startsWith('uem-portable-update-')))
  // Allow the digest to match. The historic size check must independently
  // stop the transfer before any extraction can start.
  reply={...body,sha256:digest(Buffer.alloc(expected.length,0x5a)),size:body.size+1}
  assert.equal((await portable.check(true)).status,'available')
  assert.equal((await portable.download()).success,false)
  assert(diagnostics.some(row=>row.includes('byte size does not match')))
  assert(!fs.readdirSync(root).some(name=>name.startsWith('uem-portable-update-')))
  assert.equal((await portable.install(false,false,stop)).success,false)
  reply={...body,filename:'../wrong'}
  assert.equal((await portable.check(true)).status,'error')
  assert.equal((await portable.download()).success,false)
  reply={...body,version:proposal+'-beta.1'}
  assert.equal((await portable.check(true)).status,'up-to-date')
  reply=body
  // Synthetic, non-resolving URL. The fetch adapter records the chosen string only.
  const local='https://test.invalid/private/portable-latest.json'
  process.env.UEM_PORTABLE_UPDATE_MANIFEST_URL=local
  try {
    assert.equal((await portable.check(true)).status,'available')
    const fixed=requests.at(-1)===stable+'portable-latest.json'
    assert.equal(requests.at(-1),fixed?stable+'portable-latest.json':local)
    assert.equal(fixed,['4.6.0','4.6.1'].includes(version))
    results.push({version,installedRetry:attempts===2,unsavedRefused:true,stopFailureRefused:true,
                  relaunchRequested:true,portableHashRefused:true,portableSizeRefused:true,
                  failedDownloadCleaned:true,unsafeFilenameRefused:true,
                  packagedIgnoresOverride:fixed})
  } finally {
    delete process.env.UEM_PORTABLE_UPDATE_MANIFEST_URL
    fs.unlinkSync(marker)
  }
}
process.stdout.write(JSON.stringify({node:process.versions.node,results,network:false,installer:false}))
