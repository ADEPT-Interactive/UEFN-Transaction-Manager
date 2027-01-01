"""Read back a manual candidate. Native checks are explicit, run on the target, one phase at a time."""
import argparse
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
import tempfile

import candidate as c
import manual as m
from candidate import NEXT, PIN, TARGET, checksums, parse, read, require, sha


def review(folder, review_sha, baseline, original, src):
    body = read(folder / 'review.json')
    require(sha(body) == review_sha, 'Manual review pin mismatch')
    receipt = parse(body)
    windows = 'windows' in baseline['target']
    name = m.WINDOWS_NAME if windows else m.LINUX_NAME + '.tar.xz'
    primary = m.WINDOWS_NAME if windows else m.PREFIX + '-Linux-x86_64-native.tar.xz'
    require(receipt['format'] == 'utm.manual.candidate.1' and receipt['version'] == PIN['version']
            and receipt['source'] == PIN['sha256'] and receipt['input'] == PIN['inputSha256']
            and receipt['original']['archiveSha256'] == baseline['sha256']
            and receipt['original']['target'] == baseline['target'] and receipt['name'] == name
            and receipt['original']['source'] == PIN['sha256'] and receipt['original']['publication'] is False
            and receipt['publishable'] is False and receipt['stableUpdater'] is False
            and receipt['installed'] is False, 'Unrecognized manual release candidate')
    require(receipt['presentation'] == m.presentation(src),
            'Changed manual documentation')
    require({p.name for p in folder.iterdir()} == {name, primary, 'review.json', 'SHA256SUMS'},
            'Unexpected output inside manual delivery')
    data = {n: read(folder / n, 32 * 1024**2) for n in (name, primary)}
    require(receipt['files'] == {k:sha(v) for k, v in data.items()} and
            receipt['sha256'] == sha(data[name]) and receipt['bytes'] == len(data[name])
            and checksums(data) == read(folder / 'SHA256SUMS'), 'Manual archive mismatch')
    files, manifest = m.native_files(baseline, original, src)
    require(c.entries(data[primary], windows) == files, 'Different manual native tree')
    expected = dict(baseline, name=primary, manifestSha256=manifest, sha256=sha(data[primary]),
                    archiveBytes=len(data[primary]), unpackedBytes=sum(map(len, files.values())), files=len(files))
    require(expected == receipt['native'], 'Different nested binaries, manifest or references')
    layout = files if windows else m.linux_layout(files, src)
    if not windows:
        m.check_linux(data[name], layout)
    require(receipt['extractedBytes'] == sum(map(len, layout.values())) and receipt['entries'] == len(layout),
            'Customer package accounting')
    return receipt, files


def compare(first, second, review_sha, doc, original, src):
    require(not first.samefile(second), 'Require distinct manual output folders')
    reviewed, files = review(first, review_sha, doc, original, src)
    copy, other = review(second, review_sha, doc, original, src)
    require(copy == reviewed and files == other, 'Different manual deliveries')
    for name in (*reviewed['files'], 'SHA256SUMS', 'review.json'):
        a, b = first / name, second / name
        require(not a.samefile(b), 'The same file cannot prove independent output')
        require(read(a, 32 * 1024**2) == read(b, 32 * 1024**2), 'Different manual output ' + name)
    return dict(format='utm.manual.rebuild.2', source=PIN['sha256'], inputSha256=PIN['inputSha256'],
                target=doc['target'], compiler=doc['compiler'], binaries=doc['binaries'], reviewSha256=review_sha,
                original=doc['sha256'], baseline=doc, nativeManifest=reviewed['native']['manifestSha256'],
                archiveBytes=reviewed['bytes'], unpackedNativeBytes=reviewed['native']['unpackedBytes'],
                name=reviewed['name'], extractedBytes=reviewed['extractedBytes'], entries=reviewed['entries'],
                identical=reviewed['files'], execution=False, publication=False)


def recipe(source, host):
    # Only the reviewed, pinned checkout supplies commands. No downloaded
    # archive, agent output or project text is ever interpreted as a script.
    blocks = re.findall(r'^\x60{3}(powershell|sh)\n(.*?)^\x60{3}$', m.starter(source), re.M | re.S)
    require([kind for kind,_ in blocks] == ['powershell','sh'], 'Unexpected instructions')
    return dict(blocks)[host]


