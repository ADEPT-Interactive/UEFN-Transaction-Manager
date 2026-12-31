"""Private staged migration. Only the operator-built CLI is executed."""
import hashlib, json, pathlib, subprocess, sys, tempfile, zipfile
P=pathlib.Path
sys.path.insert(0,str(P(__file__).resolve().parents[1]))
from package_native import requires_webview_loader
cli=P("target/release/utm.exe").resolve()
gui=P("studio/target/release/utm-desktop.exe").resolve()
def sha(data):
    return hashlib.sha256(data).hexdigest()
def run(*args, fail=False, exe=cli):
    p=subprocess.run([exe,"handoff",*args],capture_output=True,timeout=30)
    if fail:
        assert p.returncode==2, p
        return
    assert p.returncode==0,p.stderr
    out=json.loads(p.stdout)
    assert out["launch"]=="legacy"
    return out["state"]
with tempfile.TemporaryDirectory() as d:
    root=P(d)
    pkg=root/"package"
    pkg.mkdir()
    files={}
    # Neither a filename in update metadata nor an overlay is an import.
    assert not requires_webview_loader(cli.read_bytes()+b"WebView2Loader.dll\x00")
    dynamic=requires_webview_loader(gui.read_bytes())
    loader_path=gui.with_name("WebView2Loader.dll")
    if dynamic:
        assert sha(loader_path.read_bytes())=="86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5"
    else:
        assert not loader_path.exists(),"Unexpected DLL beside statically linked build"
    print("Packaging", "pinned WebView2 loader" if dynamic else "statically linked WebView2 loader")
    for binary in [gui,cli]+([loader_path] if dynamic else []):
        b=binary.read_bytes()
        files[binary.name]=dict(size=len(b),sha256=sha(b))
        (pkg/binary.name).write_bytes(b)
    version=json.loads(subprocess.check_output([cli,"version"]))["version"]
    for mode in ["installed","portable"]:
        lane="windows-"+mode
        home=root/mode
        home.mkdir()
        old=home/"UEFN Transaction Manager.exe"
        old.write_bytes(b"disposable legacy sentinel")
        marker=home/"portable.json"
        if mode=="portable":
            if len(sys.argv)>1:
                archive=P(sys.argv[1])
                with archive.open("rb") as f:
                    assert hashlib.file_digest(f,"sha256").hexdigest()=="18c7823eaee9b8ac68b077b3eaf6838a307fd59b5bbc9b6b3af69d7af46d83dc"
                with zipfile.ZipFile(archive) as z:
                    for path in [marker,old]:
                        path.write_bytes(z.read("UEFN Transaction Manager/"+path.name))
            else:
                marker.write_text(json.dumps(dict(distribution="portable",version="4.6.0",schemaVersion=1,managedFiles=[old.name])))
        before=sha(old.read_bytes())
        manifest=pkg/"manifest.json"
        manifest.write_text(json.dumps(dict(format="utm.native.2",loader="dynamic" if dynamic else "linked",version=version,lane=lane,arch="x86_64",files=files)))
        pin=sha(manifest.read_bytes())
        stage=root/(mode+"-stage")
        args=["stage-client",stage,lane,old,manifest]
        run(*args,"0"*64,fail=True)
        run("stage-client",stage,"windows-"+("portable" if mode=="installed" else "installed"),old,manifest,pin,fail=True)
        (pkg/gui.name).write_bytes(b"tampered")
        run(*args,pin,fail=True)
        assert not stage.exists()
        (pkg/gui.name).write_bytes(gui.read_bytes())
        loader=pkg/"WebView2Loader.dll"
        loader.write_bytes(b"unexpected library")
        run(*args,pin,fail=True)
        assert not stage.exists()
        if dynamic:loader.write_bytes(loader_path.read_bytes())
        else:loader.unlink()
        assert run(*args,pin)=="staged"
        if dynamic:assert sha((stage/loader.name).read_bytes())==files[loader.name]["sha256"]
        else:assert not (stage/loader.name).exists()
        run(*args,pin,fail=True)
        for name in ["static","storefront","dynamic","legacy-preset"]:
            saved=root/(mode+"-"+name)
            custom=name=="legacy-preset"
            src=home/("AlpineShop.verse" if custom else "source.verse")
            src.write_bytes(P("tests",name+".fixture").read_bytes())
            prefs=home/"prefs.json"
            if custom:
                raw=json.loads(P('tests/legacy-preset.json').read_bytes())
                raw.pop('schemaVersion')
                prefs.write_text(json.dumps(raw))
                wrong=home/'Other.verse'
                wrong.write_bytes(src.read_bytes())
                run('prepare',root/(mode+'-wrong-target'),wrong,prefs,old,fail=True,exe=stage/cli.name)
            else:prefs.write_text(json.dumps({"config":{"generateStorefrontBinding":name=="storefront"}}))
            def launch(action,*a,fail=False):
                return run(action,saved,*a,fail=fail,exe=stage/cli.name)
            inputs=[src,prefs,old]
            assert launch("prepare",*inputs)=="staged"
            assert launch("verify",*inputs)=="reopened"
            launch("verify",*inputs)
            snap=saved/"native.snapshot"
            original=snap.read_bytes()
            snap.write_bytes(original[:-1])
            launch("verify",*inputs,fail=True)
            snap.write_bytes(original)
            launch("rollback")
            launch("verify",*inputs,fail=True)
            restored=root/(mode+"-"+name+"-restored")
            launch("recover",restored)
            assert (restored/"original.verse").read_bytes()==src.read_bytes()
            assert (restored/"preferences.json").read_bytes()==prefs.read_bytes()
            assert sha(old.read_bytes())==before
            print(lane,name,"verified, torn snapshot rejected, rolled back, restored")

