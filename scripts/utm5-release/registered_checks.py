"""Pure receipt and file checks for the private registered-upgrade lane."""
import base64
import hashlib
import json
import os
from pathlib import Path, PureWindowsPath
import re
import stat
import uuid

from candidate import PIN, parse, read, require, sha
from private_delivery import APP_ID, BUILD
from assemble import FEED, OFFLINE, ONLINE

NAME = 'UEFN Transaction Manager'
OLD = 'UEFN Entitlement Manager'
EXE = NAME + '.exe'
# This non-default preference follows the exact 4.3.2 through 4.6.1 on-disk
# schema. It neither requests nor enables a service.
AGENT_SETTING = b'{\n  "port": 51347\n}\n'
NSIS_GUID = str(uuid.uuid5(uuid.UUID('50e065bc-3134-11e6-9bab-38c9862bdaf3'), APP_ID))
LAUNCHERS = {'4.3.2': '29c03bfb550022c42dd13a0b369167abcc6551bc278240d0771d145cccb94b12',
             '4.6.0': '5acc7d54c1fb40a6766d71b9f2621fd8233c25338a459adbc4608a354678e729',
             '4.6.1': 'a0f968f794e21802a78a0464de7fd9e92e4a203ac09c51238f4320d3d277142e'}
# The archived launcher exceeds the project/metadata buffer limit. The original
# portable inventory and extracted NSIS payload have identical launcher bytes.
LAUNCHER_BYTES = {'4.3.2': 225533440, '4.6.0': 249797632, '4.6.1': 249797632}
LIMIT = 64 * 1024 * 1024


def local(state):
    home = PureWindowsPath(state['home'])
    require(home.is_absolute() and re.fullmatch('[A-Za-z]:', home.drive) and len(home.parts) >= 3,
            'Expected a local guest home')
    for key in ('roaming', 'local', 'desktop', 'menu'):
        path = PureWindowsPath(state[key])
        require(path.is_relative_to(home) and path != home and '..' not in path.parts and
                not any(p.lower().startswith('onedrive') for p in path.parts), 'Redirected guest folder')
    require(PureWindowsPath(state['roaming']) == home / 'AppData/Roaming' and
            PureWindowsPath(state['local']) == home / 'AppData/Local', 'Guest profile redirection')


def empty(state):
    local(state)
    require(not any(state[k] for k in ('entries', 'locations', 'links', 'active')),
            'Existing registration, shortcut, installation location or running process')


def unused_profile(local_root, roaming_root):
    names = (NAME, OLD, 'uefn-entitlement-manager', 'uefn-transaction-manager',
             'uefn-entitlement-manager-updater', 'UEFN Transaction Manager 5', 'UTM5', 'UTM-Studio')
    for parent in (local_root, roaming_root, local_root / 'Programs'):
        for name in names:
            require(not os.path.lexists(parent / name), 'UTM data already exists. Stop and keep it untouched.')
    require(not os.path.lexists(local_root / 'UnrealEditorFortnite') and
            not any(local_root.glob('utm-registered-*')), 'Use a clean guest without prior editor or rehearsal data')


def remembered_project(data, descriptor):
    record = parse(data)
    require(isinstance(record, dict) and type(record.get('version')) is int and record['version'] == 1 and
            set(record) == {'projectPaths', 'manuallySelectedPaths', 'roots', 'version'},
            'Different legacy discovery cache format')
    for key in ('projectPaths', 'manuallySelectedPaths', 'roots'):
        values = record[key]
        require(isinstance(values, list) and all(isinstance(v,str) and v for v in values),
                'Invalid discovery cache paths')
        if key != 'roots':
            require(len(values) == 1 and PureWindowsPath(values[0]) == PureWindowsPath(descriptor),
                    'The disposable project must be the only remembered project and manual selection')


def single(rows):
    require(len(rows) in (1, 2) and all(r == rows[0] for r in rows), 'Ambiguous Windows registration')
    return rows[0]


