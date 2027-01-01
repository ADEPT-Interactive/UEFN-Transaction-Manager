"""Extra release check in a new Xvfb/DBus session. No injected JavaScript.
Use sh tests/linux_release.sh saved-x11 or matrix-x11. Keep the GTK sandbox enabled.
"""
import json
import os
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path as P

from packaged_checks import sample, read_store, check_cli
from native_pair import GUI, CLI, NEXT, digest

if not (__debug__ and sys.platform=='linux' and os.getuid()!=0 and os.environ.get('DISPLAY')
        and os.environ.get('UTM_SAVED_XVFB')=='1' and os.environ.get('DBUS_SESSION_BUS_ADDRESS')
        and not os.environ.get('WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS')):
    raise SystemExit('Use an isolated saved-x11 or matrix-x11 phase as a non-root Linux user.')
import gi
gi.require_version('Atspi','2.0')
from gi.repository import Atspi, GLib

def walk(obj):
    yield obj
    for index in range(obj.get_child_count()):
        child=obj.get_child_at_index(index)
        if child:
            yield from walk(child)

def command(*args):
    return subprocess.check_output(args,timeout=25).decode().strip()

def matrix_flow(phase,profile,find,press,capture,search_checks):
    def choose():
        press('Save cases')
        find('12 cases selected')
        toggle=find('Cancel prompt',enabled=True,role=Atspi.Role.CHECK_BOX)
        assert not toggle.get_state_set().contains(Atspi.StateType.CHECKED)
        assert Atspi.Action.get_n_actions(toggle)>0 and Atspi.Action.do_action(toggle,0)
        find('24 cases selected')
        press('Review checks')
        find('Add 24 checks',True,True)

    if phase=='Save':
        press('Run matrix')
        find('Page 1 of 3')
        capture('grid')
        choose()
        find('Review new checks')
        capture('review')
        press('Cancel')
        find('Page 1 of 3')
        assert not list(profile.rglob('Checks/*.json')), 'Cancel changed the local set'
        choose()
        press('Add 24 checks')
        find('24 checks added')
        find('Matches the saved result')
        capture('saved')
        return

    press('Saved checks')
    if phase=='Reopen':
        find('24 of 24')
        search_checks('provision_12')
        find('2 of 24')
        find('Pine Valley Trail Rations')
        capture('search')
        press('Replay')
        find('BuyOffer returned true')
        find('Pine Valley Trail Rations')
        capture('replayed')
        press('Saved checks')
        find('24 of 24')
        press('Undo change')
        find('Keep a result to compare later')
        capture('undo')
    else:
        assert phase=='Verify'
        find('Keep a result to compare later')
        capture('verified')

