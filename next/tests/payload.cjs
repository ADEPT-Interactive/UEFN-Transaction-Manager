// Refuse undeclared code, aliases and missing files before starting either native process.
const fs=require('node:fs'), path=require('node:path'), os=require('node:os')
const assert=require('node:assert/strict')
const {createHash}=require('node:crypto')
const {verifyPayload}=require('../bridge/payload.cjs')
const tmp=fs.mkdtempSync(path.join(os.tmpdir(),'utm-payload-'))
try {
 for (const staged of [false,true]) for(const loader of ['dynamic','linked']){
   const dir=path.join(tmp,loader+staged)
   fs.mkdirSync(dir)
   const manifest={loader,files:{}}
   const expected=['utm.exe','utm-desktop.exe']
   if(loader==='dynamic')expected.push('WebView2Loader.dll')
   for(const name of expected) {
     const data=Buffer.from('example '+name)
     fs.writeFileSync(path.join(dir,name),data)
     manifest.files[name]={size:data.length,sha256:createHash('sha256').update(data).digest('hex')}
   }
   for(const name of staged?['manifest.json','staged.json']:['native.json'])fs.writeFileSync(path.join(dir,name),'{}')
   const verify=()=>verifyPayload(dir,manifest,staged)
   verify()
   assert.throws(()=>verifyPayload(dir,manifest,!staged))
   const extra=path.join(dir,'extra.txt'), exe=path.join(dir,expected[0])
   fs.writeFileSync(extra,'unlisted')
   assert.throws(verify,/Unexpected payload/)
   fs.unlinkSync(extra)
   const alias=path.join(tmp,'link')
   fs.linkSync(exe,alias)
   assert.throws(verify,/Invalid payload link/)
   fs.unlinkSync(alias)
   verify()
   fs.appendFileSync(exe,'changed')
   assert.throws(verify,/Invalid payload member/)
   fs.unlinkSync(exe)
   assert.throws(verify,/Unexpected payload/)
 }
 console.log('Passed both payload layouts, loader policies, exact contents, changed bytes, missing member and hard link refusal')
} finally {
 if(path.dirname(tmp)!==os.tmpdir()||!path.basename(tmp).startsWith('utm-payload-'))throw Error('Unexpected test root')
 fs.rmSync(tmp,{recursive:true})
}
