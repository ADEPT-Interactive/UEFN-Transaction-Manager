// Test-only dependency. Use the @modelcontextprotocol/sdk version locked by v4.6.1.
import {createRequire} from 'node:module'
import {resolve} from 'node:path'
import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {readFileSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
const require=createRequire(resolve(process.argv[2],'package.json'))
const {Client}=require('@modelcontextprotocol/sdk/client/index.js')
const {StreamableHTTPClientTransport}=require('@modelcontextprotocol/sdk/client/streamableHttp.js')
const config={mcpServers:{'utm-mcp':{type:'http',url:process.argv[3]}}}
const server=config.mcpServers['utm-mcp']
async function connect(url=server.url){
 const c=new Client({name:'utm-offline-acceptance',version:'1.0'})
 await c.connect(new StreamableHTTPClientTransport(new URL(url)))
 return c
}
const scoped=server.url.includes('/mcp/project/')
if(process.env.UTM_STUDIO_UIA==='1')assert(scoped)
const legacyUrl=new URL('/mcp',server.url).href
if(scoped){
  for(const path of [server.url+'0',server.url+'?project=other',server.url.slice(0,-1)+(server.url.endsWith('0')?'1':'0')]){
    const rejection=await fetch(path,{method:'POST',body:'{}',headers:{'Content-Type':'application/json'}})
    assert.equal(rejection.status,404)
  }
}
// First client deliberately uses the exact stable 4.x path and JSON config.
// The second client connects through the project-pinned URL copied from the UI.
const a=await connect(legacyUrl), b=await connect()
async function call(client,name,args={},fail=false){
 const response=await client.callTool({name,arguments:args})
 assert.equal(!!response.isError,fail,name+" "+(response.structuredContent?.error?.code??""))
 return response.structuredContent
}
async function firstCatalog(){
 const operation='catalog-edit'
 const ctx=await call(a,'get_project_context')
 const {projectRoot,projectFile,assetMount,contentRoot,projectName}=ctx
 const requestedProject={projectRoot,projectFile,assetMount,contentRoot,projectName}
 const {preflightToken}=await call(a,'preflight_operation',{operation,requestedProject})
 const {activityId}=await call(a,'begin_activity',{operation,mode:'mutating',preflightToken})
 let snap=await call(b,'get_catalog_snapshot')
 assert.equal(snap.entitlements.length,0)
 const mutate=async(name,args={})=>{
    const result=await call(a,name,{expectedRevision:snap.revision,activityId,preflightToken,...args})
    snap=await call(b,'get_catalog_snapshot')
    assert.equal(result.revision,snap.revision)
    return snap
 }
 const data={name:'Shore pass',description:'Open the lighthouse.',shortDescription:'Day pass',priceVBucks:300,iconTexture:'Icons.Pass'}
 if(process.argv[6]==='absent'){
   const denied=await call(a,'create_entitlement',{expectedRevision:snap.revision,activityId,preflightToken,data},true)
   assert.match(denied.error.code,/EDITOR_CONNECTION_REQUIRED/)
   assert.equal((await call(b,'get_catalog_snapshot')).revision,snap.revision)
   await call(a,'end_activity',{activityId,status:'cancelled'})
   return
 }
 await mutate('create_entitlement',{data})
 const entitlementId=snap.entitlements[0].id
 await mutate('create_alternate_offer',{entitlementId,data:{...data,name:'Early bird',priceVBucks:200}})
 const alternateOfferId=snap.alternateOffers[0].id
 await mutate('update_alternate_offer',{entitlementId,alternateOfferId,data:{priceVBucks:150}})
 assert.equal(snap.alternateOffers[0].priceVBucks,150)
 await mutate('create_bundle',{data:{...data,name:'Explorer kit',items:[{entitlementId,quantity:1}]}})
 const bundleId=snap.bundles[0].id
 await mutate('update_bundle',{bundleId,data:{name:'Coastal explorer'}})
 await mutate('create_storefront',{data:{name:'Harbor',entries:[{bundleId}],generateTriggerBinding:true}})
 const storefrontId=snap.storefronts[0].id
 await mutate('update_storefront',{storefrontId,data:{name:'The harbor'}})
 await mutate('set_storefront_membership',{storefrontId,entries:[{entitlementId},{bundleId}]})
 await mutate('set_storefront_membership',{entries:[{bundleId},{entitlementId}]})
 const emptyReport=await call(a,'validate_migration_parity',{entries:[]},true)
 assert.equal(emptyReport.valid,false)
 const contract=await call(a,'describe_integration_contract')
 assert.equal(contract.storefronts[0].openHelper,'OpenHarbor')
 assert.equal(contract.bundles[0].purchaseHelper,'OpenExplorerKitPurchase')
 await call(a,'delete_entitlement',{entitlementId,dryRun:true,expectedRevision:snap.revision},true)
 await mutate('delete_storefront',{storefrontId})
 await mutate('set_storefront_membership',{entries:[{entitlementId}]})
 await mutate('delete_bundle',{bundleId})
 await mutate('delete_alternate_offer',{entitlementId,alternateOfferId})
 await mutate('create_entitlement',{data:{...data,name:'Spare'}})
 await mutate('delete_entitlement',{entitlementId:snap.entitlements[1].id})
 assert(snap.retiredVerseKeys.includes('spare'))
 const ops=[{type:'update_entitlement',entitlementId,data:{priceVBucks:750}}]
 await mutate('apply_catalog_patch',{operations:ops,dryRun:false})
 assert.equal((await call(a,'validate_catalog')).valid,true)
 execFileSync('pwsh',['-NoProfile','-File',fileURLToPath(new URL(process.env.UTM_STUDIO_UIA==='1'?'../studio/approve.ps1':'./approve.ps1',import.meta.url)),process.argv[4],process.argv[5],snap.revision],{timeout:8000})
 await mutate('save_catalog')
 assert.equal(snap.dirty,false)
 assert.equal(snap.savedRevision,snap.revision)
 await call(a,'end_activity',{activityId,status:'success'})
 console.log(JSON.stringify({revision:snap.revision,price:snap.entitlements[0].priceVBucks,name:snap.entitlements[0].name}))
}
async function migration(){
 const operation='catalog-only-migration'
 const {projectRoot,projectFile,assetMount,contentRoot,projectName}=await call(a,'get_project_context')
 const requestedProject={projectRoot,projectFile,assetMount,contentRoot,projectName}
 const request=JSON.parse(readFileSync(new URL('adoption-req.json',import.meta.url)))
 const start=await call(b,'get_catalog_snapshot')
 const {preflightToken}=await call(a,'preflight_operation',{operation,requestedProject,mode:'catalog-only',approval:{approved:true,confirmation:'Synthetic isolated acceptance of partial scope.'}})
 const {activityId}=await call(a,'begin_activity',{mode:'mutating',operation,preflightToken})
 const ctx={expectedRevision:start.revision,activityId,preflightToken}
 const control=(action,revision=start.revision)=>execFileSync('pwsh',['-NoProfile','-File',fileURLToPath(new URL('../studio/approve.ps1',import.meta.url)),process.argv[4],process.argv[5],revision,action],{timeout:14500})
 const preview=async()=>call(a,'apply_catalog_patch',{...ctx,...request,dryRun:true})
 const commit={...ctx,...request,dryRun:false}
 const reject=async()=>assert.equal((await call(a,'apply_catalog_patch',commit,true)).error.code,'MIGRATION_REVIEW_REQUIRED')
 await reject()
 const plain=await call(b,'apply_catalog_patch',{expectedRevision:start.revision,...request})
 assert.equal(plain.desktopReviewRequested,false)
 assert.equal(plain.identityEvidence.length,10)
 assert.equal(plain.identityEvidence[0].effective.verseKey,'power_pass')
 assert.equal((await preview()).desktopReviewRequested,true)
 await reject()
 control('decline')
 await reject()
 assert.equal((await preview()).desktopReviewRequested,true)
 assert.equal((await call(b,'get_catalog_snapshot')).revision,start.revision)
 control('adopt')
 await call(a,'heartbeat_activity',{activityId})
 const altered=structuredClone(commit)
 altered.migration.parity[0].relationships.proposed='Changed after consent'
 assert.equal((await call(a,'apply_catalog_patch',altered,true)).error.code,'MIGRATION_REVIEW_REQUIRED')
 await call(b,'apply_catalog_patch',commit,true)
 const result=await call(a,'apply_catalog_patch',commit)
 assert.equal(result.identityEvidence.length,10)
 const snap=await call(b,'get_catalog_snapshot')
 assert.equal(snap.revision,result.revision)
 assert.equal(snap.dirty,true)
 assert.equal(snap.config.entitlementsModuleName,'Entitlements')
 assert.equal(snap.entitlements[0].verseKey,'power_pass')
 assert.equal(snap.retiredVerseKeys.length,6)
 await call(a,'apply_catalog_patch',commit,true)
 const save={...ctx,expectedRevision:snap.revision}
 await call(a,'save_catalog',save,true)
 control('save',snap.revision)
 const saved=await call(a,'save_catalog',save)
 assert.equal(saved.snapshot.dirty,false)
 assert.equal(saved.revision,saved.snapshot.savedRevision)
 await call(a,'end_activity',{activityId,status:'success'})
 console.log(JSON.stringify({revision:saved.revision,price:snap.entitlements[0].priceVBucks,name:'Premium Power Pass',identities:10,retired:6}))
}
try{
 if(process.argv[6]==='migration'){await migration()}else if(['first','absent'].includes(process.argv[6])){await firstCatalog()}else{
 assert.deepEqual((await a.listTools()).tools.map(t=>t.name).sort(),['describe_operation_contract', 'preflight_operation', 'begin_activity', 'heartbeat_activity', 'update_activity_phase', 'end_activity', 'get_activity_status', 'get_project_context', 'get_catalog_snapshot', 'validate_catalog', 'validate_migration_parity', 'describe_integration_contract', 'create_entitlement', 'update_entitlement', 'delete_entitlement', 'create_alternate_offer', 'update_alternate_offer', 'delete_alternate_offer', 'create_bundle', 'update_bundle', 'delete_bundle', 'create_storefront', 'update_storefront', 'delete_storefront', 'set_storefront_membership', 'apply_catalog_patch', 'adopt_icon', 'save_catalog', 'utm_lab', 'utm_changes', 'utm_diagnostics', 'utm_templates'].sort())
 const manifests=(await call(a,'describe_operation_contract')).operations
 assert.equal(manifests.length,9)
 assert.deepEqual(manifests.find(m=>m.operation==='catalog-edit').mutationDomains,['catalog','save'])
 const operation='catalog-edit'
 await call(a,'preflight_operation',{operation},true)
 const ctx=await call(a,'get_project_context')
 const {projectRoot,projectFile,assetMount,contentRoot,projectName}=ctx
 const requestedProject={projectRoot,projectFile,assetMount,contentRoot,projectName}
 const emptyReport=await call(a,'validate_migration_parity',{entries:[]},true)
 assert.equal(emptyReport.valid,false)
 const contract=await call(a,'describe_integration_contract')
 assert.equal(contract.entitlements[0].primaryPurchaseHelper.name,'OpenVipPassPurchase')
 if(process.argv[6]==='custom'){
   assert.equal(ctx.targetManagedVerseFile,'Crew_Store.verse')
   assert.equal(contract.managedVerseFile,'Crew_Store.verse')
   assert.equal(contract.entitlements[0].publicIdentity.modules.targetFile,'Crew_Store.verse')
 }
 assert.equal(contract.entitlements[1].callbackEvents.consumed,'SubscribeBoxConsumedEvent')
 const snapshot=await call(a,'get_catalog_snapshot')
 assert.equal(snapshot.revision,ctx.catalog.revision)
 const diagnostics=await call(a,'utm_diagnostics')
 assert.equal(diagnostics.editorProbed,false)
 assert(!JSON.stringify(diagnostics).includes(ctx.projectName))
 await call(b,'utm_diagnostics',{project:'other'},true)
 const starters=await call(a,'utm_templates',{})
 assert.equal(starters.templates.length,5)
 for(const priceVBucks of ['250',0,125,250.5,5050])await call(a,'utm_templates',{template:'access',name:'Upper Lodge',priceVBucks},true)
 const proposal=await call(a,'utm_templates',{template:'access',name:'Upper Lodge',priceVBucks:250})
 assert.equal(proposal.agentOperation.data.priceVBucks,250)
 assert.equal(proposal.agentOperation.data.flags.paidArea,true)
 assert.equal(proposal.revision,starters.revision)
 await call(a,'utm_templates',{template:'random',name:'A prize'},true)
 assert.equal((await call(a,'utm_templates',{})).revision,starters.revision)
 const economy=await call(a,'utm_lab',{action:'audit'})
 assert.equal(economy.revision,snapshot.revision)
 assert.equal(economy.comparisons[0].difference,900)
 const matrix=await call(a,'utm_lab',{action:'matrix',scenario:{country:'CA',age:22}})
 assert.equal(matrix.failed,0)
 assert.equal(matrix.passed,36)
 const cells=matrix.cases.filter(c=>c.passed&&['cancel','capacity','success'].includes(c.case)).map(c=>({offerId:c.offerId,case:c.case}))
 const grouped=await call(a,'utm_lab',{action:'record_matrix',scenario:{country:'CA',age:22},cases:cells})
 assert.equal(grouped.recorded,12)
 assert.equal(grouped.revision,snapshot.revision)
 assert.equal(grouped.projectWrites,false)
 assert.equal(grouped.realTransactions,false)
 const replayedMatrix=await call(a,'utm_lab',{action:'check',suite:grouped.suite})
 assert.equal(replayedMatrix.matched,12)
 assert.equal(replayedMatrix.projectWrites,false)
 assert.equal(replayedMatrix.realTransactions,false)
 assert.equal(replayedMatrix.revision,snapshot.revision)
 await call(a,'utm_lab',{action:'record_matrix',cases:[cells[0],cells[0]]},true)
 const simulated=await call(a,'utm_lab',{action:'simulate',scenario:{offerId:'kit',outcome:'duplicate'}})
 assert.equal(simulated.granted,3)
 assert.equal(simulated.realTransactions,false)
 await call(a,'utm_lab',{action:'simulate',scenario:{offerId:'kit',player:'external'}},true)
 assert.equal((await call(a,'get_catalog_snapshot')).revision,snapshot.revision)
 const discovery=await call(a,'begin_activity',{operation,mode:'read-only'})
 await call(a,'preflight_operation',{operation,requestedProject:{...requestedProject,assetMount:'/Wrong'}},true)
 for(const manifest of manifests.filter(m=>m.requiresExternalProject)){
   const denied=await call(a,'preflight_operation',{operation:manifest.operation,requestedProject},true)
   assert.equal(denied.safeToMutate,false)
   assert.equal(denied.preflightToken,undefined)
   assert(denied.blockers.some(b=>b.code==='EDITOR_CHECK_REQUIRED'))
   assert(denied.blockers.some(b=>b.code==='UNREAL_MCP_UNAVAILABLE'))
 }
 const partial=await call(a,'preflight_operation',{operation:'catalog-only-migration',requestedProject},true)
 assert.equal(partial.error.code,'CATALOG_ONLY_APPROVAL_REQUIRED')
 const read=await call(a,'preflight_operation',{operation:'inspect-only',requestedProject})
 assert.equal(read.ready,true)
 assert.equal(read.safeToMutate,false)
 assert.equal(read.preflightToken,undefined)
 const pre=await call(a,'preflight_operation',{operation,requestedProject})
 assert.equal(pre.project.matches,true)
 assert.equal(Date.parse(pre.lease.expiresAt)-Date.parse(pre.lease.issuedAt),120000)
 assert.equal(pre.safeToMutate,true)
 const {preflightToken}=pre
 assert(preflightToken)
 await call(a,'end_activity',{activityId:discovery.activityId,status:'success'})
 const begin={operation,mode:'mutating',preflightToken}
 await call(b,'get_project_context')
 await call(b,'begin_activity',begin,true)
 await call(a,'begin_activity',{...begin,operation:'native-icon-adoption'},true)
 const {activityId}=await call(a,'begin_activity',begin)
 await call(a,'heartbeat_activity',{activityId})
 const icon={target:{kind:'primary',id:snapshot.entitlements[0].id},sourceAssetPath:'/Other/Icon.Icon',expectedRevision:snapshot.revision,activityId,preflightToken}
 await call(b,'adopt_icon',icon,true)
 const rejected=await call(a,'adopt_icon',icon,true)
 assert.equal(rejected.error.code,'OPERATION_PREFLIGHT_SCOPE')
 assert.equal((await call(b,'get_catalog_snapshot')).revision,snapshot.revision)
 const patch={expectedRevision:snapshot.revision,operations:[{type:"update_entitlement",entitlementId:snapshot.entitlements[0].id,data:{name:"Preview only"}}]}
 const preview=await call(a,'apply_catalog_patch',patch)
 assert.equal(preview.dryRun,true)
 assert.equal((await call(b,'get_catalog_snapshot')).revision,snapshot.revision)
 await call(a,'apply_catalog_patch',{...patch,migration:{mode:"existing-project"}},true)
 await call(a,'apply_catalog_patch',{...patch,dryRun:false},true)
 const change={activityId,preflightToken,expectedRevision:snapshot.revision,entitlementId:snapshot.entitlements[0].id,data:{name:(process.argv[4]?'Northern lights':'Aurora expedition')}}
 await call(b,'update_entitlement',change,true)
 await call(a,'update_entitlement',{...change,dryRun:true},true)
 await call(a,'update_entitlement',{...change,expectedRevision:1},true)
 assert.equal((await call(b,'get_catalog_snapshot')).revision,snapshot.revision)
 await call(a,'update_activity_phase',{activityId,phase:'Editing offers'})
 assert.equal((await call(b,'get_activity_status')).current.phase,'Editing offers')
 const absent=await call(a,'update_entitlement',{...change,data:{iconTexture:'Icons.Absent'}},true)
 assert.match(absent.error.code,/MISSING_TEXTURE_PACKAGE/)
 assert.equal((await call(b,'get_catalog_snapshot')).revision,snapshot.revision)
 if(process.env.UTM_STUDIO_UIA==='1'){
    const control=action=>execFileSync('pwsh',['-NoProfile','-File',fileURLToPath(new URL('../studio/approve.ps1',import.meta.url)),process.argv[4],process.argv[5],snapshot.revision,action],{timeout:10000})
    control('pending')
    const denied=await call(a,'update_entitlement',change,true)
    assert.equal(denied.error.code,'HUMAN_EDIT_PENDING')
    assert.equal((await call(b,'get_catalog_snapshot')).revision,snapshot.revision)
    control('reset')
 }
 const changed=await call(a,'update_entitlement',change)
 assert.notEqual(changed.revision,snapshot.revision)
 await call(a,'update_entitlement',{...change,data:{name:'Stale'}},true)
 const second=await call(a,'update_entitlement',{...change,expectedRevision:changed.revision,data:{priceVBucks:650}})
 let after=await call(b,'get_catalog_snapshot')
 assert.equal(after.revision,second.revision)
 const review=await call(a,'utm_changes',{includeVerse:true})
 assert.equal(review.revision,second.revision)
 assert.equal(review.modified,1)
 assert.deepEqual(review.changes[0].changes.map(f=>f.field),['name','priceVBucks'])
 assert.equal(review.timeline.at(-1).actor,'agent')
 assert(review.verse.added>0&&review.verse.removed>0)
 assert.equal(after.dirty,true)
 assert.equal(after.entitlements[0].name,(process.argv[4]?'Northern lights':'Aurora expedition'))
 if(process.argv[4]){
    const save={activityId,preflightToken,expectedRevision:after.revision}
    await call(a,'save_catalog',save,true)
    execFileSync('pwsh',['-NoProfile','-File',fileURLToPath(new URL(process.env.UTM_STUDIO_UIA==='1'?'../studio/approve.ps1':'./approve.ps1',import.meta.url)),process.argv[4],process.argv[5],after.revision],{timeout:8000})
    const saved=await call(a,'save_catalog',save)
    assert.equal(saved.success,true)
    after=await call(b,'get_catalog_snapshot')
    assert.equal(saved.snapshot.revision,after.revision)
    assert.equal(after.revision,after.savedRevision)
    assert.equal(after.dirty,false)
    await call(a,'save_catalog',{...save,expectedRevision:after.revision},true)
 }
 await call(a,'end_activity',{activityId,status:'success'})
 await call(a,'update_entitlement',{...change,expectedRevision:second.revision},true)
 console.log(JSON.stringify({revision:after.revision,price:after.entitlements[0].priceVBucks,name:after.entitlements[0].name,
     matrix:{recorded:grouped.recorded,replayed:replayedMatrix.matched,revision:replayedMatrix.revision,
             duplicateRefused:true,projectWrites:replayedMatrix.projectWrites,realTransactions:replayedMatrix.realTransactions}}))
}}finally{await a.close();await b.close()}


