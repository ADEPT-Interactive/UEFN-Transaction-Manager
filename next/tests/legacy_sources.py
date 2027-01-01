"""Verify a public tag's two pre-existing release assets. No download, install or feed access.
Use the actual helper from the hash-pinned current portable client for swap rehearsals.
"""
from pathlib import Path as P
import base64, hashlib, json, os, subprocess, sys, tempfile, zipfile
ROOT=P(__file__).resolve().parents[2]
NAME='UEFN Transaction Manager'
EXE=NAME+'.exe'
HELPER='resources/app/electron/portable-update-helper.ps1'
MAIN='resources/app/dist-electron/main.cjs'
FEED='resources/app-update.yml'
APP_ID='AD3PTInteractive.UEFNEntitlementManager'
CHANNEL='https://updates.adeptinteractive.net/uem/stable/'
# Published SHA-256 values, release asset sizes and immutable source commits.
SOURCES={
    '4.3.2':dict(revision='7e2a2e3bff5729b1b3ae2899fe6984cd93ec75cf',
        portable=('268a14776462f1e46a4d089894f50e12ad2f06926ec9eddb009a9d7fee9b6dec',142146763),
        installed=('b1b1650f110bf3f318f10551532d2e9a250a98ad4db4f1432a2eb4a764fbe444',98755875),
        main='3e92588596de919b92cade5fa5f5b6f6320ba466bc0dea2e1cb96ae6775741e7',portableFiles=147),
    '4.6.0':dict(revision='add0f1f7de4f288897981c9fcfd709113f3adeb1',
        portable=('a1d36dfe0f45eb21ed4632dc328728840d9d2532a41d0f4f921f44b05bc74772',155882758),
        installed=('df28026e2a47fde22f4b692a6c2a4a44afcf3d3221a8e759ddb940aba8569dc0',111242150),
        main='d3b0a0500bd18febf4ebd2acf22d77a5783a4ee73e55783dcd8a63821258b906',portableFiles=146),
    '4.6.1':dict(revision='6f5d504dcd8bba5c438b82d014b314b11f49ae01',
        portable=('18c7823eaee9b8ac68b077b3eaf6838a307fd59b5bbc9b6b3af69d7af46d83dc',155889071),
        installed=('4cf993b12f060151782b61673b44be3d52c5363cf64af91a7ad8eb73913a66aa',111248329),
        main='0a2ec201409b65170cfaf948cd609ed9e0f9de9f2c412ea92935b7eb6a34a6a9',portableFiles=147),
}
def require(value,label):
    if not value: raise ValueError(label)
def sha(data):return hashlib.sha256(data).hexdigest()
def tagged(version,path):
    return subprocess.check_output(['git','show',SOURCES[version]['revision']+':'+path],cwd=ROOT)
def hash_file(path,kind='sha256'):
    with path.open('rb') as f:return hashlib.file_digest(f,kind)
def identify(path,lane):
    require(__debug__ and path.is_file() and not path.is_symlink(),'Use a regular archive and enabled assertions')
    key=(hash_file(path).hexdigest(),path.stat().st_size)
    matches=[v for v,pin in SOURCES.items() if pin[lane]==key]
    require(len(matches)==1,'Unrecognized '+lane+' archive or changed size')
    return matches[0]


CHANNEL_ARTIFACTS={'portable':'Portable.zip','installed':'Installer.exe'}


def selected_downloads(args):
    """Only read the requested original clients. Always identify each selected file from its bytes."""
    versions=(args.version,) if args.version else tuple(SOURCES)
    lanes=(args.lane,) if args.lane else tuple(CHANNEL_ARTIFACTS)
    require(set(versions)<=SOURCES.keys() and set(lanes)<=CHANNEL_ARTIFACTS.keys(),'Unexpected legacy selection')
    roots={}
    for version in versions:
        key='v'+version.replace('.','')
        base=getattr(args,key,None)
        require(base is not None and not base.is_symlink() and base.is_dir(),'Supply the archive folder --'+key)
        roots[version]=base.resolve(strict=True)
    files={}
    for version,base in roots.items():
        for lane in lanes:
            path=base/('UEFN-Transaction-Manager-'+CHANNEL_ARTIFACTS[lane])
            require(identify(path,lane)==version,'Different archived release')
            files[version,lane]=path
    return files


def portable(path,version):
    pin=SOURCES[version]
    with zipfile.ZipFile(path) as z:
        files={i.filename.removeprefix(NAME+'/'):i for i in z.infolist() if not i.is_dir()}
        marker=json.loads(z.read(files['portable.json']))
        require(marker['distribution']=='portable' and marker['version']==version and
                marker['sourceRevision']==pin['revision'] and marker['schemaVersion']==1,'Incorrect original marker')
        require(sorted(files)==sorted(marker['managedFiles']) and len(files)==pin['portableFiles'],'Original inventory')
        require(sha(z.read(files[MAIN]))==pin['main'] and EXE in files,'Wrong packaged entry')
        helper=z.read(files[HELPER])
        require(helper.replace(b'\r\n',b'\n')==tagged(version,'electron/portable-update-helper.ps1').replace(b'\r\n',b'\n'),'Tagged helper differs')
        return {name:sha(z.read(item)) for name,item in files.items()}
