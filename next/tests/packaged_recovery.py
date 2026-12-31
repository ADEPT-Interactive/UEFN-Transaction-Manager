"""Launch the verified release, interrupt only that window, recover and undo.
No debug build, injected renderer, real profile, editor, launcher or SDK.
"""
import argparse,contextlib,json,subprocess,tempfile,time
from pathlib import Path as P
from native_pair import NEXT,WINDOWS,unpack,GUI,digest

@contextlib.contextmanager
def isolated():
    directory=tempfile.TemporaryDirectory(prefix='utm-restart-')
    path=P(directory.name).resolve()
    assert path.parent==P(tempfile.gettempdir()).resolve() and path.name.startswith('utm-restart-')
    try:
        yield path
    finally:
        # WebView2 may close its profile files after the host's exit.
        end=time.monotonic()+16
        while True:
            try:
                directory.cleanup()
                break
            except PermissionError:
                if time.monotonic()>=end:raise
                time.sleep(.35)
def main():
    arg=argparse.ArgumentParser()
    arg.add_argument("--rapid",action="store_true",help="Relaunch 850 ms after process exit, including when the previous runtime has not quit")
    arg.add_argument("--iteration",type=int,choices=range(1,10),help="Keep distinct captures for repeated rapid restarts")
    args=arg.parse_args()
    rapid=args.rapid
    if args.iteration is not None and not rapid:
        arg.error('--iteration requires --rapid')
    assert WINDOWS
    record=json.loads((NEXT/'target/native-package.json').read_bytes())
    name=record['name']
    assert P(name).name==name
    package=NEXT/'target'/name
    prefix=NEXT/'studio/target'/(('rapid-' if rapid else 'interrupt-')+record['sha256'][:16])
    if args.iteration is not None:
        prefix=prefix.with_name(f'{prefix.name}-{args.iteration}')
    prefix.parent.mkdir(exist_ok=True,parents=True)
    with isolated() as temp:
        root=P(temp).resolve()
        app=root/'New UTM copy'
        unpack(package,app,record)
        profile=root/'Synthetic'
        content=profile/'Content'
        content.mkdir(parents=True)
        (profile/'DISPOSABLE-UTM-TEST').touch()
        desc=profile/'Summit.uefnproject'
        desc.write_bytes(b'{"title":"Summit"}')
        original=(NEXT/'tests/static.fixture').read_bytes()
        source=content/'managed_transactions.verse'
        source.write_bytes(original)
        gui=app/GUI
        expected=record['binaries'][GUI]['sha256']
        print('Starting recovery test',record['sha256'],'Studio',expected,flush=True)
        subprocess.run(['pwsh','-NoProfile','-File',NEXT/'tests/packaged-recovery.ps1',gui,profile,expected,prefix]+(["-Rapid"] if rapid else []),cwd=NEXT,check=True,timeout=90)
        assert source.read_bytes()==original and desc.read_bytes()==b'{"title":"Summit"}'
        assert set(content.iterdir())=={source}
        assert digest(gui.read_bytes())==expected
        docs=list((profile/'UTM-Studio/Drafts').glob('*/*.utm-work'))
        assert len(docs)==2
        saved=[json.loads(p.read_bytes()) for p in docs]
        assert all(d['catalog']['entitlements'][0]['name']=='Overlook pass' and d['automatic'] for d in saved)
        keys=['applied','suggested','compared']+(['reopened'] if rapid else [])
        images={f.name:digest(f.read_bytes()) for f in [P(str(prefix)+'-'+s+'.png') for s in keys]}
        assert len(images)==len(set(images.values()))==len(keys)
        receipt=dict(rapid=rapid,iteration=args.iteration,package=record['sha256'],studio=expected,verseBeforeAndAfter=digest(original),
            route='Recovery archive' if rapid else 'Suggestion',draftCount=len(docs),afterRestart='reviewed, restored, undone, graceful exit',images=images)
        prefix.with_suffix('.json').write_text(json.dumps(receipt,indent=2),encoding='utf8')
        print('Verified project and executable bytes, two independent recovery copies and',len(images),'frames.')
        time.sleep(.7)
if __name__=='__main__':main()