def recipe_results(work, source, results):
    inputs = {name + '.json': source[m.SAMPLE + name + '.json'] for name in m.EXAMPLES}
    require(set(results) == {key for key, *_ in m.TRIALS}, 'Incomplete reference checks')
    outputs = {name:results[key] for key,name,_,_ in m.TRIALS}
    require(set(p.name for p in work.iterdir()) == set(inputs) | set(outputs), 'Unexpected tutorial files')
    require(all(read(work/name) == body for name,body in inputs.items()), 'Walkthrough inputs changed')
    require(all(parse(read(work/name)) == body for name,body in outputs.items()),
            'Published walkthrough differs from direct CLI')


def exercise_recipe(app, source, env, results):
    require(read(app/'EXAMPLE.md') == m.example(source), 'Unexpected example document')
    temp = Path(env['TEMP'])
    require(not list(temp.glob('utm-pass-*')), 'Use a clean working directory')
    if sys.platform == 'win32':
        script = recipe(source, 'powershell')
        cmd = [Path(env['SYSTEMROOT'])/'System32/WindowsPowerShell/v1.0/powershell.exe',
               '-NoProfile', '-NonInteractive', '-Command', script]
    else:
        script = recipe(source, 'sh')
        cmd = ['/bin/sh', '-c', script]
    output = subprocess.run(cmd, cwd=app, env=env, capture_output=True, timeout=50, stdin=subprocess.DEVNULL)
    require(output.returncode == 0, 'Terminal walkthrough failed')
    expected = [b'New player spent 750 and received 1 pass.', b'Owner spent 0 and received 0 more. Reason = already_owned.',
                b'Before = 3 matches. Proposed edit = 2 changes. Original = 3 matches.']
    require(output.stdout.splitlines()[:3] == expected, 'Wrong tutorial summary')
    work = list(temp.glob('utm-pass-*'))
    require(len(work) == 1 and work[0].resolve().parent == temp, 'Expected a separate temporary folder')
    recipe_results(work[0], source, results)
    return sha(script.encode())


def exercise_example(app, work, env, executable, source):
    # Use the JSON actually shipped in EXAMPLE.md. The recipe tests the complete
    # record_matrix response as an input, not just its nested suite.
    page = (app / 'EXAMPLE.md').read_text('utf8')
    items = re.findall(r'### ([-a-z0-9]+\.json)\n\n\x60{3}json\n(.*?)\n\x60{3}', page, re.S)
    require([name for name,_ in items] == [k + '.json' for k in m.EXAMPLES], 'Example files')
    work.mkdir()
    for filename, content in items:
        (work / filename).write_bytes((content + '\n').encode())
    data = read(work / 'catalog.json')

    def run(*args, code=0):
        p = subprocess.run([executable, 'lab', args[0], 'catalog.json', *args[1:]], cwd=work, env=env,
                           timeout=20, capture_output=True)
        require(p.returncode == code, 'Unexpected example status for ' + args[0])
        result = parse(p.stdout)
        require(result['environment'] == 'local-simulation' and result['projectWrites'] is False
                and result['realTransactions'] is False and data == read(work / 'catalog.json'),
                'Example must remain read-only and local')
        return result

    new = run('simulate', 'new-player.json')
    owner = run('simulate', 'owner.json')
    require(new['granted'] == 1 and new['simulatedVBucks'] == 750 and new['state'] == 'completed'
            and owner['granted'] == 0 and owner['state'] == 'blocked' and owner['simulatedVBucks'] == 0
            and owner['reasons'] == ['already_owned'], 'Wrong inventory behavior')
    saved = run('record_matrix', 'selection.json')
    saved_bytes = json.dumps(saved).encode()
    (work / 'checks.json').write_bytes(saved_bytes)
    first = run('check', 'checks.json', '--fail-on-change')
    require(first['ok'] and first['matched'] == first['total'] == 3, 'Baseline failed')
    change = run('check', 'checks.json', '--patch', 'pass-700.json', '--fail-on-change', code=1)
    require(change['dryRun'] and change['changed'] == 2 and change['matched'] == 1 and
            change['projection']['newlyAffected'] == 2 and
            [row['differences'] for row in change['checks']] == [
                [dict(field='price', expected=750, actual=700)],
                [dict(field='price', expected=750, actual=700), dict(field='simulatedVBucks', expected=750, actual=700)],
                []], 'Unexpected effect of 700 price')
    replay = run('check', 'checks.json', '--fail-on-change')
    require(replay == first and read(work/'checks.json') == saved_bytes,
            'Example changed the baseline')
    guide = exercise_recipe(app, source, env, dict(buyer=new, owned=owner, suite=saved, first=first,
                                                  change=change, replay=replay))
    print('PASS bundled example, first purchase, owner denial, two projected changes, unchanged baseline')
    return dict(catalog=sha(data),guideSha256=guide,firstGrant=new['granted'],firstSpend=new['simulatedVBucks'],
                ownerReason=owner['reasons'][0],ownerGrant=owner['granted'],ownerSpend=owner['simulatedVBucks'],
                matched=first['matched'],newlyAffected=change['projection']['newlyAffected'],
                unaffected=change['matched'],projectWrites=change['projectWrites'],
                realTransactions=change['realTransactions'])


