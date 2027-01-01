"""Serve a single reviewed NSIS update inside an authorized offline QA guest.

No installer, browser or process is started by this module. No filesystem paths
or arbitrary HTTP requests are written to receipts. A verified 4.x updater can
only fetch its immutable manifest and entire matching setup program.
"""
import base64
from collections import Counter
from contextlib import contextmanager
from dataclasses import dataclass
from hashlib import sha512
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import re
import secrets
import sys
import threading

from candidate import NEXT, PIN, TARGET, approved_descriptor, pair, parse, read, require, sha, source

sys.path.insert(0, str(NEXT / 'bridge'))
from assemble import BUILD, MODULES, TAG
from legacy_channel import APP_ID, CHANNELS, guest_snapshot, verify_manifest
from provenance import verify_identity


@dataclass(frozen=True)
class Update:
    manifest: bytes
    payload: bytes
    identity: dict
    pair_sha256: str
    source_sha256: str

    def check(self):
        meta = self.identity
        require(self.source_sha256 == PIN['sha256'] and meta['pairSha256'] == self.pair_sha256
                and meta['distributionVersion'] == BUILD == PIN['version']
                and meta['hostBase'] == TAG == PIN['stableBase'] and meta['appId'] == APP_ID
                and meta['testOnly'] is True and meta['publicUpdateEnabled'] is False
                and meta['lane'] == 'windows-installed', 'Not a private installed candidate')
        require(len(self.payload) == meta['bytes'] and sha(self.payload) == meta['sha256'] and
                base64.b64encode(sha512(self.payload).digest()).decode() == meta['sha512'], 'Setup digest')
        verify_manifest('installed', self.manifest, meta)


def bind(meta, lane, src, doc, files, descriptor=None):
    evidence = meta['privateSource']
    require(evidence['sha256'] == PIN['sha256'] and evidence['source'] == PIN['archive']
            and evidence['bytes'] == PIN['bytes'] and evidence['entries'] == PIN['entries']
            and evidence['manifestSha256'] == PIN['manifestSha256']
            and evidence['upstream'] is False and evidence['revision']==meta['sourceRevision'],
            'Wrong bridge source')
    verify_identity(evidence, descriptor)
    require(meta['lane'] == 'windows-' + lane and meta['version'] == PIN['version']
            and meta['arch'] == 'x86_64' and meta['loader'] == 'dynamic'
            and doc['target'] == 'x86_64-pc-windows-gnu'
            and meta['pairManifest'] == doc['manifestSha256'] and meta['pairSha256'] == doc['sha256'],
            'Different platform or native pair')
    require(meta['files'] == {k: dict(size=v['bytes'], sha256=v['sha256']) for k, v in doc['binaries'].items()},
            'Different embedded files')
    expected = {k: meta[k] for k in ('lane', 'version', 'arch', 'loader', 'files')}
    expected['format'] = 'utm.native.2'
    import json
    require(sha(json.dumps(expected, separators=(',', ':'), sort_keys=True).encode()) == meta['nativePackage'],
            'Embedded manifest mismatch')
    require(meta['bridgeModules'] == {m: sha(src['next/bridge/' + m + '.cjs']) for m in MODULES},
            'Different bridge modules')
    require(meta['attribution'] == {k: sha(v) for k, v in files.items()
            if k in ('LICENSE', 'DEPENDENCIES.md') or k.startswith(('licenses/', 'audit/'))},
            'Different bridge notices')


def approved_update(installed, portable, digests, descriptor, extracted=False):
    """Only run when the disk slot is granted. Uses existing files without a staging copy."""
    approved_descriptor(descriptor)
    src = source(TARGET / PIN['archive'], checkout=not extracted, extracted=extracted)
    pair_doc, files = pair(TARGET / 'native-package.json', src, digests['native'])
    paths = {'installed': installed, 'portable': portable}
    for lane, path in paths.items():
        metadata = parse(read(path))
        require(metadata['sha256'] == digests[lane] and re.fullmatch(r'[a-f0-9]{64}', digests[lane]),
                'Independent ' + lane + ' digest required')
        bind(metadata, lane, src, pair_doc, files, descriptor)
    receipt, snapshot = guest_snapshot(TARGET, paths)
    require(receipt['sourceSha256'] == PIN['sha256'] and receipt['pairSha256'] == digests['native']
            and receipt['blockmaps'] is False and receipt['publishable'] is False, 'Different handoff')
    update = Update(*snapshot, pair_doc['sha256'], receipt['sourceSha256'])
    update.check()
    for lane, (_, name) in CHANNELS.items():
        require(receipt['channels'][lane][name]['sha256'] == digests[lane], 'Package changed during checks')
    require(update.identity['sha256'] == digests['installed'] and
            update.identity['sourceRevision'] == receipt['sourceRevision'], 'Installed source changed')
    bind(update.identity, 'installed', src, pair_doc, files, descriptor)
    return update


