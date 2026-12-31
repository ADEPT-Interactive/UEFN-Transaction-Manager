"""Test the real archived updater with an isolated loopback feed. Never installs or quits to update.
From next on Windows, run python -u tests/archived_updater.py ASSEMBLY ARCHIVE [--seven TOOL].
The archive must be a pinned 4.3.2, 4.6.0 or 4.6.1 package of the matching lane. Invoke each pair separately.
"""
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from pathlib import Path as P
from urllib.parse import urlsplit
import argparse,base64,hashlib,json,os,re,shutil,subprocess,sys,tempfile,threading,zipfile
from legacy_sources import identify,SOURCES,MAIN,CHANNEL,FEED,EXE,NAME,hash_file,sha
from interactive_bridge import child_env,check_assembly
from assemble import seven

HERE=P(__file__).resolve().parent
SCRIPT=HERE/'archived-updater.cjs'
BOOT=b'var singleInstance = process.env.UEM_TEST_MODE === "1" || import_electron.app.requestSingleInstanceLock();'
TAIL=b'require("./archived-updater.cjs")(UpdateManager,distributionMode,appRoot);\n'

def response(package,meta,metadata,mode):
    if mode!='digest':return metadata
    if meta['lane']=='windows-installed':
        actual=base64.b64encode(hash_file(package,'sha512').digest())
        assert metadata.count(actual)==2
        return metadata.replace(actual,base64.b64encode(bytes(64)))
    actual=meta['sha256'].encode()
    assert metadata.count(actual)==1
    return metadata.replace(actual,b'0'*64)

