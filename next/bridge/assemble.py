"""Create a private, offline legacy upgrade candidate. Never run or register the installed package.
The normal payload contains no test approval hooks or test automation. The legacy archive is hash pinned.
"""
from pathlib import Path as P
import argparse,base64,hashlib,json,os,re,shutil,subprocess,sys,tempfile,zipfile
NEXT=P(__file__).resolve().parents[1]
ROOT=NEXT.parent
# Numeric protocol fixture required by stable 4.x clients. This is never a public version.
BUILD="5.0.0"
TAG="6f5d504dcd8bba5c438b82d014b314b11f49ae01"
SETUP="4cf993b12f060151782b61673b44be3d52c5363cf64af91a7ad8eb73913a66aa"
ZIP="18c7823eaee9b8ac68b077b3eaf6838a307fd59b5bbc9b6b3af69d7af46d83dc"
EXE="UEFN Transaction Manager.exe"
OFFLINE='http://127.0.0.1:1/utm-test-only/'
FEED='provider: generic\nurl: {}\nupdaterCacheDirName: uefn-entitlement-manager-updater\n'
ONLINE='https://updates.adeptinteractive.net/uem/stable/'
MODULES=['entry','host','payload','review','resume','transition','export','authorization']
def sha(data):return hashlib.sha256(data).hexdigest()
def digest(path,kind='sha256'):
    with path.open('rb') as f:return hashlib.file_digest(f,kind)
def old(path):return subprocess.check_output(['git','show',TAG+':'+path],cwd=ROOT)
def check(condition,message):
    if not condition:raise ValueError(message)
def seven(tool,archive,where):
    check(not where.exists(),'Extraction path must be new')
    where.mkdir()
    r=subprocess.run([tool,'x',archive,'-o'+str(where),'-y'],capture_output=True,timeout=160)
    check(r.returncode in (0,1) and b'ERROR' not in r.stdout+r.stderr,'Cannot inspect installer')
def binaries():
    desk=NEXT/'studio/target/release'
    dll=desk/'WebView2Loader.dll'
    check(digest(dll).hexdigest()=="86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5","Unknown WebView loader")
    return [NEXT/'target/release/utm.exe',desk/'utm-desktop.exe',dll]
def add_notices(base,info):
    # Use the same locked inputs as the portable Rust pair. Keep documents outside
    # the executable-only directory checked before the first native process.
    sys.path.insert(0,str(NEXT))
    from package_native import assemble as native,pack_archive
    from release_build import source_id
    compiler=subprocess.check_output(['rustc','-vV'],text=True)
    target=compiler.split('host: ')[1].splitlines()[0]
    check(target=='x86_64-pc-windows-gnu','The private migration package requires the reviewed dynamic Windows build')
    inputs=source_id()
    files,pin,binaries=native(target,inputs,compiler)
    pair=json.loads((NEXT/'target/native-package.json').read_bytes())
    check(pair.get('inputSha256')==inputs==source_id(),'Rebuild the native package after a source change')
    archive=NEXT/'target'/pair['name']
    check(pair.get('release') is False and pair['target']==target and
          archive.parent==NEXT/'target' and archive.name=='utm5-private-'+target+'-'+pair['sha256'][:16]+'.zip'
          and pair['manifestSha256']==pin and pair['binaries']==binaries
          and sha(pack_archive(files,True))==pair['sha256']==digest(archive).hexdigest(),
          'Rebuild and exercise the native archive before including it in a private bridge')
    check(info['files']=={n:dict(size=v['bytes'],sha256=v['sha256']) for n,v in binaries.items()},'Changed executable during assembly')
    folder=base/'resources/utm5-attribution'
    folder.mkdir()
    entries={}
    for name,data in sorted(files.items()):
        if name in ('LICENSE','DEPENDENCIES.md') or name.startswith(('licenses/','audit/')):
            path=folder/name
            path.parent.mkdir(parents=True,exist_ok=True)
            with path.open('xb') as f:f.write(data)
            entries[name]=sha(data)
    check({'LICENSE','licenses/crates.txt','licenses/rust/MIT.txt','audit/studio.lock','audit/core.lock'}<=entries.keys(),'Missing native attributions')
    return dict(pairManifest=pin,pairSha256=pair['sha256'],attribution=entries)
