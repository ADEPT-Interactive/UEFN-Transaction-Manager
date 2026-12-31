"""Windows only. One relocated manual-package SDK case or one paired GUI measurement.

Run after an exclusive slot and its external storage preflight. No build, network
service, installer or registration step. The SDK uses project-local loopback.
"""
import argparse
import json
import math
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
import tempfile
import time

import candidate as c
from candidate import NEXT, PIN, TARGET, parse, read, require, sha
import manual_check

CASES = ('standard', 'custom', 'first', 'absent', 'migration')
STUDIO = NEXT / 'studio'


def sdk_result(case, output):
    require(case in CASES, 'Unknown SDK case')
    lines = [s for s in output.splitlines() if s.startswith('PASS ')]
    require(len(lines) == 1, 'Expected one successful SDK receipt')
    match = re.fullmatch(r'PASS ' + case + r' · native UI Automation and SDK · (.*) · revoked endpoint', lines[0])
    require(match, 'Missing endpoint revocation')
    values = match.group(1).strip()
    if case == 'absent':
        require(not values, 'An unverified asset must not be saved')
        return dict(case=case, revoked=True, mutationRefused=True)
    doc = parse(values)
    require(type(doc['price']) is int and 0 < doc['price'] <= 5000 and
            isinstance(doc['revision'], str) and re.fullmatch(r'[a-f0-9]{12}-[0-9]+', doc['revision']),
            'Invalid synthetic edit')
    out = dict(case=case, revoked=True, revisionSha256=sha(doc['revision'].encode()), price=doc['price'])
    if case == 'first':
        require(doc['name'] == 'Shore pass' and doc['price'] == 750, 'First catalog did not survive approval')
    elif case == 'migration':
        require(doc['name'] == 'Premium Power Pass' and doc['identities'] == 10 and doc['retired'] == 6,
                'Unexpected migration identities')
        out.update(identities=10, retired=6)
    else:
        matrix = doc['matrix']
        require(doc['name'] == 'Northern lights' and doc['price'] == 650 and matrix['recorded'] == matrix['replayed'] == 12
                and matrix['duplicateRefused'] is True and matrix['projectWrites'] is False
                and matrix['realTransactions'] is False, 'Missing review or local matrix proof')
        out.update(recorded=12, replayed=12, customTarget=case == 'custom')
    # Only fixed fields leave the synthetic profile. Do not save endpoint URLs or raw UI text.
    return out


def sdk_case(app, root, sdk, case):
    package = sdk / 'node_modules/@modelcontextprotocol/sdk/package.json'
    require(parse(read(package))['version'] == '1.32.1', 'Use the existing 4.6.1 SDK')
    env = {k:v for k,v in os.environ.items() if k.upper() in
           ('PATH','PATHEXT','SYSTEMDRIVE','SYSTEMROOT','PROGRAMFILES','PROGRAMFILES(X86)','PROGRAMW6432',
            'WINDIR','COMSPEC','NUMBER_OF_PROCESSORS','PROCESSOR_ARCHITECTURE','LANG','LC_ALL')}
    for key in ('TEMP','TMP','HOME','LOCALAPPDATA','APPDATA','USERPROFILE','UEM_AGENT_HOME'):
        env[key] = str(root)
    env['UEM_TEST_NO_GLOBAL_UEFN_PROBE'] = '1'
    cmd = ['pwsh', '-NoLogo', '-NoProfile', '-NonInteractive', '-File', STUDIO / 'mcp-smoke.ps1',
           '-SdkRoot', sdk, '-Pair', app, '-Case', case]
    result = subprocess.run(cmd, capture_output=True, stdin=subprocess.DEVNULL, cwd=NEXT, timeout=150, env=env)
    if result.returncode:
        # The desktop sees a private project URL. Only pass the fixed test stage
        # through to the operator, never the raw window contents or SDK output.
        failed = re.search(r'^SDK scenario ' + case + r' · ([a-z ]{1,60}) · observed ',
                           result.stdout.decode('utf-8-sig', errors='replace'), re.M)
        where = ' at ' + failed[1] if failed else ''
        raise ValueError('Desktop SDK exercise failed for ' + case + where + '. Keep any failed profile private.')
    return dict(sdk='1.32.1', **sdk_result(case, result.stdout.decode('utf-8-sig')))


def schedule():
    for i in range(3):
        order = ('native', 'legacy') if i % 2 else ('legacy', 'native')
        for name in order:
            for profile in ('fresh', 'repeat'):
                yield i, name, profile


def complete(rows):
    require([(s['index'], s['app'], s['profile']) for s in rows] == list(schedule()),
            'Require all 12 ordered starts')
    for row in rows:
        require(0 < row['visibleMs'] <= row['catalogMs'] < 30000 and
                math.isfinite(row['idleSeconds']) and row['idleSeconds'] >= 5 and
                math.isfinite(row['idleCpuMs']) and row['idleCpuMs'] >= 0, 'Incomplete timing')
        for key in ('atCatalog', 'settled'):
            require(all(math.isfinite(row[key][k]) and row[key][k] > 0
                        for k in ('sumWorkingSet','privateBytes','processes','cpuMs')),
                    'Missing process-tree measurement')
        require(row['sampledPeakSumWorkingSet'] >= row['settled']['sumWorkingSet'] and
                row['atCatalog']['cpuMs'] <= row['settled']['cpuMs'], 'Inconsistent process-tree samples')


