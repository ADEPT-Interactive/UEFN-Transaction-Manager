// The edit shown in the campaign is an integration test against the real local desktop.
// Invoke only from studio/capture.ps1 with its unique synthetic project and bundled sample.
import { createRequire } from 'node:module'
import { join, resolve, basename } from 'node:path'
import { readFileSync, existsSync, mkdirSync, writeFileSync } from 'node:fs'
import assert from 'node:assert/strict'

const [sdk, address, project] = process.argv.slice(2)
assert.match(address, /^http:\/\/127\.0\.0\.1:\d{1,5}\/mcp\/project\/[0-9a-f]{24}$/)
assert.match(basename(project), /^ux-[0-9a-f]{32}$/)
assert(existsSync(join(project, 'DISPOSABLE-UTM-TEST')))
const file = resolve(project, 'SummitIsles', 'SummitIsles.uefnproject')
const source = resolve(project, 'SummitIsles', 'Content', 'managed_transactions.verse')
const original = readFileSync(source)
const require = createRequire(resolve(sdk, 'package.json'))
assert.equal(JSON.parse(readFileSync(resolve(sdk, 'node_modules/@modelcontextprotocol/sdk/package.json'))).version, '1.32.1')
const { Client } = require('@modelcontextprotocol/sdk/client/index.js')
const { StreamableHTTPClientTransport } = require('@modelcontextprotocol/sdk/client/streamableHttp.js')
const old = new Client({name:'utm-legacy-acceptance', version:'4.6.1'})
const scoped = new Client({name:'utm-review', version:'5.0.0'})
const config = {mcpServers:{'utm-mcp':{type:'http',url:new URL('/mcp',address).href}}}
const call = async (client, name, args={}, expectedError=false) => {
  const result=await client.callTool({name,arguments:args})
  assert.equal(Boolean(result.isError),expectedError,name+' '+(result.structuredContent?.error?.code || ''))
  return result.structuredContent
}
try {
  await old.connect(new StreamableHTTPClientTransport(new URL(config.mcpServers['utm-mcp'].url)))
  await scoped.connect(new StreamableHTTPClientTransport(new URL(address)))
  const operation='catalog-edit'
  assert((await call(old,'describe_operation_contract')).operations)
  const {projectRoot,projectFile,assetMount,contentRoot,projectName}=await call(old,'get_project_context')
  assert.equal(resolve(projectFile).toLowerCase(),file.toLowerCase())
  assert.equal((await call(scoped,'get_project_context')).projectFile,projectFile)
  const requestedProject={projectRoot,projectFile,assetMount,contentRoot,projectName}
  const snapshot=await call(scoped,'get_catalog_snapshot')
  const item=snapshot.entitlements[0]
  assert.equal(item.name,'Expedition Pass')
  assert.equal(item.priceVBucks,750)
  const {preflightToken}=await call(old,'preflight_operation',{operation,requestedProject})
  const {activityId}=await call(old,'begin_activity',{operation,mode:'mutating',preflightToken})
  const mutation={entitlementId:item.id,expectedRevision:snapshot.revision,preflightToken,activityId,data:{priceVBucks:700}}
  await call(scoped,'update_entitlement',mutation,true)
  const absent=await call(old,'update_entitlement',mutation,true)
  assert.match(absent.error.code,/MISSING_TEXTURE_PACKAGE/)
  assert.equal((await call(scoped,'get_catalog_snapshot')).revision,snapshot.revision)
  // The offline guard is for local file presence only. These are inert paths, never UEFN assets.
  const directory=resolve(project,'SummitIsles','Content','EntitlementIcons')
  mkdirSync(directory)
  for (const id of ['expedition_pass','prism_shards','trail_crate','summit_badge','lift_ticket','north_compass','lantern','base_camp']) {
    writeFileSync(join(directory,id+'.uasset'),'Local presence fixture only. No Unreal data.',{flag:'wx'})
  }
  const updated=await call(old,'update_entitlement',mutation)
  assert.notEqual(updated.revision,snapshot.revision)
  const stale=await call(old,'update_entitlement',{...mutation,data:{priceVBucks:850}},true)
  const after=await call(scoped,'get_catalog_snapshot')
  const review=await call(scoped,'utm_changes',{includeVerse:true})
  assert.equal(after.entitlements[0].priceVBucks,700)
  assert.equal(after.entitlements[0].verseKey,item.verseKey)
  assert.equal(after.revision,review.revision)
  assert.equal(after.revision,updated.revision)
  assert.equal(review.timeline.at(-1).actor,'agent')
  assert.deepEqual(review.changes[0].changes.map(f=>f.field),['priceVBucks'])
  assert.equal(review.verse.added,1)
  assert.equal(review.verse.removed,1)
  const refused=await call(old,'save_catalog',{expectedRevision:after.revision,activityId,preflightToken},true)
  await call(old,'end_activity',{activityId,status:'success'})
  assert(original.equals(readFileSync(source)))
  // No endpoint, token, project path, or session identifier in the receipt.
  console.log(JSON.stringify({revision:after.revision,stale:stale.error.code,save:refused.error.code,price:700,actor:'agent',unchanged:true,missingPackageRefused:true}))
} finally {
  await Promise.allSettled([old.close(),scoped.close()])
}