def verify_notices(base,receipt):
    folder=base/'resources/utm5-attribution'
    actual={p.relative_to(folder).as_posix():digest(p).hexdigest() for p in folder.rglob('*') if p.is_file()}
    check(actual and actual==receipt['attribution'],'Changed native notices')
def verify_metadata(read,paths,lane,revision):
    check(re.fullmatch('[0-9a-f]{40}',revision) and revision!=TAG,'Missing fixture revision')
    expected={'version':BUILD,'sourceRevision':revision}
    check(json.loads(read('resources/app/version.json'))==expected and
          json.loads(read('resources/app/package.json'))['version']==BUILD,'Host version record mismatch')
    check(read('resources/app-update.yml')==FEED.format(OFFLINE).encode(),'Private updater configuration changed')
    if lane=='windows-portable':
        marker=json.loads(read('portable.json'))
        managed=marker.pop('managedFiles',[])
        check(marker==dict(expected,distribution='portable',schemaVersion=1) and sorted(managed)==sorted(paths),
              'Incorrect portable identity or managed file list')
    else:check(lane=='windows-installed' and 'portable.json' not in paths,'Installed host contains a portable marker')
def verify_folder(base,lane,revision):
    paths=[p.relative_to(base).as_posix() for p in base.rglob('*') if p.is_file()]
    verify_metadata(lambda name:(base/name).read_bytes(),paths,lane,revision)
