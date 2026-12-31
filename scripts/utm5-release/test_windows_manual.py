"""Checks receipt parsing and comparison requirements only. No native or resource probes."""
import json
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import windows_manual as w


def line(case, **fields):
    payload = json.dumps(fields) if fields else ''
    return f'PASS {case} · native UI Automation and SDK · {payload} · revoked endpoint\n'


def samples():
    ready = dict(sumWorkingSet=2000, privateBytes=1000, processes=6, cpuMs=100)
    return [dict(index=i, app=name, profile=phase, visibleMs=500, catalogMs=1100,
                 atCatalog=ready.copy(), settled=ready.copy(), sampledPeakSumWorkingSet=2800,
                 idleSeconds=5, idleCpuMs=8) for i, name, phase in w.schedule()]


class DesktopResources(unittest.TestCase):
    def test_sdk_failure_exposes_only_the_controlled_stage(self):
        failed = SimpleNamespace(returncode=1, stdout=(
            'http://127.0.0.1:2222/mcp/project/private\n'
            'SDK scenario custom · capture recovery list · observed [Private data]\n'
        ).encode())
        with patch.object(w, 'read', return_value=b'{"version":"1.32.1"}'), \
             patch.object(w.subprocess, 'run', return_value=failed):
            with self.assertRaisesRegex(ValueError, 'custom at capture recovery list') as error:
                w.sdk_case(w.Path('App'), w.Path('Profile'), w.Path('SDK'), 'custom')
            self.assertNotIn('Private data', str(error.exception))
            self.assertNotIn('http://', str(error.exception))

    def test_profile_path_and_resource_guards(self):
        from unittest.mock import Mock
        profile = w.Path('relocated test') / 'profile'
        ps = Mock()
        ps.virtual_memory.return_value.available = 8 * 2**30
        ps.disk_usage.return_value.free = 20 * 2**30
        ps.process_iter.return_value = []
        with patch.dict(w.sys.modules, psutil=ps):
            w.room(profile)
            ps.disk_usage.assert_called_once_with(str(profile))
            ps.disk_usage.return_value.free -= 1
            with self.assertRaisesRegex(ValueError, 'disk pressure'):
                w.room(profile)
            ps.disk_usage.return_value.free += 1
            ps.virtual_memory.return_value.available -= 1
            with self.assertRaisesRegex(ValueError, 'memory'):
                w.room(profile)
            ps.virtual_memory.return_value.available += 1
            ps.process_iter.return_value = [SimpleNamespace(info={'name': 'UnrealEditorFortnite.exe'})]
            with self.assertRaisesRegex(ValueError, 'active'):
                w.room(profile)

    def test_webview_exit_cleanup_is_bounded(self):
        # No real files, timers or processes. Simulate a Windows sharing violation.
        profile = object.__new__(w.DesktopProfile)
        for code in (32, 145):
            retry = OSError('brief lock')
            retry.winerror = code
            with patch.object(w.tempfile.TemporaryDirectory, 'cleanup', side_effect=[retry, None]) as clean, \
                 patch.object(w.time, 'sleep') as delay:
                profile.cleanup()
                self.assertEqual(clean.call_count, 2)
                delay.assert_called_once_with(.25)
            with patch.object(w.tempfile.TemporaryDirectory, 'cleanup', side_effect=retry), \
                 patch.object(w.time, 'monotonic', side_effect=[100,112]), patch.object(w.time, 'sleep') as delay:
                with self.assertRaises(OSError):
                    profile.cleanup()
                delay.assert_not_called()
        denied = OSError('unexpected access denial')
        denied.winerror = 5
        with patch.object(w.tempfile.TemporaryDirectory, 'cleanup', side_effect=denied), \
             patch.object(w.time, 'sleep') as delay:
            with self.assertRaises(OSError):
                profile.cleanup()
            delay.assert_not_called()


class Receipts(unittest.TestCase):
    def test_explicit_run_required_before_package_or_system_inspection(self):
        with patch.object(w.c, 'source', side_effect=AssertionError), patch.object(w, 'room', side_effect=AssertionError):
            with self.assertRaisesRegex(ValueError, 'coordinated'):
                w.run(SimpleNamespace(slot_confirmed=False))

    def test_all_sdk_shapes_and_no_raw_agent_endpoint(self):
        old = '13ab01234567-49'
        matrix = dict(recorded=12, replayed=12, duplicateRefused=True, projectWrites=False, realTransactions=False)
        for case in ('standard', 'custom'):
            row = line(case, name='Northern lights', price=650, revision=old, matrix=matrix, private='opaque')
            out = w.sdk_result(case, 'private shortcut\n' + row)
            self.assertTrue(out['revoked'])
            self.assertEqual(out['customTarget'], case == 'custom')
            self.assertNotIn(old, json.dumps(out))
            self.assertNotIn('opaque', json.dumps(out))
            for bad in [row + row, row.replace('revoked endpoint', 'unavailable'), row.replace('650','700'),
                        row.replace('12', '11'), row.replace('false', 'true')]:
                with self.assertRaises(ValueError):
                    w.sdk_result(case, bad)
        self.assertTrue(w.sdk_result('absent', line('absent'))['mutationRefused'])
        with self.assertRaises(ValueError):
            w.sdk_result('absent', line('absent', name='created'))
        first = line('first', name='Shore pass', price=750, revision=old)
        self.assertEqual(w.sdk_result('first', first)['price'], 750)
        migration = line('migration', name='Premium Power Pass', identities=10, retired=6, price=300, revision=old)
        self.assertEqual(w.sdk_result('migration', migration)['identities'], 10)
        with self.assertRaises(ValueError):
            w.sdk_result('migration', migration.replace('"retired": 6', '"retired": 5'))

    def test_only_complete_paired_samples(self):
        full = samples()
        self.assertEqual(len(full), 12)
        self.assertEqual([row['app'] for row in full[::4]], ['legacy', 'native', 'legacy'])
        w.complete(full)
        for rows in [full[:11], full + [full[0]], full[::-1], full[:11] + [full[0]]]:
            with self.assertRaises(ValueError):
                w.complete(rows)
        for key, value in [('visibleMs', 0), ('catalogMs', 499), ('idleSeconds', 4.99),
                           ('idleCpuMs', float('nan')), ('sampledPeakSumWorkingSet', 1000)]:
            bad = samples()
            bad[-1][key] = value
            with self.assertRaises(ValueError):
                w.complete(bad)
        for key, value in [('processes', 0), ('privateBytes', 0), ('cpuMs', 2), ('sumWorkingSet', 0)]:
            bad = samples()
            bad[-1]['settled'][key] = value
            with self.assertRaises(ValueError):
                w.complete(bad)


if __name__ == '__main__':
    unittest.main()