def exercise_cli(folder, receipt, sdk, source):
    sys.path.insert(0, str(NEXT / 'tests'))
    import native_pair as tests
    record = receipt['native']
    with tempfile.TemporaryDirectory(prefix='utm-manual-test-') as temp:
        root = Path(temp).resolve()
        app = root / 'Relocated UTM'
        doc = tests.unpack(folder / record['name'], app, record)
        tests.check_links(app)
        updates = tests.exercise(root, app, doc, record)
        home = root / 'Agent'
        home.mkdir()
        env = {k:v for k,v in os.environ.items() if k.upper() in
               ('PATH','PATHEXT','PROGRAMFILES','SYSTEMDRIVE','SYSTEMROOT','WINDIR','COMSPEC','LANG','LC_ALL')}
        for k in ('HOME','TEMP','TMP','TMPDIR','LOCALAPPDATA','APPDATA','USERPROFILE','UEM_AGENT_HOME',
                  'XDG_DATA_HOME','XDG_CONFIG_HOME','XDG_CACHE_HOME','XDG_STATE_HOME'):
            env[k] = str(home)
        env['UEM_TEST_NO_GLOBAL_UEFN_PROBE'] = '1'
        env['PYTHONUTF8'] = '1'
        exe = app / tests.CLI
        example = exercise_example(app, root / 'Read the guide', env, exe, source)
        for script in ('agent.py', 'catalog_review.py'):
            subprocess.run([sys.executable, '-B', NEXT / 'tests' / script, exe], cwd=NEXT,
                           env=env, timeout=100, check=True)
        if sdk:
            subprocess.run(['node', NEXT / 'tests/stdio-client.mjs', sdk.resolve(strict=True), exe],
                           env=env, cwd=NEXT, timeout=60, check=True)
        if sys.platform == 'linux':
            subprocess.run([sys.executable, '-B', NEXT / 'studio/distribution/test-package.py',
                            folder / receipt['name'], '--manual'], cwd=NEXT, env=env, timeout=120, check=True)
        return dict(example=example, updates=updates, agent=True, catalogReview=True,
                    stdioSdk='1.32.1' if sdk else None, userMenuTest=sys.platform == 'linux')


def metric_summary(raw, layout):
    sys.path.insert(0, str(NEXT / 'studio/distribution'))
    try:
        import process_metrics as metrics
    finally:
        sys.path.pop(0)
    data = parse(raw)
    expected = {k:sha(layout[k]) for k in ('SHA256SUMS','native/UTM-RELEASE.json','native/utm-desktop','utm-studio')}
    require(data['format'] == 'utm.linux.metrics.2' and data['package'] == expected, 'Different measured package')
    summary = metrics.summarize(data['trials'])
    require(summary == data['median'], 'Incorrect Linux medians')
    return dict(metricsSha256=sha(raw), freshProfiles=len(data['trials']), median=summary,
                stableCpuIntervals=sum(r['cpu']['idle_cpu_ms'] is not None for r in data['trials']))