def embed(base,lane,source):
    check(base.name in ['UEFN Transaction Manager','win-unpacked'] and not (base/'native').exists(),'Expected a fresh archive copy')
    app=base/'resources/app'
    scripts=app/'dist-electron'
    target=scripts/'main.cjs'
    payload=base/'native'
    payload.mkdir()
    inputs=binaries()
    info=dict(format='utm.native.2',lane=lane,version=json.loads(subprocess.check_output([inputs[0],'version']))['version'],loader='dynamic',arch='x86_64',files={})
    for file in inputs:
        check(file.is_file() and not file.is_symlink() and file.read_bytes()[:2]==b'MZ','Expected a regular Windows binary')
        out=payload/file.name
        shutil.copyfile(file,out)
        info['files'][file.name]=dict(size=out.stat().st_size,sha256=digest(out).hexdigest())
    attribution=add_notices(base,info)
    raw=json.dumps(info,separators=(',',':'),sort_keys=True).encode()
    pin=sha(raw)
    (payload/'native.json').write_bytes(raw)
    for name in MODULES:
        path=name+'.cjs'
        check(not (scripts/path).exists(),'Unexpected legacy module collision')
        shutil.copyfile(NEXT/'bridge'/path,scripts/path)
    # Only integrate at the tagged, authenticated dashboard boundary. Keep legacy project setup,
    # identity, launcher, renderer, manual fallbacks and legacy recovery features intact.
    # The initial renderer can be visible while it is still populating storage.
    # In the pinned application subscribeCatalog runs after catalogReady and the
    # local preferences effect. The marker only delays a prompt, never grants trust.
    renderer=app/'dist/assets/index-DMJ_e1E3.js'
    raw=renderer.read_bytes()
    hook=b'subscribeCatalog(e){let t=new AbortController;'
    check(raw.count(hook)==1 and raw.count(b'.subscribeCatalog(')==1 and b'if(Ie)return G.subscribeCatalog(' in raw,'Tagged catalog ready hook changed')
    renderer.write_bytes(raw.replace(hook,hook+b'document.documentElement.dataset.utmCatalogReady="loaded";'))
    original=target.read_bytes()
    needle=b'await validateVisibleRenderer(target, "dashboard");'
    check(original.count(needle)==1,'The dashboard integration point changed')
    body=original
    start=body.index(b'updateManager = new UpdateManager(')
    end=body.index(b'updateManager.initialize();',start)+len(b'updateManager.initialize();')
    # This private build has NO update provider. Never contact a production feed, even from the menu.
    body=body[:start]+b'updateManager = null;'+body[end:]
    check(body.count(b'if (!showcaseMode) void updateManager.check(false);')==1,'Unexpected private update path')
    body=body.replace(b'if (!showcaseMode) void updateManager.check(false);',b'')
    dashboard=b'await target.loadURL(bridgeSession.appUrl);'
    check(body.count(dashboard)==1,'Dashboard navigation changed')
    selection=b"""
    const retained=require('./entry.cjs');
    const selection=showcaseMode?{filename:null,review:false}:await retained.chooseTarget({
      target,project:verified.projectFile,content:verified.contentDirectory,dialog:import_electron.dialog
    });
    await target.loadURL(retained.dashboardURL(bridgeSession.appUrl,selection));"""
    body=body.replace(dashboard,selection)
    integrate=r"""
    {
      const ownerSession = bridgeSession;
      const canTransfer = () => !target.isDestroyed() && mainWindow === target &&
        bridgeSession === ownerSession && !targetContext.retiring && !appHasUnsavedChanges && !shutdownStarted &&
        targetContext.mode === 'dashboard' && targetContext.dashboardOrigin === new URL(ownerSession.appUrl).origin;
      setTimeout(async () => {
        if (!selection.review || !canTransfer()) return;
        try {
          await require('./entry.cjs').offer({
            target,descriptor:verified.projectFile,content:verified.contentDirectory,origin:targetContext.dashboardOrigin,expectedTarget:selection.filename,
            legacy:process.execPath,lane:'LANE',pin:'PIN',userData:import_electron.app.getPath('userData'),
            stillCurrent:canTransfer,dialog:import_electron.dialog,finish:shutdownAndQuit,
            stopBridge:async()=>{if(!canTransfer())throw Error('Project changed');await stopOwnedProcessesForUpdate()}
          });
        } catch { if(!target.isDestroyed())target.setEnabled(true); diagnostic('Optional UTM 5 review unavailable.'); }
      },0);
    }
    """.replace('LANE',lane).replace('PIN',pin).encode()
    target.write_bytes(body.replace(needle,needle+integrate))
    package=app/'package.json'
    record=json.loads(package.read_bytes())
    check(record['version']=='4.6.1','Unexpected host version')
    revision=source['revision']
    version=app/'version.json'
    check(json.loads(version.read_bytes())=={'version':'4.6.1','sourceRevision':TAG},'Unexpected archived version metadata')
    version.write_bytes((json.dumps(dict(version=BUILD,sourceRevision=revision),indent=2)+'\n').encode())
    provider=base/'resources/app-update.yml'
    check(provider.read_bytes()==FEED.format(ONLINE).encode(),'Archived updater configuration changed')
    provider.write_bytes(FEED.format(OFFLINE).encode())
    record['version']=BUILD
    package.write_text(json.dumps(record,indent=2),encoding='utf-8')
    marker=base/'portable.json'
    if lane=='windows-installed':check(not marker.exists(),'Installed payload contains a portable marker')
    else:
        m=json.loads(marker.read_bytes())
        check(m['schemaVersion']==1 and m['version']=='4.6.1' and m['distribution']=='portable','Wrong portable source')
        m.update(version=BUILD,managedFiles=sorted(f.relative_to(base).as_posix() for f in base.rglob('*') if f.is_file()))
        check(m.get('sourceRevision')==TAG,'Archived portable revision mismatch')
        m['sourceRevision']=revision
        marker.write_text(json.dumps(m,indent=2),encoding='utf-8')
    verify_folder(base,lane,revision)
    return dict(privateSource=source,sourceRevision=revision,privateUpdateUrl=OFFLINE,dashboardBefore=sha(raw),dashboardAfter=digest(renderer).hexdigest(),bridgeModules={m:digest(scripts/(m+'.cjs')).hexdigest() for m in MODULES},hostBase=TAG,hostMainBefore=sha(original),hostMainAfter=digest(target).hexdigest(),nativePackage=pin,**attribution,**info)