def probe(folder,original,version,lane,package,meta,mode,delivery=None):
    profile=folder.parent/('profile-'+(delivery.case if delivery else mode))
    marker=profile/'DISPOSABLE-UTM-TEST'
    if delivery and getattr(delivery,'resuming',False):
        assert marker.is_file() and profile.resolve().parent==folder.parent.resolve()
        actual=profile/'observed.json'
        evidence=profile/('previous-'+str(len(list(profile.glob('previous-*.json'))))+'.json')
        assert not evidence.exists()
        actual.rename(evidence)
    else:
        profile.mkdir()
        marker.touch()
    env=child_env(profile)
    # The real updater invokes the system PowerShell for OS publisher checks
    # and archive extraction. A System32-only test path omits this tool.
    powershell=P(env['SystemRoot'])/'System32/WindowsPowerShell/v1.0'
    assert (powershell/'powershell.exe').is_file()
    env['PATH']+=os.pathsep+str(powershell)
    env['PSModulePath']=str(powershell/'Modules')

    installed=lane=='installed'
    key='latest.yml' if installed else 'portable-latest.json'
    manifest=(package.parent/key).read_bytes()
    assert meta['name']==package.name and re.fullmatch(r'[A-Za-z0-9._-]+\.(zip|exe)',package.name)
    if installed:
        assert re.findall(rb'(?m)^ *(?:- )?(?:url|path): *([^\r\n]+)',manifest)==[package.name.encode()]*2
    else:
        entry=json.loads(manifest)
        assert entry['path']==entry['filename']==package.name and entry['sha256']==meta['sha256']
    payload=response(package,meta,manifest,mode)
    if delivery:
        delivery.seed(profile,package,version)
    hits=[]
    class Private(BaseHTTPRequestHandler):
        # Keep the download connection open while Windows flushes the stream.
        # A separate early-close rehearsal exposed a legacy Undici issue.
        protocol_version="HTTP/1.1"
        def log_message(self,*args):pass
        def do_GET(self):
            if self.headers.get('Host')!='127.0.0.1:'+str(self.server.server_port):return self.send_error(403)
            name=urlsplit(self.path).path
            hits.append(name)
            if delivery and name!='/'+key:
                return delivery.send(self,name)
            if name=='/'+key:count=len(payload)
            elif name=='/'+package.name:count=meta['bytes']
            else:return self.send_error(404)
            self.send_response(200)
            self.send_header('Content-Length',str(count))
            self.send_header('Cache-Control','no-store')
            self.end_headers()
            if name=='/'+key:self.wfile.write(payload)
            else:
                with package.open('rb') as f:shutil.copyfileobj(f,self.wfile,256*1024)
    with ThreadingHTTPServer(('127.0.0.1',0),Private) as server:
        address='http://127.0.0.1:'+str(server.server_port)+'/'
        # Run the original functions up to the point at which the real app
        # would take a singleton lock, start discovery and open its window.
        # No UI, registration or install action is in the replacement boot.
        suffix=TAIL
        if mode=='interrupt':
            start=original.index(b'process.on("uncaughtException",')
            end=original.index(b'\n',original.index(b'process.on("unhandledRejection",',start))+1
            assert start>original.index(BOOT)
            handlers=original[start:end]
            assert handlers.splitlines()==[
                b'process.on("uncaughtException", (error) => void showFatalError(error));',
                b'process.on("unhandledRejection", (error) => void showFatalError(error instanceof Error ? error : new Error(String(error))));']
            assert original.index(b'async function showFatalError(')<original.index(BOOT)
            suffix=handlers+suffix
        script=original.split(BOOT)[0]+suffix
        needle=b'var defaultFeedRoot = "'+CHANNEL.encode()+b'";'
        assert script.count(needle)==1
        if not installed:
            # 4.6.x ignores feed overrides. The 4.3.2 branch is tested without overrides too.
            # Only this disposable copy gets the in-process loopback constant.
            script=script.replace(needle,b'var defaultFeedRoot = "'+address.encode()+b'";')
        assert script.removesuffix(suffix).replace(address.encode(),CHANNEL.encode())==original.split(BOOT)[0]
        (folder/MAIN).write_bytes(script)
        setup=dict(lane=lane,url=address,sha256=meta['sha256'],to=meta['distributionVersion'],case=mode)
        setup['from']=version
        (folder/MAIN).with_name('test.json').write_text(json.dumps(setup),encoding='utf-8')
        config='provider: generic\nurl: '+address+'\nupdaterCacheDirName: uefn-entitlement-manager-updater\n'
        if mode=='publisher':config+='publisherName: UTM Disposable Test Publisher\n'
        (folder/FEED).write_text(config,encoding='utf-8',newline='\n')
        t=threading.Thread(target=server.serve_forever,daemon=True)
        t.start()
        try:
            process=subprocess.run([folder/EXE,'--user-data-dir='+str(profile/'data'),'--disable-background-networking','--no-first-run'],
                env=env,cwd=profile,timeout=200,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        except subprocess.TimeoutExpired:
            progress=profile/'progress.txt'
            print('Last observed timings (milliseconds)',progress.read_text().splitlines()[-12:] if progress.is_file() else [],hits)
            raise
        finally:
            server.shutdown()
            t.join(10)
    observed=profile/'observed.json'
    assert observed.is_file(),(version,lane,mode,'No report',process.returncode,hits)
    receipt=json.loads(observed.read_bytes())
    assert process.returncode==0,(version,lane,mode,receipt,hits)
    assert hits[0]=='/'+key,hits
    if delivery:
        receipt['delivery']=delivery.verify(profile,hits)
    else:
        assert hits.count('/'+package.name)==1,hits
    assert all(h in ('/'+key,'/'+package.name) or h.endswith('.blockmap') for h in hits)
    assert receipt['from']==version and receipt['lane']==lane and receipt['case']==mode
    start=(['checking'] if installed else [])+['available','downloading']
    assert receipt['states']==(start if receipt['status']=='downloading' else start+[receipt['status']]),receipt
    if mode=='interrupt':
        assert receipt['status'] in ('downloading','error')
        assert receipt['deliberateFault'] and 'downloaded' not in receipt['states']
        if receipt['status']=='downloading':
            assert receipt['fatalShutdown']=='net::ERR_CONTENT_LENGTH_MISMATCH' and receipt['atQuit']
        else:
            assert receipt['status']=='error' and not receipt.get('fatalShutdown')
    elif mode=='ok':
        assert receipt['bytes']==meta['bytes'] and receipt['digest']==meta['sha256']
        assert receipt['status']=='downloaded'
    else:
        assert receipt['status']=='error' and 'downloaded' not in receipt['states']
        if not installed:assert 'portable digest' in receipt['reasons'],receipt
    if mode!='ok':
        assert all(mode=='interrupt' and p.name.startswith('temp-') for p in (profile/'uefn-entitlement-manager-updater').glob('pending/*.exe'))
    receipt.update(requests=hits,originalMain=sha(original),probeMain=sha(script),observer=sha(SCRIPT.read_bytes()))
    print(json.dumps(receipt,sort_keys=True),flush=True)
    return receipt

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('assembly',type=P)
    parser.add_argument('source',type=P)
    parser.add_argument('--seven',type=P)
    parser.add_argument('--case',choices=['ok','digest','publisher'])
    args=parser.parse_args()
    if os.name!='nt' or not __debug__:raise RuntimeError('Requires Windows and active assertions')
    meta,package=check_assembly(args.assembly.resolve(strict=True))
    lane=meta['lane'].removeprefix('windows-')
    assert lane in ('portable','installed')
    modes=['ok','digest']+(['publisher'] if lane=='installed' else [])
    if args.case:
        assert args.case in modes
        modes=[args.case]
    version=identify(args.source,lane)
    with tempfile.TemporaryDirectory(prefix='utm-compare-') as tmp:
        root=P(tmp).resolve()
        folder=root/NAME
        if lane=='installed':
            seven(args.seven.resolve(strict=True),args.source.resolve(),folder)
        else:
            with zipfile.ZipFile(args.source) as z:z.extractall(root)
        assert (folder/'portable.json').exists()==(lane=='portable')
        original=(folder/MAIN).read_bytes()
        assert sha(original)==SOURCES[version]['main'] and original.count(BOOT)==1
        assert (folder/FEED).read_text().strip()==('provider: generic\nurl: '+CHANNEL+'\nupdaterCacheDirName: uefn-entitlement-manager-updater')
        shutil.copyfile(SCRIPT,(folder/MAIN).with_name(SCRIPT.name))
        for mode in modes:probe(folder,original,version,lane,package,meta,mode)
if __name__=='__main__':main()
