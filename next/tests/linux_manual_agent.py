"""Exercise the unpacked customer build on a fresh, private Xvfb and D-Bus.

Read the copied configurations and rendered fields via GTK and AT-SPI. There is
no test flag for Studio, JavaScript injection or stored endpoint. Use only the
agent-x11 phase of scripts/utm5-release/manual_check.py.
"""
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import tempfile
import time

import replay
import shared_session as session


def command(*args):
    return subprocess.check_output(args, timeout=22).decode().strip()


def walk(node):
    yield node
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child:
            yield from walk(child)


def isolated(app, out):
    area = Path(os.environ['TMPDIR']).resolve(strict=True)
    if not (__debug__ and sys.platform == 'linux' and os.getuid() != 0
            and area.name.startswith('utm-menu-check-') and app == area / 'Manual download'
            and out.is_dir() and not list(out.iterdir())
            and os.environ.get('UTM_MANUAL_XVFB') == 'agent-x11'
            and os.environ.get('DBUS_SESSION_BUS_ADDRESS')
            and re.fullmatch(r':[0-9]+(?:\.0)?', os.environ.get('DISPLAY', ''))
            and Path(os.environ['XAUTHORITY']).resolve(strict=True).is_relative_to(area)
            and not os.environ.get('WAYLAND_DISPLAY')
            and not os.environ.get('WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS')):
        raise SystemExit('Requires the dedicated manual download check, private Xvfb and sandbox.')


def visible_offer(title, price, revision):
    assert title == session.TITLE and price == 250
    assert re.fullmatch(r'[a-f0-9]{12}-[0-9]+', revision)
    return dict(name=title, revision=revision)


def field_matches(label, name, dom_id, role, interfaces):
    """WebKitGTK exposes HTML numeric inputs as spin buttons or editable entries."""
    ident = {'Local TCP port': 'i_port', 'Client format': 'i_config', 'Price': 'price'}[label]
    if dom_id and dom_id != ident:
        return False
    if label not in ' '.join(name.split()) and dom_id != ident:
        return False
    if label == 'Client format':
        return role in ('combo box', 'list box', 'menu button')
    # WebKitGTK on Ubuntu reports an entry with Text and Action, but no
    # EditableText. Its actual value before and after typing is checked below.
    return ((role == 'spin button' and ('Text' in interfaces or 'Value' in interfaces))
            or (role == 'entry' and 'Text' in interfaces)
            or (role == 'text' and 'EditableText' in interfaces and 'Text' in interfaces))


