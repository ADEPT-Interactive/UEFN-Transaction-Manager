"""Tiny, inert 4.x updater cache test. Requires the existing legacy npm lock and Node 26."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
from unittest.mock import patch

from candidate import HERE, PIN, parse, read, require, sha
import private_delivery as d
from registered_checks import FEED, ONLINE, downloaded
from registered import provider
from test_private_delivery import fixture


def sdk_check(sdk):
    root = HERE.parents[1]
    def lock_bytes(directory):
        return read(directory / 'package-lock.json', 2**22).replace(b'\r\n', b'\n')
    checked = lock_bytes(root)
    require(sha(checked) == 'a305a40a24100ea3d31c3bb324a3c04d58855bf9e12764295bd8f5a06ef5a4d0' and
            lock_bytes(sdk) == checked, 'Use the checked-out 4.6.1 lock')
    lock = parse(checked)['packages']
    for module in ['electron-updater', 'builder-util-runtime', 'js-yaml']:
        package = 'node_modules/' + module
        info = parse(read(sdk / package / 'package.json'))
        require(info['name'] == module and info['version'] == lock[package]['version'], 'Different updater dependencies')
    return lock['node_modules/electron-updater']['version']


def client(sdk, guest, old, expected):
    runner = HERE / 'updater-client.cjs'
    args = ['node', '--permission', '--allow-net', '--allow-fs-write=' + str(guest)]
    args += ['--allow-fs-read=' + str(p) for p in [sdk / 'node_modules', sdk / 'package.json', guest, runner]]
    env = {k: v for k, v in os.environ.items() if k.upper() in
           {'SYSTEMROOT', 'WINDIR', 'SYSTEMDRIVE', 'PATH', 'PATHEXT', 'PROCESSOR_ARCHITECTURE', 'LANG'}}
    env.update({key: str(guest) for key in ('TEMP', 'TMP', 'TMPDIR', 'HOME', 'USERPROFILE', 'APPDATA', 'LOCALAPPDATA')})
    p = subprocess.run([*args, runner, sdk, old, d.BUILD, expected], cwd=guest, env=env,
                       stdin=subprocess.DEVNULL, capture_output=True, timeout=20)
    if p.returncode:
        errors = re.findall(r'ERR_[A-Z0-9_]+|updater-client\.cjs:\d+|"(?:line|reason|frame)":"[\w.:-]+"',
                            p.stderr.decode('utf8', 'replace'))
        raise ValueError('Updater fixture stopped: ' + ', '.join(dict.fromkeys(errors))[:180])
    return parse(p.stdout)


def trial(sdk, version, old):
    update = fixture()
    require(update.payload.startswith(b'Test bytes.') and len(update.payload) < 1024, 'Only inert data')
    with tempfile.TemporaryDirectory(prefix='utm-cache-test-') as temp:
        guest = Path(temp).resolve()
        yml = guest / 'app-update.yml'
        original = FEED.format(ONLINE).encode()
        yml.write_bytes(original)
        cache = guest / 'uefn-entitlement-manager-updater'
        pending = cache / 'pending'
        def check(expected='ready'):
            observed = client(sdk, guest, old, expected)
            require(observed == dict(updater=version, result=expected, events=int(expected == 'ready')),
                    'Wrong updater or download status')
            if expected == 'ready':
                downloaded(cache, update)
            else:
                require(not list(pending.glob('*.exe')) and not (pending / 'update-info.json').exists(),
                        'Damaged update reached the pending cache')
        # The test server itself refuses mismatched pins. Corrupt one network
        # response after validation so only the client's checksum can catch it.
        send = d.Handler.reply
        def corrupt(handler, code, data=b'', *, event='denied'):
            if event == 'payload':
                data = b'!' + data[1:]
                event = 'failure'
            return send(handler, code, data, event=event)
        with d.loopback(update, old) as broken, provider(yml, broken.url), patch.object(d.Handler, 'reply', corrupt):
            check('damaged')
            require(broken.events['failure'] == 1 and broken.events['payload'] == 0, 'Missing checksum refusal')
        with d.loopback(update, old) as live, provider(yml, live.url):
            check()
            initial = live.proof()['counts']
            require(initial.get('payload') == 1 and initial.get('map-missing', 0) >= 1, 'Full download not exercised')
        require(read(yml) == original, 'Original provider did not survive the first session')
        # Recreate the provider and adapter to match the later activation
        # session. This is a process restart, never evidence of a guest reboot.
        with d.loopback(update, old) as resumed, provider(yml, resumed.url):
            require(live.url != resumed.url, 'Loopback route did not change')
            check()
            hit = resumed.proof(cached=True)['counts']
            require(hit.get('manifest') == 1 and not hit.get('payload'), 'Fresh client ignored verified cache')
            file = pending / update.identity['name']
            file.write_bytes(b'?' + update.payload[1:])
            check()
            events = resumed.proof()['counts']
            require(events['payload'] == 1 and events['manifest'] == 2, 'Modified cache did not trigger a fresh download')
        require(read(yml) == original, 'Fixture configuration not restored')
        return dict(baseline=old, target=d.BUILD, bytes=len(update.payload), checksumRefused=True,
                    verifiedCacheReused=True, damagedCacheRedownloaded=True, pendingMetadataVerified=True,
                    providerRestored=True, routeChanged=True, rebootTested=False, first=initial,
                    cacheHit=hit, second=events)


def refused_publisher(sdk,version):
    """Test a rejection from the upstream verifier interface, not Authenticode."""
    update=fixture()
    baseline='4.6.1'
    with tempfile.TemporaryDirectory(prefix='utm-refusal-') as temp:
        guest=Path(temp).resolve()
        with d.loopback(update,baseline) as server:
            # This file is created solely in a new fixture. The released
            # provider had no publisherName and is never edited by this test.
            config=(FEED.format(server.url)+'publisherName: UTM inert refusal fixture\n').encode()
            with (guest/'app-update.yml').open('xb') as output:
                output.write(config)
            result=client(sdk,guest,baseline,'publisher-refusal')
            require(result==dict(result='publisher-refusal',refusals=1,events=0,updater=version),
                    'Expected exactly one refusal and no update-downloaded event')
            activity=server.proof()['counts']
            require(activity.get('payload')==1 and activity.get('manifest')==1,'Unexpected negative test request')
        require(read(guest/'app-update.yml')==config and not list(guest.rglob('*.exe')) and
                not list(guest.rglob('update-info.json')), 'Refused update persisted or provider changed')
        return dict(baseline=baseline, policy='inert verifier refusal only', error='ERR_UPDATER_INVALID_SIGNATURE',
                    historicalPublisher=None, osSignatureTested=False, refusals=result['refusals'],
                    downloadedEvents=result['events'], pendingFiles=0, counts=activity)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--sdk-root', type=Path, default=HERE.parents[1])
    parser.add_argument('--only-refusal', action='store_true',help='Run just the negative verifier fixture')
    args = parser.parse_args()
    sdk = args.sdk_root.resolve(strict=True)
    version = sdk_check(sdk)
    results = [] if args.only_refusal else [trial(sdk, version, old) for old in ('4.6.1', '4.6.0', '4.3.2')]
    print(json.dumps(dict(format='utm.qa.updater-js.1', updater=version, candidateSource=PIN['sha256'],
                          rejection=refused_publisher(sdk,version),
                          fixtureSha256=sha(fixture().payload), adapter='node-loopback', results=results,
                          registered=False, installerExecuted=False, nativeClient=False, production=False), indent=2))


if __name__ == '__main__':
    main()
