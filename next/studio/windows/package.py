"""Build a private, ordinary-user, native-only Windows NSIS rehearsal from the sealed ZIP."""
from pathlib import Path as P
import argparse,hashlib,json,os,re,subprocess,sys,tempfile
NEXT=P(__file__).resolve().parents[2]
HERE=P(__file__).resolve().parent
sys.path.insert(0,str(NEXT/'tests'))
from native_pair import unpack,digest,WINDOWS
sys.path.insert(0,str(NEXT))
from release_build import inspect as inspect_executable

def require(ok,why):
    if not ok:raise ValueError(why)

def build(record,compiler):
    require(WINDOWS and sys.flags.optimize==0,'Run this check with assertions on Windows')
    data=json.loads(record.read_bytes())
    path=record.parent/data['name']
    require(path.parent==record.parent and path.suffix=='.zip' and data['target'] in
        ('x86_64-pc-windows-gnu','x86_64-pc-windows-msvc'),'Expected a local Windows release pair')
    require(data['release']==False and data['profile']=='release' and not data['hostRuntimeIncluded'],'Unexpected package profile')
    require(re.fullmatch('[0-9a-f]{64}',data['manifestSha256']),'Invalid pin')
    with tempfile.TemporaryDirectory(prefix='utm-windows-build-') as scratch:
        root=P(scratch)
        package=root/'payload'
        doc=unpack(path,package,data)
        for name in ('utm.exe','utm-desktop.exe'):
            inspect_executable((package/name).read_bytes(), data['target'])
        version=doc['version']
        require(re.fullmatch(r'5\.[0-9]+\.[0-9]+(?:-[a-z]+\.[0-9]+)?',version),'Version format')
        for f in package.rglob('*'):
            if f.is_file() and f.suffix.casefold() in ('.exe','.dll'):
                require(f.parent==package and f.name in data['binaries'],'Unexpected program in native package')
            if f.is_file():
                # NSIS stores input file times. Keep private staging paths and
                # extraction times out of an otherwise identical installer.
                os.utime(f,(1798502400,1798502400))
        require(set(data['binaries'])<=set(['utm.exe','utm-desktop.exe','WebView2Loader.dll']),'Packaging mismatch')
        require(b'private-setup' in (package/'utm.exe').read_bytes(),'Rebuild the current installer helper')
        script=(HERE/'native.nsi').read_text('utf8')
        (root/'utm.ico').write_bytes((NEXT/'brand/utm.ico').read_bytes())
        (root/'setup.nsi').write_text(script,encoding='utf-8-sig',newline='\r\n')
        stamp=subprocess.check_output([compiler,'/VERSION'],timeout=12).decode().strip()
        require(stamp.startswith('v3.'),'Use NSIS 3')
        env={k:os.environ[k] for k in ('SystemRoot','SystemDrive','WINDIR','COMSPEC','PROCESSOR_ARCHITECTURE','PATHEXT','PATH') if k in os.environ}
        env.update({k:str(root) for k in ('USERPROFILE','HOME','TEMP','TMP','APPDATA','LOCALAPPDATA')})
        subprocess.run([compiler,'/V2','/NOCD','/DBUILD='+version,'/DPIN='+data['manifestSha256'],'setup.nsi'],cwd=root,check=True,env=env,timeout=100)
        body=(root/'UTM-5-Private-Setup.exe').read_bytes()
        sha=digest(body)
        artifact=record.parent/('utm5-private-setup-'+sha[:16]+'.exe')
        if not artifact.exists():
            with artifact.open('xb') as fp:fp.write(body)
        require(digest(artifact.read_bytes())==sha,'Setup storage error')
        result=dict(format='utm.win-private.1',name=artifact.name,sha256=sha,bytes=len(body),native=data,
            scriptSha256=digest((HERE/'native.nsi').read_bytes()),compiler=stamp,compilerSha256=digest(compiler.read_bytes()),
            registration=False,release=False,requiresIsolatedProfile=True)
        receipt=json.dumps(result,indent=2,sort_keys=True)+'\n'
        artifact.with_suffix('.exe.json').write_text(receipt,encoding='utf8',newline='\n')
        (record.parent/'windows-native-setup.json').write_text(receipt,encoding='utf8',newline='\n')
        print(artifact.name,len(body),sha)

if __name__=='__main__':
    ap=argparse.ArgumentParser()
    ap.add_argument('makensis',type=P)
    ap.add_argument('--record',type=P,default=NEXT/'target/native-package.json')
    args=ap.parse_args()
    build(args.record.resolve(strict=True),args.makensis.resolve(strict=True))