def installed(state, version, before=None):
    local(state)
    row = single(state['entries'])
    where = single(state['locations'])
    require(row['hive'] == where['hive'] == 'CurrentUser' and row['key'].lower() == NSIS_GUID
            and row['version'] == version and row['display'].startswith(NAME), 'Uninstall identity')
    root = PureWindowsPath(where['path'])
    require(root.parent == PureWindowsPath(state['local']) / 'Programs'
            and root.name.lower() in (NAME.lower(), 'uefn-entitlement-manager', 'uefn-transaction-manager'),
            'Unexpected per-user install directory')
    uninstall = root / ('Uninstall ' + NAME + '.exe')
    require(row['uninstall'].strip().lower() == ('"' + str(uninstall) + '" /currentuser').lower(),
            'Expected per-user uninstaller')
    links = state['links']
    require(set(links) == {'menu/' + NAME, 'desktop/' + NAME} and
            all(PureWindowsPath(link['target']) == root / EXE and link['args'] == '' for link in links.values()),
            'Both Start and Desktop shortcuts must target this installation')
    if before:
        require(all(PureWindowsPath(state[k]) == PureWindowsPath(before[k]) for k in
                    ('home', 'local', 'roaming', 'desktop', 'menu')) and
                PureWindowsPath(single(before['locations'])['path']) == root and
                single(before['entries'])['uninstall'] == row['uninstall'], 'Changed the registered installation')
    return root


def exact(file, pin, size=None):
    content = read(file, LIMIT)
    require((size is None or len(content) == size) and sha(content) == pin, 'Unexpected ' + file.name)
    return content


