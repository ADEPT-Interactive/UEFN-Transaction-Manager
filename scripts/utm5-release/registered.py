"""Operator-driven registered migration test for an explicitly authorized disposable Windows guest.

This observer never invokes an installer, uninstaller, registry writer, editor or live service.
The operator uses the actual setup UI, Check for Updates, Restart and Windows Installed Apps.
The only changes under Program Files are the private test guest's single provider URL
and the normal installation actions taken by the operator. A failed review keeps its data.
"""
import argparse
from contextlib import contextmanager
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

from candidate import HERE, NEXT, PIN, TARGET, approved_descriptor, parse, read, require, sha, source
from private_delivery import approved_update, loopback
from registered_checks import (AGENT_SETTING, BUILD, EXE, FEED, LAUNCHERS, NAME, NSIS_GUID, OLD, ONLINE,
                               downloaded, empty, exact, installed, legacy_files, local,
                               make_project, recovery, same_project, upgraded_files, verify_rollback,
                               reboot_binding, reboot_data, remembered_project, resume_data, unused_profile)

sys.path.insert(0, str(NEXT / 'tests'))
from legacy_sources import SOURCES, identify


def prompt(text):
    require(input(text + '\nType DONE when complete, or press Enter to stop. ').strip() == 'DONE',
            'Stopped at operator request')


def probe(guest, signature=None):
    require(sys.platform == 'win32' and os.environ.get('COMPUTERNAME') == guest and guest,
            'Run only on a previously authorized guest')
    cmd = ['pwsh', '-NoLogo', '-NoProfile', '-NonInteractive', '-File', HERE / 'guest-state.ps1',
           '-DisposableGuest', guest]
    if signature:
        cmd.extend(['-SignaturePath', signature])
    p = subprocess.run(cmd, capture_output=True, timeout=30)
    require(p.returncode == 0, 'Guest preflight failed. Check isolation, permissions and resources.')
    value = parse(p.stdout.decode('utf-8-sig'))
    if signature:
        require(value['signature'] == 'NotSigned', 'Review a change to the historical signature policy')
    else:
        local(value)
    return value


def unredirected(path):
    require(path.is_absolute() and path.resolve(strict=True) == path.absolute(), 'Use the original guest path')
    for item in (path, *path.parents):
        require(not getattr(item.lstat(), 'st_file_attributes', 0) & 0x400 and not item.is_symlink(),
                'Guest path contains a link')
    return path


def guest_profile(state):
    local(state)
    stopped(state)
    require(all(unredirected(Path(state[k])) for k in ('home', 'roaming', 'local', 'menu', 'desktop')),
            'Expected guest folders')
    for key, var in (('home', 'USERPROFILE'), ('local', 'LOCALAPPDATA'), ('roaming', 'APPDATA')):
        require(Path(os.environ[var]).samefile(state[key]), 'Do not redirect an existing profile')
    require(not any(name.upper().startswith(('UEM_', 'UTM_', 'ELECTRON_', 'NODE_OPTIONS', 'WEBVIEW2_'))
                    for name in os.environ), 'Use ordinary guest process settings')


def clean_guest(state):
    empty(state)
    guest_profile(state)
    unused_profile(Path(state['local']), Path(state['roaming']))


def stopped(state):
    require(not state['active'], 'Exit the guest UTM windows normally before this observation')


def running(state, expected, previous=()):
    paths = {p['pid'] for p in state['active'] if p['path'] and Path(p['path']) == expected}
    require(paths and paths.isdisjoint(previous), 'Expected an independent process at the verified path')
    require(all(p['pid'] in paths for p in state['active']), 'Unexpected second UTM process')
    return paths


def put_exclusive(path, data):
    with path.open('xb') as dest:
        dest.write(data)
        dest.flush()
        os.fsync(dest.fileno())
    require(read(path) == data, 'Incomplete guest sentinel')


def change_provider(path, before, after):
    require(unredirected(path).stat().st_nlink == 1 and read(path) == before, 'Provider changed during review')
    temporary = path.with_name('utm-guest-provider.tmp')
    put_exclusive(temporary, after)
    require(read(path) == before, 'Provider changed during preparation')
    os.replace(temporary, path)
    require(read(path) == after, 'Provider readback failed')


@contextmanager
def provider(path, url):
    # Exact historical serialization only. No publisher setting, trust or signature policy is removed.
    original = FEED.format(ONLINE).encode()
    alternate = FEED.format(url).encode()
    change_provider(path, original, alternate)
    try:
        yield
    finally:
        # Never overwrite the provider in the NEW installation or any unexpected file.
        if path.is_file() and read(path) == alternate:
            change_provider(path, alternate, original)


