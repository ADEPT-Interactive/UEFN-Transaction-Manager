"""Isolated 4.x installed differential download and fallback. Never installs.

From next, python -B tests/legacy_ranges.py ASSEMBLY ORIGINAL --seven 7za.exe
--tools LOCKED_BUILDER_DIR. Recreates the historical blockmap using the
pinned builder and genuine bytes. Does not claim a capture of a live CDN.
"""
import argparse
import base64
import gzip
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

from archived_updater import BOOT, SCRIPT, probe
from assemble import old, seven
from interactive_bridge import check_assembly
from legacy_sources import CHANNEL, FEED, MAIN, NAME, SOURCES, hash_file, identify, sha
from windows_legacy import SEVEN


def make_map(tools, source, dest):
    lock=tools/'package-lock.json'
    assert lock.read_bytes().replace(b'\r\n',b'\n')==old('package-lock.json').replace(b'\r\n',b'\n')
    module=tools/'node_modules/app-builder-lib/out/targets/blockmap/blockmap.js'
    assert module.is_file()
    cmd="""const [mod,file,out]=process.argv.slice(1)
require(mod).buildBlockMap(file,'gzip',out).catch(()=>{process.exitCode=1})"""
    subprocess.run(['node','-e',cmd,str(module),str(source),str(dest)],timeout=110,check=True)
    return sha(module.read_bytes())


def checked_map(file, path):
    assert file.stat().st_size<1024*1024
    body=file.read_bytes()
    with gzip.open(file,'rb') as stream:
        data=json.loads(stream.read(2*1024*1024+1))
    assert data['version']=='2' and len(data['files'])==1
    info=data['files'][0]
    assert sum(info['sizes'])==path.stat().st_size and len(info['checksums'])==len(info['sizes'])
    with path.open('rb') as f:
        for n,token in zip(info['sizes'],info['checksums']):
            assert 1<=n<=65536
            assert hashlib.blake2b(f.read(n),digest_size=18).digest()==base64.b64decode(token,validate=True)
        assert not f.read(1)
    return body


def intervals(header,total):
    assert 0<total<512*1024*1024 and len(header)<65536
    assert re.fullmatch(r'bytes=[0-9]{1,10}-[0-9]{1,10}(?:, *[0-9]{1,10}-[0-9]{1,10}){0,999}',header)
    parts=[]
    for pair in header[6:].split(','):
        a,b=map(int,pair.split('-'))
        assert (not parts or a>=parts[-1][1]) and 0<=a<=b<total
        parts.append((a,b+1))
    return parts


def send_bytes(handler,status,kind,data):
    handler.send_response(status)
    handler.send_header('Content-Type',kind)
    handler.send_header('Cache-Control','no-store')
    handler.send_header('Content-Length',str(len(data)))
    handler.end_headers()
    handler.wfile.write(data)