def verify_executable(file, size, pin, label):
    before = file.lstat()
    require(stat.S_ISREG(before.st_mode) and before.st_nlink == 1 and before.st_size == size
            and not getattr(before, 'st_file_attributes', 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT
            and file.resolve(strict=True) == file.absolute(), 'Wrong ' + label + ' size or location')
    with file.open('rb') as stream:
        opened = os.fstat(stream.fileno())
        require(os.path.samestat(before, opened) and opened.st_size == size, 'Changed ' + label)
        digest = hashlib.file_digest(stream, 'sha256').hexdigest()
    after = file.lstat()
    require(os.path.samestat(before, after) and after.st_nlink == 1 and after.st_size == size and
            before.st_mtime_ns == after.st_mtime_ns and digest == pin, 'The actual ' + label + ' differs')


def launcher(root, version):
    verify_executable(root / EXE, LAUNCHER_BYTES[version], LAUNCHERS[version], 'legacy launcher')


def legacy_files(root, old_version, original):
    launcher(root, old_version)
    exact(root / 'resources/app/dist-electron/main.cjs', original['main'])
    require(parse(read(root / 'resources/app/version.json')) ==
            dict(version=old_version, sourceRevision=original['revision'])
            and parse(read(root / 'resources/app/package.json'))['version'] == old_version
            and not (root / 'portable.json').exists(), 'Unexpected archived application')
    require(read(root / 'resources/app-update.yml') == FEED.format(ONLINE).encode(),
            'Unexpected legacy provider or publisher policy')


def upgraded_files(root, meta):
    # The retained executable is exactly the 4.6.1 launcher. The hosted package
    # and NSIS registration carry the new version. Never patch the PE to match.
    launcher(root, '4.6.1')
    require(meta['distributionVersion'] == meta['version'] == BUILD == PIN['version'] and
            parse(read(root / 'resources/app/version.json')) ==
            dict(version=BUILD, sourceRevision=meta['sourceRevision']) and
            parse(read(root / 'resources/app/package.json'))['version'] == BUILD and
            read(root / 'resources/app-update.yml') == FEED.format(OFFLINE).encode() and
            not (root / 'portable.json').exists(), 'Different bridge application or active provider')
    assets = root / 'resources/app/dist-electron'
    exact(assets / 'main.cjs', meta['hostMainAfter'])
    for name, digest in meta['bridgeModules'].items():
        exact(assets / (name + '.cjs'), digest)
    native = root / 'native'
    require({p.name for p in native.iterdir()} == set(meta['files']) | {'native.json'}, 'Native member list')
    exact(native / 'native.json', meta['nativePackage'])
    for name, record in meta['files'].items():
        exact(native / name, record['sha256'], record['size'])
    for name, digest in meta['attribution'].items():
        exact(root / 'resources/utm5-attribution' / name, digest)


def make_project(folder, src, resume=False):
    project = folder / 'Aurora'
    content = project / 'Plugins/Aurora/Content'
    original = {project / 'Aurora.uefnproject':
                json.dumps(dict(title='Aurora', plugins=[dict(name='Aurora', bIsRoot=True)])).encode(),
                content / 'AlpineShop.verse': src['next/tests/legacy-preset.fixture'],
                content / 'managed_transactions.verse': src['next/tests/dynamic.fixture']}
    if resume:
        same_project(original)
    else:
        content.mkdir(parents=True)
        for file, data in original.items():
            with file.open('xb') as f:
                f.write(data)
    return original


def same_project(original):
    require(all(read(p, LIMIT) == b for p, b in original.items()), 'Changed original project or alternate Verse file')


def reboot_binding(guest, state, directory, markers, pins):
    # Keep host names, user paths and marker bytes inside the guest. This digest
    # is only a continuity check, never authority for a desktop launch.
    fields = ('entries', 'locations', 'links', 'home', 'local', 'roaming', 'desktop', 'menu')
    material = dict(guest=guest, state={k: state[k] for k in fields}, directory=str(directory),
                    markers={str(k): sha(v) for k, v in markers.items()}, pins=pins)
    return sha(json.dumps(material, sort_keys=True, separators=(',', ':')).encode())


def reboot_data(stage, state, binding, observations):
    require(stage in ('pending', 'approved') and not state['active'] and
            type(state['bootTicks']) is int and type(state.get('observedTicks')) is int and
            0 < state['bootTicks'] < state['observedTicks'],
            'Guest must be stopped with a known boot time')
    required = {'delivery', 'downloadedSha256'}
    if stage == 'approved':
        required.update(('cachedAfterRestart', 'approval'))
    require(set(observations) == required, 'Incomplete checkpoint observations')
    data = dict(format='utm.qa.reboot.2', stage=stage, passed=False, binding=binding,
                boot=state['bootTicks'], asOf=state['observedTicks'], observations=observations)
    return (json.dumps(data, sort_keys=True, indent=2) + '\n').encode()


def resume_data(raw, expected, stage, state, binding):
    require(sha(raw) == expected, 'Guest checkpoint changed')
    doc = parse(raw)
    # A slightly different estimate of the same boot must never count as
    # restarting. The next boot must occur after the earlier observation.
    require(all(type(v) is int for v in (doc['boot'], doc.get('asOf'), state['bootTicks'], state.get('observedTicks')))
            and 0 < doc['boot'] < doc['asOf'] < state['bootTicks'] < state['observedTicks'],
            'A Windows guest boot after the saved observation is required')
    observed = doc['observations']
    expected_bytes = reboot_data(stage, dict(state, bootTicks=doc['boot'],observedTicks=doc['asOf']), binding, observed)
    require(raw == expected_bytes, 'Guest, registration, review inputs or pending phase changed')
    return observed


def journal_checks(base, route, prefs, meta):
    journal = base / 'journal'
    sidecar = base / 'sidecar'
    exact(sidecar / 'manifest.json', meta['nativePackage'])
    raw = exact(journal / '01-plan.json', route['generation'])
    plan = parse(raw)
    require(plan['format'] == 'utm.handoff.1' and plan['version'] == BUILD and
            Path(plan['root']).samefile(journal) and Path(plan['source']).samefile(route['source']) and
            Path(plan['preferences']).samefile(base / 'export/preferences.json') and
            plan['original.verse'] == route['verse'] and plan['native.snapshot'] == route['snapshot'] and
            plan['preferences.json'] == sha(prefs), 'Wrong recovery plan or generation')
    # The path of the old launcher can disappear after the intentional uninstall.
    # Check the recorded executable identity even then. Never invoke a path from a journal.
    legacy, cli = plan['legacy'], plan['candidate']
    require(Path(legacy['path']).name == EXE and legacy['size'] == LAUNCHER_BYTES['4.6.1'] and
            legacy['sha256'] == LAUNCHERS['4.6.1'] and Path(cli['path']).samefile(sidecar / 'utm.exe') and
            {k: cli[k] for k in ('size', 'sha256')} == meta['files']['utm.exe'], 'Wrong recovery executable')
    marker = dict(format='utm.handoff.1', generation=route['generation'], launch='legacy')
    require(parse(read(journal / '02-staged.json')) == dict(**marker, state='staged') and
            parse(read(journal / '03-reopened.json')) == dict(**marker, state='reopened', savedBinding=True),
            'Missing or mismatched stage and review markers')


def verify_rollback(journal, recovered, approved, replies):
    expected = dict(state='rolled-back', launch='legacy', verified=False)
    require(replies == [expected, expected, expected,
                        dict(state='recovered', launch='legacy', generation=approved['generation'])],
            'Invalid rollback, replay, status or recovery response')
    require(parse(read(journal / 'rollback.json')) == {'launch': 'legacy'}, 'Rollback marker missing or invalid')
    require({p.name for p in recovered.iterdir()} == {'original.verse', 'preferences.json'},
            'Recovery directory has unexpected files')
    for name, key in [('original.verse', 'originalSha256'), ('preferences.json', 'preferencesSha256')]:
        require(exact(recovered / name, approved[key]) == read(journal / name, LIMIT), 'Restored bytes changed')


def recovery(user_data, original, reference, meta, revoked, rolled_back=False):
    same_project(original)
    projects = list((user_data / 'utm5-recovery').glob('*/*/accepted.json'))
    require(len(projects) == 1, 'Expected one user-approved generation')
    accepted = projects[0]
    base = accepted.parent
    desc, source, _ = original
    route = parse(read(accepted))
    require(route['format'] == 'utm.route.2' and route['lane'] == 'windows-installed' and
            route['pin'] == meta['nativePackage'] and Path(route['project']).samefile(desc) and
            Path(route['source']).samefile(source) and route['descriptor'] == sha(original[desc]) and
            route['verse'] == sha(original[source]) and route['savedBinding'] is True and
            not (base / 'opening.json').exists(), 'Unacknowledged or different project')
    journal = base / 'journal'
    prefs = read(base / 'export/preferences.json', LIMIT)
    require(read(journal / 'preferences.json', LIMIT) == prefs and
            read(journal / 'original.verse', LIMIT) == original[source], 'Recovery copy mismatch')
    saved = parse(exact(journal / 'native.snapshot', route['snapshot']))
    require(saved['format'] == 'utm5.snapshot.1' and base64.b64decode(saved['originalBase64'], validate=True)
            == original[source], 'Review was not bound to the exact source')
    # The preset has a config field. Its generated Verse serializes only the
    # generatedModuleConfiguration subset, which the native snapshot preserves.
    prefix = b'# UEM_DATA '
    encoded = b''.join(row[len(prefix):] for row in original[source].splitlines() if row.startswith(prefix))
    manifest = parse(base64.b64decode(encoded, validate=True))
    require(saved['catalog'] == manifest and saved['preferences'] == parse(prefs) and
            all(manifest[k] == reference[k] for k in ('entitlements', 'bundles', 'retiredVerseKeys',
                                                        'schemaVersion', 'storefrontMembership')),
            'Different catalog, public IDs, retired identifiers or saved settings')
    keys = ('deviceClassName', 'entitlementsModuleName', 'offersModuleName', 'pricesModuleName',
            'infoModuleName', 'targetVerseFileName')
    exported = parse(prefs)
    require(exported['retiredVerseKeys'] == reference['retiredVerseKeys'] == ['old_pass'] and
            exported['config']['generateStorefrontBinding'] is False and
            reference['config']['generateStorefrontBinding'] is True and
            all(exported['config'][k] == reference['config'][k] for k in keys), 'Changed module or key')
    approvals = user_data / 'native-approvals'
    tickets = list(approvals.glob('*.dpapi'))
    require(len(tickets) == 1 and read(tickets[0]) and
            (tickets[0].with_suffix('.dpapi.revoked').exists() == revoked), 'Approval or revocation absent')
    if revoked:
        require(read(tickets[0].with_suffix('.dpapi.revoked')) == b'legacy', 'Damaged revocation')
    require((journal / 'rollback.json').exists() == rolled_back and (not rolled_back or
            (revoked and parse(read(journal / 'rollback.json')) == {'launch': 'legacy'})),
            'Expected the reviewed rollback state')
    journal_checks(base, route, prefs, meta)
    for name, record in meta['files'].items():
        exact(base / 'sidecar' / name, record['sha256'], record['size'])
    # No project paths, tickets, raw preferences or host IDs in retained evidence.
    return dict(generation=route['generation'], originalSha256=route['verse'], snapshotSha256=route['snapshot'],
                preferencesSha256=sha(prefs), acceptedSha256=sha(read(accepted)), retained=True)


def downloaded(cache, update):
    pending = cache / 'pending'
    candidates = list(pending.glob('*.exe'))
    require(len(candidates) == 1, 'Expected exactly one pending NSIS download')
    info = parse(read(pending / 'update-info.json', 16384))
    require(info.get('fileName') == candidates[0].name == update.identity['name'] and
            info.get('sha512') == update.identity['sha512'] and info.get('isAdminRightsRequired') is False,
            'Unexpected cached installer identity or elevation request')
    verify_executable(candidates[0], len(update.payload), update.identity['sha256'], 'pending installer')
    return update.identity['sha256']
