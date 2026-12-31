"""End-to-end CLI checks. Use --tagged for the real 4.6.1 installation function in a disposable home."""
from pathlib import Path as P
import json,os,subprocess,sys,tempfile
from guide_history import validated,tagged,CLIENTS

CLI=P(sys.argv[1]).resolve(strict=True)
NAME='uefn-transaction-manager'
ROOT=P(__file__).resolve().parents[1]

def files(folder):
    return {p.relative_to(folder).as_posix():p.read_bytes() for p in folder.rglob('*') if p.is_file()}

def test(home):
    env={**os.environ,**{k:str(home) for k in ('HOME','USERPROFILE','APPDATA','LOCALAPPDATA','XDG_STATE_HOME','XDG_CONFIG_HOME','TMP','TEMP')}}
    def call(*args,fail=False):
        p=subprocess.run([CLI,'skill',*args],env=env,cwd=home,capture_output=True,timeout=12)
        if fail:
            assert p.returncode==2 and 'error' in json.loads(p.stderr),p
            return
        assert p.returncode==0,p.stderr
        return json.loads(p.stdout)
    call('inspect','../other',fail=True)
    call('read','../../Cargo.lock',fail=True)
    guide=files(ROOT/'agent-skill')
    assert len(guide)==10
    for k,v in guide.items(): assert call('read',k)['body'].encode()==v
    for client,dirname in [('codex','.agents'),('claude','.claude'),('cursor','.cursor')]:
        def view():return call('inspect',client)
        def change(status,fail=False):return call(status['action'],client,'--review',status['review'],fail=fail)
        target=home/dirname/'skills'/NAME
        status=view()
        assert status['state']=='absent' and status['action']=='install'
        assert P(status['targetPath'])==target and not target.parent.exists()
        assert not (target/'.utm-install.json').exists()
        call('install',client,fail=True)
        call('install',client,'--review','0'*64,fail=True)
        assert not target.parent.exists()
        active=change(status)
        initial=files(target)
        assert active['upToDate'] and active['action']=='remove'
        assert initial=={**guide,'.utm-install.json':initial['.utm-install.json']}
        assert view()['review']==active['review']
        change(status,fail=True)
        call('remove','codex' if client!='codex' else 'cursor','--review',active['review'],fail=True)
        extra=target/'readme.user'
        extra.write_text('mine')
        assert view()['state']=='protected' and not view()['action']
        change(active,fail=True)
        assert extra.read_text()=='mine'
        extra.unlink()
        link=home/'hard-link'
        os.link(target/'SKILL.md',link)
        try:
            assert view()['state']=='protected'
            change(active,fail=True)
        finally:link.unlink()
        (target/'SKILL.md').write_text('retained')
        assert view()['state']=='protected'
        change(active,fail=True)
        assert (target/'SKILL.md').read_text()=='retained'
        (target/'SKILL.md').write_bytes(initial['SKILL.md'])
        removed=change(active)
        assert removed['state']=='absent' and not target.exists()
        assert files(P(removed['retained']))==initial
        assert target.parent.is_dir()
        assert not list(target.parent.iterdir())
    print('Three user-scoped clients, read-only inspection, 10 embedded guides, review binding, changed files, linked files, archive and removal passed')
    history=validated()
    def install_fixture(path,kind):
        for k,v in history[kind].items():
            out=path/k
            out.parent.mkdir(exist_ok=True,parents=True)
            with out.open('xb') as f:f.write(v.encode())
    if '--tagged' in sys.argv:tagged(home,env)
    for client,directory in CLIENTS:
        target=home/directory/'skills'/NAME
        if '--tagged' not in sys.argv:install_fixture(target,'legacy')
        old=files(target)
        assert old=={k:v.encode() for k,v in history['legacy'].items()}
        legacy=view()
        assert legacy['state']=='legacy' and legacy['action']=='update'
        active=change(legacy)
        assert active['upToDate'] and active['backup']=='legacy' and active['action']=='restore'
        prior=P(active['retained'])
        assert files(prior)==old
        if client=='cursor':
            # Simulate interruption after archiving the guide, before activation.
            target.rename(home/'interrupted')
            interrupted=view()
            assert interrupted['action']=='restore' and interrupted['state']=='absent'
            change(active,fail=True)
            active=interrupted
        restored=change(active)
        assert restored['state']=='legacy' and files(target)==old
        change(active,fail=True)
        target.rename(home/(client+'-old'))
        install_fixture(target,'earlier')
        previous=files(target)
        older=view()
        assert older['state']=='earlier' and older['action']=='update'
        active=change(older)
        assert active['backup']=='earlier' and files(P(active['retained']))==previous
        assert change(active)['state']=='earlier' and files(target)==previous
        # A native guide update must also preserve an existing original 4.x slot.
        install_fixture(prior,'legacy')
        change(older,fail=True)
        both=view()
        assert both['backup']=='legacy' and both['state']=='earlier'
        active=change(both)
        kept=P(active['retained'])
        assert active['action']=='restore' and active['backup']=='legacy'
        assert files(prior)==old and files(kept)==previous
        edited=prior/'SKILL.md'
        edited.write_bytes(b'manual')
        assert view()['backup']=='protected' and not view()['action']
        change(active,fail=True)
        edited.write_bytes(old['SKILL.md'])
        assert change(active)['state']=='legacy' and files(target)==old and files(kept)==previous
    print(('Tagged 4.6.1 installer' if '--tagged' in sys.argv else 'Portable historical guide fixtures')+
          ' and earlier native guide passed for all three clients. Update, restore, older backup, stale review and interrupted activation verified.')
    if os.name!='nt':
        other=home/'foreign'
        other.mkdir()
        fake=home/'other'
        fake.mkdir()
        (fake/'.agents').symlink_to(other,target_is_directory=True)
        p=subprocess.run([CLI,'skill','inspect','codex'],cwd=fake,env={**env,'HOME':str(fake)},capture_output=True)
        assert p.returncode==2 and list(other.iterdir())==[]
        print('Linked parent refused')

if __name__=='__main__':
    with tempfile.TemporaryDirectory(prefix='utm-guide-') as root:test(P(root).resolve())
