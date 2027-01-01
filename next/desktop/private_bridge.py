"""Private transitional archive. Must run inside compare.py's disposable directory."""
import hashlib,sys,json,os,shutil,subprocess,zipfile
from pathlib import Path as P
def build(root,base,native,installed=False):
    assert root.name.startswith('utm-compare-') and base.parent==root
    if not installed:shutil.copytree(base,root/'current')
    lane='windows-installed' if installed else 'windows-portable'
    app=base/'resources/app/dist-electron'
    for name in ('review.cjs','export.cjs','transition.cjs','resume.cjs','authorization.cjs','host.cjs','payload.cjs'):
        shutil.copyfile(P('bridge')/name,app/name)
    pkg=base/'native'
    pkg.mkdir()
    cli=P('target/release/utm.exe').resolve()
    files={}
    for binary in (native,cli,native.with_name("WebView2Loader.dll")):
        b=binary.read_bytes()
        files[binary.name]=dict(size=len(b),sha256=hashlib.sha256(b).hexdigest())
        (pkg/binary.name).write_bytes(b)
    info=dict(format='utm.native.2',loader='dynamic',lane=lane,version=json.loads(subprocess.check_output([cli,'version']))['version'],arch='x86_64',files=files)
    raw=json.dumps(info).encode()
    (pkg/'native.json').write_bytes(raw)
    pin=hashlib.sha256(raw).hexdigest()
    main=app/'main.cjs'
    needle=b' renderer ready: bodyText='+bytes([36])+b'{result.bodyText}'+bytes([96])+b');'
    assert main.read_bytes().count(needle)==1
    hook=b"""
    if(expectedMode==='dashboard' && process.env.UEM_TEST_MODE==='1'){
      const origin=new URL(target.webContents.getURL()).origin;
      setTimeout(async()=>{
        const io=require('node:fs'), file=process.env.UTM_TEST_RESULT;
        try{
          const result=await require('./transition.cjs').transition({
            wc:target.webContents,origin,project:process.env.UTM_TEST_PROJECT,content:process.env.UTM_TEST_CONTENT,
            root:process.env.UTM_TEST_RECOVERY,legacy:process.execPath,
            packageDir:require('node:path').join(require('node:path').dirname(process.execPath),'native'),
            lane:'windows-portable',pin:'PIN_DIGEST',
            onWindow:pid=>io.writeFileSync(file+'.pid',String(pid),{flag:'wx'}),
            confirm:()=>true
          });
          if(result.launch==='reviewed'){
            const {accept,resume}=require('./resume.cjs'),{capture}=require('./export.cjs')
            const root=process.env.UTM_TEST_RECOVERY,content=process.env.UTM_TEST_CONTENT
            const settings=require('node:path').join(root,'export','preferences.json')
            const cfg={root,project:process.env.UTM_TEST_PROJECT,legacy:process.execPath,
              lane:'windows-portable',pin:'PIN_DIGEST',
              unchanged:async()=>await capture(target.webContents,origin,content)===io.readFileSync(settings,'utf8')}
            const vault=require('./authorization.cjs')
            const trust=require('node:path').join(require('electron').app.getPath('userData'),'private-approvals')
            io.mkdirSync(trust,{recursive:true})
            cfg.receiptPin=accept(cfg,result)
            await vault.persist(trust,cfg,cfg.receiptPin)
            if(await vault.reopen(trust,cfg)!==cfg.receiptPin)throw Error('Approval unavailable')
            for(const change of [{receiptPin:'bad'},{pin:'bad'},{unchanged:async()=>false}]){
              if((await resume({...cfg,...change})).launch!=='legacy')throw Error('Unsafe route')
            }
            const marker=require('node:path').join(root,'opening.json')
            io.writeFileSync(marker,'interrupted',{flag:'wx'})
            if((await resume(cfg)).launch!=='legacy')throw Error('Crash guard bypassed')
            io.unlinkSync(marker)
            const opened=await vault.launch(trust,{...cfg,onWindow:pid=>io.writeFileSync(file+'.resume',String(pid),{flag:'wx'})})
            if(opened.launch!=='native'||io.existsSync(marker))throw Error('Could not open reviewed project')
            vault.revoke(trust,cfg)
            if((await vault.launch(trust,cfg)).launch!=='legacy')throw Error('Revoked approval allowed')
            result.resumed=true
          }
          io.writeFileSync(file,JSON.stringify(result),{flag:'wx'});
        }catch(e){io.writeFileSync(file+'.error',String(e.stderr||e.message).slice(0,300));}
      },1600);
    }
    """.replace(b'PIN_DIGEST',pin.encode())
    hook=hook.replace(b'windows-portable',lane.encode())
    main.write_bytes(main.read_bytes().replace(needle,needle+hook))
    if installed:
        assert not (base/"portable.json").exists()
        return base/"UEFN Transaction Manager.exe"
    version='5.0.0-bridge.1'
    marker=base/'portable.json'
    metadata=json.loads(marker.read_bytes())
    metadata.pop('sourceRevision',None)
    paths=sorted(f for f in base.rglob('*') if f.is_file())
    metadata.update(version=version,managedFiles=[f.relative_to(base).as_posix() for f in paths])
    marker.write_text(json.dumps(metadata))
    archive=root/f'UEFN-Transaction-Manager-{version}-Portable.zip'
    with zipfile.ZipFile(archive,'w',zipfile.ZIP_DEFLATED,compresslevel=1) as out:
        for f in paths:out.write(f,f.relative_to(root))
    with archive.open('rb') as f:digest=hashlib.file_digest(f,'sha256').hexdigest()
    (root/'portable-latest.json').write_text(json.dumps(dict(version=version,sha256=digest,filename=archive.name,path=archive.name,size=archive.stat().st_size)))
    shutil.copyfile('tests/private-feed.mjs',root/'feed.mjs')
    env=dict(os.environ,USERPROFILE=str(root),LOCALAPPDATA=str(root),APPDATA=str(root),TEMP=str(root),TMP=str(root))
    env['PSModulePath']=str(P(os.environ['SystemRoot'])/'System32/WindowsPowerShell/v1.0/Modules')
    for tag,revision in [('4.6.0','add0f1f7de4f288897981c9fcfd709113f3adeb1'),('4.6.1','6f5d504dcd8bba5c438b82d014b314b11f49ae01')]:
        for filename,target in [('electron/portableUpdate.ts','verify.mts'),('src/services/update.ts','update.mts')]:
            body=subprocess.check_output(['git','show',revision+':'+filename])
            (root/target).write_bytes(body.replace(b'../src/services/update.js',b'./update.mts'))
        subprocess.run(['node','feed.mjs',tag],cwd=root,env=env,check=True,timeout=160)
    return root/'stage-4.6.1'/base.name/'UEFN Transaction Manager.exe'

