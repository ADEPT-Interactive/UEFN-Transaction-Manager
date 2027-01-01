"""A real user-level NSIS installer with a private root. No registry, live profile or legacy installer."""
import json,os,shutil,subprocess,sys,tempfile
from pathlib import Path as P
from native_pair import NEXT,WINDOWS,digest,unpack

APP='UEFN Transaction Manager 5'
def tree(folder):
    return {p.relative_to(folder).as_posix():digest(p.read_bytes()) for p in folder.rglob('*') if p.is_file()}

def run(path):
    assert WINDOWS and not sys.flags.optimize
    meta=json.loads(path.read_bytes())
    assert meta['format']=='utm.win-private.1' and meta['release']==False and meta['registration']==False
    assert meta['requiresIsolatedProfile'] and meta['scriptSha256']==digest((NEXT/'studio/windows/native.nsi').read_bytes())
    setup=path.parent/meta['name']
    assert setup.name=='utm5-private-setup-'+meta['sha256'][:16]+'.exe' and setup.parent==path.parent
    assert digest(setup.read_bytes())==meta['sha256'] and setup.stat().st_size==meta['bytes']
    native=meta['native']
    assert native['target'].startswith('x86_64-pc-windows-') and native['name']==P(native['name']).name
    with tempfile.TemporaryDirectory(prefix='utm-private-setup-') as tmp:
        temp=P(tmp).resolve()
        working=temp/'Test folder 5'
        working.mkdir()
        obj=working/'Setup.exe'
        shutil.copyfile(setup,obj)
        assert digest(obj.read_bytes())==meta['sha256']
        reference=temp/'archive'
        unpack(path.parent/native['name'],reference,native)
        expected=tree(reference)
        profile=working/'UTM-Private-Profile'
        menu=profile/'Menu'
        programs=profile/'Programs'
        folder=programs/APP
        app=folder/'native'
        shortcut=menu/(APP+'.lnk')
        marker=profile/'DISPOSABLE-UTM-TEST'
        old=programs/'UEFN Transaction Manager'
        old.mkdir(parents=True)
        menu.mkdir()
        (old/'preserve.dat').write_bytes(b'legacy data')
        (menu/'UEFN Transaction Manager.lnk').write_bytes(b'legacy link fixture')
        state=profile/'settings'
        state.write_bytes(b'untouched')
        env={k:v for k,v in os.environ.items() if k.upper() in ('SYSTEMROOT','SYSTEMDRIVE','COMSPEC','WINDIR','PROCESSOR_ARCHITECTURE','NUMBER_OF_PROCESSORS','PATHEXT')}
        env.update({k:str(profile) for k in ('TEMP','TMP','HOME','LOCALAPPDATA','APPDATA','USERPROFILE','UEM_AGENT_HOME')})
        env.update(PATH=os.path.join(os.environ['SystemRoot'],'System32'),UEM_TEST_NO_GLOBAL_UEFN_PROBE='1')
        def action(which,code=0):
            r=subprocess.run([obj,'/S','/UTM='+which],cwd=working,env=env,timeout=105,capture_output=True)
            assert r.returncode==code,(which,r.returncode,code)
            assert state.read_bytes()==b'untouched' and (old/'preserve.dat').read_bytes()==b'legacy data'
            assert (menu/'UEFN Transaction Manager.lnk').read_bytes()==b'legacy link fixture'
        action('install',23)
        assert not folder.exists()
        marker.write_bytes(b'wrong')
        action('install',29)
        marker.write_bytes(b'utm.private.install.1\n')
        shortcut.write_bytes(b'custom')
        action('install',29)
        assert not folder.exists() and shortcut.read_bytes()==b'custom'
        shortcut.unlink()
        folder.mkdir()
        action('install',29)
        assert not shortcut.exists()
        folder.rmdir()
        action('install')
        assert tree(app)==expected and shortcut.is_file()
        saved=tree(folder)
        sizes=sum((folder/k).stat().st_size for k in saved)+shortcut.stat().st_size
        action('install',29)
        action('verify')
        print('Missing/invalid profile, custom link, occupied directory and duplicate refused. Exact native files verified',len(expected),sizes,'installed bytes',flush=True)
        original=shortcut.read_bytes()
        shortcut.write_bytes(original+b'tamper')
        action('remove',29)
        assert tree(folder)==saved and shortcut.read_bytes()==original+b'tamper'
        shortcut.write_bytes(original)
        extra=app/'user-document.md'
        extra.write_bytes(b'mine')
        action('remove',29)
        assert extra.read_bytes()==b'mine'
        extra.unlink()
        f=app/'utm-desktop.exe'
        clean=f.read_bytes()
        f.write_bytes(clean[:-1]+bytes([clean[-1]^1]))
        action('verify',29)
        action('remove',29)
        assert shortcut.read_bytes()==original
        f.write_bytes(clean)
        action('verify')
        print('Modified shortcut, extra documents and changed program retained without replacement')
        subprocess.run(['pwsh','-NoProfile','-File',NEXT/'tests/windows-installed.ps1',profile,
          native['binaries']['utm-desktop.exe']['sha256']],check=True,timeout=70,cwd=NEXT)
        assert tree(folder)==saved
        action('verify')
        guide=profile/'.agents/skills/uefn-transaction-manager/SKILL.md'
        saved_guide=guide.read_bytes()
        action('remove')
        assert not shortcut.exists() and not folder.exists()
        assert list(programs.iterdir())==[old] and guide.read_bytes()==saved_guide
        action('remove',29)
        action('install')
        assert tree(app)==expected
        action('remove')
        assert list(programs.iterdir())==[old] and guide.read_bytes()==saved_guide
        print('Real private NSIS remove, repeated removal refusal, reinstall and removal passed. Existing files and new guide retained')
        receipt=dict(installerSha256=meta['sha256'],archiveSha256=native['sha256'],fileCount=len(expected),
           installerBytes=meta['bytes'],nativeBytes=native['unpackedBytes'],shortcutBytes=len(original),installedBytes=sizes,
           shellExecute=False,verifiedShortcutTargetLaunch=True,registryTested=False,disposable=True)
        result=path.parent/('windows-install-'+meta['sha256'][:16]+'.json')
        result.write_text(json.dumps(receipt,indent=2)+'\n',encoding='utf8')
        print(result.name)
if __name__=='__main__':run(NEXT/'target/windows-native-setup.json')
