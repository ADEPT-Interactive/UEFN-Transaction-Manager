"""Compatibility export tests. Ordinary comparison uses the maintained Studio UI Automation gate."""
import hashlib,json,os,pathlib,shutil,subprocess,sys,tempfile,time,zipfile
import psutil
P=pathlib.Path
archive=P(sys.argv[1])
native=P("studio/target/release/utm-desktop.exe").resolve()
if not any(k in sys.argv for k in ("--bridge","--export")):
    raise SystemExit(subprocess.call([sys.executable, P(__file__).resolve().parents[1]/"studio/benchmark.py",*sys.argv[1:]]))
def rehearse(root,exe):
    profile=root/"profile-legacy-export"
    profile.mkdir()
    project=profile/"Aurora"
    (project/"Content").mkdir(parents=True)
    descriptor=project/"Aurora.uefnproject"
    descriptor.write_text(json.dumps({"title":"Aurora","plugins":[{"name":"Aurora","bIsRoot":True}]}))
    shutil.copyfile("tests/static.fixture",project/"Content/managed_transactions.verse")
    env={k:os.environ[k] for k in ["SystemRoot","SystemDrive","WINDIR","COMSPEC","PROCESSOR_ARCHITECTURE","NUMBER_OF_PROCESSORS","PATHEXT"] if k in os.environ}
    env.update({k:str(profile) for k in ["APPDATA","LOCALAPPDATA","TEMP","TMP","USERPROFILE","HOME","UEM_AGENT_HOME"]})
    env.update(PATH=os.path.join(env["SystemRoot"],"System32"),UEM_TEST_MODE="1",UEM_TEST_NO_GLOBAL_UEFN_PROBE="1",UEM_TEST_AUTO_CONFIRM="1",UEM_TEST_HIDDEN="1")
    args=[f"--user-data-dir={profile/'data'}","--disable-background-networking","--project",descriptor]
    prefs=profile/"preferences.json"
    source=project/"Content/managed_transactions.verse"
    env.update(UTM_TEST_CONTENT=str(source.parent),UTM_TEST_RESULT=str(prefs))
    if "--bridge" in sys.argv:
        recovery=root/"private-recovery"
        env.update(UTM_TEST_RECOVERY=str(recovery),UTM_TEST_PROJECT=str(descriptor))
    if "--bridge" in sys.argv and "--extracted" not in sys.argv:
        from private_bridge import swap
        p=swap(root,exe,args,env)
    else:
        p=subprocess.Popen([exe,*args],env=env,cwd=profile,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    proc=psutil.Process(p.pid)
    try:
        deadline=time.monotonic()+90
        while time.monotonic()<deadline and p.poll() is None:
            err=prefs.with_suffix(".json.error")
            if err.exists():raise RuntimeError(err.read_text())
            if prefs.exists():break
            pidfile=profile/"preferences.json.pid"
            if pidfile.exists() and not (profile/"observed").exists():
                child=psutil.Process(int(pidfile.read_text()))
                assert child.ppid()==p.pid
                subprocess.run(["pwsh","-NoProfile","-File",P("tests/reopen.ps1").resolve(),recovery/"sidecar"/native.name,recovery/"journal/native.snapshot",source,P("studio/target/"+("nsis" if "--extracted" in sys.argv else "portable" if "--bridge" in sys.argv else "export")+"-migration").resolve(),str(child.pid)],check=True,timeout=45)
                (profile/"observed").touch()
            resumed=profile/"preferences.json.resume"
            if resumed.exists() and not (profile/"editable").exists():
                child=psutil.Process(int(resumed.read_text()))
                assert child.ppid()==p.pid
                subprocess.run(["pwsh","-NoProfile","-File",P("tests/resume.ps1").resolve(),recovery/"sidecar"/native.name,recovery/"journal/native.snapshot",descriptor,P("studio/target/"+("nsis" if "--extracted" in sys.argv else "portable" if "--bridge" in sys.argv else "export")+"-migration").resolve(),str(child.pid)],check=True,timeout=20)
                (profile/"editable").touch()
            time.sleep(.15)
        assert prefs.exists(),"No export"
        if "--bridge" in sys.argv:
            result=json.loads(prefs.read_bytes())
            assert result["launch"]=="reviewed" and result["resumed"] and (profile/"editable").exists(),result
            cli=recovery/"sidecar/utm.exe"
            journal=recovery/"journal"
            assert result["verse"]==hashlib.sha256(source.read_bytes()).hexdigest()
            assert result["snapshot"]==hashlib.sha256((journal/"native.snapshot").read_bytes()).hexdigest()
            assert p.poll() is None
            subprocess.check_output([cli,"handoff","rollback",journal])
            subprocess.check_output([cli,"handoff","recover",journal,root/"recovered"])
            assert (root/"recovered/preferences.json").read_bytes()==(recovery/"export/preferences.json").read_bytes()
            assert (root/"recovered/original.verse").read_bytes()==source.read_bytes()
            print("Verified private bridge export, staging, DPAPI approval, editable launch, revocation and rollback. Exact source and preferences recovered.")
            return
        print("Actual 4.6.1 storage fields:",sorted(json.loads(prefs.read_bytes())))
        args=[root/"journal",source,prefs,exe]
        cli=P("target/release/utm.exe").resolve()
        package=root/"package"
        package.mkdir()
        files={}
        for binary in [native,cli,native.with_name("WebView2Loader.dll")]:
            blob=binary.read_bytes()
            files[binary.name]=dict(size=len(blob),sha256=hashlib.sha256(blob).hexdigest())
            (package/binary.name).write_bytes(blob)
        manifest=package/"native.json"
        manifest.write_text(json.dumps(dict(format="utm.native.2",loader="dynamic",lane="windows-portable",version=json.loads(subprocess.check_output([cli,"version"]))["version"],arch="x86_64",files=files)))
        stage=root/"sidecar"
        pin=hashlib.sha256(manifest.read_bytes()).hexdigest()
        subprocess.check_output([cli,"handoff","stage-client",stage,"windows-portable",exe,manifest,pin])
        cli=stage/cli.name
        for action in ("prepare","verify"):
            result=json.loads(subprocess.check_output([cli,"handoff",action,*args]))
            print(action,result["state"],result.get("conflicts",[]))
        saved=json.loads((root/"journal/native.snapshot").read_bytes())
        assert saved["preferences"]==json.loads(prefs.read_bytes())
        assert saved["catalog"]==json.loads(subprocess.check_output([cli,"export",source]))
        assert result["state"]=="reopened" and result["launch"]=="legacy"
        subprocess.run(["node","tests/review.cjs",stage,args[0],source,prefs,exe,pin,P("studio/target/"+("nsis" if "--extracted" in sys.argv else "portable" if "--bridge" in sys.argv else "export")+"-migration").resolve()],check=True,timeout=85,env={**os.environ,"LOCALAPPDATA":str(profile),"APPDATA":str(profile)})
        assert p.poll() is None
        subprocess.check_output([cli,"handoff","rollback",args[0]])
        subprocess.check_output([cli,"handoff","recover",args[0],root/"recovered"])
        assert (root/"recovered/preferences.json").read_bytes()==prefs.read_bytes()
        assert (root/"recovered/original.verse").read_bytes()==source.read_bytes()
        print("Preserved both documents, rolled back and recovered byte-for-byte")
        return
    finally:
        if p.poll() is None:
            children=proc.children(recursive=True)
            p.terminate()
            p.wait(timeout=10)
            for child in children:
                try:
                    if child.is_running():child.terminate()
                except psutil.NoSuchProcess:pass
            psutil.wait_procs(children,timeout=5)
extracted="--extracted" in sys.argv
expected="4cf993b12f060151782b61673b44be3d52c5363cf64af91a7ad8eb73913a66aa" if extracted else "18c7823eaee9b8ac68b077b3eaf6838a307fd59b5bbc9b6b3af69d7af46d83dc"
with archive.open("rb") as f:
    assert hashlib.file_digest(f,"sha256").hexdigest()==expected
with tempfile.TemporaryDirectory(prefix="utm-compare-") as temp:
    root=P(temp)
    base=root/"UEFN Transaction Manager"
    if extracted:
        assert "--bridge" in sys.argv
        tool=P(sys.argv[sys.argv.index("--extracted")+1]).resolve(strict=True)
        base.mkdir()
        result=subprocess.run([tool,"x",archive,"-o"+str(base),"-y"],capture_output=True,timeout=120)
        assert result.returncode in (0,1) and b"ERROR" not in result.stdout+result.stderr
        files=[p for p in base.rglob("*") if p.is_file()]
        assert len(files)==146 and sum(p.stat().st_size for p in files)==349843585
        print("Extracted 146 installed-channel payload files, 349843585 bytes. NSIS registration was not run.")
    else:
        with zipfile.ZipFile(archive) as z:
            z.extractall(root)
    app=base/"resources/app/dist-electron/main.cjs"
    body=app.read_bytes()
    assert body.count(b"updateManager.check(false)")==1
    app.write_bytes(body.replace(b"updateManager.check(false)",b"Promise.resolve()"))
    old=base/"UEFN Transaction Manager.exe"
    if "--bridge" in sys.argv:
        from private_bridge import build
        rehearse(root,build(root,base,native,extracted))
        sys.exit(0)
    if "--export" in sys.argv:
        marker=b" renderer ready: bodyText="+bytes([36])+b"{result.bodyText}"+bytes([96])+b");"
        assert body.count(marker)==1
        shutil.copyfile("bridge/export.cjs",app.with_name("export.cjs"))
        app.write_bytes(app.read_bytes().replace(marker,marker+b"""
        if(expectedMode==="dashboard" && process.env.UEM_TEST_MODE==="1"){
          const origin=new URL(target.webContents.getURL()).origin;
          setTimeout(async()=>{
            try{
              await require('./export.cjs').exportDraft(target.webContents,origin,process.env.UTM_TEST_CONTENT,process.env.UTM_TEST_RESULT);
            }catch(e){require("node:fs").writeFileSync(process.env.UTM_TEST_RESULT+".error",String(e.message).slice(0,90));}
          },1600);
        }
        """))
        rehearse(root,old)
        sys.exit(0)
