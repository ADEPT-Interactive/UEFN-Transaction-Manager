"""Produce a private offline SDK archive. No updater marker or installer."""
import hashlib, json, os, pathlib, subprocess, sys, tomllib, zipfile
P=pathlib.Path
binary=P(sys.argv[1])
desktop=binary.stem=="utm-desktop"
base=P("..") if desktop else P(".")
target=subprocess.check_output(["rustc","-vV"],text=True).split("host: ")[1].splitlines()[0]
version=tomllib.loads(P("Cargo.toml").read_text())["package"]["version"]
if desktop:
    assert hashlib.sha256(binary.read_bytes()).hexdigest()==json.loads(P("evidence/windows-gui.json").read_bytes())["sha256"].lower()
else:
    assert json.loads(subprocess.check_output([binary,"version"]))["version"]==version
audit=json.loads(P("dependencies.json").read_bytes())
if audit["lockSha256"]!=hashlib.sha256(P("Cargo.lock").read_bytes()).hexdigest():
    raise ValueError("Refresh the production dependency review before packaging")
home=P(os.environ.get("CARGO_HOME",P.home()/".cargo"))
out=P("target")/f"{binary.stem}-{version}-{target}-offline.zip"
with zipfile.ZipFile(out,"w",zipfile.ZIP_DEFLATED) as z:
    for file in [binary,base/"../LICENSE",P("README.md"),base/"CHECKPOINT.md",P("dependencies.json"),base/"CONTRACT.md",base/"LEGACY-BRIDGE.md"]:
        z.write(file,file.name)
    for pkg in audit["packages"]:
        crate=pkg["package"].replace(" v","-")
        licenses=list(home.glob("registry/src/*/"+crate+"/LICENSE*"))
        if not licenses: raise ValueError("Review notices for "+crate)
        for lic in licenses:
            if lic.is_file():z.write(lic,"licenses/"+crate+"/"+lic.name)
    docs=P(subprocess.check_output(["rustc","--print","sysroot"],text=True).strip())/"share/doc/rust"
    z.write(docs/"COPYRIGHT-library.html","licenses/COPYRIGHT-library.html")
    for file in sorted((docs/"licenses").glob("*")):
        if file.is_file(): z.write(file,"licenses/"+file.name)
with zipfile.ZipFile(out) as z:
    assert z.testzip() is None and z.read(binary.name)==binary.read_bytes()
    print(json.dumps(dict(path=str(out),bytes=out.stat().st_size,unpacked=sum(i.file_size for i in z.infolist()),
                          sha256=hashlib.sha256(out.read_bytes()).hexdigest())))
