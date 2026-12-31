"""Read back the actual packaging code's Linux tar layout with dummy files only."""
from copy import deepcopy
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

import candidate as c
import delivery as d
from test_candidate import fixture_credits, sample, pack_archive


def create(folder, src, platform):
    info, files = sample(src, platform)
    windows = 'windows' in platform
    raw = pack_archive(files, windows)
    pin = c.sha(raw)
    info.update(compiler='fixture', sha256=pin, archiveBytes=len(raw),
                name='utm5-private-' + platform + '-' + pin[:16] + ('.zip' if windows else '.tar.xz'))
    (folder / info['name']).write_bytes(raw)
    (folder / 'native-package.json').write_text(json.dumps(info))
    if windows:
        outer = b'MZsynthetic, not executable'
        op = c.sha(outer)
        doc = dict(sha256=op, name='utm5-private-setup-' + op[:16] + '.exe', format='utm.win-private.1',
                   native=info, registration=False, release=False, requiresIsolatedProfile=True, bytes=len(outer),
                   compilerSha256=d.MAKENSIS, scriptSha256=c.sha(src['next/studio/windows/native.nsi']))
    else:
        spec = importlib.util.spec_from_file_location('pin_tar', c.NEXT / 'studio/distribution/package.py')
        pkg = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(pkg)
        expected = d.wrapper(files, src)
        name, outer = pkg.build(expected)
        op = c.sha(outer)
        doc = dict(sha256=op, name=name + '.tar.xz', native=pin, archiveBytes=len(outer),
                   files=len(expected), manifestSha256=info['manifestSha256'], unpackedBytes=sum(map(len,expected.values())))
    (folder / ('windows-native-setup.json' if windows else 'linux-desktop-package.json')).write_text(json.dumps(doc))
    (folder / doc['name']).write_bytes(outer)
    receipt = {k:info[k] for k in ('target','compiler','inputSha256','manifestSha256','binaries')}
    receipt.update(format='utm.rebuild.1', identical=dict(native=dict(sha256=pin, bytes=len(raw)),
                                                        delivery=dict(sha256=op, bytes=len(outer))))
    proof = folder / 'rebuild.json'
    proof.write_bytes(json.dumps(receipt).encode('utf-8-sig'))
    return (folder, pin, op, proof, c.sha(proof.read_bytes()), src), (info, files, doc, outer, receipt)


class DeliveryReadback(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.src = c.source(c.TARGET / c.PIN['archive'])

    def test_windows_file_only(self):
        with tempfile.TemporaryDirectory() as tmp:
            args, (info, _, doc, raw, receipt) = create(Path(tmp), self.src, 'x86_64-pc-windows-msvc')
            result = d.verify(*args)
            self.assertFalse(result['outerMembersCompared'] or result['installation'] or result['publication'])
            for k, value in [('registration', True), ('native', {}), ('scriptSha256', 'c' * 64),
                             ('compilerSha256', 'a' * 64), ('requiresIsolatedProfile', False)]:
                with self.assertRaises(ValueError):
                    d.windows(raw, {**doc, k: value}, info, self.src)
            with self.assertRaises(ValueError):
                d.rebuild({**receipt, 'binaries': {}}, info, doc)

    def test_linux_both_archive_levels(self):
        with tempfile.TemporaryDirectory() as tmp:
            args, (info, files, doc, raw, receipt) = create(Path(tmp), self.src, 'x86_64-unknown-linux-gnu')
            # The dummy crate must never pass production attribution checks.
            with self.assertRaisesRegex(ValueError, 'Changed MPL license'):
                d.verify(*args)
            self.enterContext(fixture_credits())
            result = d.verify(*args)
            self.assertTrue(result['outerMembersCompared'])
            self.assertFalse(result['execution'] or result['publication'])
            for key in ('native', 'delivery'):
                wrong = deepcopy(receipt)
                wrong['identical'][key]['bytes'] += 1
                with self.assertRaisesRegex(ValueError, 'Rebuild did not'):
                    d.rebuild(wrong, info, doc)
            for key in ('utm-studio', 'user-install.py', 'README.md'):
                source = {**self.src, 'next/studio/distribution/' + key: b'other'}
                with self.assertRaisesRegex(ValueError, 'wrapper receipt'):
                    d.linux(raw, doc, info, files, source)
            with self.assertRaises(ValueError):
                d.verify(*args[:4], '0' * 64, self.src)
            (Path(tmp) / doc['name']).write_bytes(raw[:-1])
            with self.assertRaisesRegex(ValueError, 'Delivery digest'):
                d.verify(*args)


if __name__ == '__main__':
    unittest.main()