def runtime(toolcache,folder):
    env={k:v for k,v in os.environ.items() if k.upper() in ('SYSTEMROOT','WINDIR','PATH','PATHEXT','COMSPEC','PROCESSOR_ARCHITECTURE','NUMBER_OF_PROCESSORS','PROGRAMFILES','PROGRAMFILES(X86)','SYSTEMDRIVE','PROGRAMDATA')}
    env.update({k:str(folder) for k in ('APPDATA','LOCALAPPDATA','TEMP','TMP','USERPROFILE','HOME','XDG_CACHE_HOME')})
    env.update(ELECTRON_BUILDER_CACHE=str(toolcache),CSC_IDENTITY_AUTO_DISCOVERY='false',npm_config_offline='true',CI='true',
               HTTP_PROXY='http://127.0.0.1:1',HTTPS_PROXY='http://127.0.0.1:1',NO_PROXY='localhost,127.0.0.1')
    return env
def build_installed(args,base,output,receipts):
    # Feed the original, pinned NSIS settings and include to the builder that produced 4.6.1.
    staging=base.parent
    tools=args.tools.resolve(strict=True)
    compiler=tools/'node_modules/electron-builder/cli.js'
    check((tools/'package-lock.json').read_bytes().replace(b'\r\n',b'\n')==old('package-lock.json').replace(b'\r\n',b'\n'),'Tool lock mismatch')
    package=json.loads(old('package.json'))
    package.update(version=BUILD)
    for field in ['scripts','build']:package.pop(field,None)
    (staging/'package.json').write_text(json.dumps(package))
    cfg=json.loads(old('electron-builder.json'))
    check(cfg['appId']=='AD3PTInteractive.UEFNEntitlementManager' and cfg['nsis']['oneClick'] and not cfg['nsis']['perMachine'],'Unexpected installer identity')
    # Private update URLs are intentionally inert. Never publish or sign during rehearsal.
    cfg['publish']=[{'provider':'generic','url':OFFLINE}]
    cfg['directories']={'output':str(output)}
    cfg['electronVersion']='45.0.0'
    assets=staging/'electron/assets'
    assets.mkdir(parents=True)
    for path in ['electron/assets/uem-icon.ico','electron/installer.nsh']:(staging/path).write_bytes(old(path))
    config=staging/'private.json'
    config.write_text(json.dumps(cfg))
    env=runtime(args.cache.resolve(strict=True),staging)
    args_build=['node',compiler,'--projectDir',staging,'--config',config,'--prepackaged',base,'--win','nsis','--x64','--publish','never']
    subprocess.run(args_build,cwd=staging,env=env,check=True,timeout=360)
    archive=output/('UEFN-Transaction-Manager-Setup-'+BUILD+'.exe')
    inspect=staging/'inspected'
    seven(args.seven,archive,inspect)
    def files(p):return {x.relative_to(p).as_posix():digest(x).hexdigest() for x in p.rglob('*') if x.is_file()}
    orig=files(base); checked=files(inspect)
    verify_notices(inspect,receipts)
    verify_folder(inspect,receipts['lane'],receipts['sourceRevision'])
    check(orig==checked,'Unexpected differences in embedded NSIS files')
    shaw=base64.b64encode(digest(archive,'sha512').digest()).decode()
    yml=output/'latest.yml'
    check(archive.name in yml.read_text() and shaw in yml.read_text() and BUILD in yml.read_text(),'Incorrect private NSIS metadata')
    # Keep the builder sidecar for private diagnostics only. The handoff
    # allowlist in legacy_channel.py deliberately omits range metadata.
    sidecar=archive.with_suffix('.exe.blockmap')
    receipts.update(sha512=shaw,blockmapBytes=sidecar.stat().st_size,blockmapSha256=digest(sidecar).hexdigest(),
      installedPayloadFiles=len(checked),installedPayloadBytes=sum(f.stat().st_size for f in inspect.rglob('*') if f.is_file()),
      appId=cfg['appId'],nsis=cfg['nsis'],shortcutScript=digest(staging/'electron/installer.nsh').hexdigest(),
      registrationTested=False,installerExecuted=False)
    return archive
