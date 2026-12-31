"""No-registration NSIS rehearsal. Do NOT execute a shipped installer.
Exercise the whole actual payload, ordinary user permissions, duplicate, crash and rollback.
python tests/nsis_payload.py ASSEMBLY_JSON SETUP_4X 7ZA MAKENSIS [--interactive] [--profile-roundtrip]
"""
import contextlib,sys,subprocess,tempfile,json,hashlib
from pathlib import Path as P
from interactive_bridge import check_assembly,exercise,child_env
from assemble import digest,seven,EXE
from legacy_sources import SOURCES,identify,MAIN
# Nothing in this installer references shell folders, registry, live accounts, services, or other apps.
SCRIPT=r'''
Unicode true
RequestExecutionLevel user
SilentInstall silent
SetCompress off
Name "Temporary UTM file replacement test"
OutFile "private-file-test.exe"
!define ROOT "@ROOT@"
!define BRAND "UEFN Transaction Manager"
!define LIVE "${ROOT}\Programs\${BRAND}"
!define STAGE "${ROOT}\stage"
!define OLD "${ROOT}\old"
Section
  IfFileExists "${ROOT}\DISPOSABLE-UTM-TEST" +2 refuse
  Goto refuse
  IfFileExists "${ROOT}\rollback" rollback 0
  IfFileExists "${LIVE}\${BRAND}.exe" +2 0
  Goto refuse
  IfFileExists "${OLD}\*.*" refuse 0
  IfFileExists "${STAGE}\*.*" refuse 0
  ClearErrors
  SetOutPath "${STAGE}"
  SetOverwrite off
  File /r "payload\*.*"
  IfErrors refuse
  IfFileExists "${STAGE}\native\utm-desktop.exe" +2 0
  Goto refuse
  SetOutPath "${ROOT}"
  ClearErrors
  Rename "${LIVE}" "${OLD}"
  IfErrors refuse
  IfFileExists "${ROOT}\interrupt" interrupt 0
  Rename "${STAGE}" "${LIVE}"
  IfErrors interrupt
  CreateShortCut "${ROOT}\Menu\${BRAND}.lnk" "${LIVE}\${BRAND}.exe"
  CreateShortCut "${ROOT}\Desk\${BRAND}.lnk" "${LIVE}\${BRAND}.exe"
  IfErrors refuse
  Goto end
interrupt:
  Rename "${OLD}" "${LIVE}"
  IfErrors refuse
  SetErrorLevel 42
  Quit
rollback:
  IfFileExists "${OLD}\${BRAND}.exe" +2 0
  Goto refuse
  IfFileExists "${ROOT}\retained\*.*" refuse 0
  ClearErrors
  Rename "${LIVE}" "${ROOT}\retained"
  IfErrors refuse
  Rename "${OLD}" "${LIVE}"
  IfErrors refuse
  Goto end
refuse:
  SetErrorLevel 23
  Quit
end:
SectionEnd
'''
def tree(folder):
    return {f.relative_to(folder).as_posix():digest(f).hexdigest() for f in folder.rglob('*') if f.is_file()}
def main():
    receipt,package=check_assembly(P(sys.argv[1]))
    original,tool,compiler=[P(arg).resolve(strict=True) for arg in sys.argv[2:5]]
    start=identify(original,'installed')
    assert receipt['lane']=='windows-installed'
    print('Isolated file-only NSIS exercise from',start,'to',receipt['distributionVersion'],flush=True)
    with tempfile.TemporaryDirectory(prefix="utm-compare-") as folder, contextlib.ExitStack() as stack:
        root=P(folder).resolve()
        current=root/'Programs'/'UEFN Transaction Manager'
        current.parent.mkdir()
        seven(tool,original,current)
        seven(tool,package,root/'payload')
        before,after=tree(current),tree(root/'payload')
        assert len(before)==SOURCES[start]['portableFiles']-1 and len(after)==receipt['installedPayloadFiles']
        assert before[MAIN]==SOURCES[start]['main']
        assert SOURCES['4.6.1']['main']==receipt['hostMainBefore']
        assert after['resources/app/dist-electron/main.cjs']==receipt['hostMainAfter']
        # No private copy may have the production provider. Verify full bytes
        # independently of the builder, including cache ID and publisher policy.
        relative='resources/app-update.yml'
        config=(current/relative).read_bytes()
        stable=b'https://updates.adeptinteractive.net/uem/stable/'
        offline=b'http://127.0.0.1:1/utm-test-only/'
        assert config==b'provider: generic\nurl: '+stable+b'\nupdaterCacheDirName: uefn-entitlement-manager-updater\n'
        assert (root/'payload'/relative).read_bytes()==config.replace(stable,offline)
        assert receipt['privateUpdateUrl']==offline.decode() and receipt['publicUpdateEnabled'] is False
        print('Exact old provider, private loopback override and unchanged cache identity and publisher policy verified.')
        marker=root/'DISPOSABLE-UTM-TEST'
        state=root/'preferences.json'
        sentinel=b'{"settings":"untouched"}'
        state.write_bytes(sentinel)
        for link in 'Menu','Desk':(root/link).mkdir()
        (root/'isolated.nsi').write_text(SCRIPT.replace('@ROOT@',str(root).replace('$','$$')),encoding='utf-8-sig')
        env=child_env(root)
        subprocess.run([compiler,'/V2','isolated.nsi'],env=env,cwd=root,check=True,timeout=150)
        def simulate(expected):
            code=subprocess.run([root/'private-file-test.exe','/S','--updated'],cwd=root,env=env,timeout=120).returncode
            assert code==expected,(expected,code)
            assert state.read_bytes()==sentinel
        if '--profile-roundtrip' in sys.argv:
            from legacy_profile import retain
            stack.enter_context(retain(root,current,start))
        simulate(23)
        assert tree(current)==before
        marker.touch()
        (root/'interrupt').touch()
        simulate(42)
        assert tree(current)==before and tree(root/'stage')==after
        (root/'stage').rename(root/'incomplete')
        (root/'interrupt').unlink()
        simulate(0)
        assert tree(current)==after and tree(root/'old')==before
        print('Whole payload verified',len(before),'to',len(after),'files, interrupt recovery and missing sentinel passed')
        check=r'''$w=New-Object -ComObject WScript.Shell
foreach($s in 'Menu','Desk'){
 $lnk=$w.CreateShortcut((Join-Path $PWD "$s\UEFN Transaction Manager.lnk"))
 if($lnk.TargetPath -ne (Join-Path $PWD "Programs\UEFN Transaction Manager\UEFN Transaction Manager.exe") -or $lnk.Arguments){throw 'Invalid target'}
}'''
        def shortcuts():
            subprocess.run([P(env['SystemRoot'])/'System32/WindowsPowerShell/v1.0/powershell.exe','-NoProfile','-NonInteractive','-Command',check],env=env,cwd=root,check=True,timeout=18)
        shortcuts()
        simulate(23)
        assert tree(current)==after
        if '--interactive' in sys.argv:exercise(root,current,receipt)
        (root/'rollback').touch()
        simulate(0)
        shortcuts()
        assert tree(current)==before and tree(root/'retained')==after
        simulate(23)
        print('Duplicate blocked, exact rollback, both disposable links resolve before and after. No registry or installed-client exercise.')
if __name__=='__main__':main()
