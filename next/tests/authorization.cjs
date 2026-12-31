const {strict:assert}=require('node:assert')
const fs=require('node:fs'),path=require('node:path'),os=require('node:os')
const {execFileSync}=require('node:child_process')
const vault=require('../bridge/authorization.cjs')
// entry.cjs passes a canonical user-data root. A Windows runner's TEMP
// can be a short name or use a different case from the on-disk directory.
const root=process.argv[2]||fs.mkdtempSync(path.join(fs.realpathSync.native(os.tmpdir()),'utm-ticket-'))
const trust=path.join(root,'trust'),receipt=path.join(root,'accepted.json')
const cfg={project:path.join(root,'Demo.uefnproject'),legacy:path.join(root,'legacy.exe'),root,lane:'windows-installed',pin:'a'.repeat(64)}
const bytes=Buffer.from('fixture'),pin=require('node:crypto').createHash('sha256').update(bytes).digest('hex')
async function run(){
 if(process.argv[2]){assert.equal(await vault.reopen(trust,cfg),pin);return}
 try{
  fs.mkdirSync(trust)
  for(const file of [cfg.project,cfg.legacy,receipt])fs.writeFileSync(file,bytes)
  assert.equal(fs.realpathSync.native(trust),trust)
  const alias=path.join(root,'TRUST')
  if(fs.existsSync(alias)){
    assert.equal(fs.realpathSync.native(alias),trust)
    await assert.rejects(vault.persist(alias,cfg,pin),/Unsafe trust directory/)
    assert.deepEqual(fs.readdirSync(trust),[])
  }
  assert.equal(await vault.reopen(trust,cfg),null)
  await vault.persist(trust,cfg,pin)
  await vault.persist(trust,cfg,pin)
  execFileSync(process.execPath,[__filename,root],{timeout:20000})
  assert.equal(await vault.reopen(trust,{...cfg,lane:'windows-portable'}),null)
  assert.equal(await vault.reopen(trust,{...cfg,pin:'b'.repeat(64)}),null)
  const file=path.join(trust,fs.readdirSync(trust)[0])
  const sealed=fs.readFileSync(file)
  assert(!sealed.includes(Buffer.from(pin)))
  fs.writeFileSync(file,sealed.subarray(0,30))
  assert.equal(await vault.reopen(trust,cfg),null)
  fs.writeFileSync(file,sealed)
  fs.writeFileSync(receipt,'changed')
  assert.equal(await vault.reopen(trust,cfg),null)
  fs.writeFileSync(receipt,bytes)
  vault.revoke(trust,cfg);vault.revoke(trust,cfg)
  assert.equal(await vault.reopen(trust,cfg),null)
  await assert.rejects(vault.persist(trust,cfg,pin))
  console.log('Windows DPAPI approval survived process restart. Foreign lane, package, torn ticket, receipt change and revoked approval refused.')
 }finally{fs.rmSync(root,{recursive:true,force:true})}
}
run().catch(e=>{console.error(e);process.exitCode=1})