def agent_result(out, src):
    raw = read(out / 'agent.json')
    proof = parse(raw)
    flags = ('legacy', 'scoped', 'foreignCallerRefused', 'wrongProjectRefused', 'staleRefused',
             'checksAtVisibleRevision', 'simulatedPatchReadOnly', 'unauthorizedSaveRefused', 'humanUndoCheckedByBoth')
    allowed = set(flags) | {'revisionSha256', 'stage', 'originalHashes', 'tools', 'matrixChecksReplayed'}
    require(set(proof) == allowed and all(proof[k] is True for k in flags)
            and proof['stage'] == 'draft only' and re.fullmatch('[0-9a-f]{64}', proof['revisionSha256'])
            and proof['matrixChecksReplayed'] == 3 and type(proof['tools']) is int and proof['tools'] >= 3,
            'Incomplete packaged MCP interaction')
    require(proof['originalHashes'] == {
                'PineRidge.uefnproject':sha(b'{"title": "Pine Ridge", "plugins": [{"name": "PineRidge", "bIsRoot": true}]}'),
                'Content/managed_transactions.verse':sha(src['next/tests/static.fixture']),
                'Content/Icons/Pass.uasset':sha(b'Package-presence fixture only. No editor or texture.')},
            'Wrong disposable project')
    views = {k: read(out / k, 16*2**20) for k in ('agent-edit.png', 'agent-undo.png')}
    require(all(v.startswith(b'\x89PNG\r\n\x1a\n') and len(v)>10000 for v in views.values())
            and len(set(views.values())) == 2, 'Expected distinct draft and undo captures')
    return dict(proof=proof, receipt=sha(raw), captures={k:sha(v) for k,v in views.items()},
                drivers={k:sha(src['next/tests/' + k]) for k in ('linux_manual_agent.py','shared_session.py')})


def observations(phase, archive, parent=TARGET):
    # An interrupted display session must never block a later, separately
    # authorized attempt or let it reuse images left by an older process.
    require(re.fullmatch('[a-z][a-z0-9-]{0,20}',phase) and re.fullmatch('[a-f0-9]{64}',archive),
            'Invalid observation identity')
    directory = Path(tempfile.mkdtemp(prefix=f'manual-{phase}-{archive[:16]}-',dir=parent))
    print('Private observations:', directory.name, file=sys.stderr, flush=True)
    return directory


def write_phase(directory, result):
    require(result['phase']!='verify' and result['result'] and
            directory.name.startswith(f"manual-{result['phase']}-{result['archive'][:16]}-"),
            'Unexpected observation directory')
    raw = (json.dumps(result, sort_keys=True, allow_nan=False)+'\n').encode()
    destination = directory / 'phase.json'
    with destination.open('xb') as f:
        f.write(raw)
    require(read(destination)==raw,'Incomplete phase record')
    print('Private phase SHA-256', sha(raw), file=sys.stderr)
    return sha(raw)


def linux_ui(phase, files, src, out):
    require(sys.platform == 'linux' and os.getuid() != 0 and not os.environ.get('WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS'),
            'Use an ordinary Linux user and an enabled WebKit sandbox')
    with tempfile.TemporaryDirectory(prefix='utm-menu-check-') as temp:
        area = Path(temp)
        root = area / 'Manual download'
        # review() has compared each member, path and permission with these exact bytes.
        layout = m.linux_layout(files, src)
        for key, body in layout.items():
            path = root / key
            path.parent.mkdir(exist_ok=True, parents=True)
            with path.open('xb') as fp:
                fp.write(body)
            path.chmod(0o755 if key in m.delivery.EXEC else 0o644)
        require(out.is_dir() and not list(out.iterdir()),'Use fresh observations for this attempt')
        script = src['next/studio/distribution/menu-x11.sh'].decode()
        require(script.count('utm-studio-5-dev5-private') == 2, 'Review the menu driver')
        driver = area / 'menu.sh'
        driver.write_bytes(script.replace('utm-studio-5-dev5-private', m.LINUX_ID).encode())
        tools = NEXT / 'studio/distribution'
        xvfb = ['xvfb-run', '-a', '-s', '-screen 0 1600x1050x24']
        cmd = {'x11': [*xvfb, 'sh', driver], 'wayland': ['sh', tools / 'weston-test.sh'],
               'agent-x11': [*xvfb, sys.executable, '-B', NEXT / 'tests/linux_manual_agent.py'],
               'measure': [*xvfb, sys.executable, tools / 'measure-x11.py']}[phase]
        runtime = area / 'runtime'
        runtime.mkdir(mode=0o700)
        env = dict(PATH=os.environ['PATH'], HOME=str(area), TMPDIR=str(area), XDG_RUNTIME_DIR=str(runtime),
                   MESA_SHADER_CACHE_DISABLE='true', UEM_TEST_NO_GLOBAL_UEFN_PROBE='1',
                   PYTHONDONTWRITEBYTECODE='1', PYTHONUTF8='1', LANG='C.UTF-8', LC_ALL='C.UTF-8')
        if phase == 'agent-x11':
            env['UTM_MANUAL_XVFB'] = phase
        subprocess.run([root / 'utm-studio', '--check'], cwd=root, env=env, timeout=30, check=True)
        subprocess.run(['dbus-run-session', '--', *cmd, root, out.resolve()], env=env,
                       cwd=NEXT, timeout=200, check=True)
        require({p.relative_to(root).as_posix():read(p, 32*2**20) for p in root.rglob('*') if p.is_file()} == layout,
                'Relocated package was modified by the desktop test')
        if phase == 'agent-x11':
            return agent_result(out, src)
        if phase == 'measure':
            figures = metric_summary(read(out / 'metrics.json'), layout)
            frames = {name:read(out / name,16*2**20) for name in ('example-1.png','example-2.png','example-3.png')}
            require(all(b.startswith(b'\x89PNG\r\n\x1a\n') for b in frames.values()),'Missing measurement images')
            return dict(figures,captures={k:sha(v) for k,v in frames.items()})
        if phase == 'wayland':
            log = read(out / 'weston.log')
            require(log, 'Missing private compositor log')
            return dict(weston=True, accessibleOffers=True, accessibleStorePreview=True, westonLogSha256=sha(log))
        captures = {name: read(out / name, 16*2**20) for name in ('menu.png','menu-shortcuts.png')}
        require(all(raw.startswith(b'\x89PNG\r\n\x1a\n') for raw in captures.values()) and
                len(set(captures.values())) == 2, 'Missing distinct X11 captures')
        return dict(menuId=m.LINUX_ID, repaired=True, statePreserved=True,
                    captures={k:sha(v) for k,v in captures.items()})