def run(app, out, profile, project):
    import gi
    gi.require_version('Atspi', '2.0')
    gi.require_version('Gtk', '3.0')
    from gi.repository import Atspi, GLib, Gtk, Gdk

    clipboard = Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
    desktop = Atspi.get_desktop(0)
    proc = subprocess.Popen([app/'utm-studio', project], cwd=profile,
                            stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def wait(check, label):
        deadline = time.monotonic() + 24
        while time.monotonic() < deadline:
            assert proc.poll() is None, 'Unexpected desktop exit'
            try:
                result = check()
                if result:
                    return result
            except GLib.Error:
                pass  # WebKit replaces nodes on every view change.
            time.sleep(.12)
        # Report only role information and the presence of fixed UI labels.
        # Never print the clipboard, endpoint, revision or project details.
        if label != 'Isolated GTK process':
            inventory = set()
            try:
                for node in walk(root):
                    if not node.get_state_set().contains(Atspi.StateType.VISIBLE):
                        continue
                    name = ' '.join((node.get_name() or '').split())
                    kind = node.get_role_name()
                    tags = [s for s in ('Local TCP port','Enable access','Client format','Price',
                                        'Enable local MCP access?', 'Offer name','Undo draft edit') if s in name]
                    interfaces = set(node.get_interfaces()) & {'Text','EditableText','Value','Action'}
                    if tags or 'EditableText' in interfaces or 'Value' in interfaces:
                        inventory.add((kind, tuple(tags), tuple(sorted(interfaces))))
                print('Visible control types', sorted(inventory)[:28], flush=True)
            except GLib.Error:
                pass
        raise TimeoutError(label)

    def process():
        for i in range(desktop.get_child_count()):
            child = desktop.get_child_at_index(i)
            if child and child.get_process_id() == proc.pid:
                return child

    def ownership():
        assert proc.poll() is None
        assert Path('/proc', str(proc.pid), 'exe').resolve() == app/'native/utm-desktop'
        assert command('xdotool', 'getwindowpid', win) == str(proc.pid)
        assert command('xdotool', 'getwindowfocus') == win

    def lookup(condition, label, within=None):
        def find():
            for item in walk(within if within is not None else root):
                if item.get_state_set().contains(Atspi.StateType.VISIBLE):
                    result = condition(item, (item.get_name() or '').strip())
                    if result:
                        return result
        return wait(find, label)

    def text(item):
        return (Atspi.Text.get_text(item, 0, -1) or '').strip() if 'Text' in item.get_interfaces() else ''

    def contains(wanted):
        return lookup(lambda node, name: wanted in name or wanted in text(node), 'Expected visible content')

    def press(name, within=None, offer=False):
        def find(node, label):
            if 'button' not in node.get_role_name() or not node.get_state_set().contains(Atspi.StateType.ENABLED):
                return None
            matches = label.startswith(name + ', ') and ', 250 V-Bucks,' in label if offer else label == name
            return node if matches and Atspi.Action.get_n_actions(node) else None
        item = lookup(find, 'Expected button ' + name, within)
        ownership()
        assert Atspi.Action.do_action(item, 0), 'Button was not invoked'
        time.sleep(.25)

    def field_node(item, label, field):
        attrs = item.get_attributes() or {}
        identity = attrs.get('id') or attrs.get('html-id')
        return field_matches(field, label, identity, item.get_role_name(), item.get_interfaces())

    def keys(field, *values):
        def lookup_field(item, name):
            return item if field_node(item, name, field) and item.get_state_set().contains(
                Atspi.StateType.ENABLED) else None
        item = lookup(lookup_field, 'Control ' + field)
        ownership()
        def has_focus():
            return any(node.get_state_set().contains(Atspi.StateType.FOCUSED)
                       and node.get_state_set().contains(Atspi.StateType.VISIBLE)
                       and lookup_field(node, (node.get_name() or '').strip()) for node in walk(root))
        # Some GTK bridges don't implement Component.grab_focus. Use ordinary
        # keyboard navigation only in this owned window on the isolated Xvfb.
        try:
            Atspi.Component.grab_focus(item)
        except GLib.Error:
            pass
        time.sleep(.2)
        for _ in range(60):
            if has_focus():
                break
            ownership()
            command('xdotool', 'key', '--clearmodifiers', 'Tab')
            time.sleep(.08)
        wait(has_focus, 'Local focus for ' + field)
        ownership()
        command('xdotool', 'key', '--clearmodifiers', *values)

    def amount(node):
        if 'Value' in node.get_interfaces():
            return Atspi.Value.get_current_value(node)
        return int(text(node)) if text(node).isdigit() else None

    def copied():
        ownership()
        clipboard.clear()
        press('Copy config')
        def get():
            value = clipboard.wait_for_text()
            if not value or len(value) > 512:
                return None
            try:
                return json.loads(value)
            except ValueError:
                return None
        return wait(get, 'Copied MCP configuration')

    def capture(name):
        ownership()
        time.sleep(1)
        path = out / (name + '.png')
        command('import', '-window', win, str(path))
        assert path.stat().st_size > 10000 and path.read_bytes().startswith(b'\x89PNG\r\n\x1a\n')
        w, h, spread = command('identify', '-format', '%w %h %[fx:standard_deviation]', str(path)).split()
        assert int(w) >= 650 and int(h) >= 500 and .01 < float(spread) <= 1, 'Blank or clipped capture'

    def observe(revision):
        def find_revision(node, name):
            value = name if name == revision else text(node)
            return value if value == revision else None
        current = lookup(find_revision, 'Revision in Agent access')
        press('Offers')
        press(session.TITLE, offer=True)
        title = lookup(lambda n, s: text(n) if 'Offer name' in s
                       and (n.get_role_name() == 'entry' or 'EditableText' in n.get_interfaces())
                       and text(n) == session.TITLE else None, 'Changed offer in inspector')
        price = lookup(lambda n, s: amount(n) if field_node(n, s, 'Price')
                       and amount(n) == 250 else None, 'Changed price in inspector')
        capture('agent-edit')
        return visible_offer(title, price, current)

    def undo():
        press('Undo draft edit · Ctrl+Z')
        lookup(lambda n, s: n if s == 'Undo draft edit · Ctrl+Z' and
               not n.get_state_set().contains(Atspi.StateType.ENABLED) else None, 'Undo complete')
        capture('agent-undo')

    try:
        root = wait(process, 'Isolated GTK process')
        contains('Offer name')
        win = command('xdotool', 'search', '--onlyvisible', '--sync', '--pid', str(proc.pid),
                      '--name', 'UEFN Transaction Manager').splitlines()[0]
        command('xdotool', 'windowfocus', win)
        press('Agent access')
        contains('Connect a coding agent')
        lookup(lambda n, s: field_node(n, s, 'Local TCP port') and amount(n) == 8001, 'Initial Local TCP port')
        keys('Local TCP port', 'ctrl+a', '0')
        lookup(lambda n, s: field_node(n, s, 'Local TCP port') and amount(n) == 0,
               'Ephemeral port selection')
        press('Enable access')
        dialog = lookup(lambda n, s: n if n.get_role() == Atspi.Role.DIALOG and
                        s == 'Enable local MCP access?' else None, 'Explicit local access consent')
        press('Enable access', dialog)
        contains('Local access enabled')
        scoped = copied()
        keys('Client format', 'End')
        contains('The 4.x address follows the port')
        legacy = copied()
        configs = dict(scoped=scoped, legacy=legacy)
        report = session.verify(profile, configs=configs, observe=observe, undo=undo)
        press('Agent access')
        press('Stop access')
        contains('Connect a coding agent')
        assert session.fingerprint(profile) == report['originalHashes']
        return report
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=8)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=5)
                raise
        assert proc.returncode == -signal.SIGTERM


