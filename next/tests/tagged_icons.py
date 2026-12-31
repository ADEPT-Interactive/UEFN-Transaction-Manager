"""Check both historical PNG layouts with a one-shot, isolated 4.6.1 writer.

The ordinary Linux/CI fixture is byte-identical. --modules uses an existing
legacy test dependency directory and the pinned Git tree, without a checkout.
"""
import argparse, hashlib, io, json, os, subprocess, tempfile, zipfile
from pathlib import Path as P
from tagged_adoption import root, tag

NEXT=P(__file__).resolve().parents[1]
NAME='Icons/Pass.png'
HIDDEN='.uem-icon-previews/'+NAME
SIDECAR=HIDDEN[:-3]+'json'
META=dict(assetFolderName='Icons',assetName='Pass',verseAssetPath='Icons.Pass',assetObjectPath='/PineRidge/Icons/Pass.Pass')

def expected():
    return {HIDDEN:(NEXT/'studio/assets/utm-placeholder.png').read_bytes(),
            NAME:(NEXT/'brand/utm-128.png').read_bytes(),
            SIDECAR:json.dumps(META,separators=(',',':')).encode()}

def historical(modules):
    files=['server/iconPreviews.ts','server/security.ts']
    tree=subprocess.check_output(['git','archive','--format=zip',tag,*files],cwd=root)
    with tempfile.TemporaryDirectory(prefix='utm-461-art-') as folder:
        base=P(folder)
        with zipfile.ZipFile(io.BytesIO(tree)) as z:z.extractall(base)
        c=base/'Content'
        (c/'Icons').mkdir(parents=True)
        (c/NAME).write_bytes(expected()[NAME])
        (base/'sample.png').write_bytes(expected()[HIDDEN])
        (base/'probe.cjs').write_text("""
const m=require('./server/iconPreviews.ts')
const fs=require('node:fs'),p=require('node:path'),assert=require('node:assert/strict')
const root=p.resolve('Content'), keys=[root,'Icons','Pass']
assert.equal(m.resolveProjectIconPreview(...keys),p.join(root,'Icons','Pass.png'))
assert.equal(m.listProjectIconPreviews(root,'Icons').length,1)
const meta=m.persistProjectIconPreview(...keys,fs.readFileSync('sample.png'),'/PineRidge/Icons/Pass.Pass')
assert.deepEqual(m.listProjectIconPreviews(root,'Icons'),[meta])
assert.equal(m.resolveProjectIconPreview(...keys),p.join(root,'.uem-icon-previews','Icons','Pass.png'))
assert.throws(()=>m.resolveProjectIconPreview(root,'..','Pass'))
""",encoding='utf-8')
        env={k:v for k,v in os.environ.items() if k.upper() in ('SYSTEMROOT','PATH','WINDIR','PATHEXT','COMSPEC')}
        env.update({k:str(base) for k in ('APPDATA','LOCALAPPDATA','HOME','USERPROFILE','TEMP','TMP')})
        env['NODE_PATH']=str(modules.resolve())
        subprocess.run(['node','--require',str((modules/'tsx/dist/cjs/index.cjs').resolve()),'probe.cjs'],
                       check=True,cwd=base,env=env,timeout=20)
        blobs={p.relative_to(c).as_posix():p.read_bytes() for p in c.rglob('*') if p.is_file()}
        assert blobs==expected(), 'Tagged writer differs from the portable fixture'
        return blobs

def inventory(content):
    return {p.relative_to(content).as_posix():hashlib.sha256(p.read_bytes()).hexdigest()
            for p in content.rglob('*') if p.is_file()}

def fixture(root,modules=None):
    assert root.name.startswith(('ux-','utm-linux-ui-','utm-tagged-art-'))
    c=root/'Pine Ridge/Content'
    assert c.resolve()==root.resolve()/'Pine Ridge/Content'
    assert list(c.iterdir())==[c/'managed_transactions.verse']
    assert (c/'managed_transactions.verse').read_bytes()==(NEXT/'tests/static.fixture').read_bytes()
    for path,data in (historical(modules) if modules else expected()).items():
        out=c/path
        out.parent.mkdir(exist_ok=True,parents=True)
        with out.open('xb') as f:f.write(data)
    return inventory(c)

if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--create',type=P)
    parser.add_argument('--modules',type=P)
    a=parser.parse_args()
    if a.create:
        files=fixture(a.create,a.modules)
    else:
        from replay import prepare
        with tempfile.TemporaryDirectory(prefix='utm-tagged-art-') as d:
            prepare(P(d))
            files=fixture(P(d),a.modules)
    print(json.dumps(dict(source=tag if a.modules else 'fixture',files=files),sort_keys=True))