def room(profile):
    # Called only in an explicitly coordinated Windows run, between launches.
    import psutil
    require(psutil.virtual_memory().available >= 8 * 2**30 and psutil.disk_usage(os.fspath(profile)).free >= 20 * 2**30,
            'Stop for guest memory or disk pressure')
    busy = ('unrealeditor','fortniteclient','shadercompileworker','rustc','cargo','link.exe','makensis',
            'utm-desktop','utm.exe','uefn transaction manager','uefn entitlement manager','blender')
    require(not any((p.info['name'] or '').lower().startswith(busy) for p in psutil.process_iter(['name'])),
            'Another editor, builder or UTM process is active')


def paired(app, root, original):
    # Use the pinned observer and fixture so readiness has the same definition as earlier runs.
    sys.path.insert(0, str(STUDIO))
    import benchmark as b
    require(Path(b.__file__).resolve() == STUDIO / 'benchmark.py', 'Unexpected benchmark module')
    old, legacy = b.legacy_app(original, root)
    apps = dict(legacy=old, native=app / 'utm-desktop.exe')
    samples = []
    observer = b.Observer()
    try:
        for i, name, profile in schedule():
            room(root)
            result = b.measure(apps[name], root / (name + '-' + str(i)), name == 'legacy',
                               profile == 'repeat', observer, 5)
            samples.append(dict(result, app=name, profile=profile, index=i))
            time.sleep(.75)
    finally:
        observer.close()
    complete(samples)
    return dict(observer=b.sha(STUDIO / 'benchmark-ready.ps1'), runner=b.sha(STUDIO / 'benchmark.py'),
                fixture=b.sha(b.SEED), windows=platform.version(), psutil=b.psutil.__version__, legacy=legacy,
                samples=samples, medians=b.summarize(samples),
                method='Visible window and visible VIP offer via UI Automation. Three new profiles per program, '
                       'each reopened once. OS caches intact. Sum of sampled working sets can count shared pages '
                       'more than once. Idle CPU after two seconds settling. 4.6.1 automatic check suppressed.')


class DesktopProfile(tempfile.TemporaryDirectory):
    def cleanup(self):
        # WebView2 can briefly keep its profile open after the host exits.
        deadline = time.monotonic() + 12
        while True:
            try:
                return super().cleanup()
            except OSError as exc:
                if getattr(exc, 'winerror', None) not in (32, 145) or time.monotonic() >= deadline:
                    raise
                time.sleep(.25)


def run(args):
    require(__debug__ and sys.platform == 'win32' and platform.machine().lower() in ('amd64','x86_64')
            and args.slot_confirmed, 'Use the coordinated Windows desktop slot')
    require((args.phase == 'measure' and args.baseline and not args.sdk) or
            (args.phase in CASES and args.sdk and not args.baseline), 'Choose one SDK case or one paired run')
    src = c.source(args.source, checkout=not args.extracted, extracted=args.extracted)
    doc, body = c.pair(TARGET / 'native-package.json', src, args.original_sha256)
    require('windows' in doc['target'], 'Expected a verified Windows delivery')
    folder = args.folder.resolve(strict=True)
    receipt, files = manual_check.review(folder, args.review_sha256, doc, body, src)
    sys.path.insert(0, str(NEXT / 'tests'))
    import native_pair
    with DesktopProfile(prefix='utm-desktop-qa-') as temp:
        root = Path(temp).resolve()
        room(root)
        app = root / 'Relocated UTM'
        native_pair.unpack(folder / receipt['name'], app, receipt['native'])
        native_pair.check_links(app)
        if args.phase == 'measure':
            result = paired(app, root, args.baseline.resolve(strict=True))
        else:
            result = sdk_case(app, root, args.sdk.resolve(strict=True), args.phase)
        require({p.relative_to(app).as_posix(): read(p, 32*2**20) for p in app.rglob('*') if p.is_file()} == files,
                'Manual application changed in place')
    manual_check.review(folder, args.review_sha256, doc, body, src)
    return desktop_result(args.phase,receipt,args.review_sha256,doc,result)


def desktop_result(phase,receipt,review,doc,result):
    return dict(format='utm.qa.windows-manual.1', phase=phase, source=PIN['sha256'],
                archive=receipt['sha256'], review=review, original=doc['sha256'],
                unpackedBytes=receipt['native']['unpackedBytes'], archiveBytes=receipt['bytes'],
                binaryFiles=doc['binaries'], driver=sha(read(Path(__file__))), result=result,
                registered=False, production=False)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('folder', type=Path)
    p.add_argument('--source', type=Path, default=TARGET / PIN['archive'])
    p.add_argument('--extracted', action='store_true')
    p.add_argument('--review-sha256', required=True)
    p.add_argument('--original-sha256', required=True)
    p.add_argument('--phase', choices=(*CASES, 'measure'), required=True)
    p.add_argument('--slot-confirmed', action='store_true', help='Only after coordinating and checking disk health')
    p.add_argument('--sdk', type=Path)
    p.add_argument('--baseline', type=Path)
    phase = run(p.parse_args())
    manual_check.write_phase(manual_check.observations(phase['phase'],phase['archive']),phase)
    print(json.dumps(phase, indent=2, allow_nan=False))
