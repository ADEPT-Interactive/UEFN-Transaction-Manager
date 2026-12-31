"""Exercise an ephemeral loopback server with inert bytes. No installer or registry access."""
import base64
import copy
from hashlib import sha512
from http.client import HTTPConnection
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import candidate as c
import private_delivery as d
import legacy_channel as channel


def fixture():
    blob = b'Test bytes. This is not an executable.\n' * 17
    filename = d.CHANNELS['installed'][1]
    hash512 = base64.b64encode(sha512(blob).digest()).decode()
    head = (f"version: {d.BUILD}\nfiles:\n  - url: {filename}\n    sha512: {hash512}\n"
            f"    size: {len(blob)}\npath: {filename}\nsha512: {hash512}\n"
            "releaseDate: '2026-12-31T09:00:00.000Z'\n").encode()
    meta = dict(name=filename, sha256=c.sha(blob), sha512=hash512, bytes=len(blob), distributionVersion=d.BUILD,
                hostBase=d.TAG, lane='windows-installed', publicUpdateEnabled=False, testOnly=True, appId=d.APP_ID,
                pairSha256='c' * 64)
    return d.Update(head, blob, meta, meta['pairSha256'], c.PIN['sha256'])


def get(server, path, *, verb='GET', **headers):
    client = HTTPConnection('127.0.0.1', server.server_port, timeout=3)
    try:
        client.request(verb, path, headers=headers)
        r = client.getresponse()
        return r.status, r.read(), r.getheader('Cache-Control')
    finally:
        client.close()


