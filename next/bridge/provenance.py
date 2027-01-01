"""Private legacy protocol rehearsal. Never modifies the worktree, refs or remote.

The 4.x release contract carries a 40-hex Git commit. Preserve the exact, sanitized
input in a standalone bundle. The separate fixture commit never uses project
history. Reviewed candidates also check the actual commit and exact checkout
read-only. Neither mode uses a network, changes refs or authorizes a release.
"""
from pathlib import Path as P
import hashlib, io, os, re, subprocess, sys, tempfile, zipfile
NEXT=P(__file__).resolve().parents[1]
sys.path.insert(0,str(NEXT))
from source_snapshot import archive_bytes, collect, digest

REF='refs/heads/offline-proof'
def require(condition,reason):
    if not condition:raise ValueError(reason)

def git(folder,*args,data=None):
    allowed={'PATH','PATHEXT','COMSPEC','SYSTEMROOT','WINDIR','SYSTEMDRIVE','TEMP','TMP','TMPDIR','LANG'}
    env={k:v for k,v in os.environ.items() if k.upper() in allowed}
    env.update(GIT_CONFIG_NOSYSTEM='1',GIT_CONFIG_GLOBAL=os.devnull,GIT_TERMINAL_PROMPT='0',
               HOME=str(folder),USERPROFILE=str(folder),GIT_ALLOW_PROTOCOL='')
    result=subprocess.run(['git','-c','pack.threads=1','-c','core.autocrlf=false',*args],cwd=folder,
            env=env,input=data,capture_output=True,timeout=90)
    if result.returncode:
        raise ValueError('Local fixture Git operation failed: '+args[0]+' '+result.stderr.decode('utf8','replace')[-450:])
    return result.stdout

def blank(home,name):
    directory=home/name
    directory.mkdir()
    git(directory,'init','--quiet','--bare','--template=','--object-format=sha1','--initial-branch=offline-proof')
    return directory

def members(data):
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        result={}
        for entry in z.infolist():
            name=entry.filename
            require(re.fullmatch(r'[a-zA-Z0-9._@/-]+',name) and
                all(x.lower() not in {'','.git','.','..'} for x in name.split('/')) and name not in result,
                'Unsupported source entry')
            mode=entry.external_attr>>16
            require(mode in (0o100644,0o100755),'Only ordinary source files may be included')
            result[name]=(mode,z.read(entry))
    return result

def verify_bundle(path,revision,entries,work):
    require(re.fullmatch(r'[a-f0-9]{40}',revision),'Expected a complete fixture hash')
    d=blank(work,'readback')
    git(d,'bundle','verify',str(path))
    require(git(d,'bundle','unbundle',str(path)).strip().decode()==revision+' '+REF,'Unexpected bundled ref')
    require(git(d,'rev-list','--count',revision).strip()==b'1','Bundle includes unrelated history')
    listing=git(d,'ls-tree','-r','-z',revision).split(b'\0')
    actual={}
    for row in listing:
        if not row:continue
        metadata,key=row.split(b'\t',1)
        mode,kind,oid=metadata.split()
        require(kind==b'blob','Unexpected source object')
        actual[key.decode()]=(int(mode,8),oid)
    require(sorted(actual)==sorted(entries),'Bundle contents changed')
    buf=io.BytesIO(git(d,'cat-file','--batch',data=b''.join(oid+b'\n' for mode,oid in actual.values())))
    for key,(mode,oid) in actual.items():
        size=buf.readline().rstrip().split()
        require(len(size)==3 and size[:2]==[oid,b'blob'],'Missing bundle object')
        require((mode,buf.read(int(size[2])))==entries[key] and buf.read(1)==b'\n','Bundle did not preserve '+key)
    require(not buf.read(),'Extra bundle contents')

