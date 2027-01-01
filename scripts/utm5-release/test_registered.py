"""No Windows registry or installer access. Use fabricated guest observations and original synthetic files."""
import base64
from copy import deepcopy
import json
from pathlib import Path, PureWindowsPath
import tempfile
import unittest
from unittest.mock import patch

import candidate as c
import registered_checks as r
from registered import marker_set, project_checks, provider, running, stopped
from test_private_delivery import fixture


def initial():
    user = PureWindowsPath('C:/Users/Test/')
    return dict(home=str(user), local=str(user / 'AppData/Local'), roaming=str(user / 'AppData/Roaming'),
                desktop=str(user / 'Desktop'), menu=str(user / 'AppData/Roaming/Microsoft/Windows/Start Menu/Programs'),
                entries=[], locations=[], links={}, active=[])


def state(version):
    status = initial()
    path = PureWindowsPath(status['local']) / 'Programs/uefn-entitlement-manager'
    uninstaller = path / ('Uninstall ' + r.NAME + '.exe')
    status['entries'] = [dict(hive='CurrentUser', key=r.NSIS_GUID, version=version,
                              display=r.NAME, uninstall='"' + str(uninstaller) + '" /currentuser')]
    status['locations'] = [dict(hive='CurrentUser', path=str(path))]
    status['links'] = {kind + '/' + r.NAME: dict(target=str(path / r.EXE), args='') for kind in ('desktop', 'menu')}
    return status


def put(path, obj):
    path.write_bytes(json.dumps(obj).encode())


