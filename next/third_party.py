"""Collect the notices of the exact locked desktop and CLI dependencies, offline.

Check each original Cargo archive against its lock. Never extract foreign archive
paths. Keep repeated license texts once with the exact list of their owners.
"""
import io,json,os,re,subprocess,tarfile,tomllib
from pathlib import Path as P
from distribution import sha
from notice_index import index as index_notices
from audit import graph

NEXT=P(__file__).resolve().parent
HOME=P(os.environ.get('CARGO_HOME',P.home()/'.cargo'))
LOADER='86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5'
MPL='option-ext-0.2.0'
REVIEWED={
    'dlopen2-LICENSE.txt':'39fa265207450e77c62e90c5594a06c085b655d8374c7ced4bf7894b6bd95dd2',
    'webview2-rs-LICENSE.txt':'0dcf41516e608bbcb6cdc5229feb7b86fe4a643b85e7df251133c93408fdac73',
    'WebView2-1.0.3800.47-LICENSE.txt':'0af8f1b807512aae39c2ac1aa4d0cae65cabecb6fd554b8439a5162a0d6eca55',
    'WebView2-1.0.3800.47-NOTICE.txt':'106423785c5b7eba0a8e61d1837f2132e9c828e20ad530f565d981c1df60dd90',
}
REPOS={
    **{name:'webview2-rs-LICENSE.txt' for name in ('webview2-com-0.39.1','webview2-com-sys-0.39.1','webview2-com-macros-0.8.1')},
    **{name:'dlopen2-LICENSE.txt' for name in ('dlopen2-0.8.2','dlopen2_derive-0.4.3')}
}
def require(condition,error):
    if not condition:raise ValueError(error)
def original(name):
    data=(NEXT/'notices'/name).read_bytes()
    require(sha(data)==REVIEWED[name],f'Changed attribution {name}')
    return data
def archive(name,pin):
    require(re.fullmatch(r'[A-Za-z0-9._+-]+',name),name)
    paths=sorted(HOME.glob('registry/cache/*/'+name+'.crate'))
    for path in paths:
        content=path.read_bytes()
        if sha(content)==pin:return content
    raise ValueError(f'Cargo archive unavailable or differs from lock for {name}')
def attribution(name,row,files):
    out={}
    src=[]
    with tarfile.open(fileobj=io.BytesIO(archive(name,row['archiveSha256'])),mode='r:gz') as crate:
        for member in crate:
            if not member.isfile():continue
            key=member.name.removeprefix(name+'/')
            if '/' not in key and key.upper().startswith(('LICENSE','COPYING','NOTICE','UNLICENSE','COPYRIGHT')):
                text=crate.extractfile(member).read()
                require(text.strip() and key not in out,f'Duplicate or empty {name}/{key}')
                text.decode('utf-8')
                out[key]=text
            if name==MPL and key in ('src/lib.rs','src/impl.rs','Cargo.toml','Cargo.toml.orig','README.md'):
                files['licenses/'+name+'/'+key+'.txt']=crate.extractfile(member).read()
                src.append(key)
    if name==MPL:require(len(set(src))==5 and row['license']=='MPL-2.0','Review MPL source')
    if name in REPOS:
        require(row['license']=='MIT',name)
        key=REPOS[name]
        out[key]=original(key)
    require(out and ('Unicode-3.0' not in row['license'] or any(v.startswith(b'UNICODE LICENSE V3') for v in out.values())),f'Missing notices {name}')
    return out

def audited_inputs(target,refresh_tree=True):
    """The two shipped executables are the CLI and Studio, each with its own graph."""
    files={}
    dependencies={}
    for role,path in [('core',NEXT),('studio',NEXT/'studio')]:
        data=(NEXT/'audit'/target/(role+'.json')).read_bytes()
        report=json.loads(data)
        lock=(path/'Cargo.lock').read_bytes()
        require(report['format']=='utm.dependencies.2' and report['target']==target
            and report['lockSha256']==sha(lock),'Refresh dependency audit for '+role)
        pins={r['name']+' v'+r['version']:r.get('checksum') for r in tomllib.loads(lock.decode())['package']}
        if refresh_tree:
            for k,v in graph(path,target).items():
                if k!='tree':require(v==[{p:u for p,u in row.items() if p!='patched'} for row in report[k]]
                    if k=='packages' else v==report[k],f'Changed {k} for {role}, refresh audit')
        for row in report['packages']:
            identity=row['package']
            require(pins[identity] and row['archiveSha256']==pins[identity],identity)
            name=identity.replace(' v','-')
            old=dependencies.setdefault(name,row)
            require((old['archiveSha256'],old['license'])==(row['archiveSha256'],row['license']),name)
        files['audit/'+role+'.json']=data
        files['audit/'+role+'.lock']=lock
    return files,dependencies

def license_index(files,dependencies):
    grouped={}
    for name,row in sorted(dependencies.items()):
        for key,data in attribution(name,row,files).items():
            grouped.setdefault(data,[]).append(f"{name}/{key} ({row['license']})")
    header=b'UTM 5 - Third-party notices\n\nEach group applies to the packages and original files immediately above it.\n'
    return header+b''.join(b'\n'+b'='*72+b'\n'+'\n'.join(names).encode('utf8')+b'\n\n'+data+b'\n' for data,names in grouped.items())

def reviewed_files(target,refresh_tree=True):
    files,dependencies=audited_inputs(target,refresh_tree)
    files['licenses/crates.txt']=license_index(files,dependencies)
    docs=P(subprocess.check_output(['rustc','--print','sysroot'],text=True).strip())/'share/doc/rust'
    files['licenses/COPYRIGHT-library.html']=index_notices((docs/'COPYRIGHT-library.html').read_bytes())
    for p in (docs/'licenses').iterdir():
        if p.is_file() and p.suffix=='.txt':files['licenses/rust/'+p.name]=p.read_bytes()
    if 'windows' in target:
        for name in REVIEWED:
            if name.startswith('WebView2-'):files['licenses/'+name]=original(name)
    require('licenses/rust/MIT.txt' in files and 'licenses/rust/Apache-2.0.txt' in files,'Rust standard library notices missing')
    return files
if __name__=='__main__':
    import sys
    for target in sys.argv[1:]:
        files=reviewed_files(target)
        print(target,len(files),'files',sum(map(len,files.values())),'bytes',sha(files['licenses/crates.txt']))