def marker_set(state, resume=False):
    local_user = Path(state['local']) / OLD
    if not resume:
        local_user.mkdir(exist_ok=True)
    profiles = [Path(state['roaming']) / v for v in (NAME, 'uefn-entitlement-manager')]
    profiles = [p for p in profiles if p.is_dir()]
    require(len(profiles) == 1, 'Launch and exit the original picker once to identify its natural profile')
    dirs = (unredirected(local_user), unredirected(profiles[0]))
    setting = local_user / 'agent-integration.json'
    if not resume:
        put_exclusive(setting, AGENT_SETTING)
    require(unredirected(setting).stat().st_nlink == 1 and read(setting) == AGENT_SETTING,
            'Different legacy port preference')
    result = {setting: AGENT_SETTING}
    for p in dirs:
        path = p / 'utm-disposable-marker.bin'
        if not resume:
            put_exclusive(path, os.urandom(64))
        result[path] = read(unredirected(path), 64)
        require(len(result[path]) == 64 and path.stat().st_nlink == 1, 'Invalid guest marker')
    return profiles[0], result


def project_checks(original, markers):
    same_project(original)
    for path, data in markers.items():
        require(unredirected(path).stat().st_nlink == 1 and read(path) == data,
                'Guest settings or marker were not preserved')
    old_state = next(k.parent for k in markers if k.name == 'agent-integration.json')
    cache = unredirected(old_state / 'project-discovery.json')
    require(cache.stat().st_nlink == 1, 'A discovery cache must be a single ordinary file')
    remembered_project(read(cache), next(p for p in original if p.suffix == '.uefnproject'))


def resume_request(path, digest, state):
    if path is None:
        require(digest is None, 'Missing guest checkpoint')
        clean_guest(state)
        return None
    guest_profile(state)
    require(digest and re.fullmatch('[a-f0-9]{64}', digest), 'Use the independently retained checkpoint digest')
    require(path.parent.parent == Path(state['local']) and
            re.fullmatch('utm-registered-[a-z0-9_]{8,32}', path.parent.name) and
            path.name in ('pending-reboot.json', 'approved-reboot.json'), 'Unknown checkpoint location')
    require(unredirected(path).stat().st_nlink == 1 and sha(read(path, 16384)) == digest,
            'Changed guest checkpoint')
    require(not os.path.lexists(path.parent / 'registered-result.json'), 'This trial is already complete')
    return path.name.split('-')[0]


def pause(stage, state, directory, binding, observations):
    raw = reboot_data(stage, state, binding, observations)
    dest = directory / (stage + '-reboot.json')
    put_exclusive(dest, raw)
    print('No passing result yet. Keep this checkpoint and its digest separately inside the isolated guest.')
    print('Checkpoint:', dest)
    print('SHA-256:', sha(raw))
    print('Only if authorized for this disposable guest, restart it normally and resume under the same user.')


def fetch_update(setup, old, guest, root, baseline, cache, observations, cached, pause_pending):
    with loopback(setup, old) as srv, provider(root / 'resources/app-update.yml', srv.url):
        prompt('Open the original app from Start. Check for updates and choose Download. '
               'Stop at Ready to restart. Do not run the downloaded EXE yourself.')
        pending = probe(guest)
        installed(pending, old, baseline)
        running(pending, root / EXE)
        unredirected(cache / 'pending')
        observations['downloadedSha256'] = downloaded(cache, setup)
        event = 'cachedAfterRestart' if cached else 'delivery'
        observations[event] = srv.proof(cached=cached)
        if pause_pending:
            prompt('Close the original app normally without installing the download. Leave the cache intact.')
            state = probe(guest)
            stopped(state)
            installed(state, old, baseline)
            require(downloaded(cache, setup) == observations['downloadedSha256'], 'Pending download changed on exit')
        else:
            prompt('Use Restart to update. Wait until the new picker has opened automatically.')
            state = probe(guest)
            installed(state, BUILD, baseline)
            running(state, root / EXE)
            upgraded_files(root, setup.identity)
        observations[event] = srv.proof(cached=cached)
    return state