def run_phase(app,profile,env,catalog,out,phase,matrix=False):
    proc=subprocess.Popen([app/'utm-studio',catalog],env=env,cwd=profile)
    desktop=Atspi.get_desktop(0)
    window=None
    def wait(predicate,label):
        end=time.monotonic()+25
        while time.monotonic()<end:
            assert proc.poll() is None, (label,proc.returncode)
            try:
                value=predicate()
                if value:return value
            except GLib.Error:
                pass # WebKit replaces accessible nodes when views change.
            time.sleep(.12)
        if window:capture('failed-'+phase)
        raise TimeoutError(label)
    def application():
        for i in range(desktop.get_child_count()):
            child=desktop.get_child_at_index(i)
            if child and child.get_process_id()==proc.pid:return child
    def capture(label):
        assert P('/proc',str(proc.pid),'exe').resolve()==app/'native'/GUI
        # WebKit exposes the new accessibility tree before software composition finishes.
        time.sleep(3)
        image=out/(label+'.png')
        command('import','-window',window,str(image))
        assert image.stat().st_size>10000 and image.read_bytes()[:8]==bytes.fromhex('89504e470d0a1a0a')
    def find(name,button=False,enabled=False,*,role=None,editable=False):
        def lookup():
            for item in walk(root):
                if button and 'button' not in item.get_role_name():continue
                if role is not None and item.get_role()!=role:continue
                if editable:
                    interfaces=item.get_interfaces()
                    # Ubuntu WebKitGTK exposes HTML inputs as entry + Text
                    # without EditableText. Ctrl+F must still visibly focus the
                    # named entry and real typing must filter to two results.
                    if ('EditableText' not in interfaces and
                            not (item.get_role_name()=='entry' and 'Text' in interfaces)):continue
                states=item.get_state_set()
                if not states.contains(Atspi.StateType.VISIBLE):continue
                if enabled and not states.contains(Atspi.StateType.ENABLED):continue
                label=(item.get_name() or '').strip()
                if button:
                    if label==name and Atspi.Action.get_n_actions(item)>0:return item
                elif name in label:
                    return item
                elif 'Text' in item.get_interfaces():
                    # WebKitGTK can expose static text via Atspi.Text only.
                    if name in (Atspi.Text.get_text(item,0,-1) or ''):return item
        return wait(lookup,name)
    def press(name):
        item=find(name,True,True)
        assert item.get_state_set().contains(Atspi.StateType.ENABLED), name
        # Invoke an accessible action on the owned WebKit element. Never use a
        # system-wide shortcut or search for a window without a matching PID.
        assert Atspi.Action.get_n_actions(item)>0 and Atspi.Action.do_action(item,0), name
        time.sleep(.3)
    try:
        root=wait(application,'isolated GTK process')
        find('Offer name')
        window=command('xdotool','search','--sync','--onlyvisible','--pid',str(proc.pid),
                       '--name','UEFN Transaction Manager').splitlines()[0]
        assert P('/proc',str(proc.pid),'exe').resolve()==app/'native'/GUI
        command('xdotool','windowmove',window,'0','0')
        command('xdotool','windowfocus',window)
        press('Test bench')
        if matrix:
            def search_checks(query):
                # Only the owned app in this newly created virtual display can
                # receive input. Check both the X11 focus and AT-SPI's field.
                def owned_focus():
                    return (proc.poll() is None and command('xdotool','getwindowfocus')==window
                            and command('xdotool','getwindowpid',window)==str(proc.pid))
                find('Search saved checks',editable=True)
                assert owned_focus(), 'Another window has focus before search'
                command('xdotool','key','--clearmodifiers','ctrl+f')
                def focused_search():
                    item=find('Search saved checks',editable=True)
                    return item.get_state_set().contains(Atspi.StateType.FOCUSED)
                wait(focused_search,'Ctrl+F must focus Search saved checks')
                assert owned_focus(), 'Wrong input target after Ctrl+F'
                command('xdotool','type','--delay','35',query)
            matrix_flow(phase,profile,find,press,capture,search_checks)
        else:
            if phase=='save':
                press('Run scenario')
                find('Simulated cost')
                press('Save check')
                find('Check name')
                # The modal's default title includes the listing and the outcome.
                press('Save check')
            else:
                press('Saved checks')
            find('Matches the saved result')
            capture(phase)
            if phase=='reopen':
                press('Inspect listing')
                press('Decrease by 50')
                press('Apply')
                # The save indicator can already read "Saved locally".
                find('Undo draft edit · Ctrl+Z',True,True)
                press('Changes')
                find('One saved check needs review')
                press('Edit prices')
                press('Select all')
                find('Allowed change for this selection')
                press('Review changes')
                find('The saved check matches')
                find('1 restored')
                find('700 → 750')
                press('Back to prices')
                find('Allowed change for this selection')
                press('Review changes')
                find('700 → 750')
                press('Cancel')
                find('One saved check needs review')
                press('View checks')
                find('Simulated spend')
                find('750 V-Bucks')
                find('700 V-Bucks')
                capture('different')
                press('Use current result')
                press('Cancel')
                find('Simulated spend')
                press('Use current result')
                press('Update check')
                find('Matches the saved result')
                press('Undo change')
                find('Simulated spend')
                press('Undo draft edit · Ctrl+Z')
                find('Matches the saved result')
                capture('reverted')
                press('Replay')
                find('BuyOffer returned true')
                capture('replayed')
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:proc.wait(timeout=8)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=5)
    assert proc.returncode==-signal.SIGTERM, proc.returncode

