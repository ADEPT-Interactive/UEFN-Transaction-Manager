"""Review a locked production Cargo graph against a local RustSec data snapshot.

Example from next: python audit.py DB.zip x86_64-pc-windows-gnu --all
Read-only with respect to Cargo. Unknown licenses and unsupported affected ranges fail closed.
"""
import argparse,collections,hashlib,json,pathlib,re,subprocess,sys,tomllib,zipfile
from pathlib import Path as P
ROOT=P(__file__).resolve().parent
ACCEPT={
    "MIT","MIT/Apache-2.0","MIT OR Apache-2.0","Unlicense OR MIT","Apache-2.0 OR MIT",
    "Apache-2.0 WITH LLVM-exception","(MIT OR Apache-2.0) AND Unicode-3.0",
    "0BSD OR MIT OR Apache-2.0","Apache-2.0","Apache-2.0 AND MIT","CC0-1.0 OR MIT-0 OR Apache-2.0",
    "MIT OR Apache-2.0 OR Zlib","MIT OR Zlib OR Apache-2.0","Unicode-3.0"
}
def digest(b):return hashlib.sha256(b).hexdigest()
def cargo(root,target,*args):
    return subprocess.check_output(["cargo","tree","--locked","--offline","--target",target,*args],cwd=root,encoding="utf8").splitlines()
def review_db(db):
    found=collections.defaultdict(list)
    for path in db.namelist():
        parts=path.split("/")
        if len(parts)!=4 or parts[1]!="crates" or not path.endswith(".md"):continue
        data=tomllib.loads(db.read(path).decode().split(chr(96)*3)[1].removeprefix("toml"))
        if "withdrawn" in data["advisory"]:continue
        if data["advisory"]["package"]!=parts[2]:raise ValueError(f"Unexpected advisory path {path}")
        found[parts[2]].append(data)
    if not found:raise ValueError("Expected an advisory-db archive.")
    return found
def review_rule(data,package,version):
    # Only claim a patch if the advisory has an unconditional, inclusive lower
    # bound on this exact stable release. Everything else needs manual review.
    for rule in data["versions"]["patched"]:
        if re.fullmatch(r">= *\d+\.\d+\.\d+",rule) and re.fullmatch(r"\d+\.\d+\.\d+",version):
            if tuple(map(int,version.split(".")))>=tuple(map(int,rule[2:].split("."))):
                return [data["advisory"]["id"],rule]
    raise ValueError(f"{package} {version} needs individual review for {data['advisory']['id']}")
def graph(root,target):
    def clean(line):
        line=line.removesuffix(" (*)")
        return re.sub(r" \((?:[A-Za-z]:|/).*\)$","",line)
    tree=[clean(line) for line in cargo(root,target,"-e","features","--charset","ascii")]
    if any(user.lower() in line.lower() for line in tree for user in (str(root.resolve()),str(P.home()))):
        raise ValueError("Cargo output contains an absolute user directory")
    locks=(root/"Cargo.lock").read_bytes()
    pins={(p["name"],p["version"]):p.get("checksum") for p in tomllib.loads(locks.decode())["package"]}
    normal={clean(x).removesuffix(" (proc-macro)") for x in cargo(root,target,"-e","normal","--prefix","none","--format","{p}")}
    packages=cargo(root,target,"-e","normal,build","--prefix","none","--format","{p}|{l}|{f}")
    rows={}
    for line in sorted(set(x.removesuffix(" (*)") for x in packages)):
        spec,lic,features=line.split("|")
        if spec.startswith(("utm v","utm-desktop v","utm-studio v","utm-linux v")) and " (" in spec:continue
        macro=spec.endswith(" (proc-macro)")
        spec=spec.removesuffix(" (proc-macro)")
        name,ver=spec.split(" v")
        if lic not in ACCEPT and not (lic=="MPL-2.0" and name=="option-ext" and ver=="0.2.0"):
            raise ValueError(f"Review {name} license: {lic}")
        locked=pins.get((name,ver))
        if not locked:raise ValueError(f"{spec} has no locked registry checksum")
        entry=rows.setdefault(spec,dict(package=spec,license=lic,features=[],archiveSha256=locked,
                                   buildOnly=spec not in normal,procMacro=macro))
        entry["features"]=sorted(set(entry["features"])|set(filter(None,features.split(","))))
    return dict(target=target,lockSha256=digest(locks),tree=tree,packages=list(rows.values()))
def review(root,target,advisories,revision,fingerprint):
    result=graph(root,target)
    for row in result["packages"]:
        name,ver=row["package"].split(" v")
        row["patched"]=[review_rule(a,name,ver) for a in advisories.get(name,[])]
    result.update(format="utm.dependencies.2",rustsec=revision,archiveSha256=fingerprint,
                  scope="locked production and build features, excluding tests and the acceptance harness")
    return result
def main():
    p=argparse.ArgumentParser()
    p.add_argument('database',type=P)
    p.add_argument('target',nargs='?')
    p.add_argument('--all',action='store_true',help="Write machine-readable reports for all three production manifests.")
    p.add_argument('--check',action='store_true',help="Compare an existing report with the active lock and resolved feature tree.")
    args=p.parse_args()
    target=args.target or subprocess.check_output(['rustc','-vV'],text=True).split('host: ')[1].splitlines()[0]
    with zipfile.ZipFile(args.database) as archive:
        sha=digest(args.database.read_bytes())
        revision=archive.comment.decode()
        if not re.fullmatch('[0-9a-f]{40}',revision):raise ValueError("Expected a Git archive with exact commit identity.")
        db=review_db(archive)
    folders={"core":ROOT,"desktop":ROOT/"desktop","studio":ROOT/"studio"} if args.all else {"one":P.cwd()}
    for prefix,path in folders.items():
        result=review(path,target,db,revision,sha)
        data=(json.dumps(result,indent=2)+'\n').encode()
        if args.all:
            out=ROOT/"audit"/target/(prefix+".json")
            if args.check:
                if data!=out.read_bytes():raise ValueError("Stale "+str(out.relative_to(ROOT)))
            else:
                out.parent.mkdir(parents=True,exist_ok=True)
                out.write_bytes(data)
            count=len(result["packages"])
            affected=sum(len(r["patched"]) for r in result["packages"])
            print(prefix,target,count,"crates",affected,"patched advisory records",digest(data))
        else:sys.stdout.buffer.write(data)
if __name__=="__main__":main()
