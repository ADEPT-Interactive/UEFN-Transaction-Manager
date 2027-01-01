"""Cross-platform structural contract for Linux packaging. Does not execute ELF or install anything."""
import hashlib,importlib.util,json,os,sys,tempfile,tarfile,io,tomllib
from contextlib import redirect_stdout
from unittest import mock
from pathlib import Path as P
NEXT=P(__file__).resolve().parents[1]
sys.path.insert(0,str(NEXT))
from package_native import pack_archive
from distribution import finalize,sha
def load(name):
    path=NEXT/'studio/distribution'/(name+'.py')
    spec=importlib.util.spec_from_file_location(name,path)
    module=importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module
pkg=load('package')
installer=load('user-install')
metrics=load('process_metrics')
def refuse(fn,*args):
    try:fn(*args)
    except (SystemExit,ValueError,FileNotFoundError):return
    raise AssertionError('expected refusal')


def exercise_metrics():
    # Fixed /proc-style data, no measurements or process queries on this host.
    line='21 (Web worker) with space) S 5 1 2 3 4 5 6 7 8 9 104 6 20 8 0 0 3 0 987 0'
    fields=metrics.cpu_fields(line,21,5)
    assert fields==dict(self_ticks=110,waited_ticks=28,start_ticks=987)
    refuse(metrics.cpu_fields,line,21,11)
    refuse(metrics.cpu_fields,line.replace(') S ',') Z '),21,5)
    names=('utm-desktop','WebKitNetworkPr','WebKitWebProces')
    a=[dict(pid=i+2,name=name,**fields) for i,name in enumerate(names)]
    b=[dict(r, self_ticks=r['self_ticks']+3, Pss=100, Rss=120) for r in a]
    b[0]['waited_ticks']+=1
    first=metrics.cpu_sample(a,14,100)
    last=metrics.cpu_sample(b,19,100)
    cpu=metrics.cpu_interval(first,last)
    assert (cpu['idle_cpu_ms'],cpu['idle_one_core_pct'])==(100,2)
    assert (cpu['live_cpu_ms'],cpu['waited_cpu_ms'])==(3390,850)
    trial=dict(window_s=1,nonblank_s=4,idle_start_s=14,sample_s=19,processes=b,idle_start=a,
               rss_kib=360,pss_kib=300,cpu=cpu)
    trials=[dict(trial,trial=i) for i in (1,2,3)]
    assert metrics.summarize(trials)['idle_one_core_pct']==2
    refuse(metrics.summarize,[*trials[:2],dict(trials[-1],cpu=dict(cpu,idle_cpu_ms=0))])
    refuse(metrics.summarize,[*trials[:2],dict(trials[-1],pss_kib=100)])
    refuse(metrics.cpu_interval,first,metrics.cpu_sample(a,19,250))
    refuse(metrics.cpu_interval,last,metrics.cpu_sample(a,24,100))
    refuse(metrics.cpu_sample,[*a,a[0]],14,100)
    # The PID is reused by another helper. Never report a negative or zero
    # idle CPU number from a different tree, even when memory is available.
    changed=[*b[:2],dict(b[-1],start_ticks=1066)]
    rotated=metrics.cpu_interval(first,metrics.cpu_sample(changed,19,100))
    assert rotated['idle_cpu_ms'] is None and rotated['joined']==rotated['departed']==1
    partial=metrics.summarize([*trials[:2],dict(trials[-1],cpu=rotated,processes=changed)])
    assert partial['idle_cpu_ms'] is None and partial['pss_kib']==300


