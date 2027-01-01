"""Real archived Chromium storage on a synthetic old origin. Only temp copies.

The origin is held open for this test. A new dashboard can use a different port.
Retention at this origin and export from the active dashboard are distinct claims.
"""
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
from pathlib import Path as P
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import zipfile

from interactive_bridge import child_env
from legacy_sources import (EXE, MAIN, NAME, ROOT, SOURCES, hash_file, identify,
                            portable, require, tagged)

ARCHIVED_EXE = {
    '4.3.2':'29c03bfb550022c42dd13a0b369167abcc6551bc278240d0771d145cccb94b12',
    '4.6.0':'5acc7d54c1fb40a6766d71b9f2621fd8233c25338a459adbc4608a354678e729',
    '4.6.1':'a0f968f794e21802a78a0464de7fd9e92e4a203ac09c51238f4320d3d277142e',
}
HERE=P(__file__).resolve().parent


class Page(BaseHTTPRequestHandler):
    def log_message(self,*args):
        pass

    def do_GET(self):
        if self.headers.get('Host')!='127.0.0.1:'+str(self.server.server_port) or self.path!='/storage':
            return self.send_error(403)
        body=b'<!doctype html><title>Private storage check</title>'
        self.send_response(200)
        self.send_header('Content-Type','text/html')
        self.send_header('Content-Security-Policy',"default-src 'none'")
        self.send_header('Cache-Control','no-store')
        self.send_header('Content-Length',str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def prefix(version,content,home,env):
    # Run the actual path hashing and namespace expression from that client.
    text=tagged(version,'src/services/fileService.ts').decode('utf8').replace('\r\n','\n')
    body=re.findall(r'function hashProjectPath\(contentFolderPath: string\): string (\{.*?\n\})',text,re.S)
    expr=re.findall(r'getStorageNamespace\(contentFolderPath: string\): string \{\n +return ([^\n]+);',text)
    require(len(body)==len(expr)==1,'Review namespace source.')
    script='function hashProjectPath(contentFolderPath) '+body[0]
    script+='\nconst contentFolderPath=process.argv[1]; console.log('+expr[0]+')'
    name=subprocess.check_output([shutil.which('node'),'-e',script,str(content)],env=env,cwd=home,timeout=12).decode().strip()
    require(re.fullmatch('uefn_entitlement_project_[a-f0-9]{8}',name),'Unexpected archived namespace')
    return name


@contextmanager
def local_origin():
    with HTTPServer(('127.0.0.1',0),Page) as server:
        service=threading.Thread(target=server.serve_forever,daemon=True)
        service.start()
        try:
            yield f'http://127.0.0.1:{server.server_port}/storage'
        finally:
            server.shutdown()
            service.join(5)


@contextmanager
def retain(root,original,version):
    require(sys.platform=='win32' and __debug__ and root.name.startswith('utm-compare-')
            and root.parent==P(os.environ['TEMP']).resolve() and root.resolve()==root
            and original.resolve().is_relative_to(root),'Expected a new disposable root')
    require(hash_file(original/MAIN).hexdigest()==SOURCES[version]['main']
            and hash_file(original/EXE).hexdigest()==ARCHIVED_EXE[version],'Archived input changed')
    home=root/'state'
    home.mkdir()
    content=(home/'Aurora/Plugins/Aurora' if '--plugin' in sys.argv else home/'Aurora')/'Content'
    other=home/'Separate example'/'Content'
    for path in (content,other):
        path.mkdir(parents=True)
    (home/'ISOLATED-ORIGIN-TEST').write_bytes(b'utm.test.origin.1')
    env=child_env(home)
    data=json.loads((HERE/'legacy-preset.json').read_bytes())
    keys=['config','entitlements','bundles','storefrontMembership','retiredVerseKeys']
    values={k:data[k] for k in keys}
    values['dismissedWarnings']=['example-only','Café · Ω · 交易']
    # A second copy boots only this probe. Never patch either the update
    # source or the candidate and never use global renderer debugging ports.
    archived=root/'origin-reader'
    shutil.copytree(original,archived)
    main=archived/MAIN
    require(hash_file(archived/EXE).hexdigest()==ARCHIVED_EXE[version],'Reader binary changed')
    shutil.copyfile(HERE/'legacy-origin.cjs',main)
    shutil.copyfile(HERE.parent/'bridge/export.cjs',main.with_name('origin-export.cjs'))
    parameters=main.with_name('origin-parameters.json')
    params=dict(version=version,prefix=prefix(version,content,home,env),content=str(content),
                other=str(other),values=values)
    observations=[]

    def launch(operation):
        parameters.write_text(json.dumps(dict(params,op=operation)),encoding='utf-8')
        run=subprocess.run([archived/EXE,'--user-data-dir='+str(home/'data'),
                            '--disable-background-networking','--no-first-run'],cwd=home,env=env,
                           stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,timeout=45)
        event=home/('observed-'+operation+'.json')
        require(event.is_file(),f'No local storage receipt at {operation}, code {run.returncode}')
        record=json.loads(event.read_bytes())
        require(run.returncode==0 and record['op']==operation and record['version']==version
                and record['isolated'] and record['separatePort'] and record['values']==6,
                f'Expected storage readback at {operation} ({record.get("failed")})')
        observations.append(record)
        require(record['digest']==observations[0]['digest'],'Historical settings changed')
        print('Historical origin',json.dumps(record,sort_keys=True),flush=True)

    with local_origin() as first, local_origin() as second:
        require(first!=second,'Need two separate loopback origins')
        params.update(url=first,alternate=second)
        launch('seed')
        launch('retained')
        yield
        launch('return')


def smoke(path):
    version=identify(path,'portable')
    portable(path,version)
    with tempfile.TemporaryDirectory(prefix='utm-compare-') as directory:
        root=P(directory).resolve()
        with zipfile.ZipFile(path) as z:z.extractall(root)
        with retain(root,root/NAME,version):
            # This is a persistence calibration only. The caller can use the
            # same context around the original portable or installed tests.
            pass


if __name__=='__main__':
    if len(sys.argv)!=2:sys.exit('Supply one authenticated portable ZIP.')
    smoke(P(sys.argv[1]))
