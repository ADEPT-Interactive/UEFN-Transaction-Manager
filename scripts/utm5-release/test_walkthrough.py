"""Run the guide's file staging, output checks and error handling with an inert command adapter."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest

import candidate as c
import manual as m
import manual_check as check


# This adapter is only a process and I/O fixture. It does not implement UTM.
ADAPTER = r"""
import json, os, sys
from pathlib import Path
args = sys.argv[1:]
assert args[0]=='lab' and args[2]=='catalog.json'
json.loads(Path(args[2]).read_bytes())
json.loads(Path(args[3]).read_bytes())
result = dict(argv=args, simulatedVBucks=7, granted=2, reasons=['test'], matched=4, changed=5,
              label='Expedition Pass · soirée 🌊')
sys.stdout.buffer.write(json.dumps(result,ensure_ascii=False).encode()+b'\n')
if '--patch' in args:
    json.loads(Path(args[args.index('--patch')+1]).read_bytes())
    sys.exit(int(os.environ['FIXTURE_STATUS']))
"""


def adapter(shell, src, app, folder, stub, status):
    env = {k:v for k,v in os.environ.items() if k.upper() in
           ('PATH','PATHEXT','SYSTEMROOT','WINDIR','SYSTEMDRIVE','COMSPEC','LANG','LC_ALL')}
    for k in ('HOME','TMP','TEMP','TMPDIR','APPDATA','LOCALAPPDATA','USERPROFILE'):
        env[k] = str(folder)
    env.update(FIXTURE_PYTHON=sys.executable, FIXTURE_SCRIPT=str(stub), FIXTURE_STATUS=str(status))
    if shell == 'powershell':
        body = check.recipe(src, shell)
        body = m.replace_once(body, r'(Get-Item -LiteralPath .\utm.exe).FullName', '$env:FIXTURE_PYTHON')
        body = m.replace_once(body, '& $utm @arguments', '& $utm -I -B $env:FIXTURE_SCRIPT @arguments')
        cmd = [Path(env['SYSTEMROOT'])/'System32/WindowsPowerShell/v1.0/powershell.exe',
               '-NoProfile', '-NonInteractive', '-Command', body]
    else:
        body = check.recipe(src, 'sh')
        match = re.fullmatch("python3 -I -B - <<'PY'\n(.*)\nPY\n", body, flags=re.S)
        assert match
        raw = m.replace_once(match[1], "Path('utm').resolve(strict=True)", '__import__("sys").executable')
        raw = m.replace_once(raw, '[utm, *command.split()]',
                             '[utm, "-I", "-B", __import__("os").environ["FIXTURE_SCRIPT"], *command.split()]')
        cmd = [sys.executable, '-I', '-B', '-c', raw]
    return subprocess.run(cmd, cwd=app, capture_output=True, timeout=20, env=env)


class Walkthrough(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.src = {k:c.read(c.ROOT / k) for k in [m.TEMPLATES+'EXAMPLE.md',
                   *(m.SAMPLE+name+'.json' for name in m.EXAMPLES)]}

    def run_recipe(self, shell):
        with tempfile.TemporaryDirectory(prefix='utm-example-') as temp:
            root = Path(temp).resolve()
            stub = root / 'inert.py'
            stub.write_text(ADAPTER, encoding='utf8')
            app = root / 'Example folder'
            app.mkdir()
            guide = m.example(self.src)
            path = app/'EXAMPLE.md'
            path.write_bytes(guide)
            good = root/'Good run'
            good.mkdir()
            p = adapter(shell,self.src,app,good,stub,1)
            self.assertEqual(p.returncode,0,p.stderr[:400])
            self.assertEqual(p.stdout.splitlines()[:3], [
                b'New player spent 7 and received 2 pass.', b'Owner spent 7 and received 2 more. Reason = test.',
                b'Before = 4 matches. Proposed edit = 5 changes. Original = 4 matches.'])
            created, = good.glob('utm-pass-*')
            results = {k:dict(argv=cmd.split(),simulatedVBucks=7,granted=2,reasons=['test'],matched=4,changed=5,
                              label='Expedition Pass · soirée 🌊')
                       for k,_,cmd,_ in m.TRIALS}
            check.recipe_results(created,self.src,results)
            (created/'replay.json').write_bytes(b'{}')
            with self.assertRaisesRegex(ValueError, 'differs'):
                check.recipe_results(created,self.src,results)
            bad = root/'Error run'
            bad.mkdir()
            p = adapter(shell,self.src,app,bad,stub,2)
            self.assertNotEqual(p.returncode,0)
            self.assertIn(b'proposal.json',p.stderr)
            self.assertFalse(list(bad.rglob('replay.json')))
            self.assertEqual(list(app.iterdir()),[path])
            self.assertEqual(path.read_bytes(),guide)

    @unittest.skipUnless(sys.platform=='win32', 'Windows PowerShell only')
    def test_windows_powershell(self):
        self.run_recipe('powershell')

    def test_linux_recipe_python_body(self):
        self.run_recipe('sh')

    def test_guide_must_be_the_reviewed_source(self):
        with self.assertRaisesRegex(ValueError,'recipe changed'):
            check.recipe({**self.src,m.TEMPLATES+'EXAMPLE.md':b'different'},'sh')


if __name__=='__main__':
    unittest.main()
