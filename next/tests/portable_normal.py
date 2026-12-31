"""Actual stable-client offer decision, verifier, tagged replacement and normal compatibility UI.
python tests/portable_normal.py ASSEMBLY_JSON PORTABLE_432_460_OR_461
"""
from pathlib import Path as P
import contextlib,os,sys,subprocess,tempfile,shutil,zipfile
from interactive_bridge import check_assembly,exercise,child_env
from assemble import EXE
from legacy_sources import SOURCES,identify,portable
sys.path.insert(0,str(P('desktop').resolve()))
def main():
    receipt,package=check_assembly(P(sys.argv[1]))
    original=P(sys.argv[2]).resolve(strict=True)
    assert receipt['lane']=='windows-portable'
    start=identify(original,'portable')
    portable(original,start)
    print('Private version jump from real',start,'to',receipt['distributionVersion'],flush=True)
    with tempfile.TemporaryDirectory(prefix='utm-compare-') as folder, contextlib.ExitStack() as stack:
        root=P(folder).resolve()
        env=child_env(root)
        env['PSModulePath']=str(P(os.environ['SystemRoot'])/'System32/WindowsPowerShell/v1.0/Modules')
        env['PATH']+=os.pathsep+str(P(env['PSModulePath']).parent)
        with zipfile.ZipFile(original) as z:z.extractall(root)
        current=root/'current'
        (root/'UEFN Transaction Manager').rename(current)
        shutil.copyfile(package,root/package.name)
        shutil.copyfile(package.with_name('portable-latest.json'),root/'portable-latest.json')
        shutil.copyfile('tests/private-feed.mjs',root/'feed.mjs')
        node=shutil.which('node')
        # Exercise the actual source of the selected client, plus the most
        # recent extraction fix. Keep both 4.6.x checks on the usual path.
        for tag in (('4.3.2','4.6.1') if start=='4.3.2' else ('4.6.0','4.6.1')):
            revision=SOURCES[tag]['revision']
            for filename,target in [('electron/portableUpdate.ts','verify.mts'),('src/services/update.ts','update.mts')]:
                body=subprocess.check_output(['git','show',revision+':'+filename])
                (root/target).write_bytes(body.replace(b'../src/services/update.js',b'./update.mts'))
            subprocess.run([node,'feed.mjs',tag,'--require-stable'],cwd=root,env=env,check=True,timeout=160)
        staged=root/('stage-'+start)/'UEFN Transaction Manager'/EXE
        if '--profile-roundtrip' in sys.argv:
            from legacy_profile import retain
            stack.enter_context(retain(root,current,start))
        exercise(root,current,receipt,staged)
        assert (current/'untouched-test.txt').read_text()=='synthetic carry-over'
        with zipfile.ZipFile(original) as z:
            for item in z.infolist():
                if not item.is_dir():
                    retained=root/'retained-legacy'/P(item.filename).relative_to('UEFN Transaction Manager')
                    assert retained.read_bytes()==z.read(item)
        print('Both stable offer checks, original helper, unmanaged files and independent complete legacy recovery copy verified.')
if __name__=='__main__':main()