class Delivery:
    """Serve just the two maps and the selected package, all on loopback."""
    def __init__(self,case,source,originalMap,newMap,builder):
        self.case,self.source=case,source
        self.maps=originalMap,newMap
        self.builder=builder
        self.receipts=[]
        self.failed=False

    def seed(self,profile,package,version):
        self.fault_marker=profile/'response-closed'
        if getattr(self,'resuming',False):
            assert self.folder.parent==profile and self.fault_marker.is_file()
            assert self.package==package and self.oldSha==hash_file(self.installer).hexdigest()
            return
        self.folder=profile/'uefn-entitlement-manager-updater'
        self.folder.mkdir()
        self.installer=self.folder/'installer.exe'
        shutil.copyfile(self.source,self.installer)
        if self.case not in ('remote-map','missing-map'):
            (self.folder/'current.blockmap').write_bytes(self.maps[0])
        if self.case=='damaged-cache':
            # Change only temporary cache bytes, which no process may execute.
            with self.installer.open('r+b') as f:
                # Damage a few KiB of each MiB, including copied chunks.
                while prefix:=f.read(1024*1024):
                    block=bytearray(prefix)
                    for index in range(0,len(block),1024):block[index]^=1
                    f.seek(-len(block),1)
                    f.write(block)
        self.package=package
        self.url='/'+package.name
        self.size=package.stat().st_size
        self.old=self.url.replace('5.0.0',version)+'.blockmap'
        assert self.old!=self.url+'.blockmap' and self.url.endswith('5.0.0.exe')
        self.oldSha=hash_file(self.installer).hexdigest()

    def send(self,h,name):
        try:
            if name in (self.old,self.url+'.blockmap'):
                old=name==self.old
                if not old and (getattr(self,'resuming',False) or self.case in ('interrupted-full','full-only')):
                    self.receipts.append(['newMapMissing',0])
                    return send_bytes(h,404,'text/plain',b'')
                if old and self.case=='missing-map':
                    self.receipts.append(['priorMapMissing',0])
                    return send_bytes(h,404,'text/plain',b'')
                body=self.maps[0 if old else 1]
                self.receipts.append(['priorMap' if old else 'newMap',len(body)])
                return send_bytes(h,200,'application/octet-stream',body)
            assert name==self.url
            header=h.headers.get('Range')
            if header is None:
                if self.case=='interrupted-full' and not self.resuming:
                    self.receipts.append(['partialFull',262144])
                    h.send_response(200)
                    h.send_header('Content-Type','application/octet-stream')
                    h.send_header('Content-Length',str(self.size))
                    h.send_header('Connection','close')
                    h.end_headers()
                    with self.package.open('rb') as f:h.wfile.write(f.read(262144))
                    h.wfile.flush()
                    self.fault_marker.touch()
                    h.close_connection=True
                    return
                self.receipts.append(['full',self.size])
                h.send_response(200)
                h.send_header('Content-Type','application/octet-stream')
                h.send_header('Content-Length',str(self.size))
                h.send_header('Cache-Control','no-store')
                h.end_headers()
                with self.package.open('rb') as f:
                    shutil.copyfileobj(f,h.wfile,256*1024)
                return
            parts=intervals(header,self.size)
            if self.case=='range-unavailable':
                self.receipts.append(['rangeUnavailable',0,len(parts)])
                return send_bytes(h,503,'text/plain',b'')
            if self.case=='interrupted-range':
                self.receipts.append(['truncated',0,len(parts)])
                h.send_response(206)
                h.send_header('Content-Type','multipart/byteranges; boundary=utm-partial' if len(parts)>1 else 'application/octet-stream')
                h.send_header('Accept-Ranges','bytes')
                h.send_header('Content-Length',str(sum(b-a for a,b in parts)))
                h.send_header('Connection','close')
                h.end_headers()
                h.wfile.flush()
                self.fault_marker.touch()
                h.close_connection=True
                return
            bad=self.case=='damaged-range'
            multi=len(parts)>1
            boundary='utm-private-offline-map'
            kind='multipart/byteranges; boundary='+boundary if multi else 'application/octet-stream'
            limit=lambda a,b:f'bytes {a}-{b-1}/{self.size}'
            split=lambda a,b:(f'--{boundary}\r\nContent-Type: application/octet-stream\r\nContent-Range: {limit(a,b)}\r\n\r\n').encode('ascii')
            end=f'--{boundary}--\r\n'.encode('ascii')
            n=sum(b-a for a,b in parts)
            length=n+(len(end)+sum(len(split(a,b))+2 for a,b in parts) if multi else 0)
            self.receipts.append(['damaged' if bad else 'ranged',n,len(parts)])
            h.send_response(206)
            h.send_header('Content-Type',kind)
            h.send_header('Accept-Ranges','bytes')
            if not multi:h.send_header('Content-Range',limit(*parts[0]))
            h.send_header('Content-Length',str(length))
            h.send_header('Cache-Control','no-store')
            h.end_headers()
            with self.package.open('rb') as f:
                for a,b in parts:
                    if multi:h.wfile.write(split(a,b))
                    f.seek(a)
                    left=b-a
                    while left:
                        chunk=f.read(min(left,128*1024))
                        assert chunk
                        if bad:
                            chunk=bytes([chunk[0]^1])+chunk[1:]
                            bad=False
                        h.wfile.write(chunk)
                        left-=len(chunk)
                    if multi:h.wfile.write(b'\r\n')
            if multi:h.wfile.write(end)
        except Exception:
            self.failed=True
            raise

    def verify(self,profile,hits):
        assert not self.failed
        assert hash_file(self.installer).hexdigest()==self.oldSha
        seq=[x[0] for x in self.receipts]
        print('Transport',self.case,self.receipts,flush=True)
        if self.case in ('interrupted-range','interrupted-full','full-only'):
            assert len(hits)==1+len(seq)
            if self.resuming or self.case=='full-only':
                assert self.receipts==[['newMapMissing',0],['full',self.size]]
            else:
                assert self.fault_marker.is_file()
                assert seq==(['newMap','truncated'] if self.case=='interrupted-range' else ['newMapMissing','partialFull'])
            pending=self.folder/'pending'
            temp=[p.stat().st_size for p in pending.glob('temp-*.exe')]
            return dict(scenario=self.case,requested=self.receipts,sourceSha256=self.oldSha,
                newMap=sha(self.maps[1]),cacheUnchanged=True,priorMap=sha(self.maps[0]),
                priorMapOrigin='regenerated locally',retryInSameProfile=self.resuming,
                unfinishedBytes=temp,installed=False)
        assert seq[0]=='newMap' and len(hits)==1+len(seq)
        remote=self.case in ('remote-map','missing-map')
        assert seq.count('priorMap')==(self.case=='remote-map')
        assert seq.count('priorMapMissing')==(self.case=='missing-map')
        assert len(seq)>=2+remote
        full=self.case in ('missing-map','damaged-range','range-unavailable','damaged-cache','digest')
        assert seq.count('full')==int(full)
        if full:assert seq[-1]=='full'
        path=seq[1+int(remote):len(seq)-int(full)]
        if self.case=='missing-map':assert not path
        elif self.case=='range-unavailable':assert path==['rangeUnavailable']
        else:
            typ='damaged' if self.case=='damaged-range' else 'ranged'
            assert path and set(path)=={typ}
            assert 0<sum(n for kind,n,*_ in self.receipts if kind==typ)<self.size
        return dict(scenario=self.case,requested=self.receipts,cacheSha256=self.oldSha,sourceSha256=hash_file(self.source).hexdigest(),
                    priorMap=sha(self.maps[0]),newMap=sha(self.maps[1]),builderModule=self.builder,
                    cacheUnchanged=True,installed=False,priorMapOrigin='regenerated locally')


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('assembly',type=Path)
    p.add_argument('source',type=Path)
    p.add_argument('--seven',type=Path,required=True)
    p.add_argument('--tools',type=Path,required=True)
    cases=['cached','remote-map','missing-map','range-unavailable','damaged-range','digest','publisher','damaged-cache','interrupted-range','interrupted-full','full-only']
    p.add_argument('--case',choices=cases,action='append')
    args=p.parse_args()
    if os.name!='nt' or not __debug__:raise RuntimeError('Requires Windows and active assertions')
    tools=args.tools.resolve(strict=True)
    source=args.source.resolve(strict=True)
    tool=args.seven.resolve(strict=True)
    assert hash_file(tool).hexdigest()==SEVEN
    meta,package=check_assembly(args.assembly.resolve(strict=True))
    assert meta['lane']=='windows-installed'
    assert hash_file(package,'sha512').digest()==base64.b64decode(meta['sha512'],validate=True)
    version=identify(source,'installed')
    with tempfile.TemporaryDirectory(prefix='utm-delta-') as tmp:
        root=Path(tmp).resolve()
        folder=root/NAME
        seven(tool,source,folder)
        original=(folder/MAIN).read_bytes()
        assert sha(original)==SOURCES[version]['main'] and original.count(BOOT)==1
        assert (folder/FEED).read_text().strip()=='provider: generic\nurl: '+CHANNEL+'\nupdaterCacheDirName: uefn-entitlement-manager-updater'
        shutil.copyfile(SCRIPT,(folder/MAIN).with_name(SCRIPT.name))
        basis=root/'prior.blockmap'
        builder=make_map(tools,source,basis)
        priorMap=checked_map(basis,source)
        newMap=checked_map(package.with_suffix('.exe.blockmap'),package)
        assert len(newMap)==meta['blockmapBytes'] and newMap!=priorMap
        if 'blockmapSha256' in meta:assert sha(newMap)==meta['blockmapSha256']
        for case in args.case or cases:
            # All profiles are independent. The real archived update code and
            # checks proceed unchanged. No quitAndInstall or registration.
            run=Delivery(case,source,priorMap,newMap,builder)
            mode=case if case in ('digest','publisher') else 'ok'
            run.resuming=False
            if case in ('interrupted-range','interrupted-full'):
                first=probe(folder,original,version,'installed',package,meta,'interrupt',run)
                assert first['status']!='downloading' or first['atQuit']
                run.resuming=True
                run.receipts=[]
            probe(folder,original,version,'installed',package,meta,mode,run)
        assert identify(source,'installed')==version and meta['sha256']==hash_file(package).hexdigest()
    print('Verified',version,len(args.case or cases),'private installed download scenarios. No installation.')

if __name__=='__main__':main()
