"""Resize real packaged Windows dialogs without a debug renderer or global input."""
from pathlib import Path as P
import json,subprocess,sys
from native_pair import NEXT,WINDOWS,unpack,GUI,digest
from packaged_recovery import isolated

def main():
    if not WINDOWS or not __debug__:sys.exit('Use native Windows Python with assertions enabled.')
    record=json.loads((NEXT/'target/native-package.json').read_bytes())
    assert record['release'] is False and record['target'].startswith('x86_64-pc-windows')
    name=record['name']
    assert P(name).name==name and name.startswith('utm5-private-') and name.endswith('.zip')
    archive=NEXT/'target'/name
    assert digest(archive.read_bytes())==record['sha256']
    prefix=NEXT/'studio/target'/('resize-'+record['sha256'][:16])
    prefix.parent.mkdir(exist_ok=True,parents=True)
    with isolated() as root:
        app=root/'New UTM copy'
        unpack(archive,app,record)
        profile=root/'Synthetic'
        profile.mkdir()
        (profile/'DISPOSABLE-UTM-TEST').touch()
        expected=record['binaries'][GUI]['sha256']
        before={p.relative_to(app):digest(p.read_bytes()) for p in app.rglob('*') if p.is_file()}
        subprocess.run(['pwsh','-NoProfile','-File',NEXT/'tests/packaged-layout.ps1',
                        app/GUI,profile,expected,prefix],cwd=NEXT,check=True,timeout=110)
        assert before=={p.relative_to(app):digest(p.read_bytes()) for p in app.rglob('*') if p.is_file()}
        data=json.loads(prefix.with_suffix('.viewports.json').read_bytes())
        assert [r['view'] for r in data]==['find-standard','find-compact','find-medium','form-standard','form-compact','form-medium']
        for view in data:
            path=prefix.with_name(prefix.name+'-'+view['view']+'.png')
            frame=path.read_bytes()
            assert frame[:8]==b'\x89PNG\r\n\x1a\n' and len(frame)>10000
            assert int.from_bytes(frame[16:20],'big')==view['w'] and int.from_bytes(frame[20:24],'big')==view['h']
            view['image']=path.name
            view['sha256']=digest(frame)
        receipt=dict(format='utm.dialog-sizes.1',archive=record['sha256'],binary=expected,
            runtime='WebView2',unchangedFiles=len(before),views=data)
        prefix.with_suffix('.json').write_text(json.dumps(receipt,indent=2)+'\n',encoding='utf8')
        print('PASS six packaged views. Dialog text, active controls and package bytes preserved across resize.',record['sha256'])
if __name__=='__main__':main()
