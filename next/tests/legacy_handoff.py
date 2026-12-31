"""Exercise the exact private handoff layout with authenticated 4.x clients.

Run from next after bridge/legacy_channel.py. Requires Windows and the
original downloads. No installed or downloaded file is launched as an installer.
"""
import argparse
from pathlib import Path
import os, shutil, sys, tempfile, zipfile

from archived_updater import BOOT, SCRIPT, probe
from interactive_bridge import check_assembly
from assemble import seven
import legacy_channel as channel
from legacy_sources import CHANNEL, FEED, MAIN, NAME, SOURCES, hash_file, identify, sha
from windows_legacy import SEVEN


def expect_denial(fn):
    try:fn()
    except (ValueError,OSError):return
    raise AssertionError('Invalid private channel accepted')


def guard_tests(files,record):
    # Synthetic negatives only. Never alter the genuine input or staged copy.
    with tempfile.TemporaryDirectory(prefix='utm-channel-reject-') as tmp:
        root=Path(tmp).resolve()
        check={'channels':{}}
        for lane,names in channel.CHANNELS.items():
            (root/lane).mkdir()
            check['channels'][lane]={}
            for name in names:
                f=root/lane/name
                f.write_bytes(b'local')
                check['channels'][lane][name]=channel.record(f)
        (root/'review.json').write_bytes(channel.canonical(check))
        verify=lambda:channel.verify(root,check)
        verify()
        installed=root/'installed'
        installer=installed/channel.CHANNELS['installed'][1]
        sidecar=installer.with_suffix('.exe.blockmap')
        sidecar.write_bytes(b'forbidden')
        expect_denial(verify)
        sidecar.unlink()
        installer.write_bytes(b'other')
        expect_denial(verify)
        installer.write_bytes(b'local')
        wrong=installed/'unexpected'
        wrong.mkdir()
        expect_denial(verify)
        wrong.rmdir()
        verify()
        (root/'review.json').write_bytes(b'{}')
        expect_denial(verify)
    for lane,(idx,package) in files.items():
        raw=idx.read_bytes()
        meta=record[lane]
        test=lambda data:channel.verify_manifest(lane,data,meta)
        test(raw)
        expect_denial(lambda:test(raw.replace(package.name.encode(),b'../outside')))
        if lane=='installed':
            expect_denial(lambda:test(raw+b'path: elsewhere.exe\n'))
            expect_denial(lambda:test(raw.replace(meta['sha512'].encode(),b'bad')))
        else:
            expect_denial(lambda:test(b'{"version":"other",'+raw[1:]))
            expect_denial(lambda:test(raw.replace(meta['sha256'].encode(),b'bad')))
    print('Refused extra blockmap, stray directory, changed files and receipt, wrong paths, duplicate fields and digests.',flush=True)


class Channel:
    def __init__(self,lane):
        self.lane=lane
        self.case='channel-'+lane
        self.step='initial'
        self.resuming=False

    def seed(self,profile,package,version):
        self.package=package
        self.profile=profile
        self.hits=[]
        self.installed=self.lane=='installed'
        self.size=package.stat().st_size
        assert sorted(p.name for p in package.parent.iterdir())==sorted(channel.CHANNELS[self.lane])

    def send(self,h,name):
        assert h.headers.get('Range') is None
        if self.installed and name=='/'+self.package.name+'.blockmap':
            assert not os.path.lexists(self.package.with_suffix('.exe.blockmap'))
            self.hits.append('missing-map')
            h.send_response(404)
            h.send_header('Content-Length','0')
            h.end_headers()
            return
        assert name=='/'+self.package.name
        truncate=not self.installed and self.step=='initial'
        self.hits.append('partial' if truncate else 'full')
        h.send_response(200)
        h.send_header('Cache-Control','no-store')
        h.send_header('Content-Type','application/octet-stream')
        h.send_header('Content-Length',str(self.size))
        if truncate:h.send_header('Connection','close')
        h.end_headers()
        with self.package.open('rb') as f:
            if truncate:
                h.wfile.write(f.read(1024*256))
                h.wfile.flush()
                (self.profile/'response-closed').touch()
                h.close_connection=True
            else:
                shutil.copyfileobj(f,h.wfile,256*1024)

    def cached(self):
        return self.profile/'uefn-entitlement-manager-updater'/'pending'/self.package.name

    def verify(self,profile,hits):
        assert self.profile==profile and len(hits)==1+len(self.hits)
        if self.installed:
            assert self.hits==([] if self.step=='verified-reuse' else ['missing-map','full']),self.hits
            assert channel.record(self.cached())==channel.record(self.package)
        else:
            assert self.hits==(['partial'] if self.step=='initial' else ['full'])
        return dict(scenario=self.step,requests=self.hits,sameProfile=self.resuming,
                    registered=False,blockmap=False)


