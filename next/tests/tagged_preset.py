"""Exercise 4.6.1 FileService.exportPresetJson. All catalog data is synthetic.
A DOM stand-in intercepts the browser's Blob download. No network, live client,
installer, UEFN, storage export or real project is needed.
"""
import argparse,hashlib,io,json,os,subprocess,tempfile,zipfile
from pathlib import Path as P
from tagged_adoption import tag,root

def files(modules):
    source=subprocess.check_output(['git','archive','--format=zip',tag,'src','shared','version.json'],cwd=root)
    with tempfile.TemporaryDirectory(prefix='utm-preset-') as folder:
        base=P(folder)
        with zipfile.ZipFile(io.BytesIO(source)) as z:z.extractall(base)
        (base/'data.json').write_bytes((P(__file__).parent/'catalog.json').read_bytes())
        (base/'probe.cjs').write_text("""
const {FileService}=require('./src/services/fileService.ts')
const {generateVerseCode}=require('./src/services/verseGenerator.ts')
const v=require('./data.json')
let blob, clicked=false, removed=false
global.document={createElement:()=>({click:()=>{clicked=true},remove:()=>{removed=true}}),body:{appendChild:()=>{}}}
URL.createObjectURL=b=>{blob=b;return 'blob:local'}
URL.revokeObjectURL=()=>{}
FileService.exportPresetJson({...v,retiredVerseKeys:['old_pass'],config:{
 ...v.generatedModuleConfiguration,
 targetVerseFileName:'AlpineShop.verse',contentFolderPath:'C:/Temporary/DoNotExport',
 autoBackup:false,enableVerseWorkflowServer:false,generateStorefrontBinding:true
}})
if(!clicked||!removed||blob.type!=='application/json')throw Error('Did not export')
blob.text().then(raw=>{
 const p=JSON.parse(raw)
 if(p.config.contentFolderPath!=='')throw Error('Path leaked')
 const verse=generateVerseCode(p.entitlements,p.bundles,p.config,p.storefrontMembership,p.retiredVerseKeys)
 process.stdout.write(JSON.stringify({raw,verse}))
})
""",encoding='utf-8')
        env={k:v for k,v in os.environ.items() if k.upper() in ('SYSTEMROOT','PATH','WINDIR','PATHEXT','COMSPEC')}
        env.update({k:str(base) for k in ('APPDATA','LOCALAPPDATA','HOME','USERPROFILE','TEMP','TMP')})
        env['NODE_PATH']=str(modules.resolve())
        return json.loads(subprocess.check_output(['node','--require',str((modules/'tsx/dist/cjs/index.cjs').resolve()),'probe.cjs'],env=env,cwd=base,timeout=20))

def test(args):
    fixture=P(__file__).parent/'legacy-preset.json'
    expected=P(__file__).parent/'legacy-preset.fixture'
    if args.modules:
        result=files(args.modules)
        for field,path in [('raw',fixture),('verse',expected)]:
            generated=result[field].encode()
            if args.record:
                with path.open('xb') as f:f.write(generated)
            assert generated==path.read_bytes(),f'Tagged {field} changed'
        print('Reproduced tagged JSON export and storefront-bound Verse in memory.')
    sha=lambda b:hashlib.sha256(b).hexdigest()
    before=fixture.read_bytes()
    p=json.loads(before)
    assert p['schemaVersion']==4 and p['config']['enableVerseWorkflowServer'] is False
    assert not p['config']['contentFolderPath'] and p['retiredVerseKeys']==['old_pass']
    def call(*args_):return json.loads(subprocess.check_output([args.cli,*args_],timeout=12))
    managed=call('generate',fixture)['verse'].encode()
    if managed!=expected.read_bytes():
        import difflib
        delta=difflib.unified_diff(expected.read_text().splitlines(),managed.decode().splitlines(),n=1)
        print('\n'.join(list(delta)[:16]))
        raise AssertionError('Preset generation differs from 4.6.1')
    assert call('diff',fixture,expected)['changes']==[]
    assert call('generate',fixture,'--target','Other.verse','--no-storefront-binding')['verse'].startswith('# Other.verse\n')
    assert call('validate',fixture)==call('validate',expected)
    assert call('lab','audit',fixture)==call('lab','audit',expected)
    with tempfile.TemporaryDirectory(prefix='utm-legacy-draft-') as folder:
        root=P(folder)
        out=root/'reviewed.json'
        snapshot=root/'protected.snapshot'
        for action in ('plan','apply','apply'):
            call('migrate',action,fixture,snapshot)
        assert call('generate',snapshot)['verse'].encode()==managed
        assert call('generate',expected)['verse'].encode()==managed
        with subprocess.Popen([args.cli,'mcp',fixture,'--export',out],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,encoding='utf-8') as proc:
            def mcp(name,**arguments):
                doc=dict(jsonrpc='2.0',id=2,method='tools/call',params=dict(name=name,arguments=arguments))
                proc.stdin.write(json.dumps(doc)+'\n')
                proc.stdin.flush()
                reply=json.loads(proc.stdout.readline())['result']
                assert not reply['isError'],reply
                return reply['structuredContent']
            context=mcp('utm_context')
            assert context['targetVerseFileName']=='AlpineShop.verse' and context['storefrontBinding']
            assert mcp('utm_generate')['verse'].encode()==managed
            assert mcp('utm_snapshot')['retiredVerseKeys']==['old_pass']
            patch=mcp('utm_patch_preview',operations=[dict(op='update',group='entitlements',id='pass',value=dict(name='Imported pass'))])
            assert not out.exists()
            assert mcp('utm_export_proposal',proposal=patch['proposal'])['saved']
        proposed=json.loads(out.read_bytes())
        assert proposed['config']['targetVerseFileName']=='AlpineShop.verse' and proposed['config']['generateStorefrontBinding']
        assert proposed['config']['autoBackup'] is False and proposed['config']['enableVerseWorkflowServer'] is False
        assert 'contentFolderPath' not in proposed['config'] and proposed['retiredVerseKeys']==['old_pass']
        assert call('generate',out)['verse'].startswith('# AlpineShop.verse\n')
        call('migrate','rollback',fixture,snapshot)
        assert not snapshot.exists()
        print('Verified dry run, repeatable snapshot, CLI, MCP, reviewed agent export and rollback.')
    assert fixture.read_bytes()==before
    print('Legacy offline preset passed',sha(before),'Verse',len(managed),sha(managed))
if __name__=='__main__':
    arg=argparse.ArgumentParser()
    arg.add_argument('--cli',type=P,required=True)
    arg.add_argument('--modules',type=P)
    arg.add_argument('--record',action='store_true')
    test(arg.parse_args())
