"""Local-only install protocol fixture. No registry, shortcuts, updater, signing or live client."""
import base64,hashlib,json,os,pathlib,shutil,subprocess,sys,tempfile
P=pathlib.Path
compiler=P(sys.argv[1]).resolve(strict=True)
desktop=P("desktop/target/release/utm-desktop.exe").resolve(strict=True)
assert hashlib.sha256(desktop.read_bytes()).hexdigest()==json.loads(P("desktop/evidence/windows-gui.json").read_bytes())["sha256"].lower()
with tempfile.TemporaryDirectory(prefix="utm-private-") as folder:
    root=P(folder)
    env=dict(os.environ,USERPROFILE=folder,APPDATA=folder,LOCALAPPDATA=folder,TEMP=folder,TMP=folder)
    def run(*args):
        return subprocess.run(args,env=env,cwd=root,timeout=45,check=True,capture_output=True)
    old=root/"Programs"/"UEFN Transaction Manager"
    old.mkdir(parents=True)
    current=old/"UEFN Transaction Manager.exe"
    current.write_bytes(b"synthetic old client")
    state=root/"settings.json"
    state.write_bytes(b'{"example":true}')
    original=[p.read_bytes() for p in (current,state)]
    shutil.copyfile(desktop,root/"candidate.exe")
    name="UEFN-Transaction-Manager-Setup-5.0.0-dev.5.exe"
    # A unique temporary directory is compiled into each test binary.
    # Refuse to run if the sentinel is missing or the destination already exists.
    (root/"fixture-only").touch()
    script=r'''
Unicode true
Name "UTM private test"
OutFile "@NAME@"
RequestExecutionLevel user
SilentInstall silent
SetCompressor /SOLID lzma
Section
  IfFileExists "@ROOT@\fixture-only" +2 0
  Goto refuse
  IfFileExists "@ROOT@\candidate\utm-desktop.exe" refuse 0
  SetOutPath "@ROOT@\candidate"
  SetOverwrite off
  File /oname=utm-desktop.exe "candidate.exe"
  IfErrors refuse
  IfFileExists "@ROOT@\candidate\utm-desktop.exe" done refuse
refuse:
  SetErrorLevel 23
  Quit
done:
SectionEnd
'''
    (root/"test.nsi").write_text(script.replace("@ROOT@",folder.replace("$","$$")).replace("@NAME@",name),encoding="utf-8-sig")
    run(compiler,"/V2","test.nsi")
    setup=root/name
    def digest(data):
        return base64.b64encode(hashlib.sha512(data).digest()).decode()
    blob=setup.read_bytes()
    entry=dict(url=name,size=len(blob),sha512=digest(blob))
    feed=dict(version="5.0.0-dev.5",path=name,sha512=entry["sha512"],files=[entry])
    (root/"latest.yml").write_text(json.dumps(feed))
    def verify(data):
        info=json.loads((root/"latest.yml").read_bytes())["files"][0]
        return info["url"]==name and len(data)==info["size"] and digest(data)==info["sha512"]
    assert verify(blob) and not verify(blob[:-1]+bytes([blob[-1]^1]))
    run(setup,"/S","--updated")
    installed=root/"candidate"/"utm-desktop.exe"
    assert installed.read_bytes()==desktop.read_bytes()
    try:
        run(setup,"/S","--updated")
    except subprocess.CalledProcessError as e:
        assert e.returncode==23
    else:
        raise AssertionError("duplicate install should refuse")
    assert installed.read_bytes()==desktop.read_bytes()
    installed.unlink()
    assert not installed.exists() and original==[p.read_bytes() for p in (current,state)]
    print(json.dumps(dict(privateInstallerBytes=len(blob),candidateBytes=len(desktop.read_bytes()),
        tamperRejected=True,duplicateRefused=True,oldFilesPreserved=True)))
