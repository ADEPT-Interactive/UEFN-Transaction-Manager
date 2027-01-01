"""Inert synthetic package fixtures. Never starts a build, installer or desktop app."""
from copy import deepcopy
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import candidate as c

sys.path.insert(0, str(c.NEXT))
from distribution import finalize
from notice_index import index
from package_native import pack_archive, payload_receipt
from third_party import audited_inputs, license_index, REPOS


SAMPLE_MPL = {key:('inert attribution '+key).encode() for key in c.MPL}


def fixture_credits():
    return patch.object(c,'MPL',{key:c.sha(value) for key,value in SAMPLE_MPL.items()})


def sample(src, target, mpl=SAMPLE_MPL):
    windows = 'windows' in target
    loader = c.LOADERS[target]
    names = ('utm.exe', 'utm-desktop.exe') if windows else ('utm', 'utm-desktop')
    files = {name: (b'MZ' if windows else b'\x7fELF') + b'not a program' + name.encode() for name in names}
    if loader == 'webview2-dynamic':
        files['WebView2Loader.dll'] = b'MZinert loader fixture'
    bins = {k: dict(bytes=len(v), sha256=c.sha(v)) for k, v in files.items()}
    reports, dependencies = audited_inputs(target, refresh_tree=False)
    files.update(reports)
    def test_terms(name, row, _files):
        if name==c.MPL_NAME:
            return {'LICENSE.txt':mpl['LICENSE.txt']}
        if name in REPOS:
            return {REPOS[name]: src['next/notices/' + REPOS[name]]}
        return {'LICENSE': b'UNICODE LICENSE V3\nfixture' if 'Unicode-3.0' in row['license'] else b'fixture'}
    with patch('third_party.attribution', test_terms):
        credits = license_index(files, dependencies)
    files.update({k: src['next/' + k] for k in ('DEPENDENCIES.md', 'MIGRATION.md', 'OFFLINE-UPDATES.md',
                                               'AGENTS-HTTP.md', 'CONTRACT.md', 'QA.md')})
    files['licenses/rust/Apache-2.0.txt'] = b'dummy'
    if windows:
        for key, value in src.items():
            if key.startswith('next/notices/WebView2-'):
                files['licenses/' + key.split('/')[-1]] = value
    else:
        for suffix,body in mpl.items():
            if suffix!='LICENSE.txt':
                files['licenses/option-ext-0.2.0/' + suffix + '.txt'] = body
    orig = b'<body>' + (b'<pre>' + b'ab' * 700 + b'</pre>') * 3 + b'</body>'
    small = index(orig)
    files.update({'LICENSE': src['LICENSE'], 'README.md': src['next/PORTABLE.md'],
                  'licenses/COPYRIGHT-library.html': small, 'licenses/crates.txt': credits,
                  'licenses/rust/MIT.txt': b'dummy'})
    manifest = finalize(files, c.PIN['version'], 'windows' if windows else 'linux', loader)
    doc = payload_receipt(target, c.PIN['inputSha256'], 'fixture', files, manifest, bins)
    return doc, files