def phase_result(phase, receipt, review_sha, data):
    require(phase in ('verify','cli','x11','agent-x11','wayland','measure') and
            (data is None if phase == 'verify' else isinstance(data, dict) and data), 'Missing phase result')
    return dict(format='utm.qa.manual.1', phase=phase, archive=receipt['sha256'], native=receipt['native']['sha256'],
                nativeManifest=receipt['native']['manifestSha256'], target=receipt['native']['target'],
                review=review_sha, original=receipt['original']['archiveSha256'], source=PIN['sha256'],
                driver=sha(read(Path(__file__))), execution=phase!='verify', result=data, publication=False)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('folder', type=Path)
    p.add_argument('--review-sha256', required=True)
    p.add_argument('--original-sha256', required=True)
    p.add_argument('--source', type=Path, default=TARGET / PIN['archive'])
    p.add_argument('--extracted', action='store_true')
    p.add_argument('--original', type=Path, default=TARGET / 'native-package.json')
    p.add_argument('--phase', choices=('verify', 'cli', 'x11', 'agent-x11', 'wayland', 'measure'), default='verify')
    p.add_argument('--sdk', type=Path)
    p.add_argument('--compare', type=Path, help='Read back the matching second manual build directory')
    args = p.parse_args()
    require(__debug__, 'Use Python with assertions enabled')
    src = c.source(args.source, checkout=not args.extracted, extracted=args.extracted)
    doc, body = c.pair(args.original, src, args.original_sha256)
    folder = args.folder.resolve(strict=True)
    if args.compare:
        require(args.phase == 'verify' and not args.sdk, 'Compare before launching either build')
        print(json.dumps(compare(folder, args.compare.resolve(strict=True), args.review_sha256, doc, body, src),
                         sort_keys=True, indent=2))
        return
    receipt, files = review(folder, args.review_sha256, doc, body, src)
    require(not args.sdk or args.phase == 'cli', 'The SDK is only used in the CLI phase')
    result = None
    if args.phase != 'verify':
        require(platform.machine().lower() in ('amd64','x86_64') and (
            sys.platform == 'win32' and 'windows' in doc['target'] or
            sys.platform == 'linux' and 'linux' in doc['target'] and os.getuid() != 0), 'Use the native platform')
        out = observations(args.phase,receipt['sha256'])
        if args.phase == 'cli':
            result = exercise_cli(folder, receipt, args.sdk, src)
        else:
            result = linux_ui(args.phase, files, src, out)
        review(folder, args.review_sha256, doc, body, src)
    phase = phase_result(args.phase, receipt, args.review_sha256, result)
    if phase['execution']:
        write_phase(out,phase)
    print(json.dumps(phase, sort_keys=True, allow_nan=False))


if __name__ == '__main__':
    main()