def build(data):
    entries=members(data)
    description=('Private UTM bridge test fixture\n\nSanitized source SHA-256 '+digest(data)+
                 '\nOffline rehearsal only. No upstream release authority.\n').encode()
    stream=io.BytesIO()
    stream.write(('commit '+REF+'\ncommitter UTM offline fixture <fixture@example.invalid> 1798502400 +0000\n').encode())
    stream.write(('data %d\n'%len(description)).encode()+description+b'\n')
    for key,(mode,content) in sorted(entries.items()):
        stream.write(('M %o inline %s\ndata %d\n'%(mode,key,len(content))).encode()+content+b'\n')
    stream.write(b'\ndone\n')
    with tempfile.TemporaryDirectory(prefix='utm-offline-commit-') as temp:
        root=P(temp).resolve()
        d=blank(root,'source')
        git(d,'fast-import','--quiet','--done',data=stream.getvalue())
        revision=git(d,'rev-parse',REF).strip().decode()
        path=root/'offline.bundle'
        git(d,'bundle','create',str(path),REF)
        verify_bundle(path,revision,entries,root)
        return revision,path.read_bytes()

def candidate_tools():
    sys.path.insert(0,str(NEXT.parent/'scripts/utm5-release'))
    try:
        import candidate
        require(P(candidate.__file__).resolve()==NEXT.parent/'scripts/utm5-release/candidate.py',
                'Unexpected review tool')
        return candidate
    finally:
        sys.path.pop(0)


def reviewed_identity(fixture,descriptor_sha256):
    """Use the actual reviewed commit for the protocol, keep the bundle commit separate."""
    c=candidate_tools()
    pin=c.approved_descriptor(descriptor_sha256)
    require(fixture['kind']=='private-source-fixture' and fixture['upstream'] is False and
            not {'fixtureRevision','descriptorSha256'}.intersection(fixture) and
            re.fullmatch('[a-f0-9]{40}',fixture['revision']) and
            pin['commit'] not in (fixture['revision'],pin['stableBase']) and
            pin['archive']==fixture['source'] and
            all(fixture[k]==pin[k] for k in ('sha256','bytes','manifestSha256','entries')),
            'Different protocol source, revision or authority')
    return dict(fixture,kind='private-reviewed-checkout',revision=pin['commit'],
                fixtureRevision=fixture['revision'],descriptorSha256=descriptor_sha256)


def verify_identity(source,expected=None):
    require(source['upstream'] is False and re.fullmatch('[a-f0-9]{40}',source['revision']),
            'Unexpected source authority')
    if source['kind']=='private-source-fixture':
        require(expected is None and not {'fixtureRevision','descriptorSha256'}.intersection(source),
                'A historical fixture cannot establish reviewed commit identity')
        return source['revision']
    require(source['kind']=='private-reviewed-checkout' and
            (expected is None or source.get('descriptorSha256')==expected),
            'Unexpected review identity')
    clean=source.copy()
    descriptor=clean.pop('descriptorSha256')
    clean.update(kind='private-source-fixture',revision=clean.pop('fixtureRevision'))
    require(reviewed_identity(clean,descriptor)==source,'Changed reviewed commit')
    return clean['revision']


def checked_source(path,descriptor_sha256=None):
    if descriptor_sha256 is not None:
        c=candidate_tools()
        pin=c.approved_descriptor(descriptor_sha256)
        require(path==c.TARGET/pin['archive'],'Use the approved source archive in the private build folder')
        files=c.source(path,checkout=True)
        data=c.read(path,8*1024**2)
        index=c.read(path.with_suffix('.SHA256SUMS'))
        require(digest(data)==pin['sha256'] and index==c.checksums(files),'Source changed during verification')
        return data,index
    data=path.read_bytes()
    expected,index=archive_bytes(collect())
    require(data==expected,'Run source_snapshot.py after source changes and supply its exact archive')
    require(path.name=='utm-source-'+digest(data)[:16]+'.zip' and path.with_suffix('.SHA256SUMS').read_bytes()==index,
            'Expected the matching source pin and exact manifest')
    return data,index

def stamp(path,descriptor_sha256=None):
    data,index=checked_source(path,descriptor_sha256)
    revision,packed=build(data)
    bundle=NEXT/'target'/('utm-bridge-source-'+digest(packed)[:16]+'.bundle')
    if not bundle.exists():
        with bundle.open('xb') as f:f.write(packed)
    require(bundle.read_bytes()==packed,'Unexpected fixture bundle')
    fixture=dict(kind='private-source-fixture',upstream=False,revision=revision,
        source=path.name,bytes=len(data),sha256=digest(data),manifestSha256=digest(index),
        entries=len(index.splitlines()),bundle=bundle.name,bundleBytes=len(packed),bundleSha256=digest(packed))
    return fixture if descriptor_sha256 is None else reviewed_identity(fixture,descriptor_sha256)
