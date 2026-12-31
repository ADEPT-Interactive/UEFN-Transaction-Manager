"""Assemble the locked CLI and the maintained Studio for the local host. Offline only."""
from pathlib import Path as P
import io,json,os,platform,subprocess,sys,tarfile,tomllib,zipfile
from distribution import sha,finalize
from release_build import check_build, source_id, inspect as inspect_executable
from notice_index import restore
from third_party import NEXT,LOADER,require,reviewed_files

def requires_webview_loader(data):
    """Read imports without loading or running the executable.

    Studio also knows the filename as data for verifying staged updates.
    Searching the binary for that string misclassifies the MSVC build.
    """
    import pefile
    require(pefile.__version__=='2024.8.26','Use the inspector pinned in windows-checks.txt')
    tables=('IMAGE_DIRECTORY_ENTRY_IMPORT','IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT')
    with pefile.PE(data=data,fast_load=True) as image:
        require(image.FILE_HEADER.Machine==0x8664 and image.OPTIONAL_HEADER.Magic==0x20b,
                'Expected an x64 PE32+ executable')
        indices=[pefile.DIRECTORY_ENTRY[name] for name in tables]
        image.parse_data_directories(directories=indices.copy())
        imports=set()
        for index,name in zip(indices,tables):
            directory=image.OPTIONAL_HEADER.DATA_DIRECTORY[index]
            entries=getattr(image,name.removeprefix('IMAGE_'),[])
            require(bool(directory.VirtualAddress)==bool(directory.Size)==bool(entries),
                    'Incomplete PE import directory '+name)
            for entry in entries:
                require(entry.dll and entry.imports,'Partial PE import descriptor')
                imports.add(entry.dll.lower())
        require(b'kernel32.dll' in imports and not image.get_warnings(),
                'Unverified PE imports. Inspect the Windows build before packaging.')
        return b'webview2loader.dll' in imports

def pack_archive(files,windows):
    blob=io.BytesIO()
    if windows:
        with zipfile.ZipFile(blob,'w') as z:
            for name,data in sorted(files.items()):
                header=zipfile.ZipInfo(name,(2026,12,29,0,0,0))
                header.create_system=0
                header.external_attr=32
                z.writestr(header,data,compress_type=zipfile.ZIP_DEFLATED,compresslevel=9)
        with zipfile.ZipFile(blob) as z:
            require(len(z.infolist())==len(files) and {n:z.read(n) for n in z.namelist()}==files,'ZIP mismatch')
    else:
        with tarfile.open(fileobj=blob,mode='w:xz',preset=4) as t:
            for name,data in sorted(files.items()):
                info=tarfile.TarInfo(name)
                info.size=len(data)
                info.mode=0o755 if name in ('utm','utm-desktop') else 0o644
                t.addfile(info,io.BytesIO(data))
        blob.seek(0)
        with tarfile.open(fileobj=blob,mode='r:xz') as t:
            require(len(t.getmembers())==len(files) and {m.name:t.extractfile(m).read() for m in t}==files,'tar mismatch')
    return blob.getvalue()

def assemble(target,inputs,compiler):
    windows='windows' in target
    suffix='.exe' if windows else ''
    system='windows' if windows else 'linux'
    loader='webview2-static' if target.endswith('-msvc') else ('webview2-dynamic' if windows else 'webkitgtk-4.1')
    cli,gui='utm'+suffix,'utm-desktop'+suffix
    folder=NEXT/'studio/target/release'
    versions=[tomllib.loads((NEXT/sub/'Cargo.toml').read_text('utf8'))['package']['version'] for sub in ('','desktop','studio')]
    require(len(set(versions))==1,'Version mismatch')
    files={cli:(NEXT/'target/release'/cli).read_bytes(),gui:(folder/gui).read_bytes()}
    for name,payload in files.items():
        path=(NEXT/'target/release' if name==cli else folder)/name
        check_build(path,payload,inputs,compiler)
        inspect_executable(payload,target)
        require(b'UTM_STUDIO_TEST' not in payload and b'async function runChecks(' not in payload,'Rebuild without the acceptance feature')
    require(b'<!--UTMAPP-->' not in files[gui] and b'Explore Summit Isles' in files[gui], 'Expected the Studio frontend')
    if loader=='webview2-dynamic':
        data=(folder/'WebView2Loader.dll').read_bytes()
        require(sha(data)==LOADER,'Expected the reviewed x64 WebView2 loader')
        files['WebView2Loader.dll']=data
    if windows:
        dynamic=requires_webview_loader(files[gui])
        require(dynamic==(loader=='webview2-dynamic'),'Review WebView2 linkage')
        if not dynamic:
            require(not (folder/'WebView2Loader.dll').exists(),'Unexpected loader beside linked Studio')
    binaries={k:{'sha256':sha(v),'bytes':len(v)} for k,v in files.items()}
    files['LICENSE']=(NEXT.parent/'LICENSE').read_bytes()
    for name in ('PORTABLE','CONTRACT','AGENTS-HTTP','QA','OFFLINE-UPDATES','MIGRATION','DEPENDENCIES'):
        files[('README' if name=='PORTABLE' else name)+'.md']=(NEXT/(name+'.md')).read_bytes()
    files.update(reviewed_files(target))
    pin=finalize(files,versions[0],system,loader)
    return files,pin,binaries

def payload_receipt(target,inputs,compiler,files,pin,binaries):
    """Describe the member set before compression. No compiler or disk access."""
    notices=files['licenses/COPYRIGHT-library.html']
    original=restore(notices)
    return dict(format='utm.packaging.1',target=target,compiler=compiler.splitlines()[0],
        manifestSha256=pin,unpackedBytes=sum(map(len,files.values())),files=len(files),
        executableBytes=sum(i['bytes'] for i in binaries.values()),binaries=binaries,
        rustNotices=dict(originalBytes=len(original),indexedBytes=len(notices),originalSha256=sha(original)),
        noticesBytes=sum(len(v) for n,v in files.items() if n.startswith('licenses/')),
        inputSha256=inputs,release=False,profile='release',hostRuntimeIncluded=False)

def pack():
    os.chdir(NEXT)
    compiler=subprocess.check_output(['rustc','-vV'],text=True)
    target=compiler.split('host: ')[1].splitlines()[0]
    require(target in ('x86_64-pc-windows-gnu','x86_64-pc-windows-msvc','x86_64-unknown-linux-gnu'),'Unsupported build host '+target)
    windows='windows' in target
    require(platform.system()==('Windows' if windows else 'Linux'),'Run on the native target')
    inputs=source_id()
    files,pin,binaries=assemble(target,inputs,compiler)
    require(inputs==source_id(),'Build inputs changed during packaging')
    receipt=payload_receipt(target,inputs,compiler,files,pin,binaries)
    body=pack_archive(files,windows)
    digest=sha(body)
    path=NEXT/'target'/('utm5-private-'+target+'-'+digest[:16]+('.zip' if windows else '.tar.xz'))
    if not path.exists():
        with path.open('xb') as f:f.write(body)
    require(sha(path.read_bytes())==digest,'Archive verification failed')
    receipt.update(name=path.name,sha256=digest,archiveBytes=len(body))
    report=json.dumps(receipt,indent=2,sort_keys=True)+'\n'
    (path.parent/(path.name+'.json')).write_text(report,encoding='utf8',newline='\n')
    (path.parent/'native-package.json').write_text(report,encoding='utf8',newline='\n')
    print(report)
if __name__=='__main__':pack()
