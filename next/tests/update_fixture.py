"""Prepare either an inert package or an extracted real archive for the desktop verifier."""
import sys,tomllib
from pathlib import Path as P
NEXT=P(__file__).resolve().parents[1]
sys.path.insert(0,str(NEXT))
from distribution import finalize

def prepare(root):
    windows=sys.platform=="win32"
    data=bytearray(128)
    if windows:
        data[:2]=b"MZ";data[60]=64;data[64:70]=b"PE\0\0\x64\x86";data[86]=2;data[88:90]=b"\x0b\x02"
    else:
        data[:7]=b"\x7fELF\x02\x01\x01";data[16]=3;data[18]=62
    files={name+(".exe" if windows else ""):data for name in ("utm","utm-desktop")}
    files["LICENSE"]=(NEXT.parent/"LICENSE").read_bytes()
    version=tomllib.loads((NEXT/"Cargo.toml").read_text())["package"]["version"]
    pin=finalize(files,version,"windows" if windows else "linux","webview2-static" if windows else "webkitgtk-4.1")
    folder=root/"UTM-Studio/fixture"
    folder.mkdir(parents=True,exist_ok=False)
    for name,b in files.items():
        p=folder/name
        p.write_bytes(b)
        if name.startswith("utm"):p.chmod(0o700)
    return pin

def packaged(root):
    """Use the exact package for selection within the disposable profile."""
    import json
    from native_pair import unpack
    record=json.loads((NEXT/'target/native-package.json').read_bytes())
    assert P(record['name']).name==record['name']
    parent=root/'UTM-Studio'
    parent.mkdir(exist_ok=True)
    unpack(NEXT/'target'/record['name'],parent/'fixture',record)
    return record['manifestSha256']

if __name__=="__main__":
    assert sys.argv[2:] in ([],['--native'])
    print((packaged if len(sys.argv)>2 else prepare)(P(sys.argv[1])))
