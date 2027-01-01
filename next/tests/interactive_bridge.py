"""Drive shipped legacy prompts and the actual Rust app. No registered install or automatic approvals.
Usage from next: python -u tests/interactive_bridge.py <private assembly.json> [7za.exe] [--plugin] [--custom]
"""
import os,sys,tempfile,subprocess,json,shutil,time,zipfile,contextlib
from pathlib import Path as P
import psutil
sys.path.insert(0,str(P('bridge').resolve()))
from assemble import seven,digest,EXE,BUILD,TAG,check,verify_notices,verify_folder
def wait_for(probe,timeout=22):
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        result=probe()
        if result:return result
        time.sleep(.13)
    raise TimeoutError('Did not observe '+probe.__name__)
def child_env(profile):
    # Shell components expand %SystemDrive% while the GUI is open. An unresolved
    # variable would create an unexpected relative folder in the staged program.
    keys='SystemRoot SystemDrive WINDIR COMSPEC PROCESSOR_ARCHITECTURE NUMBER_OF_PROCESSORS PATHEXT'.split()
    env={k:os.environ[k] for k in keys if k in os.environ}
    env.update({k:str(profile) for k in 'APPDATA LOCALAPPDATA TEMP TMP USERPROFILE HOME UEM_AGENT_HOME PROGRAMDATA ALLUSERSPROFILE'.split()})
    env.update(PATH=os.path.join(env["SystemRoot"],"System32"),UEM_TEST_MODE="1",UEM_TEST_NO_GLOBAL_UEFN_PROBE="1",
       UEM_TEST_AUTO_CONFIRM="1",UEM_TEST_HIDDEN="0" if {'--cancel-preview','--decline-review','--interrupt-preview'}&set(sys.argv) else "1",HTTP_PROXY="http://127.0.0.1:1",HTTPS_PROXY="http://127.0.0.1:1",NO_PROXY="localhost,127.0.0.1")
    return env
def check_assembly(artifact):
    receipt=json.loads(artifact.read_bytes())
    check(receipt.get('testOnly') and receipt['publicUpdateEnabled'] is False and receipt['hostBase']==TAG and receipt['distributionVersion']==BUILD,'Not a private assembly')
    package=artifact.parent/receipt['name']
    check(package.parent.resolve().is_relative_to(P('target').resolve()) and digest(package).hexdigest()==receipt['sha256'],'Unknown private fixture')
    return receipt,package
def unpack(receipt,package,root):
    if receipt['lane']=='windows-installed':
        legacy=root/'Programs'/'UEFN Transaction Manager'
        legacy.parent.mkdir()
        seven(sys.argv[2],package,legacy)
    else:
        with zipfile.ZipFile(package) as z:z.extractall(root)
        legacy=root/'UEFN Transaction Manager'
    return legacy