def swap(root,staged_exe,args,env,version='5.0.0-bridge.1'):
    """Apply the tagged helper only inside this one uniquely generated test root."""
    import psutil
    current=root/'current'
    # Parent directories are always freshly created by this rehearsal.
    # Use the exact helper bytes from the authenticated starting distribution.
    starting=json.loads((current/'portable.json').read_bytes())['version']
    revisions={'4.3.2':'7e2a2e3bff5729b1b3ae2899fe6984cd93ec75cf','4.6.0':'add0f1f7de4f288897981c9fcfd709113f3adeb1','4.6.1':'6f5d504dcd8bba5c438b82d014b314b11f49ae01'}
    assert starting in revisions
    cleanup=root/('stage-'+starting)
    target=current/staged_exe.name
    assert root.name.startswith('utm-compare-') and root.resolve().parent==P(os.environ['TEMP']).resolve()
    assert staged_exe.resolve()==cleanup/'UEFN Transaction Manager/UEFN Transaction Manager.exe'
    assert current.resolve()==root/'current' and target.is_file()
    assert P(env['TEMP']).resolve().parent==root
    before=(current/'portable.json').read_bytes()
    assert json.loads(before)['sourceRevision']==revisions[starting]
    sentinel=current/'untouched-test.txt'
    sentinel.write_text('synthetic carry-over')
    # The helper discards its own backup. Preserve a separate copy of all old files.
    shutil.copytree(current,root/'retained-legacy')
    helper=root/'tagged.ps1'
    shipped=current/'resources/app/electron/portable-update-helper.ps1'
    tagged=subprocess.check_output(['git','show',revisions[starting]+':electron/portable-update-helper.ps1'])
    assert shipped.is_file() and not shipped.is_symlink()
    body=shipped.read_bytes()
    assert body.replace(b'\r\n',b'\n')==tagged.replace(b'\r\n',b'\n')
    assert hashlib.sha256(body).hexdigest()=='03f8d9c398279ad1a96f1429cb01eca7a63e8813e8294b7c5efe4dc1045a55e3'
    helper.write_bytes(body)
    print('Using exact packaged',starting,'portable helper',hashlib.sha256(body).hexdigest(),flush=True)
    result=root/'update-result.json'
    plan=dict(currentRoot=str(current),stagedRoot=str(staged_exe.parent),processId=2147483646,
              relaunchPath=str(target),relaunchArguments=[subprocess.list2cmdline([str(a)]) for a in args],
              resultPath=str(result),cleanupRoot=str(cleanup))
    (root/'plan.json').write_text(json.dumps(plan))
    # Use the profile inherited by Start-Process. Do not depend on any shell profile.
    ps=P(env['SystemRoot'])/'System32/WindowsPowerShell/v1.0/powershell.exe'
    runner=subprocess.Popen([ps,'-NoProfile','-NonInteractive','-File',helper,'-PlanPath',root/'plan.json'],cwd=root,env=env)
    # Windows may spend over a minute starting the freshly copied executable.
    # Do not race TemporaryDirectory cleanup against the active helper.
    runner.wait()
    matches=[]
    for proc in psutil.process_iter(['pid','name','exe','ppid']):
        info=proc.info
        if info['ppid']==runner.pid and info['exe'] and P(info['exe'])==target:
            matches.append(proc)
    if len(matches)!=1:
        print("Helper result",json.loads(result.read_text(encoding="utf-8-sig")),flush=True)
        raise RuntimeError("Expected one test helper child")
    child=matches[0]
    try:
        assert runner.returncode==0 and json.loads(result.read_text(encoding='utf-8-sig'))['success']
        assert sentinel.read_text()=='synthetic carry-over'
        assert json.loads((current/'portable.json').read_bytes())['version']==version
        assert (root/'retained-legacy/portable.json').read_bytes()==before
        assert not cleanup.exists()
    except BaseException:
        for sub in child.children(recursive=True):sub.terminate()
        child.terminate()
        raise
    # The Windows helper, not Python, was the immediate parent. Keep a read/wait handle
    # through shutdown so a disappeared PID cannot be mistaken for a successful exit.
    import _winapi
    class Relaunched:
        pid=child.pid
        code=None
        handle=_winapi.OpenProcess(0x100000|0x1000,False,child.pid)
        def poll(self):
            if self.handle is None:return self.code
            if _winapi.WaitForSingleObject(self.handle,0)==_winapi.WAIT_TIMEOUT:return None
            self.code=_winapi.GetExitCodeProcess(self.handle)
            _winapi.CloseHandle(self.handle)
            self.handle=None
            return self.code
        def terminate(self):
            if self.poll() is None:child.terminate()
        def wait(self,timeout):
            if self.handle is not None and _winapi.WaitForSingleObject(self.handle,int(1000*timeout))==_winapi.WAIT_TIMEOUT:
                raise TimeoutError('Isolated host still running')
            return self.poll()
    print(f'Packaged helper replaced the disposable {starting} tree, preserved unmanaged bytes and relaunched the real host.')
    return Relaunched()
