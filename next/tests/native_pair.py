"""Inspect and exercise exactly the local native package in a disposable profile."""
import argparse,hashlib,json,os,re,stat,subprocess,sys,tarfile,tempfile,zipfile
from pathlib import Path as P,PurePosixPath,PureWindowsPath
NEXT=P(__file__).resolve().parents[1]
WINDOWS=sys.platform=='win32'
CLI,GUI=('utm.exe','utm-desktop.exe') if WINDOWS else ('utm','utm-desktop')
def digest(data):
    return hashlib.sha256(data).hexdigest()
def unpack(archive,profile,record):
    assert digest(archive.read_bytes())==record['sha256']
    assert archive.stat().st_size==record['archiveBytes']
    assert record['format']=='utm.packaging.1' and not record['hostRuntimeIncluded'] and not record['release']
    profile.mkdir()
    def write(name,body,mode):
        # No archive extraction API on untrusted member paths.
        assert '\\' not in name and ':' not in name and not PureWindowsPath(name).drive
        rel=PurePosixPath(name)
        assert not rel.is_absolute() and '..' not in rel.parts and rel.as_posix()==name
        target=profile/name
        target.parent.mkdir(parents=True,exist_ok=True)
        with target.open('xb') as out:out.write(body)
        if not WINDOWS:
            assert mode==(0o755 if name in (GUI,CLI) else 0o644)
            target.chmod(mode)
    if WINDOWS:
        with zipfile.ZipFile(archive) as z:
            for info in z.infolist():
                assert not info.is_dir() and not stat.S_ISLNK(info.external_attr>>16)
                write(info.filename,z.read(info),0)
    else:
        with tarfile.open(archive,'r:xz') as t:
            for m in t:
                assert m.isfile()
                write(m.name,t.extractfile(m).read(),m.mode)
    files={p.relative_to(profile).as_posix():p for p in profile.rglob('*') if p.is_file()}
    assert len(files)==len({k.casefold() for k in files})==record['files']
    assert sum(f.stat().st_size for f in files.values())==record['unpackedBytes']
    if 'rustNotices' in record:
        sys.path.insert(0,str(NEXT))
        try:from notice_index import restore
        finally:sys.path.pop(0)
        index=files['licenses/COPYRIGHT-library.html'].read_bytes()
        content=restore(index)
        assert record['rustNotices']==dict(originalBytes=len(content),indexedBytes=len(index),originalSha256=digest(content))
    manifest=files['UTM-RELEASE.json'].read_bytes()
    assert digest(manifest)==record['manifestSha256']
    doc=json.loads(manifest)
    wanted={CLI,GUI}
    if doc['loader']=='webview2-dynamic':wanted.add('WebView2Loader.dll')
    assert set(record['binaries'])==wanted
    assert {n for n in files if n.lower().endswith(('.exe','.dll','.js','.cjs','.node','.so','.py','.asar')) or n in (GUI,CLI)}==wanted
    for name,binary in record['binaries'].items():
        assert digest(files[name].read_bytes())==binary['sha256'] and files[name].stat().st_size==binary['bytes']
    sums=''.join(digest(f.read_bytes())+'  '+n+'\n' for n,f in sorted(files.items()) if n!='SHA256SUMS')
    assert sums.encode()==files['SHA256SUMS'].read_bytes()
    assert {r['path'] for r in doc['files']}==set(files)-{'SHA256SUMS','UTM-RELEASE.json'}
    return doc

def check_links(app):
    files={f.relative_to(app).as_posix():f for f in app.rglob('*') if f.is_file()}
    for title,path in files.items():
        if title.endswith('.md') and '/' not in title:
            for link in re.findall(r'\]\(([^) \n]+)\)',path.read_text('utf-8')):
                assert link.startswith(('https://','#')) or link.split('#',1)[0] in files,(title,link)