def exercise(version,lane,archive,package,meta,tool):
    assert identify(archive,lane)==version
    with tempfile.TemporaryDirectory(prefix='utm-handoff-retry-') as tmp:
        root=Path(tmp).resolve()
        folder=root/NAME
        if lane=='installed':
            seven(tool,archive,folder)
        else:
            with zipfile.ZipFile(archive) as z:z.extractall(root)
        original=(folder/MAIN).read_bytes()
        assert sha(original)==SOURCES[version]['main'] and original.count(BOOT)==1
        assert (folder/FEED).read_text().strip()=='provider: generic\nurl: '+CHANNEL+'\nupdaterCacheDirName: uefn-entitlement-manager-updater'
        shutil.copyfile(SCRIPT,(folder/MAIN).with_name(SCRIPT.name))
        delivery=Channel(lane)
        def launch(mode):
            return probe(folder,original,version,lane,package,meta,mode,delivery)
        if lane=='portable':
            row=launch('interrupt')
            assert row['status']=='error' and 'downloaded' not in row['states']
            delivery.resuming=True
            delivery.step='restart'
            launch('ok')
        else:
            launch('ok')
            delivery.resuming=True
            delivery.step='verified-reuse'
            launch('ok')
            cached=channel.plain(delivery.cached())
            assert cached.resolve().is_relative_to(root)
            assert cached.stat().st_size==meta['bytes'] and hash_file(cached).hexdigest()==meta['sha256']
            with cached.open('r+b') as f:f.truncate(262144)
            delivery.step='torn-replaced'
            launch('ok')
    print('Verified private drop',version,lane,flush=True)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for lane in channel.CHANNELS:
        p.add_argument('--'+lane,required=True,type=Path)
    p.add_argument('--seven',required=True,type=Path)
    p.add_argument('--original',required=True,type=Path)
    p.add_argument('--lane',choices=channel.CHANNELS)
    args=p.parse_args()
    assert sys.platform=='win32' and __debug__
    paths={lane:getattr(args,lane) for lane in channel.CHANNELS}
    tool=args.seven.resolve(strict=True)
    assert hash_file(tool).hexdigest()==SEVEN
    base=Path('target').absolute()
    files,r=channel.review(base,paths)
    target=base/('private-legacy-handoff-'+sha(channel.canonical(r))[:16])
    channel.verify(target,r)
    meta={lane:check_assembly(paths[lane].resolve(strict=True))[0] for lane in channel.CHANNELS}
    guard_tests(files,meta)
    root=args.original.resolve(strict=True)
    versions={}
    for lane,title in [('portable','Portable.zip'),('installed','Installer.exe')]:
        archive=root/('UEFN-Transaction-Manager-'+title)
        versions[lane]=identify(archive,lane)
    assert versions['portable']==versions['installed']
    for lane,title in [('portable','Portable.zip'),('installed','Installer.exe')]:
        if not args.lane or args.lane==lane:
            archive=root/('UEFN-Transaction-Manager-'+title)
            package=target/lane/channel.CHANNELS[lane][1]
            exercise(versions[lane],lane,archive,package,meta[lane],tool)
    channel.verify(target,r)
    print('Unchanged channel receipt',sha(channel.canonical(r)))

if __name__=='__main__':main()