class Registered(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.src = c.source(c.TARGET / c.PIN['archive'])

    def test_identity(self):
        r.empty(initial())
        self.assertEqual(r.NSIS_GUID, '17dc548b-ded7-59b3-844c-78d26cbe8d5a')
        self.assertIn(r.NSIS_GUID, (c.HERE / 'guest-state.ps1').read_text('utf8'))
        for old in r.LAUNCHERS:
            before, after = state(old), state('5.0.0')
            before['entries'] *= 2  # Same key in HKCU 32- and 64-bit views.
            self.assertEqual(r.installed(before, old), r.installed(after, '5.0.0', before))
            with self.assertRaises(ValueError):
                r.empty(before)
        for key in ('desktop', 'local', 'roaming', 'menu'):
            with self.assertRaisesRegex(ValueError, 'Redirected'):
                r.empty({**initial(), key: 'C:/Users/Example/'})

    def test_existing_state_is_never_admitted_as_a_blank_guest(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp).resolve()
            local, roaming = base / 'local', base / 'roaming'
            (local / 'Programs').mkdir(parents=True)
            roaming.mkdir()
            r.unused_profile(local, roaming)
            for path in (local/'UTM-Studio', local/'UnrealEditorFortnite', roaming/r.NAME,
                         local/'utm-registered-previous', local/'Programs/uefn-entitlement-manager'):
                with self.subTest(path=path.name):
                    path.mkdir()
                    with self.assertRaises(ValueError):
                        r.unused_profile(local, roaming)
                    path.rmdir()

    def test_old_selection_and_non_default_preference_survive_resume(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp).resolve()
            local, roaming = base / 'local', base / 'roaming'
            (local / r.OLD).mkdir(parents=True)
            (roaming / r.NAME).mkdir(parents=True)
            value = dict(local=str(local), roaming=str(roaming))
            original = r.make_project(base, self.src)
            project = str(next(iter(original)))
            cache = local / r.OLD / 'project-discovery.json'
            history = dict(version=1, roots=[], manuallySelectedPaths=[project], projectPaths=[project])
            put(cache,history)
            profile, markers = marker_set(value)
            self.assertEqual(profile,roaming/r.NAME)
            project_checks(original, markers)
            self.assertEqual(marker_set(value, True), (profile, markers))
            # A semantic discovery match tolerates normal casing and root updates.
            put(cache, dict(history, projectPaths=[project.upper()], roots=[str(base)]))
            project_checks(original,markers)
            for change in (dict(version=True), dict(manuallySelectedPaths=[]), dict(projectPaths=[]),
                           dict(projectPaths=[project,'another project']), dict(manuallySelectedPaths=['other'])):
                put(cache,dict(history,**change))
                with self.assertRaises(ValueError):
                    project_checks(original,markers)
            put(cache,history)
            setting = local / r.OLD / 'agent-integration.json'
            self.assertEqual(c.parse(setting.read_bytes()),{'port':51347})
            setting.write_bytes(b'changed')
            with self.assertRaises(ValueError):
                project_checks(original, markers)
            with self.assertRaises(ValueError):
                marker_set(value, True)
            with self.assertRaises(FileExistsError):
                marker_set(value)
            self.assertEqual(setting.read_bytes(),b'changed')

    def test_wrong_shortcut_location_key_and_machine(self):
        before = state('4.6.1')
        after = state('5.0.0')
        for field, change in [('key', 'other'), ('version', '4.6.1'), ('hive', 'LocalMachine'),
                              ('uninstall', 'anything /allusers'), ('display', r.OLD)]:
            bad = deepcopy(after)
            bad['entries'][0][field] = change
            with self.assertRaises(ValueError):
                r.installed(bad, '5.0.0', before)
        for field in ('args', 'target'):
            bad = deepcopy(after)
            bad['links']['desktop/' + r.NAME][field] = 'wrong'
            with self.assertRaisesRegex(ValueError, 'shortcuts'):
                r.installed(bad, '5.0.0', before)
        for key, value in [('locations', [dict(hive='CurrentUser', path='C:/Other')]),
                           ('links', {}), ('entries', after['entries'] + before['entries'])]:
            with self.assertRaises(ValueError):
                r.installed({**after, key: value}, '5.0.0', before)

    def test_observation_is_pid_and_location_scoped(self):
        path = Path('synthetic/utm-desktop.exe')
        active = dict(active=[dict(path=str(path), pid=41)])
        self.assertEqual(running(active, path), {41})
        with self.assertRaises(ValueError):
            running(active, path, {41})
        with self.assertRaises(ValueError):
            running(active, path.with_name('another.exe'))
        with self.assertRaises(ValueError):
            stopped(active)

    def test_restart_needs_a_later_boot_and_the_same_guest_phase_and_scope(self):
        root = PureWindowsPath('C:/Users/Test/AppData/Local/utm-registered-synthetic')
        markers = {root / 'marker': b'Sample data for the same guest'}
        pins = dict(source='a'*64, installed='b'*64, native='c'*64, portable='d'*64)
        for phase in ('pending','approved'):
            before = dict(state('4.6.1' if phase == 'pending' else c.PIN['version']), bootTicks=350, observedTicks=610)
            after = dict(before, bootTicks=660, observedTicks=802)
            bind = r.reboot_binding('test-guest', before, root, markers, pins)
            observations = dict(delivery={'transport':'loopback-full'}, downloadedSha256=pins['installed'])
            if phase == 'approved':
                with self.assertRaisesRegex(ValueError, 'Incomplete'):
                    r.reboot_data(phase, before, bind, observations)
                observations.update(cachedAfterRestart={'transport':'verified-cache'}, approval={'generation':'a'*64})
            raw = r.reboot_data(phase, before, bind, observations)
            self.assertFalse(c.parse(raw)['passed'])
            for text in (b'AppData', b'test-guest', b'Sample data', b'Users'):
                self.assertNotIn(text, raw)
            self.assertEqual(r.resume_data(raw, c.sha(raw), phase, after, bind), observations)
            for bad in [before, dict(after, bootTicks=1), dict(after, bootTicks=True), dict(after, active=[1]),
                        dict(after,bootTicks=351), dict(after,bootTicks=610), dict(after,observedTicks=659),
                        dict(after,observedTicks=False)]:
                with self.assertRaises(ValueError):
                    r.resume_data(raw, c.sha(raw), phase, bad, bind)
            for scope in [('other', after, root, markers, pins),
                          ('test-guest', after, root / 'other', markers, pins),
                          ('test-guest', after, root, {}, pins),
                          ('test-guest', dict(after, links={}), root, markers, pins),
                          ('test-guest', after, root, markers, dict(pins, native='e'*64))]:
                with self.assertRaisesRegex(ValueError, 'registration'):
                    r.resume_data(raw, c.sha(raw), phase, after, r.reboot_binding(*scope))
            with self.assertRaisesRegex(ValueError, 'checkpoint changed'):
                r.resume_data(raw+b' ', c.sha(raw), phase, after, bind)
            with self.assertRaises(ValueError):
                r.resume_data(raw, c.sha(raw), 'pending' if phase == 'approved' else 'approved', after, bind)

    def test_resume_only_verifies_the_existing_two_verse_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            files = r.make_project(root, self.src)
            self.assertEqual(r.make_project(root, self.src, resume=True), files)
            _, custom, other = files
            custom.write_bytes(files[other])
            with self.assertRaisesRegex(ValueError, 'project'):
                r.make_project(root, self.src, resume=True)
            self.assertEqual(custom.read_bytes(), files[other])
            other.unlink()
            with self.assertRaises((ValueError, FileNotFoundError)):
                r.make_project(root, self.src, resume=True)
            self.assertFalse(other.exists())

    def test_guest_provider_restoration_and_preservation(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp).resolve() / 'app-update.yml'
            original = r.FEED.format(r.ONLINE).encode()
            url = 'http://127.0.0.1:1/private/'
            path.write_bytes(original)
            with self.assertRaisesRegex(ValueError, 'interruption'):
                with provider(path, url):
                    self.assertEqual(path.read_bytes(), r.FEED.format(url).encode())
                    raise ValueError('interruption')
            self.assertEqual(path.read_bytes(), original)
            with provider(path, url):
                path.write_bytes(b'replacement by new installer')
            self.assertEqual(path.read_bytes(), b'replacement by new installer')
            path.write_bytes(original + b'publisherName: keep\n')
            with self.assertRaisesRegex(ValueError, 'Provider'):
                with provider(path, url):
                    self.fail('Existing publisher policy was changed')
            self.assertTrue(path.read_bytes().endswith(b'publisherName: keep\n'))

    def test_pending_cache_is_independent_of_the_feed(self):
        with tempfile.TemporaryDirectory() as tmp:
            cache = Path(tmp).resolve()
            pending = cache / 'pending'
            pending.mkdir()
            sample = fixture()
            exe = pending / sample.identity['name']
            with self.assertRaises(ValueError):
                r.downloaded(cache, sample)
            exe.write_bytes(sample.payload)
            info = pending / 'update-info.json'
            good = dict(fileName=exe.name, sha512=sample.identity['sha512'], isAdminRightsRequired=False)
            for bad in [dict(fileName='elsewhere.exe'), dict(sha512='wrong'),
                        dict(isAdminRightsRequired=True), dict(isAdminRightsRequired=0)]:
                put(info, {**good, **bad})
                with self.assertRaisesRegex(ValueError, 'cached installer'):
                    r.downloaded(cache, sample)
            put(info, good)
            self.assertEqual(r.downloaded(cache, sample), sample.identity['sha256'])
            exe.write_bytes(b'X' + sample.payload[1:])
            with self.assertRaisesRegex(ValueError, 'actual pending'):
                r.downloaded(cache, sample)
            (pending / 'other.exe').write_bytes(sample.payload)
            with self.assertRaisesRegex(ValueError, 'exactly one'):
                r.downloaded(cache, sample)

    def test_real_launcher_dimensions_do_not_use_the_metadata_reader(self):
        sizes = {'4.3.2': 225533440, '4.6.0': 249797632, '4.6.1': 249797632}
        self.assertEqual(set(sizes), set(r.LAUNCHERS))
        with patch.object(r, 'verify_executable') as check, patch.object(r, 'read', side_effect=AssertionError):
            for version, size in sizes.items():
                self.assertGreater(size, r.LIMIT)
                r.launcher(Path('guest'), version)
                check.assert_called_with(Path('guest') / r.EXE, size, r.LAUNCHERS[version], 'legacy launcher')

    def test_streaming_digest_size_tamper_and_change_while_reading(self):
        with tempfile.TemporaryDirectory() as tmp:
            file = Path(tmp).resolve() / r.EXE
            data = bytes(range(256)) * 1025
            file.write_bytes(data)
            def verify():
                r.verify_executable(file, len(data), c.sha(data), 'sample')
            with patch.object(Path, 'read_bytes', side_effect=AssertionError):
                verify()
            file.write_bytes(data[:-1])
            with self.assertRaisesRegex(ValueError, 'size or location'):
                verify()
            file.write_bytes(data[:-1] + b'!')
            with self.assertRaisesRegex(ValueError, 'differs'):
                verify()
            file.write_bytes(data)
            old_digest = r.hashlib.file_digest
            def changed(stream, kind):
                result = old_digest(stream, kind)
                with file.open('ab') as append:
                    append.write(b'!')
                return result
            with patch.object(r.hashlib, 'file_digest', changed), self.assertRaisesRegex(ValueError, 'differs'):
                verify()

    def test_recovery_uses_the_tagged_preset_and_embedded_manifest(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp).resolve()
            original = r.make_project(folder, self.src)
            desc, verse, other = original
            reference = c.parse(self.src['next/tests/legacy-preset.json'])
            prefs = deepcopy(reference)
            del prefs['schemaVersion']
            prefs['config']['generateStorefrontBinding'] = False
            encoded = b''.join(row.split()[-1] for row in original[verse].splitlines() if row.startswith(b'# UEM_DATA '))
            managed = c.parse(base64.b64decode(encoded, validate=True))
            self.assertNotEqual(managed, reference)
            gen = folder / 'utm5-recovery/fixture/00001'
            j = gen / 'journal'
            j.mkdir(parents=True)
            (gen / 'export').mkdir()
            approvals = folder / 'native-approvals'
            approvals.mkdir()
            (approvals / 'simulated.dpapi').write_bytes(b'not a protected ticket')
            (j / 'original.verse').write_bytes(original[verse])
            put(j / 'preferences.json', prefs)
            put(gen / 'export/preferences.json', prefs)
            snap = dict(format='utm5.snapshot.1', preferences=prefs, catalog=managed,
                        originalBase64=base64.b64encode(original[verse]).decode())
            put(j / 'native.snapshot', snap)
            sidecar = gen / 'sidecar'
            sidecar.mkdir()
            (sidecar / 'manifest.json').write_bytes(b'fixture')
            cli = sidecar / 'utm.exe'
            cli.write_bytes(b'cli')
            binary = dict(size=3, sha256=c.sha(b'cli'))
            plan = dict(format='utm.handoff.1', version=r.BUILD, source=str(verse), root=str(j),
                        preferences=str(gen / 'export/preferences.json'),
                        legacy=dict(path=str(folder / r.EXE), size=r.LAUNCHER_BYTES['4.6.1'], sha256=r.LAUNCHERS['4.6.1']),
                        candidate=dict(**binary, path=str(cli)))
            for name in ['original.verse', 'preferences.json', 'native.snapshot']:
                plan[name] = c.sha((j / name).read_bytes())
            put(j / '01-plan.json', plan)
            generation = c.sha((j / '01-plan.json').read_bytes())
            marker = dict(format='utm.handoff.1', generation=generation, launch='legacy')
            put(j / '02-staged.json', dict(**marker, state='staged'))
            put(j / '03-reopened.json', dict(**marker, state='reopened', savedBinding=True))
            route = dict(format='utm.route.2', lane='windows-installed', project=str(desc), source=str(verse),
                         descriptor=c.sha(original[desc]), verse=c.sha(original[verse]), savedBinding=True,
                         snapshot=plan['native.snapshot'], pin=c.sha(b'fixture'), generation=generation)
            put(gen / 'accepted.json', route)
            meta = dict(nativePackage=route['pin'], files={'utm.exe': binary})
            def observe(revoked=False):
                return r.recovery(folder, original, reference, meta, revoked)
            first = observe()
            self.assertTrue(first['retained'])
            with self.assertRaisesRegex(ValueError, 'revocation'):
                observe(True)
            (approvals / 'simulated.dpapi.revoked').write_bytes(b'legacy')
            self.assertEqual(observe(True), first)
            with self.assertRaises(ValueError):
                observe()
            for file in (verse, other, desc, j / 'preferences.json', j / 'original.verse', j / 'native.snapshot',
                         j / '01-plan.json', cli, sidecar / 'manifest.json', approvals / 'simulated.dpapi.revoked'):
                before = file.read_bytes()
                file.write_bytes(before + b' ')
                with self.subTest(file=file.name), self.assertRaises(ValueError):
                    observe(True)
                file.write_bytes(before)
            for name in ('02-staged.json', '03-reopened.json'):
                before = (j / name).read_bytes()
                put(j / name, {**c.parse(before), 'launch': 'native'})
                with self.assertRaisesRegex(ValueError, 'review markers'):
                    observe(True)
                (j / name).write_bytes(before)
            recovered = folder / 'recovered'
            recovered.mkdir()
            for name in ('original.verse', 'preferences.json'):
                (recovered / name).write_bytes((j / name).read_bytes())
            put(j / 'rollback.json', {'launch': 'legacy'})
            with self.assertRaisesRegex(ValueError, 'rollback state'):
                observe(True)
            self.assertEqual(r.recovery(folder, original, reference, meta, True, rolled_back=True), first)
            stop = dict(state='rolled-back', launch='legacy', verified=False)
            replies = [stop, stop, stop, dict(state='recovered', launch='legacy', generation=generation)]
            r.verify_rollback(j, recovered, first, replies)
            for pos in range(4):
                wrong = deepcopy(replies)
                wrong[pos] = {**replies[pos], 'launch': 'native'}
                with self.assertRaisesRegex(ValueError, 'response'):
                    r.verify_rollback(j, recovered, first, wrong)
            with self.assertRaisesRegex(ValueError, 'response'):
                r.verify_rollback(j, recovered, first, replies[:-1] + [{**replies[-1], 'generation': 'wrong'}])
            (recovered / 'preferences.json').write_bytes(b'{}')
            with self.assertRaisesRegex(ValueError, 'preferences.json'):
                r.verify_rollback(j, recovered, first, replies)
            (j / 'rollback.json').unlink()
            for key, wrong in [('pin', 'a' * 64), ('generation', 'new'), ('savedBinding', False), ('source', str(other))]:
                put(gen / 'accepted.json', {**route, key: wrong})
                with self.assertRaises(ValueError):
                    observe(True)
            # An internally consistent but misbound snapshot must still fail.
            snap['catalog']['retiredVerseKeys'] = []
            put(j / 'native.snapshot', snap)
            put(gen / 'accepted.json', {**route, 'snapshot': c.sha((j / 'native.snapshot').read_bytes())})
            with self.assertRaisesRegex(ValueError, 'catalog'):
                observe(True)


if __name__ == '__main__':
    unittest.main()
