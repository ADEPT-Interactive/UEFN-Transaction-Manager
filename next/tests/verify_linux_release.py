"""Verify and relocate the local, private Linux build. Never accepts an arbitrary archive path."""
from pathlib import Path as P
import argparse,hashlib,json,os,subprocess,sys,tarfile,tempfile
NEXT=P(__file__).resolve().parents[1]
TARGET=NEXT/'target'
def check_files(path,root,extract):
    with tarfile.open(path,'r:xz') as t:
        names=set()
        for entry in t:
            top,name=entry.name.split('/',1)
            assert top==path.name.removesuffix('.tar.xz')
            assert entry.isfile() and name not in names and not P(name).is_absolute()
            assert P(name).as_posix()==name and '..' not in P(name).parts
            assert entry.mode==(0o755 if name in {'native/utm','native/utm-desktop','user-install.py','utm-studio'} else 0o644)
            data=t.extractfile(entry).read()
            p=root/name
            if extract:
                p.parent.mkdir(parents=True,exist_ok=True)
                with p.open('xb') as f:f.write(data)
                p.chmod(entry.mode)
            assert not p.is_symlink() and p.read_bytes()==data
            names.add(name)
        assert {p.relative_to(root).as_posix() for p in root.rglob('*') if p.is_file()}==names
def main():
    arg=argparse.ArgumentParser()
    arg.add_argument('--path',action='store_true')
    opts=arg.parse_args()
    assert sys.platform=='linux' and os.getuid()!=0 and not sys.flags.optimize
    record=json.loads((TARGET/'linux-desktop-package.json').read_bytes())
    path=TARGET/record['name']
    assert path.parent==TARGET and hashlib.sha256(path.read_bytes()).hexdigest()==record['sha256']
    root=TARGET/'Relocated Linux Studio'
    if opts.path:
        check_files(path,root,False)
        print(root)
        return
    root.mkdir(exist_ok=False)
    check_files(path,root,True)
    subprocess.run(['sha256sum','--check','--quiet','SHA256SUMS'],cwd=root,check=True)
    with tempfile.TemporaryDirectory(prefix='utm-run-') as home:
        env=dict(os.environ,HOME=home,XDG_STATE_HOME=home,XDG_DATA_HOME=home,
                 XDG_CONFIG_HOME=home,XDG_CACHE_HOME=home,UEM_TEST_NO_GLOBAL_UEFN_PROBE='1')
        for name in ('DISPLAY','WAYLAND_DISPLAY','WAYLAND_SOCKET'):env.pop(name,None)
        subprocess.run([root/'utm-studio','--check'],env=env,cwd=root,check=True,timeout=50)
        no_display=subprocess.run([root/'utm-studio'],env=env,cwd=root,capture_output=True,timeout=30)
        assert no_display.returncode!=0 and b'No display' in no_display.stderr
        data=json.loads(subprocess.check_output([root/'native/utm','update','inspect',root/'native/UTM-RELEASE.json',record['manifestSha256']],env=env,cwd=root,timeout=30))
        assert data['verified'] and not data['started']
        subprocess.run([sys.executable,'studio/distribution/test-package.py',path],env=env,cwd=NEXT,check=True,timeout=120)
        print('PASS relocated release data, diagnostics and nested native package')
if __name__=='__main__':main()
