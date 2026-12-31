"""Use the 4.6.1 backup implementation in an already marked, disposable fixture."""
from pathlib import Path as P
import hashlib,os,re,sys,tempfile,subprocess

ORIGIN='6f5d504dcd8bba5c438b82d014b314b11f49ae01:shared/projectBackups.ts'
SHA256='bd57e4090edf6fa8bc56597402d2cb2e5b9253ea22dde1baac32d6056c6a9382'
fixture=P(__file__).with_name('tagged-project-backups.fixture')
if fixture.is_symlink() or not fixture.is_file() or fixture.stat().st_size!=6263:
    raise RuntimeError('Expected the archived v4.6.1 backup source')
src=fixture.read_bytes()
if hashlib.sha256(src).hexdigest()!=SHA256:
    raise RuntimeError('Archived v4.6.1 backup source mismatch')
if sys.argv[1:] in (['--verify'],['--compare-tag']):
    if sys.argv[1]=='--compare-tag' and src!=subprocess.check_output(['git','show',ORIGIN]):
        raise RuntimeError('Compare the fixture with the original tag')
    print('PASS v4.6.1 backup source',sys.argv[1],SHA256)
    raise SystemExit(0)
if len(sys.argv)!=2 or not __debug__:
    raise SystemExit('Use the marked SDK fixture or --verify with assertions enabled.')
root=P(sys.argv[1]).resolve()
if (root.parent!=P(tempfile.gettempdir()).resolve() or not re.fullmatch(r'utm-uia-[0-9a-f]{32}',root.name)
        or not (root/'DISPOSABLE-UTM-TEST').is_file()):raise RuntimeError('Not a disposable fixture')
with (root/'backups.mts').open('xb') as f:f.write(src)
(root/'exercise.mjs').write_text("""
import {createProjectBackup,listBackupsInDirectory} from './backups.mts'
import {resolve,dirname} from 'node:path'
const f=resolve('Content/Crew_Store.verse'),dir=dirname(f),project=resolve('Aurora.uefnproject')
const backup=createProjectBackup(f,dir,project)
if(createProjectBackup(f,dir,project)!==backup||listBackupsInDirectory(dirname(backup)).length!==1)throw Error('Legacy de-duplication failed')
process.stdout.write(backup)
""")
env={k:v for k,v in os.environ.items() if k.upper() in ['PATH','SYSTEMROOT','WINDIR','PATHEXT','COMSPEC']}
env.update({k:str(root) for k in ['APPDATA','LOCALAPPDATA','TEMP','TMP','HOME','USERPROFILE']})
source=(root/'Content/Crew_Store.verse').read_bytes()
out=P(subprocess.check_output(['node','exercise.mjs'],cwd=root,env=env,timeout=8).decode()).resolve()
assert out.is_relative_to(root/'UEFN Entitlement Manager/backups') and out.read_bytes()==source
print(out)