def assemble(args):
    installed=args.lane=='windows-installed'
    archive=args.input.resolve(strict=True)
    from provenance import stamp,checked_source
    source_path=args.source.resolve(strict=True)
    source=stamp(source_path,args.descriptor_sha256)
    check(digest(archive).hexdigest()==(SETUP if installed else ZIP),'Expected the verified 4.6.1 archive')
    destination=NEXT/'target'/('private-'+args.lane+'-'+digest(binaries()[1]).hexdigest()[:12])
    destination.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='utm-private-build-') as temp:
        stage=P(temp).resolve()
        if installed:
            base=stage/'win-unpacked'
            seven(args.seven,archive,base)
            check(sum(1 for f in base.rglob('*') if f.is_file())==146,'Unexpected installed payload')
        else:
            with zipfile.ZipFile(archive) as z:z.extractall(stage)
            base=stage/'UEFN Transaction Manager'
        receipts=embed(base,args.lane,source)
        receipts['distributionVersion']=BUILD
        receipts['publicUpdateEnabled']=False
        receipts['testOnly']=True
        output=destination/sha(json.dumps(receipts,sort_keys=True).encode())[:12]
        # Keep previous test packages immutable, including interrupted builds.
        if output.exists():
            output=output.with_name(output.name+'-'+os.urandom(4).hex())
        output.mkdir()
        if installed:out=build_installed(args,base,output,receipts)
        else:
            out=output/f'UEFN-Transaction-Manager-{BUILD}-Portable.zip'
            with zipfile.ZipFile(out,'w',zipfile.ZIP_DEFLATED,compresslevel=5) as z:
                for f in sorted(base.rglob('*')):
                    if f.is_file():
                        info=zipfile.ZipInfo(f.relative_to(stage).as_posix(),(2026,12,29,0,0,0))
                        info.create_system=0
                        info.external_attr=0x20
                        info.compress_type=zipfile.ZIP_DEFLATED
                        with f.open('rb') as src,z.open(info,'w') as dst:shutil.copyfileobj(src,dst,1024*1024)
            with zipfile.ZipFile(out) as z:
                prefix='UEFN Transaction Manager/'
                check(all(k.startswith(prefix) for k in z.namelist()) and len(set(z.namelist()))==len(z.namelist()),
                      'Invalid portable tree')
                verify_metadata(lambda key:z.read(prefix+key),[k[len(prefix):] for k in z.namelist()],args.lane,source['revision'])
                check({k:sha(z.read('UEFN Transaction Manager/resources/utm5-attribution/'+k)) for k in receipts['attribution']}==receipts['attribution'],'ZIP license mismatch')
                receipts.update(portableFiles=len(z.infolist()),portableExpandedBytes=sum(f.file_size for f in z.infolist()))
            marker=dict(version=BUILD,sourceRevision=source['revision'],filename=out.name,path=out.name,sha256=digest(out).hexdigest(),size=out.stat().st_size)
            (output/'portable-latest.json').write_text(json.dumps(marker))
        checked_source(source_path,args.descriptor_sha256)
        receipts.update(name=out.name,bytes=out.stat().st_size,sha256=digest(out).hexdigest())
        (output/'assembly.json').write_text(json.dumps(receipts,indent=2))
        print('Verified private assembly',out,receipts['sha256'],receipts['bytes'],flush=True)
if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('lane',choices=['windows-installed','windows-portable'])
    p.add_argument('input',type=P)
    p.add_argument('--source',type=P,required=True,help='Exact private archive produced by source_snapshot.py')
    p.add_argument('--descriptor-sha256',help='Use the reviewed checkout revision with this independent candidate.json digest')
    p.add_argument('--seven',type=P)
    p.add_argument('--tools',type=P)
    p.add_argument('--cache',type=P)
    assemble(p.parse_args())