def exercise(root,legacy,receipt,staged=None):
    (root/'DISPOSABLE-UTM-TEST').touch(exist_ok=True)
    if 'attribution' in receipt:verify_notices(staged.parent if staged else legacy,receipt)
    if 'privateSource' in receipt:verify_folder(staged.parent if staged else legacy,receipt['lane'],receipt['sourceRevision'])
    scripts=(staged.parent if staged else legacy)/'resources/app/dist-electron'
    body=(scripts/'main.cjs').read_bytes()
    assert digest(scripts/'main.cjs').hexdigest()==receipt['hostMainAfter'] and b'updateManager.initialize();' not in body
    assert b"require('./entry.cjs').offer" in body and b'UTM_TEST_RECOVERY' not in body
    for m,h in receipt['bridgeModules'].items():assert digest(scripts/(m+'.cjs')).hexdigest()==h
    exe=legacy/EXE
    profile=root/'state'
    project=profile/'Aurora'
    content=(project/'Plugins/Aurora' if '--plugin' in sys.argv else project)/'Content'
    # A separate archived-runtime test can pre-create only this empty Content
    # directory to verify storage at an earlier, inactive dashboard origin.
    seeded='--profile-roundtrip' in sys.argv
    if seeded:assert (profile/'ISOLATED-ORIGIN-TEST').read_bytes()==b'utm.test.origin.1' and not any(content.iterdir())
    content.mkdir(parents=True,exist_ok=seeded)
    desc=project/'Aurora.uefnproject'
    desc.write_text(json.dumps({"title":"Aurora","plugins":[{"name":"Aurora","bIsRoot":True}]}))
    tagged='--tagged-custom' in sys.argv
    custom='--custom' in sys.argv or tagged
    source=content/('AlpineShop.verse' if custom else 'managed_transactions.verse')
    original=P('tests/static.fixture').read_bytes()
    if custom:
        # Two different, valid catalogs. The default must survive untouched.
        other=content/'managed_transactions.verse'
        other.write_bytes(P('tests/dynamic.fixture').read_bytes())
        if tagged:
            original=P('tests/legacy-preset.fixture').read_bytes()
            print('Using the exact tagged 4.6.1 generated AlpineShop.verse including retired key and button bindings.',flush=True)
        else:
            original=json.loads(subprocess.check_output([P('target/release/utm.exe').resolve(),'generate','tests/static.fixture','--target',source.name]))['verse'].encode()
    source.write_bytes(original)
    settings=profile/'data'
    args=[exe,f'--user-data-dir={settings}','--disable-background-networking','--project',desc]
    def scoped_processes():
        for proc in psutil.process_iter(['pid','name']):
            try:
                if proc.info['name'] not in ['utm-desktop.exe',EXE,'utm.exe','msedgewebview2.exe']:continue
                if P(proc.exe()).is_relative_to(root) or (proc.info['name']=='msedgewebview2.exe' and any(str(root) in arg for arg in proc.cmdline())):yield proc
            except (psutil.NoSuchProcess,psutil.AccessDenied):pass
    @contextlib.contextmanager
    def launched():
        nonlocal staged
        if staged:
            from private_bridge import swap
            p=swap(root,staged,args[1:],child_env(profile),version=BUILD)
            staged=None
        else:
            p=subprocess.Popen(args,cwd=profile,env=child_env(profile),stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        try:
            if custom:prompt(p,'Which catalog should UTM review?',source.name)
            yield p
        except Exception:
            logfile=profile/'UEFN Entitlement Manager/logs'/f'electron-main-{p.pid}.log'
            if logfile.exists():
                print('Legacy renderer milestones:',[s.split(']')[-1][:100] for s in logfile.read_text(errors='replace').splitlines() if any(q in s for q in ('renderer ready','UTM 5','Dashboard navigation','failed to start','Fatal error','shutdown completed'))][-9:])
            print('Last observed generation:',[x.name for x in settings.glob('utm5-recovery/*/*/*')])
            print('Staged files:',[(x.name,x.stat().st_nlink) for x in settings.glob('utm5-recovery/*/*/sidecar/*')])
            if tagged and (gen:=generation()):
                fixture=json.loads(P('tests/legacy-preset.json').read_bytes())
                export=gen/'export/preferences.json'
                for_test=json.loads(export.read_bytes())
                compare=('entitlements','bundles','storefrontMembership','retiredVerseKeys')
                print('Difference groups:',[k for k in compare if fixture.get(k)!=for_test.get(k)])
                print('Different config names:',sorted(k for k,v in fixture['config'].items() if for_test.get('config',{}).get(k)!=v))
                if not (gen/'journal/rollback.json').exists():
                    candidate=gen/'sidecar/utm.exe'
                    assert digest(candidate).hexdigest()==receipt['files']['utm.exe']['sha256']
                    audit=subprocess.run([candidate,'handoff','verify',gen/'journal',source,export,exe],capture_output=True,timeout=20)
                    if audit.returncode==0:
                        print('Staged consistency result:',json.loads(audit.stdout).get('state'))
            raise
        finally:
            # No system-wide process names, editing real windows or scanning user profiles.
            if p.poll() is None:p.terminate()
            p.wait(timeout=6)
            for proc in scoped_processes():
                try:proc.terminate()
                except psutil.NoSuchProcess:pass
            psutil.wait_procs(list(scoped_processes()),timeout=4)
            time.sleep(.3)
    def prompt(p,name,choice):
        started=time.monotonic()
        subprocess.run(['pwsh','-NoProfile','-File',P('tests/bridge-prompt.ps1').resolve(),str(p.pid),root,choice,name],check=True,timeout=85)
        print('Prompt and action observed after',round(time.monotonic()-started,2),'s',flush=True)
    def generation():
        return next((p for p in settings.glob('utm5-recovery/*/00001') if (p/'journal/native.snapshot').is_file()),None)
    def observe(editable=False,cancel=False,interrupt=False):
        gen=wait_for(generation)
        binary=gen/'sidecar/utm-desktop.exe'
        flag='--resume-handoff' if editable else '--review-handoff'
        prev=None
        started=time.monotonic()
        def native_window():
            nonlocal prev
            status=tuple(f.name for f in (gen/'accepted.json',gen/'opening.json') if f.is_file())
            if prev!=status:
                prev=status
                print('Observing',flag,round(time.monotonic()-started,2),'s',status,flush=True)
            for c in scoped_processes():
                try:
                    if P(c.exe())==binary and flag in c.cmdline():return c
                except psutil.NoSuchProcess:pass
        # The retained host has its own 45-second readiness timeout, after
        # receipt verification. Record progress rather than treating a slow
        # signature or DPAPI call as a missing launch.
        proc=wait_for(native_window,60)
        print('Observed',flag,'process after',round(time.monotonic()-started,2),'s',flush=True)
        assert {x.name for x in (gen/'sidecar').iterdir()}==set(receipt['files'])|{'manifest.json','staged.json'},'Staged directory changed'
        script="tests/resume.ps1" if editable else "tests/reopen.ps1"
        subprocess.run(["pwsh","-NoProfile","-File",P(script).resolve(),binary,gen/"journal/native.snapshot",desc if editable else source,
            P("studio/target/interactive-"+receipt['lane']+('-tagged' if tagged else '')).resolve(),str(proc.pid),
            *(['-CancelBeforeVerse'] if cancel else []), *(['-InterruptAfterVerse'] if interrupt else [])],check=True,timeout=95)
    if {'--cancel-preview','--decline-review','--interrupt-preview'} & set(sys.argv):
        cancel='--cancel-preview' in sys.argv
        interrupt='--interrupt-preview' in sys.argv
        assert not staged and sum([cancel,interrupt,'--decline-review' in sys.argv])==1
        with launched() as p:
            prompt(p,'Review a local copy in UTM 5?','Review a copy')
            if tagged:
                prompt(p,'Keep the storefront buttons in saved Verse?','Review saved Verse')
            observe(cancel=cancel,interrupt=interrupt)
            if interrupt:
                prompt(p,'UTM 5 could not verify this transfer','Continue in 4.x')
            elif not cancel:
                prompt(p,'Approve this build for this project?','Stay in 4.x')
            gen=wait_for(generation)
            prompt(p,'','VerifyActiveDashboard')
            assert p.poll() is None
            assert not any(c.name()=='utm-desktop.exe' for c in scoped_processes())
        assert not (gen/'accepted.json').exists() and not list((settings/'native-approvals').glob('*.dpapi'))
        assert (gen/'journal/original.verse').read_bytes()==source.read_bytes()==original
        assert (gen/'journal/preferences.json').read_bytes()==(gen/'export/preferences.json').read_bytes()
        with launched() as p:
            prompt(p,'Keep using 4.x or start a fresh review?','Stay in 4.x')
            prompt(p,'','VerifyActiveDashboard')
        assert not (gen.parent/'00002').exists()
        action='Interrupted process, warning confirmed' if interrupt else 'Early close' if cancel else 'Declined approval'
        print(action,'kept 4.x available with original source and settings, no approval or silent retry.')
        return
    if '--decline-binding' in sys.argv:
        assert tagged and not staged
        with launched() as p:
            prompt(p,'Review a local copy in UTM 5?','Review a copy')
            prompt(p,'Keep the storefront buttons in saved Verse?','Stay in 4.x')
            gen=wait_for(generation)
            assert p.poll() is None
            assert not any(c.name()=='utm-desktop.exe' for c in scoped_processes())
        assert not (gen/'accepted.json').exists() and not (gen/'journal/03-reopened.json').exists()
        assert not list((settings/'native-approvals').glob('*.dpapi'))
        assert (gen/'journal/original.verse').read_bytes()==source.read_bytes()==original
        assert (gen/'journal/preferences.json').read_bytes()==(gen/'export/preferences.json').read_bytes()
        with launched() as p:
            prompt(p,'Keep using 4.x or start a fresh review?','Stay in 4.x')
            assert p.poll() is None
        assert not (gen.parent/'00002').exists()
        print('Explicit binding decline kept the real 4.x client available, no approval, no native process, original source and settings retained.')
        return
    with launched() as p:
        prompt(p,'Review a local copy in UTM 5?','Review a copy')
        if tagged:
            prompt(p,'Keep the storefront buttons in saved Verse?','Review saved Verse')
        observe()
        prompt(p,'Approve this build for this project?','Approve and open')
        observe(True)
        assert p.wait(timeout=24)==0
        assert not (generation()/'opening.json').exists()
    if '--faults' in sys.argv:
        # Change only our staged, disposable generation. There must be no
        # replacement, automatic deletion, second reviewer or silent failure.
        gen=generation()
        backup=gen/'journal/native.snapshot'
        accepted=gen/'accepted.json'
        prefs=gen/'export/preferences.json'
        marker=gen/'opening.json'
        def recorded():
            return {f:f.read_bytes() for f in (desc,source,backup,prefs,accepted)}
        expected=recorded()
        def retained(host):
            assert host.poll() is None
            assert all(p.name()!='utm-desktop.exe' for p in scoped_processes() if p.is_running())
            assert not (gen.parent/'00002').exists()
        interruption=b'{"fixture":"stopped before acknowledgement"}'
        with marker.open('xb') as f:f.write(interruption)
        with launched() as p:
            prompt(p,'A previous transfer did not finish','Stay in 4.x')
            retained(p)
        assert marker.read_bytes()==interruption and recorded()==expected
        # Remove exactly the injected test marker, never a real user's record.
        marker.unlink()
        print('Interrupted native start diagnosed. Legacy active and opening marker and recovery bytes preserved.')
        broken=expected[backup]+b' '
        backup.write_bytes(broken)
        with launched() as p:
            prompt(p,'A reviewed project is available','Open UTM 5')
            prompt(p,'UTM 5 could not verify this transfer','Continue in 4.x')
            retained(p)
        assert recorded()==dict(expected)|{backup:broken}
        assert not marker.exists()
        backup.write_bytes(expected[backup])
        assert recorded()==expected
        print('Changed staged snapshot refused with a visible diagnosis. Legacy active, source and settings unchanged.')
    with launched() as p:
        prompt(p,'A reviewed project is available','Open UTM 5')
        observe(True)
        assert p.wait(timeout=24)==0
    with launched() as p:
        prompt(p,'A reviewed project is available','Revoke approval')
        prompt(p,'Approval revoked','Continue in 4.x')
        assert p.poll() is None and list((settings/'native-approvals').glob('*.revoked'))
    with launched() as p:
        prompt(p,'Keep using 4.x or start a fresh review?','Stay in 4.x')
        assert p.poll() is None and source.read_bytes()==original
    g=generation()
    if custom:
        assert json.loads((g/'export/preferences.json').read_bytes())['config']['targetVerseFileName']==source.name
        assert P(json.loads((g/'accepted.json').read_bytes())['source']).samefile(source)
        assert other.read_bytes()==P('tests/dynamic.fixture').read_bytes()
        print('Verified explicit custom target in real authenticated dashboard across',6 if '--faults' in sys.argv else 4,'launches and separately preserved default catalog.')
    if tagged:
        settings_copy=json.loads((g/'export/preferences.json').read_bytes())
        trusted=json.loads(P('tests/legacy-preset.json').read_bytes())
        assert settings_copy['retiredVerseKeys']==trusted['retiredVerseKeys']==['old_pass']
        for field in ('deviceClassName','entitlementsModuleName','infoModuleName','offersModuleName','pricesModuleName','targetVerseFileName'):
            assert settings_copy['config'][field]==trusted['config'][field],field
        assert settings_copy['config']['generateStorefrontBinding'] is False
        assert trusted['config']['generateStorefrontBinding'] is True
        route=json.loads((g/'accepted.json').read_bytes())
        assert route['savedBinding'] is True
        reconnect=json.loads((g/'journal/03-reopened.json').read_bytes())
        assert reconnect['savedBinding'] is True and route['generation']==reconnect['generation']
        print('Tagged names, target, retired key and explicitly chosen saved binding survived. Original dashboard preferences remain unchanged.')
    cli=g/'sidecar/utm.exe'
    subprocess.check_output([cli,'handoff','rollback',g/'journal'])
    subprocess.check_output([cli,'handoff','recover',g/'journal',root/'recover'])
    assert (root/'recover/original.verse').read_bytes()==original==source.read_bytes()
    assert (root/'recover/preferences.json').read_bytes()==(g/'export/preferences.json').read_bytes()
    print('Normal host passed',receipt['lane'],receipt['sha256'],'review, explicit approval, two native openings, editable undo, restart, revoke, legacy retention, exact recovery')
def main():
    receipt,package=check_assembly(P(sys.argv[1]))
    with tempfile.TemporaryDirectory(prefix='utm-compare-') as folder:
        root=P(folder).resolve()
        exercise(root,unpack(receipt,package,root),receipt)
if __name__=='__main__':main()
