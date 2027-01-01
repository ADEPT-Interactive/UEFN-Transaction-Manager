"""Exercise the standalone review using only the selected package's CLI and stdio server."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

NEXT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(NEXT / 'launch/pass-review/workflow'))
from agent_review import FOLDER, inputs, review, verify


def run(exe: Path, folder: Path) -> dict:
    data = (FOLDER / 'catalog.json').read_bytes()
    src = folder / 'catalog.json'
    src.write_bytes(data)
    env = {k: v for k, v in os.environ.items() if k.upper() in
           ('PATH', 'SYSTEMROOT', 'WINDIR', 'SYSTEMDRIVE', 'LANG', 'LC_ALL', 'PATHEXT')}
    for key in ('HOME', 'USERPROFILE', 'APPDATA', 'LOCALAPPDATA', 'TMPDIR', 'TEMP', 'TMP', 'UEM_AGENT_HOME'):
        env[key] = str(folder)
    env['UEM_TEST_NO_GLOBAL_UEFN_PROBE'] = '1'
    calls = []
    seq = 0
    compared = 0
    sample = inputs()
    for name, expected in sample.items():
        verify(json.loads((FOLDER / (name + '.json')).read_bytes()) == expected, 'Wrong request fixture')

    def cli(action, args):
        nonlocal compared
        cmd = [exe, 'lab', action, src]
        if action == 'check':
            body = args['suite']
        elif action == 'record_matrix':
            body = {k:v for k,v in args.items() if k != 'action'}
        else:
            body = args['scenario']
        request = folder / 'input.json'
        request.write_bytes(json.dumps(body).encode())
        cmd.append(request)
        if 'operations' in args:
            proposal = folder / 'operations.json'
            proposal.write_bytes(json.dumps(args['operations']).encode())
            cmd.extend(['--patch', proposal])
        if action == 'check':
            cmd.append('--fail-on-change')
        result = subprocess.run(cmd, cwd=folder, env=env, capture_output=True, timeout=12)
        expected = 1 if 'operations' in args else 0
        verify(result.returncode == expected, 'Wrong CLI status for ' + action)
        compared += 1
        return json.loads(result.stdout)

    with subprocess.Popen([exe, 'mcp', src], cwd=folder, env=env, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, stderr=subprocess.DEVNULL) as app:
        def rpc(method, params, reply=True):
            nonlocal seq
            msg = dict(jsonrpc='2.0', method=method, params=params)
            if reply:
                seq += 1
                msg['id'] = seq
            app.stdin.write(json.dumps(msg).encode() + b'\n')
            app.stdin.flush()
            if not reply:
                return
            line = app.stdout.readline(8 * 1024 * 1024 + 1)
            verify(line.endswith(b'\n'), 'Missing or oversized stdio result')
            value = json.loads(line)
            verify(value.get('id') == seq and value.get('jsonrpc') == '2.0' and
                   'result' in value and 'error' not in value, 'Wrong RPC envelope')
            return value['result']

        def call(tool, args):
            verify(tool in ('utm_snapshot', 'utm_lab'), 'Unexpected tool')
            result = rpc('tools/call', dict(name=tool, arguments=args))
            verify(result.get('isError') is False, 'Tool refused ' + tool)
            payload = result['structuredContent']
            if tool == 'utm_lab':
                verify(payload == cli(args['action'], args), 'CLI/stdio mismatch in ' + args['action'])
            verify(src.read_bytes() == data, 'Unexpected project edit')
            calls.append(args.get('action', 'snapshot'))
            return payload

        try:
            version = '2025-06-18'
            server = rpc('initialize', dict(protocolVersion=version, capabilities={},
                         clientInfo=dict(name='utm-private-review', version='1')))
            verify(server['protocolVersion'] == version, 'Protocol mismatch')
            rpc('notifications/initialized', {}, False)
            report = review(call)
        finally:
            try:
                app.stdin.close()
                app.wait(timeout=10)
            except (BrokenPipeError, subprocess.TimeoutExpired):
                if app.poll() is None:
                    app.kill()
                app.wait()
                raise
    verify(app.returncode == 0 and src.read_bytes() == data, 'Unexpected shutdown or source change')
    verify(len(calls) == 21 and compared == 16, 'Expected the complete review')
    return dict(format='utm.ownership.review.1', cliSha256=hashlib.sha256(exe.read_bytes()).hexdigest(),
                inputSha256=hashlib.sha256(data).hexdigest(), calls=calls, comparisons=compared,
                unchanged=True, result=report)


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='utm-ownership-review-') as tmp:
        print(json.dumps(run(Path(sys.argv[1]).resolve(strict=True), Path(tmp)), sort_keys=True))