class LocalServer(ThreadingHTTPServer):
    # Do not opt into SO_REUSEADDR on Windows for a private updater test.
    allow_reuse_address = False
    daemon_threads = False
    request_queue_size = 6

    def handle_error(self, request, client_address):
        self.note('failure')

    def note(self, event):
        with self.lock:
            self.events[event] += 1
            self.lock.notify_all()

    def proof(self, cached=False):
        with self.lock:
            if not cached:
                self.lock.wait_for(lambda: self.events['payload'] >= 1, timeout=0.3)
            events = dict(self.events)
        complete = events.get('payload', 0) == 0 if cached else events.get('payload', 0) >= 1
        require(events.get('manifest', 0) >= 1 and complete
                and not any(events.get(k) for k in ('failure', 'denied', 'partial')), 'Incomplete private download')
        return dict(installerSha256=sha(self.update.payload), manifestSha256=sha(self.update.manifest),
                    bytes=len(self.update.payload), counts=events, transport='verified-cache' if cached else 'loopback-full',
                    blockmapsServed=0, registeredInstallationProven=False)


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def setup(self):
        super().setup()
        self.connection.settimeout(15)

    def reply(self, code, data=b'', *, event='denied'):
        self.send_response(code)
        self.send_header('Content-Type', 'application/octet-stream' if event == 'payload' else 'text/plain')
        self.send_header('Cache-Control', 'no-store, max-age=0')
        self.send_header('Content-Length', str(len(data)))
        self.send_header('Connection', 'close')
        self.end_headers()
        if self.command == 'GET' and data:
            self.wfile.write(data)
        self.server.note('head' if self.command == 'HEAD' and code == 200 else event)
        self.close_connection = True

    def do_GET(self):
        srv = self.server
        if (self.client_address[0] != '127.0.0.1' or self.headers.get_all('Host') != [srv.address]
                or 'Origin' in self.headers or 'Authorization' in self.headers or 'Cookie' in self.headers
                or 'Transfer-Encoding' in self.headers or self.headers.get('Content-Length', '0') != '0'
                or not self.path.startswith(srv.prefix) or self.requestline.split()[1] != self.path):
            return self.reply(403)
        resource, _, query = self.path[len(srv.prefix):].partition('?')
        if query and not re.fullmatch(r'noCache=[A-Za-z0-9_.-]{1,80}', query):
            return self.reply(400)
        if resource in srv.maps:
            return self.reply(404, event='map-missing')
        if 'Range' in self.headers:
            return self.reply(416, event='partial')
        manifest, archive = CHANNELS['installed']
        if resource == manifest:
            return self.reply(200, srv.update.manifest, event='manifest')
        if resource == archive:
            return self.reply(200, srv.update.payload, event='payload')
        return self.reply(404)

    do_HEAD = do_GET


@contextmanager
def loopback(update, baseline):
    update.check()
    require(baseline in ('4.3.2', '4.6.0', '4.6.1'), 'Unreviewed 4.x source')
    with LocalServer(('127.0.0.1', 0), Handler) as srv:
        srv.events = Counter()
        srv.lock = threading.Condition()
        srv.update = update
        srv.maps = {CHANNELS['installed'][1].replace(BUILD, v) + '.blockmap' for v in (BUILD, baseline)}
        srv.address = '127.0.0.1:' + str(srv.server_port)
        srv.prefix = '/' + secrets.token_hex(18) + '/'
        srv.url = 'http://' + srv.address + srv.prefix
        thread = threading.Thread(target=srv.serve_forever, kwargs=dict(poll_interval=0.05), daemon=True)
        thread.start()
        try:
            yield srv
        finally:
            srv.shutdown()
            thread.join(timeout=5)
            require(not thread.is_alive(), 'Private server shutdown failed')
