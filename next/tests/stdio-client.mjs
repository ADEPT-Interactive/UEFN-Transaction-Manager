// Test-only. Runs the uninstrumented CLI over the SDK pinned by v4.6.1.
// No existing project, agent settings, editor, shell or network endpoint.
import assert from 'node:assert/strict'
import {createRequire} from 'node:module'
import {readFileSync, existsSync, writeFileSync, mkdtempSync, unlinkSync, rmdirSync} from 'node:fs'
import {resolve, join} from 'node:path'
import {tmpdir} from 'node:os'

const [sdkDir, cli] = process.argv.slice(2)
const sdk = resolve(sdkDir)
const require = createRequire(join(sdk,'package.json'))
const version = JSON.parse(readFileSync(join(sdk,'node_modules/@modelcontextprotocol/sdk/package.json'))).version
assert.equal(version,'1.32.1')
const {Client}=require('@modelcontextprotocol/sdk/client/index.js')
const {StdioClientTransport}=require('@modelcontextprotocol/sdk/client/stdio.js')
const root=mkdtempSync(join(tmpdir(),'utm-stdio-'))
const env=Object.fromEntries(['HOME','APPDATA','LOCALAPPDATA','TEMP','TMP','USERPROFILE','UEM_AGENT_HOME'].map(k=>[k,root]))
env.UEM_TEST_NO_GLOBAL_UEFN_PROBE='1'
const file=join(root,'Test project.json')
const output=join(root,'Price review.json')
const bytes=readFileSync(new URL('catalog.json',import.meta.url))
writeFileSync(file,bytes,{flag:'wx'})

async function exercise(canExport) {
    const args=['mcp',file,...(canExport?['--export',output]:[])]
    const app=new StdioClientTransport({command:resolve(cli),args,cwd:root,env})
    const client=new Client({name:'utm-stdio-acceptance',version:'1.0'})
    try {
        await client.connect(app)
        assert.equal(client.getServerVersion()?.name,'utm-offline')
        const {tools}=await client.listTools()
        const names=new Set(tools.map(t=>t.name))
        assert.equal(tools.length,names.size)
        assert.equal(names.has('utm_export_proposal'),canExport)
        for(const name of ['utm_context','utm_templates','utm_generate','utm_patch_preview','utm_lab','utm_diagnostics'])assert(names.has(name))
        async function call(name,params,fail=false) {
            const reply=await client.callTool({name,...(params===undefined?{}:{arguments:params})})
            assert.equal(Boolean(reply.isError),fail,name)
            assert.deepEqual(reply.structuredContent,JSON.parse(reply.content[0].text))
            return reply.structuredContent
        }
        const ctx=await call('utm_context')
        assert(!ctx.connected && !ctx.projectWrites)
        assert.equal(ctx.draftExport,canExport)
        assert.equal((await call('utm_templates')).templates.length,5)
        const preview=await call('utm_templates',{template:'access',name:'Summit lounge',priceVBucks:250})
        assert(preview.dryRun && preview.agentOperation.data.priceVBucks===250)
        assert.equal((await call('utm_generate')).compiled,false)
        const events=await call('utm_lab',{action:'simulate',scenario:{offerId:'pass',outcome:'cancel'}})
        assert.equal(events.realTransactions,false)
        const player={country:'CA',age:22}
        const matrix=await call('utm_lab',{action:'matrix',scenario:player})
        const cells=matrix.cases.filter(c=>c.passed&&['cancel','capacity','success'].includes(c.case)).map(c=>({offerId:c.offerId,case:c.case}))
        const grouped=await call('utm_lab',{action:'record_matrix',scenario:player,cases:cells})
        assert.equal(grouped.recorded,12)
        assert.equal(grouped.projectWrites,false)
        assert.equal(grouped.realTransactions,false)
        const replayedMatrix=await call('utm_lab',{action:'check',suite:grouped.suite})
        assert.equal(replayedMatrix.matched,12)
        assert.equal(replayedMatrix.projectWrites,false)
        assert.equal(replayedMatrix.realTransactions,false)
        await call('utm_lab',{action:'record_matrix',scenario:player,cases:[cells[0],cells[0]]},true)
        const checkArgs={action:'record',scenario:{offerId:'pass',outcome:'cancel',delivery:'direct'}}
        const saved=await call('utm_lab',checkArgs)
        assert.equal(saved.suite.format,'utm.lab.checks.1')
        assert.equal(saved.suite.checks[0].expected.simulatedVBucks,0)
        const suite=saved.suite
        const report=await call('utm_lab',{action:'check',suite})
        assert(report.ok && report.matched===1 && !report.projectWrites && !report.realTransactions)
        suite.checks[0].expected.price=700
        const drift=await call('utm_lab',{action:'check',suite})
        assert(!drift.ok && drift.changed===1)
        assert.deepEqual(drift.checks[0].differences,[{field:'price',expected:700,actual:500}])
        suite.checks[0].scenario.offerId='retired'
        const retired=await call('utm_lab',{action:'check',suite})
        assert(!retired.ok && retired.unavailable===1 && retired.changed===0)
        await call('utm_lab',{action:'check',suite,path:file},true)
        await call('utm_lab',{action:'check',suite,scenario:{}},true)
        await call('utm_lab',{action:'record',scenario:{...checkArgs.scenario,path:file}},true)
        assert(!existsSync(output))
        const operations=[{op:'update',group:'entitlements',id:'pass',value:{priceVBucks:650}}]
        const predicted=await call('utm_lab',{action:'check',suite:(await call('utm_lab',checkArgs)).suite,operations})
        assert(predicted.dryRun && predicted.changed===1 && predicted.projection.newlyAffected===1)
        const [shift]=predicted.projection.transitions
        assert.equal(shift.kind,'introduced')
        assert.equal(shift.index,0)
        assert.equal(shift.from,'matched')
        assert.equal(shift.to,'changed')
        assert(shift.fields.includes('price') && shift.values.some(v=>v.field==='price'))
        assert.deepEqual(predicted.checks[0].differences,[{field:'price',expected:500,actual:650}])
        assert(!existsSync(output))
        const proposal=async()=>(await call('utm_patch_preview',{operations})).proposal
        const draft=await proposal()
        assert(!existsSync(output))
        if(canExport) {
            assert(Number.isSafeInteger(draft))
            const latest=await proposal()
            await call('utm_export_proposal',{proposal:draft},true)
            assert(!existsSync(output))
            assert((await call('utm_export_proposal',{proposal:latest})).saved)
            await call('utm_export_proposal',{proposal:latest},true)
            assert.equal(JSON.parse(readFileSync(output)).entitlements.find(o=>o.id==='pass').priceVBucks,650)
        } else assert.equal(draft,undefined)
        assert.deepEqual(readFileSync(file),bytes)
        console.log('PASS SDK',version,'stdio',names.size,'tools',canExport?'reviewed file, supersession and replay guards':'read-only', 'saved checks matched, changed and unavailable, unchanged source, matrix cases replayed',replayedMatrix.matched,'duplicate refused')
    } finally {await client.close()}
}

try {
    await exercise(false)
    await exercise(true)
} finally {
    for(const f of [output,file]) if(existsSync(f)) unlinkSync(f)
    rmdirSync(root)
}