def exercise_recovery(base, root, files):
    """Only temporary inert package trees. No real menu, desktop or OS install."""
    app = installer
    dest = app.DEST = base/'Test Home'/'opt'/'Copy'
    item = app.ENTRY = base/'Test Home'/'Menu'/'Expected.desktop'
    state = base/'Test Home'/'State'/'existing-draft'
    for path in (dest, item, state):
        path.parent.mkdir(parents=True)
    state.write_bytes(b'unchanged')
    expected = app.entry()
    app.SOURCE = root
    original = files['SHA256SUMS']

    # Do not create profiler or desktop artifacts. Only the ephemeral fixture
    # touches the filesystem. The real X11 lane runs the unmocked CLI.
    with redirect_stdout(io.StringIO()), mock.patch.object(os, 'fsync') as flush:
        with mock.patch.object(os, 'link', side_effect=PermissionError('menu unavailable')):
            refuse(app.install)
        assert app.verify(dest) == original and not item.exists()
        assert not list(item.parent.iterdir())
        refuse(app.install)
        app.SOURCE = dest
        refuse(app.repair)
        app.SOURCE = root
        icon = dest/'utm.png'
        icon.write_bytes(b'custom')
        refuse(app.repair)
        substituted = original.replace(sha(files['utm.png']).encode(),sha(b'custom').encode())
        (dest/'SHA256SUMS').write_bytes(substituted)
        assert app.verify(dest) == substituted
        refuse(app.repair)
        assert not item.exists()
        icon.write_bytes(files['utm.png'])
        (dest/'SHA256SUMS').write_bytes(original)
        app.repair()
        assert item.read_bytes() == expected and flush.call_count == 2
        app.repair()
        assert flush.call_count == 2
        # Stop the real publication routine between the atomic link and
        # staging cleanup. Explicit repair may remove that exact link only.
        item.unlink()
        with mock.patch.object(P, 'unlink', side_effect=PermissionError('interrupted cleanup')):
            try:
                app.publish_menu(expected)
            except PermissionError:
                pass
            else:
                raise AssertionError('Missing link interruption')
        stage, = item.parent.glob(app.temporary_prefix(expected) + '*.part')
        same = item.stat()
        assert same.st_nlink == 2 and item.samefile(stage)
        refuse(app.uninstall)
        third = item.parent / 'my-copy'
        os.link(item, third)
        refuse(app.repair)
        assert third.samefile(item) and stage.samefile(item)
        third.unlink()
        other = item.parent / (app.temporary_prefix(b'other') + 'x.part')
        stage.rename(other)
        # Matching text and name are insufficient if it is a separate file.
        decoy = item.parent / (app.temporary_prefix(expected) + 'separate.part')
        decoy.write_bytes(expected)
        refuse(app.repair)
        assert other.samefile(item) and decoy.read_bytes() == expected
        other.rename(stage)
        item.write_bytes(b'changed contents')
        refuse(app.repair)
        assert stage.read_bytes() == b'changed contents'
        item.write_bytes(expected)
        app.repair()
        assert os.path.samestat(same,item.stat()) and item.stat().st_nlink == 1 and not stage.exists()
        assert item.read_bytes() == decoy.read_bytes() == expected and state.read_bytes() == b'unchanged'
        decoy.unlink()
        app.repair()
        item.write_bytes(b'custom menu')
        refuse(app.repair)
        refuse(app.uninstall)
        assert item.read_bytes() == b'custom menu' and app.verify(dest) == original
        item.write_bytes(expected)
        extra = dest/'unsaved'
        extra.write_bytes(b'keep')
        refuse(app.uninstall)
        assert extra.read_bytes() == b'keep' and item.read_bytes() == expected
        extra.unlink()
        # A failed detach must restore the exact menu and leave the app whole.
        with mock.patch.object(P, 'rename', side_effect=PermissionError('busy')):
            try:
                app.uninstall()
            except PermissionError:
                pass
            else:
                raise AssertionError('detach failure not observed')
        assert app.verify(dest) == original and item.read_bytes() == expected
        # An interruption *after* detach cannot consume state or obstruct reinstall.
        with mock.patch.object(app.shutil, 'rmtree', side_effect=OSError('interruption')):
            refuse(app.uninstall)
        assert not dest.exists() and not item.exists() and state.read_bytes() == b'unchanged'
        leftover, = dest.parent.iterdir()
        assert app.verify(leftover/'app') == original
        app.install()
        assert app.verify(dest) == original and item.read_bytes() == expected
        app.SOURCE = dest
        app.uninstall()
        app.SOURCE = root
        assert not dest.exists() and not item.exists() and state.read_bytes() == b'unchanged'
        assert app.verify(leftover/'app') == original and app.verify(root) == original


