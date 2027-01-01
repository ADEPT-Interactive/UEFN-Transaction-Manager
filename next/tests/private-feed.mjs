import {createServer} from 'node:http'
import {createReadStream,createWriteStream,readFileSync} from 'node:fs'
import {pipeline} from 'node:stream/promises'
import assert from 'node:assert/strict'
import * as u from './verify.mts'
import {compareSemver,shouldOfferUpdate} from './update.mts'
const meta=readFileSync('portable-latest.json')
const name=JSON.parse(meta).filename
const server=createServer((req,res)=>{
  if(req.url==='/portable-latest.json')res.end(meta)
  else if(req.url==='/'+name)createReadStream(name).pipe(res)
  else res.writeHead(404).end()
})
await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve))
try {
 const base='http://127.0.0.1:'+server.address().port+'/'
 const manifest=u.parsePortableUpdateManifest(await(await fetch(base+'portable-latest.json')).json())
 assert.equal(compareSemver(manifest.version,process.argv[2]),1)
 const url=u.portableUpdateUrl(base,manifest)
 assert.equal(url,base+name)
 if(process.argv.includes('--require-stable'))assert(shouldOfferUpdate(process.argv[2],{version:manifest.version}))
 const archivePath=process.argv[2]+'.zip'
 await pipeline((await fetch(url)).body,createWriteStream(archivePath,{flags:'wx'}))
 const extractTo='stage-'+process.argv[2]
 const result=await u.verifyPortableDownload({archivePath,extractTo,manifest})
 assert.deepEqual(result.inspection.files.slice().sort(),result.inspection.marker.managedFiles.slice().sort())
 console.log(process.argv[2],'verified private transition archive',manifest.size,'bytes and',result.inspection.files.length,'files')
} finally {server.close()}
