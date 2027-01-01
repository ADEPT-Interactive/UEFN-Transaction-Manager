"""Unmodified Windows release, synthetic catalog, real saved check + CLI replay."""
from pathlib import Path as P
import json, os, subprocess, sys
from native_pair import NEXT, WINDOWS, unpack, GUI, CLI, digest
from packaged_recovery import isolated

def sample(root,profile):
    catalog=profile/'Summit.json'
    changed=profile/'Changed price.json'
    data=json.loads((NEXT/'tests/catalog.json').read_bytes())
    data['entitlements'][0].update(name='Summit pass',priceVBucks=750)
    catalog.write_text(json.dumps(data),encoding='utf8')
    original=catalog.read_bytes()
    data['entitlements'][0]['priceVBucks']=700
    changed.write_text(json.dumps(data),encoding='utf8')
    suite=root/'Results.json'
    return catalog,changed,suite,original

def read_store(profile):
    files=list(profile.rglob('Checks/*.json'))
    assert len(files)==1
    store=json.loads(files[0].read_bytes())
    assert store['format']=='utm.local-checks.1'
    group=store['suite']
    assert group['format']=='utm.lab.checks.1' and len(group['checks'])==1
    item=group['checks'][0]
    assert item['label'].startswith('Summit pass') and item['scenario']['offerId']=='pass'
    assert item['expected']['price']==item['expected']['simulatedVBucks']==750
    return store

def check_cli(app,catalog,changed,suite,profile,env):
    def run(path,code):
        result=subprocess.run([app/CLI,'lab','check',path,suite,'--fail-on-change'],
                              env=env,cwd=profile,capture_output=True,timeout=10)
        assert result.returncode==code, result.stderr[:250]
        return json.loads(result.stdout)
    exact=run(catalog,0)
    assert exact['ok'] and exact['matched']==1 and exact['realTransactions'] is False
    drift=run(changed,1)
    assert drift['changed']==1 and not drift['ok']
    differences=drift['checks'][0]['differences']
    assert differences==[dict(field=f,expected=750,actual=700) for f in ('price','simulatedVBucks')]
    return differences

def main():
    if not WINDOWS or not __debug__:
        sys.exit('Use native Windows Python with assertions enabled.')
    rec=json.loads((NEXT/'target/native-package.json').read_bytes())
    assert rec['release'] is False and rec['target'].startswith('x86_64-pc-windows')
    name=rec['name']
    assert P(name).name==name and name.startswith('utm5-private-') and name.endswith('.zip')
    archive=NEXT/'target'/name
    assert digest(archive.read_bytes())==rec['sha256']
    prefix=NEXT/'studio/target'/('checks-'+rec['sha256'][:16])
    prefix.parent.mkdir(parents=True,exist_ok=True)
    with isolated() as root:
        app=root/'New UTM copy'
        unpack(archive,app,rec)
        profile=root/'Synthetic'
        profile.mkdir()
        (profile/'DISPOSABLE-UTM-TEST').touch()
        catalog,changed,suite,original=sample(root,profile)
        expected=rec['binaries'][GUI]['sha256']
        before={p.relative_to(app):digest(p.read_bytes()) for p in app.rglob('*') if p.is_file()}
        receipts=[]
        for phase in ('Save','Reopen','Verify'):
            subprocess.run(['pwsh','-NoProfile','-File',NEXT/'tests/packaged-checks.ps1',
                            app/GUI,profile,expected,prefix,phase],cwd=NEXT,check=True,timeout=110)
            assert catalog.read_bytes()==original
            store=read_store(profile)
            group=store['suite']
            assert group['checks'][0]['label']=='Summit pass first purchase'
            if phase=='Save':
                suite.write_text(json.dumps(group),encoding='utf8')
            else:
                assert group==json.loads(suite.read_bytes())
            receipts.append(dict(phase=phase,sequence=store['sequence'],suite=digest(suite.read_bytes())))
        assert [i['sequence'] for i in receipts]==[1,3,3]
        env={k:os.environ[k] for k in ['SystemRoot','WINDIR','SystemDrive'] if k in os.environ}
        env.update({k:str(profile) for k in ('APPDATA','LOCALAPPDATA','USERPROFILE','HOME','TEMP','TMP','UEM_AGENT_HOME')})
        env['UEM_TEST_NO_GLOBAL_UEFN_PROBE']='1'
        differences=check_cli(app,catalog,changed,suite,profile,env)
        assert catalog.read_bytes()==original
        assert before=={p.relative_to(app):digest(p.read_bytes()) for p in app.rglob('*') if p.is_file()}
        views={}
        for view in ['recorded','reopen','different','reverted','replayed','verify']:
            pic=prefix.with_name(prefix.name+'-'+view+'.png')
            frame=pic.read_bytes()
            assert frame[:8]==bytes.fromhex('89504e470d0a1a0a') and len(frame)>10000
            views[pic.name]=digest(frame)
        report=dict(format='utm.checks-restart.1',archive=rec['sha256'],binary=expected,
                    runtime='WebView2',unchangedFiles=len(before),catalog=digest(original),
                    receipts=receipts,cliExit=[0,1],differences=differences,views=views)
        prefix.with_suffix('.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf8')
        print('PASS real package saved, reopened, compared, accepted, undid and replayed. Two restarts, six captures, unchanged source and CLI exit 0/1.',rec['sha256'])
if __name__=='__main__':main()
