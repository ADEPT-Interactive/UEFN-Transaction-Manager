"""Read-only 4.6.1 archive acceptance. Never run extracted executables."""
import hashlib,json,os,pathlib,subprocess,sys,tempfile,zipfile
P=pathlib.Path
repo=P(__file__).resolve().parents[2]
revision="6f5d504dcd8bba5c438b82d014b314b11f49ae01"
digest="18c7823eaee9b8ac68b077b3eaf6838a307fd59b5bbc9b6b3af69d7af46d83dc"
archive=P(sys.argv[1]).resolve(strict=True)
with archive.open("rb") as f:
    if hashlib.file_digest(f,"sha256").hexdigest()!=digest: raise ValueError("archive digest mismatch")
with tempfile.TemporaryDirectory(prefix="utm-archive-") as folder:
    root=P(folder)
    env=dict(os.environ,USERPROFILE=folder,LOCALAPPDATA=folder,APPDATA=folder,TEMP=folder,TMP=folder)
    for path,target in [("electron/portableUpdate.ts","verify.mts"),("src/services/update.ts","update.mts")]:
        raw=subprocess.check_output(["git","show",revision+":"+path],cwd=repo)
        (root/target).write_bytes(raw.replace(b"../src/services/update.js",b"./update.mts"))
    (root/"verify.mjs").write_text("""
import {verifyPortableDownload} from './verify.mts';
import {statSync,readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
const file=process.argv[2];
const manifest={version:'4.6.1',filename:'UEFN-Transaction-Manager-4.6.1-Portable.zip',size:155889071,sha256:process.argv[3]};
const verify=(archivePath,extractTo,patch={})=>verifyPortableDownload({archivePath,extractTo,manifest:{...manifest,...patch}});
await assert.rejects(verify(file,'bad-hash',{sha256:'0'.repeat(64)}),/SHA-256/);
await assert.rejects(verify(file,'bad-size',{size:1}),/byte size/);
const result=await verify(file,'ok');
assert.equal(result.inspection.marker.sourceRevision,process.argv[4]);
for(const part of ['entry','exe','marker','schema','version']){
 const path=part+'.zip';
 const sha256=createHash('sha256').update(readFileSync(path)).digest('hex');
 await assert.rejects(verify(path,part,{size:statSync(path).size,sha256}),part==='version'?/marker version/:/valid portable marker/);
}
console.log('Tagged verifier accepted original and rejected hash, size, entry, executable, marker, schema and version faults.');
""")
    if "--from-460" in sys.argv:
        for path,target in [("electron/portableUpdate.ts","verify.mts"),("src/services/update.ts","update.mts")]:
            raw=subprocess.check_output(["git","show","add0f1f7de4f288897981c9fcfd709113f3adeb1:"+path],cwd=repo)
            (root/target).write_bytes(raw.replace(b"../src/services/update.js",b"./update.mts"))
        env["PSModulePath"]=str(P(os.environ["SystemRoot"])/"System32/WindowsPowerShell/v1.0/Modules")
        script=root/"verify.mjs"
        script.write_text(script.read_text().split("for(const part")[0]+"console.log('4.6.0 accepted genuine 4.6.1 archive and rejected size/hash faults.');")
        subprocess.run(["node","verify.mjs",archive,digest,revision],cwd=root,env=env,timeout=180,check=True)
        sys.exit(0)
    with zipfile.ZipFile(archive) as z:
        prefix="UEFN Transaction Manager/"
        for fault in ("entry","exe","marker","schema","version"):
            with zipfile.ZipFile(root/(fault+".zip"),"w",zipfile.ZIP_DEFLATED,compresslevel=1) as out:
                for obj in z.infolist():
                    path=obj.filename.removeprefix(prefix)
                    if obj.is_dir() or path==dict(entry="resources/app/dist-electron/main.cjs",exe="UEFN Transaction Manager.exe",marker="portable.json").get(fault): continue
                    data=z.read(obj)
                    if path=="portable.json" and fault in ("schema","version"):
                        marker=json.loads(data)
                        marker.update({"schemaVersion":2} if fault=="schema" else {"version":"4.5.0"})
                        data=json.dumps(marker).encode()
                    out.writestr(obj.filename,data)
    subprocess.run(["node","verify.mjs",archive,digest,revision],cwd=root,env=env,timeout=240,check=True)
