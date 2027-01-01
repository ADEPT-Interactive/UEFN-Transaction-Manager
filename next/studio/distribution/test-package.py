"""Run in a clean directory. Pass the trusted candidate tar.xz. No GUI needed."""
from pathlib import Path
import fcntl, os, subprocess, sys, tarfile, tempfile
assert sys.platform=='linux' and os.getuid()!=0 and __debug__
assert sys.argv[2:] in ([], ['--manual'])
manual=sys.argv[2:]==['--manual']
archive=Path(sys.argv[1]).resolve()
with tarfile.open(archive) as t:
    for m in t:
        assert m.isfile() and not m.name.startswith('/') and '..' not in Path(m.name).parts
        exe=Path(m.name).name in {'utm','utm-studio','utm-desktop','user-install.py'}
        assert m.mode==(0o755 if exe else 0o644)
with tempfile.TemporaryDirectory() as tmp:
    root=Path(tmp)
    subprocess.run(['tar','-xJf',archive],cwd=root,check=True)
    source=(root/archive.name.removesuffix('.tar.xz')).rename(root/'Moved Studio')
    home=root/'Empty Home'
    home.mkdir()
    dest=home/'.local/opt'/('utm-studio-5' if manual else 'utm-studio-5-dev5-private')
    data=home/'Data Space'
    entry=data/'applications'/f'{dest.name}.desktop'
    env=dict(os.environ,HOME=str(home),XDG_DATA_HOME=str(data),XDG_STATE_HOME=str(home/'.local/state'),
             XDG_CONFIG_HOME=str(home/'config'),XDG_CACHE_HOME=str(home/'cache'),UEM_TEST_NO_GLOBAL_UEFN_PROBE='1')
    def run(*args, ok=True):
        p=subprocess.run(args,cwd=source,env=env,text=True,capture_output=True,timeout=20)
        print(*args,p.returncode,(p.stdout+p.stderr).strip(),flush=True)
        assert (p.returncode==0)==ok
        return p.stdout+p.stderr
    def manage(op='install',ok=True):
        return run(sys.executable,'user-install.py',op,ok=ok)
    run('sha256sum','-c','SHA256SUMS','--quiet')
    run('./native/utm','version')
    manage()
    run('desktop-file-validate',entry)
    expected='UEFN Transaction Manager 5'+('' if manual else ' (Private)')
    assert 'Name='+expected in entry.read_text().splitlines()
    assert f'Exec="{dest}/utm-studio"' in entry.read_text()
    run(dest/'native/utm','version')
    manage(ok=False)
    marker=home/'.local/state/UTM-Studio/keep'
    marker.parent.mkdir(parents=True,exist_ok=True)
    marker.write_text('user state')
    extra=dest/'mine'
    extra.write_text('keep')
    manage('uninstall',False)
    assert extra.read_text()=='keep'
    extra.unlink()
    original=entry.read_bytes()
    entry.write_text('mine')
    manage('repair',False)
    manage('uninstall',False)
    assert entry.read_text()=='mine'
    entry.unlink()
    run(sys.executable,dest/'user-install.py','repair',ok=False)
    lock=os.open(dest.parent,os.O_RDONLY|os.O_DIRECTORY)
    try:
        fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
        manage('repair',False)
        assert not entry.exists()
    finally:
        os.close(lock)
    manage('repair')
    same=entry.stat()
    manage('repair')
    assert entry.read_bytes()==original and os.path.samestat(same,entry.stat())
    linked_menu=home/'second-entry'
    os.link(entry,linked_menu)
    manage('repair',False)
    manage('uninstall',False)
    assert linked_menu.read_bytes()==original
    linked_menu.unlink()
    # Model link success followed by process loss before hidden staging cleanup.
    import hashlib
    staging=entry.parent/('.utm-menu-'+hashlib.sha256(original).hexdigest()+'-stopped.part')
    os.link(entry,staging)
    manage('uninstall',False)
    assert entry.samefile(staging)
    manage('repair')
    assert not staging.exists() and os.path.samestat(same,entry.stat()) and entry.stat().st_nlink==1
    assert entry.read_bytes()==original and marker.read_text()=='user state'
    installed=dest/'utm.png'
    installed.write_bytes(b'changed')
    manage('uninstall',False)
    installed.write_bytes((source/'utm.png').read_bytes())
    # A replaced file plus a matching forged local list must still conflict with
    # the install receipt in the existing desktop entry.
    sums=dest/'SHA256SUMS'
    pristine=sums.read_bytes()
    other=b'changed'
    installed.write_bytes(other)
    before=hashlib.sha256((source/'utm.png').read_bytes()).hexdigest().encode()
    sums.write_bytes(pristine.replace(before,hashlib.sha256(other).hexdigest().encode()))
    run(sys.executable,dest/'user-install.py','uninstall',ok=False)
    entry.unlink()
    manage('repair',False)
    assert not entry.exists()
    sums.write_bytes(pristine)
    installed.write_bytes((source/"utm.png").read_bytes())
    manage('repair')
    assert entry.read_bytes()==original
    linked=home/'linked-copy'
    os.link(installed,linked)
    manage('uninstall',False)
    linked.unlink()
    run(sys.executable,dest/'user-install.py','uninstall')
    assert not dest.exists() and not entry.exists() and marker.read_text()=='user state'
    dest.symlink_to(home)
    manage(ok=False)
    dest.unlink()
    entry.write_text('existing')
    manage(ok=False)
    assert entry.read_text()=='existing' and not dest.exists()
    entry.unlink()
    (source/'utm.png').write_bytes(b'bad')
    manage(ok=False)
    assert not dest.exists() and not entry.exists()
    print('PASS archive permissions, relocation, checksum, CLI, menu repair, concurrent access, install, refusal cases and removal')