def test():
    exercise_metrics()
    with tempfile.TemporaryDirectory(prefix='utm-linux-structure-') as folder:
        base=P(folder)
        # Inert header only. This fixture can neither link nor start.
        stub=b'\x7fELF\x02\x01\x01'+b'\x00'*121
        binaries={'utm':stub,'utm-desktop':stub}
        inputs={**binaries,'LICENSE':b'fixture','README.md':b'synthetic offline archive'}
        version=tomllib.loads((NEXT/'Cargo.toml').read_text('utf8'))['package']['version']
        pin=finalize(inputs,version,'linux','webkitgtk-4.1')
        tar=base/'native.tar.xz'
        tar.write_bytes(pack_archive(inputs,False))
        record=dict(name=tar.name,target='x86_64-unknown-linux-gnu',format='utm.packaging.1',
                    archiveBytes=tar.stat().st_size,sha256=sha(tar.read_bytes()),files=len(inputs),
                    unpackedBytes=sum(map(len,inputs.values())),manifestSha256=pin,
                    binaries={k:dict(sha256=sha(v),bytes=len(v)) for k,v in binaries.items()})
        files=pkg.collect(tar,record)
        for key,wrong in [('manifestSha256','0'*64),('target','x86_64-pc-windows-gnu'),('files',2),('archiveBytes',1),('sha256','a'*64)]:
            refuse(pkg.collect,tar,{**record,key:wrong})
        name,body=pkg.build(files)
        assert pkg.build(files)==(name,body)
        with tarfile.open(fileobj=io.BytesIO(body),mode='r:xz') as t:
            assert sorted(m.name for m in t)==sorted(name+'/'+p for p in files)
            for key in pkg.EXEC:assert t.getmember(name+'/'+key).mode==0o755
        assert files['native/UTM-RELEASE.json']==inputs['UTM-RELEASE.json']
        assert files['utm.png']==(NEXT/'brand/utm-128.png').read_bytes()
        assert b'$here/native/utm-desktop' in files['utm-studio']
        root=base/'package with spaces'
        for k,v in files.items():
            path=root/k
            path.parent.mkdir(parents=True,exist_ok=True)
            path.write_bytes(v)
            path.chmod(0o755 if k in pkg.EXEC else 0o644)
        installer.verify(root)
        installer.SOURCE=root
        exercise_recovery(base,root,files)
        installer.DEST=base/'private test'/'app'
        prior=installer.entry()
        assert sha(files['SHA256SUMS']).encode() in prior
        added=root/'release.log'
        added.write_text('unlisted')
        refuse(installer.verify,root)
        added.unlink()
        icon=root/'utm.png'
        backup=icon.read_bytes()
        linked=base/'external-link'
        os.link(icon,linked)
        refuse(installer.verify,root)
        linked.unlink()
        icon.write_bytes(b'fault')
        refuse(installer.verify,root)
        index=root/'SHA256SUMS'
        index.write_bytes(files['SHA256SUMS'].replace(sha(backup).encode(),sha(icon.read_bytes()).encode()))
        installer.verify(root)
        assert installer.entry()!=prior
        index.write_bytes(files['SHA256SUMS']+b'0'*64+b'  ../outside\n')
        refuse(installer.verify,root)
        print('PASS Linux structure, receipt, modes, missing menu, interrupted link, unrelated files, cleanup recovery and CPU accounting. Inert inputs only.')
if __name__=='__main__':test()
