"""From next after build, in a disposable 1600x1050 Xvfb session only.
dbus-run-session -- xvfb-run -a -s '-screen 0 1600x1050x24' python3 tests/linux_interruption.py
"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

import gi
gi.require_version('Atspi', '2.0')
from gi.repository import Atspi
from replay import prepare

assert __debug__ and os.getuid() and os.environ.get('DISPLAY')
app = Path('target/Relocated Linux Studio').resolve()
binary = app / 'native/utm-desktop'
receipt = json.loads(Path('target/native-package.json').read_text())
out = Path(tempfile.mkdtemp(prefix='interruption-', dir='target'))
print('Evidence', out, flush=True)
changed = 'Cloud Summit Badge'


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def command(*args):
    return subprocess.check_output(args, timeout=25).decode().strip()


def nodes(root):
    yield root
    for i in range(root.get_child_count()):
        child = root.get_child_at_index(i)
        if child:
            yield from nodes(child)


def wait_for(test, label, seconds=20):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        assert proc.poll() is None, proc.returncode
        try:
            value = test()
            if value:
                return value
        except gi.repository.GLib.Error:
            pass  # disconnected nodes during a page transition
        time.sleep(.12)
    capture('timeout')
    raise TimeoutError(label)


def find(prefix, roles=('button', 'push button'), suffix=''):
    def lookup():
        for obj in nodes(root):
            if obj.get_role_name() in roles and obj.get_state_set().contains(Atspi.StateType.VISIBLE):
                name = obj.get_name() or ''
                if name.startswith(prefix) and name.endswith(suffix):
                    return obj
    return wait_for(lookup, prefix)


def offer(value=''):
    return Atspi.Text.get_text(find('Offer name', ('entry',), value), 0, -1)


def click(obj):
    assert proc.poll() is None and command('xdotool', 'getwindowpid', win) == str(proc.pid)
    assert command('xdotool', 'getwindowfocus') == win
    assert obj.get_state_set().contains(Atspi.StateType.ENABLED)
    if 'button' in obj.get_role_name() and Atspi.Action.get_n_actions(obj) > 0:
        assert Atspi.Action.do_action(obj, 0)
        time.sleep(1)
        return
    box = obj.get_extents(Atspi.CoordType.SCREEN)
    x, y = box.x + box.width // 2, box.y + box.height // 2
    assert 0 < x < 1600 and 0 < y < 1050, (x, y)
    command('xdotool', 'mousemove', str(x), str(y))
    command('xdotool', 'click', '1')
    time.sleep(1)


def capture(label):
    time.sleep(1)
    command('import', '-window', win, str(out / (label + '.png')))


assert digest(binary) == receipt['binaries']['utm-desktop']['sha256']
print('Packaged Studio', digest(binary))
desk = Atspi.get_desktop(0)
with tempfile.TemporaryDirectory(prefix='utm-interruption-') as tmp:
    home = Path(tmp)
    desc = prepare(home)
    verse = desc.parent / 'Content/managed_transactions.verse'
    before = [digest(desc), digest(verse)]
    print('Descriptor and Verse', *before)
    env = dict(os.environ, HOME=tmp, UEM_AGENT_HOME=tmp, GDK_BACKEND='x11',
               UEM_TEST_NO_GLOBAL_UEFN_PROBE='1')
    for key in ('XDG_STATE_HOME', 'XDG_CONFIG_HOME', 'XDG_CACHE_HOME', 'XDG_DATA_HOME'):
        env[key] = str(home / key)
    for trial in range(6):
        start = time.monotonic()
        proc = subprocess.Popen([app / 'utm-studio', desc], cwd=tmp, env=env)
        try:
            win = command('xdotool', 'search', '--sync', '--onlyvisible', '--pid',
                          str(proc.pid), '--name', 'UEFN Transaction Manager').splitlines()[0]
            assert Path('/proc', str(proc.pid), 'exe').resolve() == binary
            command('xdotool', 'windowfocus', win)
            root = wait_for(lambda: next((a for a in
                            (desk.get_child_at_index(i) for i in range(desk.get_child_count()))
                            if a and a.get_process_id() == proc.pid), None), 'GTK app')
            current = offer()
            print('Launch', trial, 'PID', proc.pid, 'offer', repr(current),
                  'ready_s', round(time.monotonic() - start, 3), flush=True)
            assert current and current != changed
            if trial == 0:
                original = current
                time.sleep(2)  # let the initial project rendering settle before keyboard input
                click(find('Offer name', ('entry',)))
                command('xdotool', 'key', '--clearmodifiers', 'ctrl+a')
                command('xdotool', 'type', '--delay', '45', changed)
                command('xdotool', 'key', 'ctrl+Return')
                time.sleep(1)
                assert offer(changed) == changed
                click(find('Recovery'))
                click(find('Save applied edits automatically', ('check box', 'switch', 'toggle button')))
                draft = wait_for(lambda: next(home.rglob('*.utm-work'), None), 'draft on disk')
                record = json.loads(draft.read_bytes())
                assert record['automatic'] and changed in json.dumps(record['catalog'])
                saved = digest(draft)
                print('Automatic draft', saved, flush=True)
            else:
                assert current == original and digest(draft) == saved
            if trial == 5:
                click(find('Recovery'))
                click(find('Compare draft 1'))
                restore = find('Restore draft')
                def diff_ready():
                    texts = []
                    for obj in nodes(root):
                        texts.append(obj.get_name() or '')
                        if 'Text' in obj.get_interfaces():
                            texts.append(Atspi.Text.get_text(obj, 0, -1) or '')
                    return ' '.join(texts) if all(any(s in t for t in texts)
                                                  for s in (original, changed)) else None
                names = wait_for(diff_ready, 'both names in draft comparison')
                capture('compare')
                assert original in names and changed in names
                click(restore)
                click(find('Offers'))
                assert offer(changed) == changed
                capture('restored')
                click(find('Undo draft edit'))
                assert offer(original) == original
                capture('undo')
            assert before == [digest(desc), digest(verse)]
        finally:
            if proc.poll() is None:
                proc.kill()
            proc.wait(timeout=5)
        assert proc.returncode == -9
    print('PASS five immediate relaunches, original first, reviewed restore, undo, hashes unchanged')
