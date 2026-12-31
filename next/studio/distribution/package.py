"""Wrap the verified Linux offline package with opt-in launcher and user installer.

Run on the Linux build host after package_native.py and tests/native_pair.py.
The extracted native/ subdirectory alone remains a valid package for offline selection.
"""
import hashlib,io,json,os,platform,sys,tarfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
NEXT=HERE.parents[1]
sys.path.insert(0,str(NEXT))
from release_build import inspect as inspect_executable
EXEC={"native/utm","native/utm-desktop","utm-studio","user-install.py"}

def sha(b):return hashlib.sha256(b).hexdigest()
def need(ok,why):
    if not ok:raise ValueError(why)
def collect(source,record):
    need(record['target']=='x86_64-unknown-linux-gnu' and record['format']=='utm.packaging.1','Wrong native build')
    need(record['name']==source.name and record['archiveBytes']==source.stat().st_size and sha(source.read_bytes())==record['sha256'],'Archive mismatch')
    files={}
    with tarfile.open(source,'r:xz') as tar:
        for m in tar:
            name='native/'+m.name
            need(m.isfile() and '\\' not in m.name and '..' not in Path(m.name).parts
                 and not m.name.startswith('/') and str(Path(m.name))==m.name and name not in files,'Unsafe native file')
            need(m.mode==(0o755 if name in EXEC else 0o644),'Wrong file mode')
            files[name]=tar.extractfile(m).read()
    need(len(files)==record['files'] and sum(map(len,files.values()))==record['unpackedBytes'],'Native inventory')
    manifest=files['native/UTM-RELEASE.json']
    need(sha(manifest)==record['manifestSha256'],'Native manifest digest')
    doc=json.loads(manifest)
    need(doc['os']=='linux' and doc['arch']=='x86_64' and doc['loader']=='webkitgtk-4.1','Wrong package')
    checks={n.removeprefix('native/'):sha(data) for n,data in files.items() if n!='native/SHA256SUMS'}
    need(files['native/SHA256SUMS']==''.join(d+'  '+k+'\n' for k,d in sorted(checks.items())).encode('ascii'),'Native checksum mismatch')
    need({row['path']:row['sha256'] for row in doc['files']}=={n:d for n,d in checks.items() if n!='UTM-RELEASE.json'},'Native manifest mismatch')
    for exe in ('utm','utm-desktop'):
        inspect_executable(files['native/'+exe],record['target'])
        need(files['native/'+exe].startswith(b'\x7fELF\x02\x01\x01') and checks[exe]==record['binaries'][exe]['sha256'],exe)
    for name in ('utm-studio','user-install.py','README.md'):
        data=(HERE/name).read_bytes()
        need(b'\r' not in data,'Use original LF line endings for '+name)
        files[name]=data
    files['utm.png']=(NEXT/'brand/utm-128.png').read_bytes()
    files['SHA256SUMS']=''.join(sha(b)+'  '+p+'\n' for p,b in sorted(files.items())).encode('ascii')
    return files

def build(files):
    name='UTM-5-private-linux-x86_64-'+sha(files['SHA256SUMS'])[:16]
    stream=io.BytesIO()
    with tarfile.open(fileobj=stream,mode='w:xz',preset=4) as tar:
        for key,data in sorted(files.items()):
            header=tarfile.TarInfo(name+'/'+key)
            header.size=len(data)
            header.mode=0o755 if key in EXEC else 0o644
            tar.addfile(header,io.BytesIO(data))
    stream.seek(0)
    with tarfile.open(fileobj=stream,mode='r:xz') as tar:
        need(len(tar.getmembers())==len(files),'Count mismatch')
        for m in tar:
            root,key=m.name.split('/',1)
            need(root==name and m.isfile() and m.mode==(0o755 if key in EXEC else 0o644) and tar.extractfile(m).read()==files[key],m.name)
    return name,stream.getvalue()
def main():
    need(platform.system()=='Linux' and platform.machine()=='x86_64' and os.getuid()!=0,'Use the Linux builder as a normal user')
    record=json.loads((NEXT/'target/native-package.json').read_bytes())
    need(Path(record['name']).name==record['name'],'Unsafe archive path')
    files=collect(NEXT/'target'/record['name'],record)
    name,body=build(files)
    path=NEXT/'target'/(name+'.tar.xz')
    if not path.exists():
        with path.open('xb') as f:f.write(body)
    need(sha(path.read_bytes())==sha(body),'Refusing to replace another archive')
    info=dict(name=path.name,sha256=sha(body),archiveBytes=len(body),files=len(files),
              unpackedBytes=sum(map(len,files.values())),native=record['sha256'],manifestSha256=record['manifestSha256'])
    (path.parent/'linux-desktop-package.json').write_text(json.dumps(info,indent=2)+'\n',encoding='utf8')
    print(json.dumps(info))
if __name__=='__main__':main()
