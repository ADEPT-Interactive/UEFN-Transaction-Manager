// Synthetic protocol boundaries only. Real approval and cancellation are exercised separately.
const assert=require('node:assert/strict')
const {receiptMatches}=require('../bridge/payload.cjs')
const id={pid:12345,challenge:'a'.repeat(64)}
const accepted=[{...id,cancelled:true},{...id,snapshot:'b'.repeat(64),verse:'c'.repeat(64)},{...id,loaded:true}]
let refusals=0
for(const expected of accepted){
  const ok=JSON.stringify(expected)
  assert(receiptMatches(ok+'\r\n',expected))
  assert(receiptMatches(JSON.stringify(Object.fromEntries(Object.entries(expected).reverse())),expected))
  for(const out of [
    '', ' ', '\n', 'null', '{}','[{}]','false',ok.slice(1),ok+'\n'+ok,ok+' '.repeat(2048),
    JSON.stringify({...expected,unexpected:false}),
    JSON.stringify({...expected,pid:12346}),JSON.stringify({...expected,pid:'12345'}),
    JSON.stringify({...expected,challenge:'d'.repeat(64)}),
    JSON.stringify({...expected,challenge:undefined}),
    JSON.stringify({...expected,cancelled:true,loaded:true}),
    ok.replace('"pid":12345','"pid":3,"pid":12345'),
    ...accepted.filter(x=>x!==expected).map(x=>JSON.stringify(x))
  ]){
    assert.equal(receiptMatches(out,expected),false)
    refusals++
  }
}
for (const key of ['snapshot','verse']){
  assert.equal(receiptMatches(JSON.stringify({...accepted[1],[key]:'e'.repeat(64)}),accepted[1]),false)
  refusals++
}
console.log('PASS three distinct reply types, both key orders and',refusals,'malformed, foreign, changed or mixed receipts')

const {EventEmitter}=require('node:events')
const {PassThrough}=require('node:stream')
const {readReady}=require('../bridge/payload.cjs')
function stub(){
  return Object.assign(new EventEmitter(),{stdout:new PassThrough()})
}
async function pipeCases(){
  const expected=accepted[2]
  const line=JSON.stringify(expected)
  for(const chunks of [[line+'\n'],[line.slice(0,2),line.slice(2),'\r','\n'],[...line,'\n']]){
    const child=stub(),reply=readReady(child)
    chunks.forEach(chunk=>child.stdout.write(chunk))
    assert(receiptMatches((await reply).stdout,expected))
    assert(child.stdout.destroyed)
  }
  for(const send of [
    p=>p.stdout.end(line),p=>p.stdout.destroy(),p=>p.emit('exit',0),
    p=>p.stdout.write('x'.repeat(2049)),p=>p.stdout.write(line+'\n'+line+'\n'),
    p=>p.stdout.write('\n'+line+'\n'),p=>p.stdout.destroy(Error('pipe')),
    p=>p.emit('error',Error('spawn'))
  ]){
    const child=stub(),reply=readReady(child)
    send(child)
    await assert.rejects(reply,/Missing native/)
    assert(child.stdout.destroyed)
  }
  const child=stub(),reply=readReady(child,10)
  const keepTestRunning=setTimeout(()=>{},200)
  try{await assert.rejects(reply,/Missing native/)}finally{clearTimeout(keepTestRunning)}
  assert(child.stdout.destroyed)
  console.log('PASS whole, fragmented and split CRLF readiness. Exit, truncation, duplicate lines, overflow, pipe failure and timeout refused.')
}
pipeCases().catch(error=>{console.error(error);process.exitCode=1})
