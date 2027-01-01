"""Read-only generator differential using the verified legacy release's fixtures.

The optional --modules argument points at existing test-only tsx in node_modules.
The source-only run needs only Python and the Rust executable. Never executes Verse.
"""
import argparse, difflib, hashlib, io, json, os, subprocess as sp, tempfile, zipfile
from pathlib import Path as P
from tagged_adoption import tag, root

REFERENCE = P(__file__).with_name("generated-cases.json")
PROBE = r"""
const {generateVerseCode}=require('./src/services/verseGenerator.ts');
const {parseVerseCode}=require('./src/services/verseParser.ts');
const {defaultProjectConfig}=require('./src/services/catalogSession.ts');
const f=require('./tests/fixtures/flashlight-tag-identity-fixture.ts');
const api=require('./tests/public-api-fixture.ts');
const {DEFAULT_PRESETS}=require('./src/constants/presets.ts');
const examples={
   complex:require('./tests/fixtures/phase21-complex-project.json'),
   showcase:require('./docs/showcase/showcase-project.json'),
   api:{entitlements:api.publicApiItems,bundles:api.publicApiBundles,displayGroups:api.publicApiDisplayGroups,config:api.publicApiConfig},
   identity:{entitlements:f.FLASHLIGHT_TAG_ENTITLEMENTS,displayGroups:f.FLASHLIGHT_TAG_STOREFRONTS,config:f.FLASHLIGHT_TAG_CONFIG},
   presets:{entitlements:DEFAULT_PRESETS.map(({presetExample,presetTitle,presetDescription,...v},index)=>({id:'preset-'+index,...v}))}
};
const rows={};
for (const [name,x] of Object.entries(examples)){
  for (const flag of [false,true]){
    const config={...defaultProjectConfig(''),...x.config,contentFolderPath:'',generateStorefrontBinding:flag};
    if(flag)config.targetVerseFileName='Mountain_Store.verse';
    const code=generateVerseCode(x.entitlements,x.bundles||[],config,x.storefrontMembership||x.displayGroups||[],x.retiredVerseKeys||[]);
    const check=parseVerseCode(code);
    if(!check.managed) throw Error(check.error||name);
    const packed=code.split('\n').filter(v=>v.startsWith('# UEM_DATA ')).map(v=>v.slice(11)).join('');
    const catalog=JSON.parse(Buffer.from(packed,'base64').toString());
    rows[name+(flag?'-binding':'')]={code,catalog};
  }
}
process.stdout.write(JSON.stringify(rows));
"""
def sha(b):
    return hashlib.sha256(b).hexdigest()

def capture(modules):
    paths=['src','shared','tests/fixtures','tests/public-api-fixture.ts','docs/showcase/showcase-project.json','version.json']
    git=sp.check_output(['git','archive','--format=zip',tag,*paths],cwd=root,timeout=20)
    with tempfile.TemporaryDirectory(prefix='utm-verse-fixtures-') as tmp:
        base=P(tmp)
        with zipfile.ZipFile(io.BytesIO(git)) as f:
            f.extractall(base)
        (base/'probe.cjs').write_text(PROBE,encoding='utf-8')
        env={k:v for k,v in os.environ.items() if k.upper() in ('SYSTEMROOT','PATH','WINDIR','PATHEXT','COMSPEC')}
        env.update({k:tmp for k in ('TMP','TEMP','APPDATA','LOCALAPPDATA','HOME','USERPROFILE')})
        env['NODE_PATH']=str(modules.resolve())
        pairs=json.loads(sp.check_output(['node','--require',str((modules/'tsx/dist/cjs/index.cjs').resolve()),'probe.cjs'],cwd=base,env=env,timeout=30))
    reference={'revision':tag,'inputs':{},'cases':{}}
    for name,pair in pairs.items():
        raw=pair['code'].encode()
        key=name.removesuffix('-binding')
        assert pair['catalog']==reference['inputs'].setdefault(key,pair['catalog']),name
        reference['cases'][name]={'size':len(raw),'sha256':sha(raw),'file':pair['code'].splitlines()[0][2:]}
    return reference,pairs

