// Boot only a disposable copy of the exact archived Windows runtime. No
// original launcher, updater, project discovery, app credentials or editor.
const {app, BrowserWindow,session}=require('electron')
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict')
const {createHash}=require('node:crypto')
const probe=require('./origin-parameters.json')
const {capture,namespace}=require('./origin-export.cjs')
const digest=s=>createHash('sha256').update(s).digest('hex')
const home=process.env.USERPROFILE
const vault=path.join(home,'data')
const view=probe.op
const record=path.join(home,'observed-'+view+'.json')
let step='startup', window
async function run(){
  assert(['seed','retained','return'].includes(view))
  assert.equal(process.env.UEM_TEST_NO_GLOBAL_UEFN_PROBE,'1')
  assert.equal(path.resolve(process.cwd()),home)
  assert.equal(fs.readFileSync(path.join(home,'ISOLATED-ORIGIN-TEST'),'utf8'),'utm.test.origin.1')
  assert.equal(process.env.APPDATA,home)
  assert.equal(process.env.LOCALAPPDATA,home)
  assert.equal(app.getVersion(),probe.version)
  assert.equal(app.isPackaged,true)
  const origin=new URL(probe.url).origin
  assert.match(origin,/^http:\/\/127\.0\.0\.1:\d+$/)
  assert.equal(origin+'/storage',probe.url)
  const alternate=new URL(probe.alternate).origin
  assert.match(alternate,/^http:\/\/127\.0\.0\.1:\d+$/)
  assert.equal(alternate+'/storage',probe.alternate)
  assert.notEqual(origin,alternate)
  await app.whenReady()
  assert.equal(path.resolve(app.getPath('userData')),vault)
  assert.equal(path.resolve(app.getPath('sessionData')),vault)
  const s=session.defaultSession
  s.setPermissionCheckHandler(()=>false)
  s.setPermissionRequestHandler((_wc,_permission,cb)=>cb(false))
  s.webRequest.onBeforeRequest((r,next)=>next({cancel:r.url!==probe.url&&r.url!==probe.alternate}))
  step='load private origin'
  window=new BrowserWindow({show:false,webPreferences:{sandbox:true,nodeIntegration:false,
    contextIsolation:true,devTools:false,backgroundThrottling:false}})
  const wc=window.webContents
  wc.setWindowOpenHandler(()=>({action:'deny'}))
  await wc.loadURL(probe.url)
  assert.equal(wc.getURL(),probe.url)
  const keys=Object.keys(probe.values)
  const content=probe.content
  assert.equal(namespace(content),probe.prefix)
  const values=keys.map(k=>JSON.stringify(probe.values[k]))
  const pairs=keys.map((k,i)=>[probe.prefix+':'+k,values[i]])
  const other=namespace(probe.other)
  assert.notEqual(other,probe.prefix)
  pairs.push([other+':dismissedWarnings',JSON.stringify(['different-project'])])
  const invoke=async(fn,...args)=>wc.executeJavaScript('('+fn.toString()+')(...'+JSON.stringify(args)+')')
  step='read prior values'
  const read=()=>invoke(list=>list.map(([k])=>localStorage.getItem(k)),pairs)
  if(view==='seed'){
    assert((await read()).every(v=>v===null))
    step='create synthetic records'
    await invoke(list=>{for(const [k,v] of list)localStorage.setItem(k,v)},pairs)
    s.flushStorageData()
  }
  step='verify retained values'
  const seen=await read()
  assert.deepEqual(seen,pairs.map(p=>p[1]))
  await invoke(root=>sessionStorage.setItem('uem_content_root',root),content)
  step='verify project boundaries'
  assert.deepEqual(JSON.parse(await capture(wc,origin,content)),probe.values)
  await assert.rejects(capture(wc,origin,probe.other),/Project changed/)
  await assert.rejects(capture(wc,origin+'/wrong',content),/Unexpected dashboard origin/)
  await invoke(root=>sessionStorage.setItem('uem_content_root',root),probe.other)
  await assert.rejects(capture(wc,origin,content),/Project changed/)
  assert.deepEqual(await read(),seen)
  step='verify isolation on a second loopback port'
  await wc.loadURL(probe.alternate)
  assert.equal(wc.getURL(),probe.alternate)
  assert((await read()).every(v=>v===null))
  await invoke(root=>sessionStorage.setItem('uem_content_root',root),content)
  await assert.rejects(capture(wc,origin,content),/Unexpected dashboard origin/)
  await assert.rejects(capture(wc,alternate,content),/Incomplete project draft/)
  await wc.loadURL(probe.url)
  assert.equal(wc.getURL(),probe.url)
  assert.deepEqual(await read(),seen)
  step='save receipt'
  fs.writeFileSync(record,JSON.stringify({version:app.getVersion(),engine:process.versions.electron,
    op:view,values:keys.length,isolated:true,separatePort:true,digest:digest(JSON.stringify(seen))}),{flag:'wx'})
  window.destroy()
  app.quit()
}
run().catch(e=>{
  if(fs.existsSync(path.join(home,'ISOLATED-ORIGIN-TEST'))){
    fs.writeFileSync(record,JSON.stringify({failed:step,code:e.code}),{flag:'wx'})
  }
  app.exit(2)
})