class Delivery(unittest.TestCase):
    def test_same_open_bytes_for_both_digests_and_the_guest(self):
        original = fixture()
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp).resolve()
            paths = {}
            native = b'inert native pair'
            pair = dict(release=False, target='x86_64-pc-windows-gnu', archiveBytes=len(native),
                        sha256=c.sha(native), manifestSha256='b'*64,
                        name='utm5-private-x86_64-pc-windows-gnu-'+c.sha(native)[:16]+'.zip')
            (root / pair['name']).write_bytes(native)
            (root / 'native-package.json').write_bytes(channel.canonical(pair))
            source = b'inert source'
            doc = dict(sha256=c.sha(source), bytes=len(source), revision='1'*40, upstream=False,
                       source='utm-source-'+c.sha(source)[:16]+'.zip', kind='private-source-fixture')
            (root / doc['source']).write_bytes(source)
            for lane,(index,filename) in d.CHANNELS.items():
                folder = root / lane
                folder.mkdir()
                paths[lane] = folder / 'assembly.json'
                payload = original.payload if lane=='installed' else b'inert portable'
                meta = dict(original.identity, lane='windows-'+lane, sha256=c.sha(payload), bytes=len(payload),
                            pairManifest=pair['manifestSha256'],pairSha256=pair['sha256'], privateSource=doc,
                            sourceRevision=doc['revision'], name=filename, privateUpdateUrl=channel.OFFLINE,
                            installerExecuted=False, registrationTested=False, bridgeModules={}, files={},
                            version=d.BUILD, arch='x86_64', loader='dynamic')
                paths[lane].write_bytes(channel.canonical(meta))
                (folder / filename).write_bytes(payload)
                manifest = original.manifest if lane=='installed' else channel.canonical(dict(
                    version=d.BUILD,sourceRevision=doc['revision'],filename=filename,path=filename,
                    sha256=c.sha(payload),size=len(payload)))
                (folder / index).write_bytes(manifest)
            index, name = (root / 'installed' / p for p in d.CHANNELS['installed'])
            opens = []
            ordinary = Path.open
            def counted(path,*args,**kwargs):
                if path in (name,index):
                    opens.append(path)
                return ordinary(path,*args,**kwargs)
            with patch.object(Path, 'open', counted):
                receipt, snapshot = channel.guest_snapshot(root,paths)
            self.assertCountEqual(opens,[index,name])
            self.assertEqual(receipt, channel.review(root,paths)[1])
            self.assertEqual(receipt['channels']['installed'][name.name],channel.record(name))
            index.write_bytes(b'changed')
            name.write_bytes(b'damaged')
            self.assertEqual(snapshot[:2], (original.manifest,original.payload))
            with self.assertRaisesRegex(ValueError,'installed manifest'):
                channel.guest_snapshot(root,paths)
            index.write_bytes(original.manifest)
            with self.assertRaisesRegex(ValueError,'SHA-512'):
                channel.guest_snapshot(root,paths)

    def test_streamed_payload_and_file_changes(self):
        with tempfile.TemporaryDirectory() as temp:
            name = Path(temp) / 'non-executable.dat'
            content = b'a'*262144 + b'after chunk boundary'
            name.write_bytes(content)
            checksum = base64.b64encode(sha512(content).digest()).decode()
            self.assertEqual(channel.payload(name, installed_sha512=checksum),
                             (dict(bytes=len(content), sha256=c.sha(content)), None))
            with self.assertRaisesRegex(ValueError,'SHA-512'):
                channel.payload(name, installed_sha512='wrong')
            # Model replacement after the read closes, before the last identity check.
            old = channel.plain
            def changing(path):
                if changing.first:
                    changing.first = False
                else:
                    new = name.with_suffix('.new')
                    new.write_bytes(b'x' * len(content))
                    new.replace(name)
                return old(path)
            changing.first = True
            with patch.object(channel,'plain',changing), self.assertRaisesRegex(ValueError,'changed during'):
                channel.payload(name, installed_sha512=checksum, retain=True)

    def test_full_read_and_blockmap_absence_for_all_baselines(self):
        update = fixture()
        filename = update.identity['name']
        for baseline in ('4.3.2', '4.6.0', '4.6.1'):
            with self.subTest(version=baseline), d.loopback(update, baseline) as server:
                self.assertEqual(server.server_address[0], '127.0.0.1')
                path = server.prefix
                self.assertEqual(get(server, path + 'latest.yml?noCache=1kvn13')[:2], (200, update.manifest))
                self.assertEqual(get(server, path + filename, verb='HEAD')[:2], (200, b''))
                for v in (baseline, d.BUILD):
                    self.assertEqual(get(server, path + filename.replace(d.BUILD, v) + '.blockmap')[0], 404)
                with self.assertRaises(ValueError):
                    server.proof()
                self.assertEqual(get(server, path + filename), (200, update.payload, 'no-store, max-age=0'))
                proof = server.proof()
                self.assertFalse(proof['registeredInstallationProven'])
                self.assertEqual(proof['counts'], {'payload': 1, 'manifest': 1, 'head': 1, 'map-missing': 2})
                self.assertNotIn(path, json.dumps(proof))

    def test_channel_scope_and_unexpected_requests(self):
        update = fixture()
        with d.loopback(update, '4.6.1') as srv:
            m = srv.prefix + 'latest.yml'
            p = srv.prefix + update.identity['name']
            for path, extra in [('/latest.yml', {}), (m, {'Host': 'example.invalid'}),
                                (m, {'Origin': 'https://example.invalid'}), (m, {'Cookie': 'synthetic'}),
                                (m + '?url=other', {}), (srv.prefix + 'portable-latest.json', {}),
                                (srv.prefix + 'assembly.json', {}), (srv.prefix + '../source', {}),
                                ('/' + m, {}), (p, {'Range': 'bytes=1-9'})]:
                code, body, _ = get(srv, path, **extra)
                self.assertIn(code, [400, 403, 404, 416])
                self.assertEqual(body, b'')
            get(srv, m)
            get(srv, p)
            with self.assertRaisesRegex(ValueError, 'Incomplete'):
                srv.proof()

    def test_reject_invalid_before_listening(self):
        original = fixture()
        for field, bad in [('testOnly', False), ('publicUpdateEnabled', True), ('appId', 'other'),
                           ('sha512', 'a' * 88), ('sha256', 'a' * 64), ('lane', 'windows-portable'),
                           ('bytes', 1), ('hostBase', 'a' * 40)]:
            item = copy.deepcopy(original)
            item.identity[field] = bad
            with self.subTest(field=field), self.assertRaises(ValueError), d.loopback(item, '4.6.1'):
                self.fail('Listened before verification')
        for edit in [dict(manifest=original.manifest + b'blockMapSize: 15\n'),
                     dict(payload=original.payload[:-1]), dict(source_sha256='0' * 64)]:
            with self.assertRaises(ValueError):
                d.Update(**{**original.__dict__, **edit}).check()

    def test_cross_bind_packaging(self):
        pin = c.PIN
        src = c.source(c.TARGET / pin['archive'])
        payload = {'utm.exe': b'cli', 'utm-desktop.exe': b'gui', 'WebView2Loader.dll': b'loader'}
        doc = dict(binaries={k: dict(bytes=len(v), sha256=c.sha(v)) for k, v in payload.items()},
                   sha256='a' * 64, target='x86_64-pc-windows-gnu', manifestSha256='b' * 64)
        pkg = dict(payload, LICENSE=b'dummy', **{'audit/core.lock': b'dummy'})
        native = dict(format='utm.native.2', lane='windows-installed', version=pin['version'], loader='dynamic',
                      arch='x86_64', files={k: dict(size=len(v), sha256=c.sha(v)) for k, v in payload.items()})
        metadata = dict(native, privateSource=dict(sha256=pin['sha256'], source=pin['archive'], bytes=pin['bytes'],
                        entries=pin['entries'], manifestSha256=pin['manifestSha256'], kind='private-source-fixture',
                        upstream=False,revision='a'*40), sourceRevision='a'*40,
                        pairManifest=doc['manifestSha256'], pairSha256=doc['sha256'],
                        nativePackage=c.sha(json.dumps(native, separators=(',', ':'), sort_keys=True).encode()),
                        bridgeModules={m: c.sha(src['next/bridge/' + m + '.cjs']) for m in d.MODULES},
                        attribution={k: c.sha(v) for k, v in pkg.items() if k not in payload})
        d.bind(metadata, 'installed', src, doc, pkg)
        from provenance import reviewed_identity, verify_identity
        descriptor=c.sha(c.read(c.DESCRIPTOR))
        with self.assertRaisesRegex(ValueError,'historical fixture'):
            d.bind(metadata,'installed',src,doc,pkg,descriptor)
        reviewed=reviewed_identity(metadata['privateSource'],descriptor)
        self.assertEqual(verify_identity(reviewed,descriptor),'a'*40)
        self.assertEqual(reviewed['revision'],pin['commit'])
        exact=dict(metadata,privateSource=reviewed,sourceRevision=pin['commit'])
        d.bind(exact,'installed',src,doc,pkg,descriptor)
        for edited in (dict(revision='a'*40),dict(sha256='0'*64),dict(fixtureRevision=pin['commit']),
                       dict(descriptorSha256='1'*64),dict(upstream=True),dict(kind='private-source-fixture')):
            with self.subTest(change=edited), self.assertRaises(ValueError):
                wrong=dict(exact,privateSource={**reviewed,**edited})
                d.bind(wrong,'installed',src,doc,pkg,descriptor)
        with self.assertRaisesRegex(ValueError,'descriptor'):
            reviewed_identity(metadata['privateSource'],'f'*64)
        for attr in ('files', 'privateSource', 'bridgeModules', 'attribution', 'nativePackage', 'pairManifest'):
            bad = copy.deepcopy(metadata)
            bad[attr] = {'sha256': 'wrong'} if attr == 'privateSource' else {}
            with self.subTest(attr=attr), self.assertRaises(ValueError):
                d.bind(bad, 'installed', src, doc, pkg)


if __name__ == '__main__':
    unittest.main()