def main():
    ap=argparse.ArgumentParser()
    ap.add_argument("cli",type=P)
    ap.add_argument("--modules",type=P)
    ap.add_argument("--record",action="store_true")
    args=ap.parse_args()
    cli=args.cli.resolve(strict=True)
    pairs={}
    if args.modules:
        observed,pairs=capture(args.modules)
        if args.record:
            with REFERENCE.open('x',encoding='utf-8',newline='\n') as f:
                json.dump(observed,f,ensure_ascii=False,indent=2)
                f.write('\n')
        assert observed==json.loads(REFERENCE.read_bytes()),'Tagged fixture mismatch'
    source=json.loads(REFERENCE.read_bytes())
    assert source['revision']==tag and len(source['cases'])==10
    failed=[]
    with tempfile.TemporaryDirectory(prefix='utm-byte-parity-') as tmp:
        data=P(tmp)/'input.json'
        managed=P(tmp)/'actual.verse'
        for name,ref in source["cases"].items():
            catalog=source["inputs"][name.removesuffix('-binding')]
            data.write_bytes(json.dumps(catalog,ensure_ascii=False).encode())
            flag='--storefront-binding' if name.endswith('-binding') else '--no-storefront-binding'
            p=sp.run([cli,'generate',data,'--target',ref['file'],flag],capture_output=True,timeout=15)
            if p.returncode:
                failed.append(name)
                print(name,'declined',p.stderr.decode()[:220],p.stdout.decode()[:280])
                continue
            verse=json.loads(p.stdout)['verse'].encode('utf-8')
            if len(verse)!=ref['size'] or sha(verse)!=ref['sha256']:
                failed.append(name)
                print(name,len(verse),'expected',ref['size'])
                if name in pairs:
                    delta=difflib.unified_diff(pairs[name]['code'].splitlines(),verse.decode().splitlines(),n=0)
                    for j,line in enumerate(delta):
                        if j<12:print(line[:140])
                continue
            managed.write_bytes(verse)
            result=json.loads(sp.check_output([cli,'generate',managed],timeout=15))
            assert result['verse'].encode()==verse,(name,'parse and regenerate')
            print(name,len(verse),'exact bytes and round trip')
        for key,src in [('complex','tests/fixtures/phase21-complex-project.json'),('showcase','docs/showcase/showcase-project.json')]:
            ref=source['cases'][key]
            data_in=source['inputs'][key].copy()
            del data_in['generatedModuleConfiguration']
            if key=='complex':
                data_in=json.loads(json.dumps(data_in))
                fill=next(b for b in data_in['bundles'] if b['id']=='bundle-dynamic')
                del fill['items'][0]['quantityBehavior']
                del fill['dynamicOffer']
                fill['dynamicRemaining']=True
            if args.modules:
                untouched=sp.check_output(['git','show',tag+':'+src],cwd=root)
                data.write_bytes(untouched)
                assert sha(json.loads(sp.check_output([cli,'generate',data],timeout=15))['verse'].encode())==ref['sha256']
            blob=b'\xef\xbb\xbf  '+json.dumps(data_in).encode()
            data.write_bytes(blob)
            actual=json.loads(sp.check_output([cli,'generate',data],timeout=15))['verse']
            assert sha(actual.encode())==ref['sha256']
            batch=[{'id':i,'jsonrpc':'2.0','method':'tools/call','params':{'name':n,'arguments':{}}}
                   for i,n in enumerate(('utm_snapshot','utm_generate','describe_integration_contract'),1)]
            stdin=''.join(json.dumps(call)+'\n' for call in batch).encode()
            out=sp.check_output([cli,'mcp',data],input=stdin,timeout=15)
            responses=[json.loads(line)['result']['structuredContent'] for line in out.splitlines()]
            assert responses[0]==data_in and responses[1]['verse']==actual and responses[2]
            assert data.read_bytes()==blob
            print(key,'standalone generation, raw MCP snapshot, integration and source protection')
    assert not failed,failed

if __name__=='__main__':
    main()
