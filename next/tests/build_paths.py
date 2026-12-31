"""Offline build guard self-tests. These small headers are parser fixtures only."""
import os
from pathlib import Path
import struct
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from release_build import flags, inspect, private_paths, GNU, LINUX, MSVC

if not __debug__:
    raise SystemExit('Enable Python assertions.')


def refused(f):
    try:
        f()
    except ValueError:
        return
    raise AssertionError('An invalid release input passed.')


test_paths = [(r'C:\Users\Example\Build Folder', '/user'),
              (r'C:\Users\Example\Build Folder\cargo cache', '/cargo'),
              ('/home/builder/My Project/next','/utm')]
target_flags = flags(GNU, test_paths).split('\x1f')
assert len(target_flags) == 4
assert target_flags[0] == '--remap-path-prefix=' + test_paths[0][0] + '=/user'
assert target_flags[-1] == '-Clink-arg=-Wl,--no-insert-timestamp'
assert flags(MSVC,test_paths).split('\x1f')[-1]=='-Clink-arg=/Brepro'
assert len(flags(LINUX,test_paths).split('\x1f')) == 3
refused(lambda: flags('unknown-target',test_paths))
refused(lambda: flags(LINUX,[('safe\x1f-flag','/utm')]))
generated = private_paths()
assert set(p[1] for p in generated)=={'/user','/cargo','/utm'}
assert [len(n) for n,_ in generated]==sorted(len(n) for n,_ in generated)

pe = bytearray(128)
pe[:2]=b'MZ'
struct.pack_into('<I',pe,60,64)
pe[64:68]=b'PE\0\0'
elf=b'\x7fELF'
for data,target in [(bytes(pe),GNU),(bytes(pe),MSVC),(elf,LINUX)]:
    inspect(data+b'/cargo/registry/x.rs /utm/src/lib.rs',target,test_paths)
    for path in [r'C:\Users\Example\Build Folder\cargo cache\pkg\lib.rs',
            r'c:\\users\\example\\build folder\\other', 'C:/Users/Example/Build Folder/Studio',
            '/home/builder/My Project/next/src/main.rs']:
        for charset in ['utf8','utf-16-le']:
            refused(lambda: inspect(data+path.encode(charset),target,test_paths))
refused(lambda:inspect(bytes(pe[:72]),GNU,test_paths))
struct.pack_into('<I',pe,72,123456789)
refused(lambda:inspect(bytes(pe),GNU,test_paths))
inspect(bytes(pe),MSVC,test_paths)
refused(lambda:inspect(bytes(pe),LINUX,test_paths))
refused(lambda:inspect(elf,GNU,test_paths))
print('PASS native release flags, space-containing paths, UTF-8/UTF-16, escaped paths, host formats and Windows timestamps')

# Staging must preserve the production dependency graph and packaging inputs.
# This test also runs on machines without an offline crate cache.
import tempfile
import tomllib
from release_build import ROOT, stage_studio, studio_manifest

with tempfile.TemporaryDirectory(prefix="utm workspace ") as tmp:
    path = Path(tmp)
    staged = stage_studio(path)
    assert (path/'Cargo.lock').read_bytes() == (ROOT/'studio/Cargo.lock').read_bytes()
    assert (path/'LICENSE').read_bytes() == (ROOT.parent/'LICENSE').read_bytes()
    # The built-in example is consumed by normal production code as well.
    assert (staged/'tests/catalog.json').read_bytes() == (ROOT/'tests/catalog.json').read_bytes()
    assert not (staged/'target').exists()
    assert not (staged/'studio/target').exists()
    workspace = tomllib.loads((path/'Cargo.toml').read_text('utf8'))
    assert workspace['workspace'] == dict(members=['next/studio'], exclude=['next','next/desktop'], resolver='2')
    package = tomllib.loads((staged/'studio/Cargo.toml').read_text('utf8'))
    package['profile'] = workspace['profile']
    assert package == tomllib.loads((ROOT/'studio/Cargo.toml').read_text('utf8'))
    originals = [p for p in staged.rglob('*') if p.is_file() and p != staged/'studio/Cargo.toml']
    assert len(originals) > 80
    for p in originals:
        assert p.read_bytes() == (ROOT/p.relative_to(staged)).read_bytes()
try:
    studio_manifest('[package]\nname="example"\n')
except ValueError:
    pass
else:
    raise AssertionError('Expected a real release profile.')
print('PASS isolated Studio workspace, original package, features, profiles, lock, license and build inputs')

# Model an interrupted second build, a component from a different catalog
# revision, a changed JS input, a stale compiler and a post-build binary edit.
from release_build import build_receipt, check_build, source_id
import json
with tempfile.TemporaryDirectory() as tmp:
    folder=Path(tmp)
    staged=stage_studio(folder)
    for name in ['release_build.py','Cargo.lock','studio/Cargo.lock','desktop/Cargo.lock','studio/Cargo.toml']:
        (staged/name).write_bytes((ROOT/name).read_bytes())
    code=source_id()
    assert source_id(staged)==code
    binary=folder/'utm.exe'
    stamp=binary.with_suffix('.build.json')
    def reject(data=b'cli',inputs=code,compiler='rustc A'):
        try: check_build(binary,data,inputs,compiler)
        except ValueError:return
        raise AssertionError('Stale binary accepted')
    reject()
    stamp.write_text(json.dumps(build_receipt('utm.exe',b'cli',code,'rustc A')),encoding='utf8')
    check_build(binary,b'cli',code,'rustc A')
    reject(compiler='rustc B')
    reject(data=b'other')
    for name in ['src/lib.rs','studio/src/review.js','desktop/src/model.rs','Cargo.lock','studio/Cargo.lock','release_build.py','tests/catalog.json']:
        path=staged/name
        original=path.read_bytes()
        path.write_bytes(original+b' ')
        reject(inputs=source_id(staged))
        path.write_bytes(original)
    assert source_id(staged)==code
print('PASS native build pair verification, relocation, missing receipt, source drift, compiler mismatch and changed bytes')