def exercise(root,app,doc,record):
    env={k:v for k,v in os.environ.items() if k.upper() in
         ('SYSTEMROOT','WINDIR','COMSPEC','NUMBER_OF_PROCESSORS','LANG','LC_ALL','PROCESSOR_ARCHITECTURE','PATH','PATHEXT')}
    home=root/'Profile'
    home.mkdir()
    for k in ('LOCALAPPDATA','USERPROFILE','APPDATA','TMP','TEMP','TMPDIR','HOME','XDG_STATE_HOME','XDG_DATA_HOME','XDG_CACHE_HOME','XDG_CONFIG_HOME'):
        env[k]=str(home)
    env['UEM_TEST_NO_GLOBAL_UEFN_PROBE']='1'
    def run(*args,refuse=False,exe=app/CLI):
        p=subprocess.run([exe,*args],cwd=root,env=env,capture_output=True,timeout=30)
        if refuse:
            assert p.returncode==2 and not p.stdout and json.loads(p.stderr)['error'],p
            return
        assert p.returncode==0,p.stderr
        return json.loads(p.stdout)
    def update(*args,**kwargs):return run('update',*args,**kwargs)
    assert run('version')['version']==doc['version']
    manifest=app/'UTM-RELEASE.json'
    h=record['manifestSha256']
    info=update('inspect',manifest,h)
    assert info['verified'] and not info['projectWrites'] and not info['started'] and not info['signatureVerified']
    assert info['bytes']==record['unpackedBytes'] and info['files']==record['files']
    initial=update('status')
    assert not initial['selected'] and initial['head']=='initial'
    update('stage',manifest,h,refuse=True)
    update('stage',manifest,'0'*64,'--confirm',refuse=True)
    extra=app/'extra.txt'
    extra.write_bytes(b'unexpected')
    update('inspect',manifest,h,refuse=True)
    extra.unlink()
    original=(app/'README.md').read_bytes()
    (app/'README.md').write_bytes(original[:-1]+b'x')
    update('stage',manifest,h,'--confirm',refuse=True)
    (app/'README.md').write_bytes(original)
    # Matching bytes linked from elsewhere still cannot enter an immutable slot.
    link=root/'copy'
    os.link(app/'README.md',link)
    update('inspect',manifest,h,refuse=True)
    link.unlink()
    assert update('status')==initial
    fresh=update('stage',manifest,h,'--confirm')
    reused=update('stage',manifest,h,'--confirm')
    assert not fresh['reused'] and reused['reused']
    slot=P(fresh['directory'])
    assert slot.resolve().is_relative_to(home.resolve()) and h==slot.name
    assert update('status')==initial
    update('select',h,'stale','--confirm',refuse=True)
    current=update('select',h,initial['head'],'--confirm')
    assert current['selected']['verified'] and current['canRollback'] and current['head']!=initial['head']
    assert P(current['selected']['desktopPath'])==slot/GUI
    assert run('version',exe=slot/CLI)['version']==doc['version']
    update('rollback',h,initial['head'],'--confirm',refuse=True)
    (slot/'README.md').write_bytes(b'fault injection')
    damaged=update('status')
    assert not damaged['selected']['verified']
    update('stage',manifest,h,'--confirm',refuse=True)
    rolled=update('rollback',h,current['head'],'--confirm')
    assert not rolled['selected'] and not rolled['canRollback'] and rolled['sequence']==2
    assert (slot/'README.md').read_bytes()==b'fault injection'
    assert update('inspect',manifest,h)==info
    print('PASS archive, native identity, isolated CLI, rejected unconfirmed/extra/link/changed/wrong pin, '
          'stage/reuse/select, stale choice, damaged selection and rollback with retained recovery')
    return dict(manifest=h,files=info['files'],bytes=info['bytes'],projectWrites=info['projectWrites'],
                verified=info['verified'],signatureVerified=info['signatureVerified'],reused=reused['reused'],
                selected=current['selected']['verified'],damagedValid=damaged['selected']['verified'],
                rollbackSequence=rolled['sequence'],emptyAfterRollback=not rolled['selected'])

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('sdk',nargs='?',type=P,help='Also run Windows Studio UIA and project-scoped MCP scenarios with this SDK directory.')
    parser.add_argument('--stdio-sdk',type=P,help='Also test the extracted CLI over stdio with an existing v4.6.1 SDK on either platform.')
    parser.add_argument('--record',type=P,default=NEXT/'target/native-package.json')
    opts=parser.parse_args()
    if opts.stdio_sdk and opts.sdk:
        parser.error('Use one SDK root. The Windows suite already includes stdio.')
    record=json.loads(opts.record.read_bytes())
    assert opts.record.parent.resolve()==(NEXT/'target').resolve()
    assert P(record['name']).name==record['name']
    package=opts.record.parent/record['name']
    with tempfile.TemporaryDirectory(prefix='utm-pair-') as tmp:
        root=P(tmp).resolve()
        app=root/'New UTM copy'
        doc=unpack(package,app,record)
        check_links(app)
        exercise(root,app,doc,record)
        subprocess.run([sys.executable,'tests/agent.py',app/CLI],check=True,cwd=NEXT,timeout=90)
        subprocess.run([sys.executable,'-B','tests/catalog_review.py',app/CLI],check=True,cwd=NEXT,timeout=90)
        sdk=opts.stdio_sdk or opts.sdk
        if sdk is not None:
            subprocess.run(['node','tests/stdio-client.mjs',sdk.resolve(),app/CLI],
                           check=True,cwd=NEXT,timeout=60)
        if opts.sdk is not None:
            assert WINDOWS
            # Keep every synthetic SDK profile inside this same disposable run.
            # Resolve SDK locations before redirecting child temporary storage.
            test_env=dict(os.environ,TEMP=str(root),TMP=str(root))
            for case in ('standard','absent','first','migration','custom'):
                subprocess.run(['pwsh','-NoProfile','-File','studio/mcp-smoke.ps1','-Pair',app,
                                '-SdkRoot',opts.sdk.resolve(),'-Case',case],check=True,cwd=NEXT,env=test_env,timeout=120)
            print('PASS all five archived Windows desktop and SDK cases')
if __name__=='__main__':main()