def main():
    app, out = (Path(x).resolve(strict=True) for x in sys.argv[1:])
    isolated(app, out)
    with tempfile.TemporaryDirectory(prefix='utm-linux-ui-') as temp:
        profile = Path(temp)
        for key in ('HOME', 'UEM_AGENT_HOME', 'XDG_DATA_HOME', 'XDG_STATE_HOME',
                    'XDG_CONFIG_HOME', 'XDG_CACHE_HOME', 'TMPDIR'):
            os.environ[key] = temp
        os.environ.update(GDK_BACKEND='x11', UEM_TEST_NO_GLOBAL_UEFN_PROBE='1',
                          MESA_SHADER_CACHE_DISABLE='true', LANG='C.UTF-8', LC_ALL='C.UTF-8')
        project = replay.prepare(profile)
        session.prepare(profile)
        before = session.fingerprint(profile)
        result = run(app, out, profile, project)
        assert result['originalHashes'] == session.fingerprint(profile) == before
        assert not (profile/'UTM-Studio/acceptance.jsonl').exists()
        result['revisionSha256'] = sha256(result.pop('checkedRevision').encode()).hexdigest()
        with (out/'agent.json').open('x', encoding='utf8') as writer:
            json.dump(result, writer, sort_keys=True)
            writer.write('\n')


if __name__ == '__main__':
    main()
