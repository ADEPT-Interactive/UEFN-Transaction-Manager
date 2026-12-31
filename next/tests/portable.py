"""Exercise the 4.x verifier and helper locally with a synthetic profile and launcher."""
import hashlib, json, os, pathlib, shutil, subprocess, sys, tempfile, tomllib, zipfile

repo = pathlib.Path(__file__).resolve().parents[2]
binary = pathlib.Path(sys.argv[1]).resolve()
exe = "UEFN Transaction Manager.exe"
version = tomllib.loads((repo / "next/Cargo.toml").read_text("utf8"))["package"]["version"]
assert sys.platform == "win32"
with tempfile.TemporaryDirectory(prefix="utm5-private-") as tmp:
    root = pathlib.Path(tmp)
    env = dict(os.environ, USERPROFILE=tmp, APPDATA=tmp, LOCALAPPDATA=tmp, TEMP=tmp, TMP=tmp)
    def run(*args):
        subprocess.run(args,cwd=root,env=env,check=True,timeout=45)

    # Only redirect the TS module extension for Node's built-in type stripping.
    verifier = (repo/"electron/portableUpdate.ts").read_text(encoding="utf8")
    if "--stable" in sys.argv:
        verifier = subprocess.check_output(["git","show","add0f1f7de4f288897981c9fcfd709113f3adeb1:electron/portableUpdate.ts"],cwd=repo).decode()
        env["PSModulePath"] = str(pathlib.Path(os.environ["SystemRoot"])/"System32/WindowsPowerShell/v1.0/Modules")
    (root/"verify.mts").write_text(verifier.replace("../src/services/update.js","./update.mts"),encoding="utf8")
    shutil.copy(repo/"src/services/update.ts",root/"update.mts")
    (root/"check.mjs").write_text("""
import * as u from './verify.mts';
import {compareSemver} from './update.mts';
import {readFileSync} from 'node:fs';
import {writeFileSync} from 'node:fs';
import {createServer} from 'node:http';
import assert from 'node:assert/strict';
const meta=readFileSync('portable-latest.json');
const name=JSON.parse(meta).filename;
const server=createServer((req,res)=>{
    if(req.url==='/portable-latest.json') res.end(meta);
    else if(req.url==='/'+name) res.end(readFileSync(name));
    else res.writeHead(404).end();
});
await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
try {
const root='http://127.0.0.1:'+server.address().port+'/';
const manifest=u.parsePortableUpdateManifest(await (await fetch(root+'portable-latest.json')).json());
for(const v of ['4.6.0','4.6.1']) assert.equal(compareSemver(manifest.version,v),1);
const url=u.portableUpdateUrl(root,manifest);
assert.equal(url,root+name);
const archivePath='download.zip';
writeFileSync(archivePath,new Uint8Array(await (await fetch(url)).arrayBuffer()));
const extractTo='stage';
await assert.rejects(u.verifyPortableDownload({archivePath,manifest:{...manifest,sha256:'0'.repeat(64)},extractTo}),/SHA-256/);
await assert.rejects(u.verifyPortableDownload({archivePath,manifest,extractTo}),/valid portable marker/);
} finally { server.close(); }
""")
    # A disposable stand-in for the future persistent window, never distributed.
    (root/"fixture.rs").write_text("""
fn main() {
    let out=std::process::Command::new("./utm.exe").arg("version").output().unwrap();
    assert!(out.status.success());
    std::fs::write("started.json",out.stdout).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2400));
}
""")
    run("rustc","--edition=2021","fixture.rs")
    current = root/"current"
    current.mkdir()
    shutil.copy(binary,current/exe)
    (current/"keep.txt").write_text("mine")
    def marker(v,files):
        return json.dumps(dict(distribution="portable",schemaVersion=1,version=v,managedFiles=files))
    old = marker("4.6.0",[exe,"portable.json"])
    (current/"portable.json").write_text(old)
    for crash in [True,False]:
        archive = root/("UEFN-Transaction-Manager-"+version+"-Portable.zip")
        with zipfile.ZipFile(archive,"w",zipfile.ZIP_DEFLATED) as z:
            z.write(binary if crash else root/"fixture.exe",exe)
            z.write(binary,"utm.exe")
            z.writestr("portable.json",marker(version,[exe,"portable.json","utm.exe"]))
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        (root/"portable-latest.json").write_text(json.dumps(dict(version=version,filename=archive.name,
            size=archive.stat().st_size,sha256=digest)))
        run("node","check.mjs")
        # Separate synthetic unit test of the swap helper, never a promotion path.
        # Discard the rejected download and build the helper fixture independently.
        shutil.rmtree(root/"stage")
        stage=root/"stage"
        stage.mkdir()
        shutil.copy(binary if crash else root/"fixture.exe",stage/exe)
        shutil.copy(binary,stage/"utm.exe")
        (stage/"portable.json").write_text(marker(version,[exe,"portable.json","utm.exe"]))
        plan = dict(currentRoot=str(current),stagedRoot=str(root/"stage"),processId=2147483646,
                    relaunchPath=str(current/exe),resultPath=str(root/"result.json"),cleanupRoot=str(root/"stage"))
        (root/"plan.json").write_text(json.dumps(plan))
        run("powershell.exe","-NoProfile","-NonInteractive","-File",repo/"electron/portable-update-helper.ps1","-PlanPath",root/"plan.json")
        result = json.loads((root/"result.json").read_text(encoding="utf-8-sig"))
        assert result["success"] == (not crash),result
        assert (current/"keep.txt").read_text()=="mine"
        if crash:
            assert "exited during relaunch" in result["message"],result
            assert (current/"portable.json").read_text()==old and not (current/"utm.exe").exists()
            shutil.rmtree(root/"stage")
        else:
            assert json.loads((current/"started.json").read_bytes())["version"]==version
            import time
            time.sleep(1.5)  # let Windows release the disposable launcher
        print(result["message"])