def run(args):
    require(sys.stdin.isatty() and sys.stdout.isatty() and __debug__, 'Use an interactive QA console')
    require(sys.platform == 'win32' and args.disposable_guest == os.environ.get('COMPUTERNAME'),
            'Authorization is scoped to the named offline disposable guest')
    require(input('Type DISPOSABLE GUEST only after the owner has authorized registration on this isolated guest. ')
            == 'DISPOSABLE GUEST', 'No guest authorization')
    approved_descriptor(args.descriptor_sha256)
    src = source(TARGET / PIN['archive'], checkout=not args.extracted, extracted=args.extracted)
    for name in ('registered.py','registered_checks.py','private_delivery.py','guest-state.ps1'):
        require(src.get('scripts/utm5-release/' + name)==read(HERE / name), 'Use the reviewed guest observer')
    guest = args.disposable_guest
    initial = probe(guest)
    stage = resume_request(args.resume, args.resume_sha256, initial)
    old = identify(unredirected(args.baseline), 'installed')
    require(old in LAUNCHERS and old == args.from_version, 'Unexpected baseline installer')
    probe(guest, args.baseline)
    digests = dict(native=args.native_sha256, installed=args.installed_sha256, portable=args.portable_sha256)
    setup = approved_update(args.installed, args.portable, digests, args.descriptor_sha256, args.extracted)
    meta = setup.identity
    probe(guest, args.installed.parent / meta['name'])
    ready = probe(guest)
    require(resume_request(args.resume, args.resume_sha256, ready) == stage, 'Guest changed during verification')
    directory = args.resume.parent if stage else Path(tempfile.mkdtemp(prefix='utm-registered-', dir=ready['local']))
    original = make_project(directory, src, resume=bool(stage))
    for file in original:
        require(unredirected(file).stat().st_nlink == 1, 'Redirected project fixture')
    reference = parse(src['next/tests/legacy-preset.json'])
    print('Private guest folder:', directory)
    print('Synthetic project, only for the UTM picker:', next(iter(original)))
    print('Original setup:', args.baseline)
    if not stage:
        prompt('Run only the verified original installer. Use its default per-user location. '
               'In its picker use Browse to select the synthetic Aurora.uefnproject above. '
               'Wait for the selection to be saved. Do not open the project or enable agent access. '
               'Close UTM normally.')
    baseline = probe(guest)
    guest_profile(baseline)
    root = unredirected(Path(installed(baseline, BUILD if stage == 'approved' else old)))
    if stage == 'approved':
        upgraded_files(root, meta)
    else:
        legacy_files(root, old, SOURCES[old])
    history = unredirected(Path(baseline['local']) / OLD / 'project-discovery.json')
    remembered_project(read(history), next(p for p in original if p.suffix == '.uefnproject'))
    data, markers = marker_set(baseline, resume=bool(stage))
    project_checks(original, markers)
    cache = Path(baseline['local']) / 'uefn-entitlement-manager-updater'
    pins = dict(source=PIN['sha256'], descriptor=args.descriptor_sha256, revision=PIN['commit'],
                original=SOURCES[old]['installed'][0], **digests)
    pins['observer'] = {name: sha(read(HERE / name)) for name in
                        ('registered.py', 'registered_checks.py', 'private_delivery.py', 'guest-state.ps1')}

    def binding(state):
        return reboot_binding(guest, state, directory, markers, pins)

    observations = {}
    if stage:
        observations = resume_data(read(args.resume, 16384), args.resume_sha256, stage,
                                   baseline, binding(baseline))
        require(observations['downloadedSha256'] == digests['installed'], 'Expected the reviewed download')
    else:
        require(not (cache / 'pending').exists() or not list(unredirected(cache / 'pending').iterdir()),
                'Stale pending cache')
    evidence = dict(format='utm.qa.registered.1', source=PIN['sha256'], inputs=PIN['inputSha256'],
                    descriptor=args.descriptor_sha256, sourceRevision=meta['sourceRevision'],
                    native=digests['native'], installed=digests['installed'], portable=digests['portable'],
                    original=SOURCES[old]['installed'][0], fromVersion=old, toVersion=BUILD,
                    uninstallGuid=NSIS_GUID, registered=True, observer=pins['observer'],
                    historicalPublisher=None, signatureStatus='NotSigned', publication=False,
                    scope='isolated per-user guest, real NSIS and shell, provider URL redirected to loopback')
    # Only the operator can install or restart. Checkpoints are never passing results.
    if stage != 'approved':
        if stage == 'pending':
            unredirected(cache / 'pending')
            require(downloaded(cache, setup) == observations['downloadedSha256'], 'Cache changed across restart')
        pause_pending = args.reboot_checks and not stage
        updated = fetch_update(setup, old, guest, root, baseline, cache, observations,
                               cached=stage == 'pending', pause_pending=pause_pending)
        project_checks(original, markers)
        if pause_pending:
            require(read(root / 'resources/app-update.yml') == FEED.format(ONLINE).encode(),
                    'The temporary provider was not restored')
            return pause('pending', updated, directory, binding(updated), observations)
        prompt('Close the picker. Open UTM from its Desktop shortcut, then open only the synthetic Aurora project. '
               'Select AlpineShop.verse, Review a copy, Review saved Verse, verify the read-only review, '
               'then Approve and open. Leave only the editable native window open.')
        first = probe(guest)
        installed(first, BUILD, baseline)
    approved = recovery(data, original, reference, meta, False)
    record = next((data / 'utm5-recovery').glob('*/*/accepted.json'))
    sidecar = unredirected(record.parent / 'sidecar')
    native = sidecar / 'utm-desktop.exe'
    pid = ()
    if stage == 'approved':
        require(observations.pop('approval') == approved, 'Review changed across guest restart')
        project_checks(original, markers)
    else:
        pid = running(first, native)
    if stage == 'pending':
        prompt('Close the approved native application normally. Keep the saved approval for the next startup.')
        closed = probe(guest)
        guest_profile(closed)
        installed(closed, BUILD, baseline)
        project_checks(original, markers)
        require(recovery(data, original, reference, meta, False) == approved, 'Review changed while closing')
        return pause('approved', closed, directory, binding(closed), dict(observations, approval=approved))
    evidence.update(observations, pendingReboot=stage == 'approved', approvedReboot=stage == 'approved')
    prompt('Close any open UTM window normally. Reopen the same project from Start, choose AlpineShop.verse '
           'and Open UTM 5. Keep the second native window open.')
    second = probe(guest)
    installed(second, BUILD, baseline)
    running(second, native, pid)
    require(recovery(data, original, reference, meta, False) == approved, 'Review changed on restart')
    prompt('Exit and reopen the same project. Choose Revoke approval and Continue in 4.x. '
           'Verify the legacy catalog, close it, reopen once and choose Stay in 4.x. Leave this window open.')
    legacy = probe(guest)
    installed(legacy, BUILD, baseline)
    running(legacy, root / EXE)
    require(recovery(data, original, reference, meta, True) == approved, 'Recovery lost after revocation')
    project_checks(original, markers)
    prompt('Exit the legacy application. Allow the guest to test rollback and recovery on the disposable copy.')
    stopped(probe(guest))
    cli = sidecar / 'utm.exe'
    exact(cli, meta['files']['utm.exe']['sha256'])
    journal = record.parent / 'journal'
    recovered = directory / 'restored'
    replies = []
    for action in (['rollback', journal], ['rollback', journal], ['status', journal], ['recover', journal, recovered]):
        check = subprocess.run([cli, 'handoff', *action], cwd=sidecar, capture_output=True, timeout=30)
        require(check.returncode == 0, 'The native rollback or copy recovery command failed')
        replies.append(parse(check.stdout))
    verify_rollback(journal, recovered, approved, replies)
    require(recovery(data, original, reference, meta, True, rolled_back=True) == approved,
            'Rollback changed the accepted recovery copy')
    prompt('In Windows Installed apps uninstall only this guest UTM. Leave app data intact.')
    clean = probe(guest)
    empty(clean)
    require(not (root / EXE).exists(), 'Installed executable remains')
    project_checks(original, markers)
    require(recovery(data, original, reference, meta, True, rolled_back=True) == approved, 'Backup lost on uninstall')
    require(identify(args.baseline, 'installed') == old, 'Original installer changed')
    prompt('Reinstall the original verified baseline with normal defaults. '
           'Reopen the synthetic project from Start, verify the original catalog, then close UTM.')
    restored = probe(guest)
    stopped(restored)
    installed(restored, old, baseline)
    legacy_files(root, old, SOURCES[old])
    project_checks(original, markers)
    require(recovery(data, original, reference, meta, True, rolled_back=True) == approved, 'Recovery changed after reinstall')
    verify_rollback(journal, recovered, approved, replies)
    evidence.update(recovery=approved, shortcutTargets=2, restoredBaseline=old, reopened=True,
                    rememberedSelection=True, syntheticPortPreferenceSha256=sha(AGENT_SETTING),
                    pendingVerified=True, revoked=True, recovered=True, rollbackIdempotent=True, guestUninstallVerified=True)
    put_exclusive(directory / 'registered-result.json', (json.dumps(evidence, indent=2) + '\n').encode())
    print(json.dumps(evidence, sort_keys=True))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--disposable-guest', required=True)
    p.add_argument('--descriptor-sha256', required=True, help='Independent SHA-256 of the approved candidate record')
    p.add_argument('--extracted', action='store_true', help='Use the verified source-only extraction without Git')
    p.add_argument('--from-version', required=True, choices=LAUNCHERS)
    restart = p.add_mutually_exclusive_group()
    restart.add_argument('--reboot-checks', action='store_true', help='Pause for separately authorized guest restarts')
    restart.add_argument('--resume', type=Path, help='Absolute path of the guest-only checkpoint after restarting')
    p.add_argument('--resume-sha256', help='Digest recorded independently before the restart')
    for flag in ('baseline', 'installed', 'portable'):
        p.add_argument('--' + flag, type=Path, required=True)
    for flag in ('native', 'installed', 'portable'):
        p.add_argument('--' + flag + '-sha256', required=True)
    run(p.parse_args())


if __name__ == '__main__':
    main()