def main():
    if sys.argv[1:] not in ([],['--matrix']):
        raise SystemExit('Use saved-x11 or matrix-x11.')
    matrix=sys.argv[1:]==['--matrix']
    label='matrix-x11-' if matrix else 'saved-x11-'
    # The independent package verifier checks the full extracted file set.
    app=P(command(sys.executable,'tests/verify_linux_release.py','--path'))
    record=json.loads((NEXT/'target/native-package.json').read_bytes())
    archive=json.loads((NEXT/'target/linux-desktop-package.json').read_bytes())
    for name in (GUI,CLI):
        assert digest((app/'native'/name).read_bytes())==record['binaries'][name]['sha256']
    out=P(tempfile.mkdtemp(prefix=label,dir=NEXT/'target'))
    print('Evidence',out,flush=True)
    with tempfile.TemporaryDirectory(prefix='utm-'+label) as tmp:
        root=P(tmp)
        profile=root/'Synthetic'
        profile.mkdir()
        env=dict(os.environ,HOME=str(profile),UEM_AGENT_HOME=str(profile),GDK_BACKEND='x11',
                 UEM_TEST_NO_GLOBAL_UEFN_PROBE='1',LANG='C.UTF-8',LC_ALL='C.UTF-8')
        for key in ('XDG_STATE_HOME','XDG_CONFIG_HOME','XDG_CACHE_HOME','XDG_DATA_HOME'):
            env[key]=str(profile/key)
        if matrix:
            from matrix_fixture import prepare
            from packaged_matrix import verify_group, MATRIX_VIEWS
            catalog=prepare(profile)

            def launch(phase):
                run_phase(app,profile,env,catalog,out,phase,matrix=True)

            report=verify_group(app/'native',profile,catalog,launch)
            expected=set(MATRIX_VIEWS)
        else:
            catalog,changed,suite,original=sample(root,profile)
            runs=[]
            for phase in ('save','reopen','verify'):
                run_phase(app,profile,env,catalog,out,phase)
                assert catalog.read_bytes()==original
                store=read_store(profile)
                if phase=='save':suite.write_text(json.dumps(store['suite']),encoding='utf8')
                assert store['suite']==json.loads(suite.read_bytes())
                runs.append(dict(phase=phase,sequence=store['sequence'],suite=digest(suite.read_bytes())))
            assert [r['sequence'] for r in runs]==[1,3,3]
            differences=check_cli(app/'native',catalog,changed,suite,profile,env)
            assert catalog.read_bytes()==original
            report=dict(format='utm.checks-restart.1',catalog=digest(original),receipts=runs,
                        cliExit=[0,1],differences=differences)
            expected={'save','reopen','verify','different','reverted','replayed'}
        assert P(command(sys.executable,'tests/verify_linux_release.py','--path'))==app
        report.update(archive=archive['sha256'],native=record['sha256'],binary=record['binaries'][GUI]['sha256'],
                      runtime='WebKitGTK/Xvfb',termination='SIGTERM',
                      views={p.name:digest(p.read_bytes()) for p in sorted(out.glob('*.png'))})
        assert set(report['views'])=={key+'.png' for key in expected}
        (out/'results.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf8')
        if matrix:
            print('PASS matrix through three relocated launches, cancellation, 24 cases, search, replay, undo and exact CLI comparison.')
        else:
            print('PASS saved checks through three relocated launches, approval/undo, replay, CLI and unchanged catalog.')

if __name__=='__main__':main()