class Candidate(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.src = c.source(c.TARGET / c.PIN['archive'])
        cls.doc, cls.files = sample(cls.src, 'x86_64-pc-windows-msvc')

    def test_derived_inputs_and_locks(self):
        self.assertEqual(c.input_digest(self.src), c.PIN['inputSha256'])
        altered = {**self.src, 'next/studio/src/acceptance.js': b'changed'}
        self.assertNotEqual(c.input_digest(altered), c.PIN['inputSha256'])
        with self.assertRaisesRegex(ValueError, 'input set'):
            c.input_digest({**self.src, 'next/src/untracked.rs': b''})

    def test_archive_documents_really_exist_at_the_claimed_git_commit(self):
        records = {k:self.src[k] for k in ('next/bridge/assemble.py','next/studio/distribution/user-install.py',
                                          'next/Cargo.lock','next/tests/legacy-preset.fixture')}
        c.git_members(records,c.PIN['commit'])
        records['next/bridge/assemble.py'] += b'# stray build change'
        with self.assertRaisesRegex(ValueError,'reviewed Git revision|Reviewed Git revision'):
            c.git_members(records,c.PIN['commit'])
        with self.assertRaisesRegex(ValueError,'full Git revision'):
            c.git_members(records,'main')

    def test_clean_extraction_reconstructs_only_the_approved_source_descriptor(self):
        pin = c.PIN
        args = (c.TARGET / pin['archive'], pin['commit'], pin['sha256'], pin['manifestSha256'])
        meta, files = c.describe(*args)
        self.assertEqual(meta, c.DESCRIPTOR.read_bytes())
        self.assertEqual(files, self.src)
        digest = c.sha(meta)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            descriptor = root / 'candidate.json'
            get = c.read
            def disk(path, *opts):
                key = path.relative_to(root).as_posix() if path.is_relative_to(root) else None
                return files[key] if key in files else get(path, *opts)
            with patch.object(c, 'DESCRIPTOR', descriptor), patch.object(c, 'ROOT', root), patch.object(c, 'read', disk):
                for i, value in [(1, 'f' * 40), (2, 'a' * 64), (3, 'b' * 64), (4, 'c' * 64)]:
                    bad = [*args, digest]
                    bad[i] = value
                    with self.assertRaises(ValueError):
                        c.initialize(*bad)
                    self.assertFalse(descriptor.exists())
                key = 'next/studio/src/acceptance.js'
                files[key] += b' '
                with self.assertRaisesRegex(ValueError, 'Different extracted'):
                    c.initialize(*args, digest)
                self.assertFalse(descriptor.exists())
                files[key] = self.src[key]
                self.assertEqual(c.initialize(*args, digest), pin)
                self.assertEqual(c.initialize(*args, digest), pin)
                self.assertEqual(descriptor.read_bytes(), meta)
                descriptor.write_bytes(b'previous approved data')
                with self.assertRaisesRegex(ValueError, 'prior pin'):
                    c.initialize(*args, digest)
                self.assertEqual(descriptor.read_bytes(), b'previous approved data')

    def test_detached_source_rejection(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'source.zip'
            path.write_bytes(b'other source')
            with self.assertRaisesRegex(ValueError, 'Source ZIP'):
                c.source(path)

    def test_private_pair_readback(self):
        self.enterContext(fixture_credits())
        with tempfile.TemporaryDirectory() as folder:
            for platform in ('x86_64-pc-windows-msvc', 'x86_64-unknown-linux-gnu'):
                doc, files = sample(self.src, platform)
                is_zip = 'windows' in platform
                raw = pack_archive(files, is_zip)
                digest = c.sha(raw)
                name = 'utm5-private-' + platform + '-' + digest[:16] + ('.zip' if is_zip else '.tar.xz')
                doc.update(archiveBytes=len(raw), name=name, sha256=digest)
                (Path(folder) / name).write_bytes(raw)
                p = Path(folder) / 'native-package.json'
                p.write_text(json.dumps(doc), encoding='utf8')
                self.assertEqual(c.pair(p, self.src, digest), (doc, files))
                with self.assertRaisesRegex(ValueError, 'independently'):
                    c.pair(p, self.src, 'a' * 64)
                (Path(folder) / name).write_bytes(b'broken')
                with self.assertRaisesRegex(ValueError, 'archive mismatch'):
                    c.pair(p, self.src, digest)

    def test_dynamic_windows_loader_is_explicit_and_bound(self):
        doc, files = sample(self.src, 'x86_64-pc-windows-gnu')
        self.assertEqual(set(doc['binaries']), {'utm.exe', 'utm-desktop.exe', 'WebView2Loader.dll'})
        with self.assertRaisesRegex(ValueError, 'Wrong WebView2 loader'):
            c.verify_pair(files, doc, self.src)
        with patch.object(c, 'LOADER_PIN', c.sha(files['WebView2Loader.dll'])):
            c.verify_pair(files, doc, self.src)

    def test_reject_mixed_receipts_and_embedded_runtime(self):
        for field, value in [('inputSha256', '0' * 64), ('hostRuntimeIncluded', True), ('release', True),
                             ('files', 1), ('manifestSha256', '0' * 64), ('executableBytes', 0), ('rustNotices', {})]:
            with self.subTest(field=field), self.assertRaises(ValueError):
                c.verify_pair(self.files, {**self.doc, field: value}, self.src)
        corrupt = deepcopy(self.files)
        corrupt['LICENSE'] += b'\n'
        with self.assertRaisesRegex(ValueError, 'accounting'):
            c.verify_pair(corrupt, self.doc, self.src)
        # Even a self-consistently reindexed payload must not substitute a license or a lock.
        for filename in ('LICENSE', 'audit/core.lock', 'audit/desktop.lock', 'audit/studio.json', 'licenses/node.exe',
                         'extra.txt', 'config/settings.json'):
            wrong = {k: v for k, v in self.files.items() if k not in ('UTM-RELEASE.json', 'SHA256SUMS')}
            if filename == 'audit/studio.json':
                del wrong[filename]
            else:
                wrong[filename] = b'MZ' if filename.endswith('exe') else b'wrong'
            fp = finalize(wrong, c.PIN['version'], 'windows', 'webview2-static')
            changed = dict(self.doc, files=len(wrong), unpackedBytes=sum(map(len, wrong.values())), manifestSha256=fp)
            with self.assertRaisesRegex(ValueError, 'document|dependencies|program|Unreviewed package member'):
                c.verify_pair(wrong, changed, self.src)

    def test_linux_corresponding_source(self):
        target='x86_64-unknown-linux-gnu'
        doc,files=sample(self.src,target)
        with self.assertRaisesRegex(ValueError,'MPL license'):
            c.verify_pair(files,doc,self.src)
        with fixture_credits():
            c.verify_pair(files,doc,self.src)
            for key,body in SAMPLE_MPL.items():
                changed = dict(files)
                if key=='LICENSE.txt':
                    changed['licenses/crates.txt']=changed['licenses/crates.txt'].replace(body,b'changed')
                else:
                    changed['licenses/'+c.MPL_NAME+'/'+key+'.txt']=body+b'changed'
                with self.subTest(key=key),self.assertRaisesRegex(ValueError,'MPL'):
                    c.attribution_index(changed,self.src)

    def test_crate_index_checks_credits_against_the_two_graphs(self):
        self.enterContext(fixture_credits())
        for target, key in [('x86_64-pc-windows-msvc', 'webview2-rs-LICENSE.txt'),
                            ('x86_64-unknown-linux-gnu', 'dlopen2-LICENSE.txt')]:
            doc, files = sample(self.src, target)
            c.attribution_index(files, self.src)
            raw = files['licenses/crates.txt']
            line = next(x for x in raw.splitlines() if b'/LICENSE (' in x)
            original = self.src['next/notices/' + key]
            delim = b'\n' + b'=' * 72 + b'\n'
            self.assertIn(original, raw)
            variants = {
                'no index': b'anything',
                'missing crate': raw.replace(line + b'\n', b'', 1),
                'duplicate': raw.replace(line, line + b'\n' + line, 1),
                'license': raw.replace(line, line[:-1] + b' OR bogus)', 1),
                'unlisted': raw.replace(line, b'other-' + line, 1),
                'missing terms': raw.replace(b'UNICODE LICENSE V3', b'other terms'),
                'changed original': raw.replace(original, original + b' ', 1),
                'empty group': raw.replace(b'\n\nfixture\n', b'\n\n\n', 1),
                'double group': raw + delim + raw.split(delim)[-1]
            }
            for case, data in variants.items():
                with self.subTest(target=target, case=case):
                    self.assertNotEqual(raw, data)
                    changed = {k: v for k, v in files.items() if k not in ('UTM-RELEASE.json', 'SHA256SUMS')}
                    changed['licenses/crates.txt'] = data
                    pin = finalize(changed, c.PIN['version'], 'windows' if 'windows' in target else 'linux',
                                   c.LOADERS[target])
                    full = payload_receipt(target, doc['inputSha256'], doc['compiler'], changed, pin, doc['binaries'])
                    with self.assertRaisesRegex(ValueError, 'attribution|notice index|license'):
                        c.verify_pair(changed, full, self.src)

    def test_noncanonical_members_and_keys(self):
        # Pretty JSON can be semantically equal and still fail native offline staging.
        wrong = dict(self.files)
        wrong['UTM-RELEASE.json'] = json.dumps(c.parse(wrong['UTM-RELEASE.json']),indent=2).encode()
        del wrong['SHA256SUMS']
        wrong['SHA256SUMS'] = c.checksums(wrong)
        doc = dict(self.doc,manifestSha256=c.sha(wrong['UTM-RELEASE.json']),unpackedBytes=sum(map(len,wrong.values())))
        with self.assertRaisesRegex(ValueError,'manifest identity'):
            c.verify_pair(wrong,doc,self.src)
        for path in ('../a', '/windows', 'a\\b', 'C:/windows', 'AA', 'bad. ', 'bad./name'):
            data = io.BytesIO()
            with zipfile.ZipFile(data, 'w') as z:
                z.writestr('aa', b'first')
                z.writestr('a/b' if path == 'a\\b' else path, b'second')
            # Windows normalizes the name when writing a ZIP. Build the actual
            # noncanonical member in both its local and central directory entry.
            raw = data.getvalue()
            if path == 'a\\b':
                raw = raw.replace(b'a/b', b'a\\b')
            with self.subTest(path=path), self.assertRaisesRegex(ValueError, 'member name'):
                c.entries(raw, True)
        with self.assertRaisesRegex(ValueError, 'Repeated'):
            c.parse('{"version":1,"version":1}')


if __name__ == '__main__':
    unittest.main()