def check(version,folder,seven):
    inputs=SOURCES[version]
    assets={k:folder/('UEFN-Transaction-Manager-'+suffix) for k,suffix in [('portable','Portable.zip'),('installed','Installer.exe')]}
    for lane,f in assets.items():require(identify(f,lane)==version,'Wrong version')
    zipfiles=portable(assets['portable'],version)
    cfg=json.loads(tagged(version,'electron-builder.json'))
    require(cfg['appId']==APP_ID and cfg['nsis']['oneClick'] and not cfg['nsis']['perMachine'],'Installed identity')
    require(cfg['productName']==cfg['executableName']==cfg['nsis']['shortcutName']==NAME,'Shell identity')
    require(cfg['publish'][0]['url']==CHANNEL,'Unexpected stable provider')
    lock=json.loads(tagged(version,'package-lock.json'))['packages']['node_modules/electron-updater']
    with tempfile.TemporaryDirectory(prefix='utm-release-source-') as d:
        current=P(d)/'extracted'
        seven(assets['installed'],current)
        original={p.relative_to(current).as_posix():hash_file(p).hexdigest() for p in current.rglob('*') if p.is_file()}
        require(original=={k:h for k,h in zipfiles.items() if k!='portable.json'},'Installed payload differs from portable files')
        config=(current/FEED).read_text('utf-8')
        require('url: '+CHANNEL in config and 'updaterCacheDirName: uefn-entitlement-manager-updater' in config and 'publisherName:' not in config,'Provider mismatch')
        require(json.loads((current/'resources/app/package.json').read_bytes())['version']==version,'Wrong installed version')
        # An untrusted publisher name is never added to the real configuration.
        sig=subprocess.check_output(['pwsh','-NoProfile','-Command',
            '(Get-AuthenticodeSignature -LiteralPath $env:UTM_PUBLIC_ARCHIVE).Status.ToString()'],
            env=dict(os.environ,UTM_PUBLIC_ARCHIVE=str(assets['installed'])),text=True,timeout=45).strip()
        require(sig=='NotSigned','Review changed installer signature')
        return dict(version=version,source=inputs['revision'],appId=APP_ID,productName=NAME,
            nsis=cfg['nsis'],updaterVersion=lock['version'],updaterIntegrity=lock['integrity'],
            updaterConfigSha256=original[FEED],helperSha256=original[HELPER],
            shortcutIncludeSha256=sha(tagged(version,'electron/installer.nsh')),
            installedFileCount=len(original),installedBytes=sum(p.stat().st_size for p in current.rglob('*') if p.is_file()),
            portableFileCount=len(zipfiles),portableBytes=sum(i.file_size for i in zip_entries(assets['portable'])),
            installerSignature=sig,publisherConfigured=False,releaseBase=CHANNEL,
            installerSha512=base64.b64encode(hash_file(assets['installed'],'sha512').digest()).decode(),
            installerExecuted=False,assets={lane:dict(name=f.name,bytes=inputs[lane][1],sha256=inputs[lane][0]) for lane,f in assets.items()})
def zip_entries(file):
    with zipfile.ZipFile(file) as z:return z.infolist()
if __name__=='__main__':
    sys.path.insert(0,str(ROOT/'next/bridge'))
    from assemble import seven
    import argparse
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('seven', type=P)
    parser.add_argument('folder460', type=P)
    parser.add_argument('folder461', type=P)
    parser.add_argument('output', type=P)
    parser.add_argument('--folder432', type=P)
    args=parser.parse_args()
    require(sys.platform=='win32' and __debug__, 'Use Windows with assertions enabled.')
    tool=args.seven.resolve(strict=True)
    roots={'4.6.0':args.folder460, '4.6.1':args.folder461}
    if args.folder432:roots['4.3.2']=args.folder432
    receipts=[check(version,folder.resolve(strict=True),lambda s,t:seven(tool,s,t)) for version,folder in roots.items()]
    for k in ['appId','productName','nsis','updaterIntegrity','updaterConfigSha256','helperSha256','shortcutIncludeSha256']:
        require(all(r[k]==receipts[0][k] for r in receipts),'Compare changed field '+k)
    with args.output.open('x',encoding='utf-8',newline='\n') as out:
        out.write(json.dumps(receipts,indent=2)+'\n')
    for row in receipts:
        print(row['version'],row['installerSignature'],row['installedFileCount'],'installed files',row['installedBytes'],'bytes and identical portable payload plus marker.',flush=True)
