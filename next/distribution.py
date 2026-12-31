"""Metadata for extracted offline native archives. The independent manifest pin travels separately."""
import hashlib,json
MANIFEST="UTM-RELEASE.json"
def sha(data):return hashlib.sha256(data).hexdigest()
def finalize(files,version,os,loader):
    if MANIFEST in files or "SHA256SUMS" in files:raise ValueError("Already finalized")
    if os not in ("windows","linux"):raise ValueError(os)
    entries=[dict(path=k,size=len(v),sha256=sha(v)) for k,v in sorted(files.items())]
    data=dict(format="utm.offline.1",product="UEFN Transaction Manager",version=version,os=os,arch="x86_64",loader=loader,files=entries)
    files[MANIFEST]=json.dumps(data,sort_keys=True,ensure_ascii=False,separators=(",",":")).encode("utf-8")
    files["SHA256SUMS"]="".join(sha(v)+"  "+k+"\n" for k,v in sorted(files.items())).encode("ascii")
    return sha(files[MANIFEST])
