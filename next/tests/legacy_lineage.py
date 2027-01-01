"""Check historical Git identities and version decisions. No downloads or installer execution.

Use the full checkout with local tags, Node 26 and Python 3.11 or later.
Optionally supply a tested local portable assembly to use its exact metadata.
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
from legacy_sources import APP_ID, CHANNEL, NAME, ROOT, SOURCES, hash_file, require, sha

REVISIONS = {
    '4.3.2': '7e2a2e3bff5729b1b3ae2899fe6984cd93ec75cf',
    '4.3.3': 'eb06548b0b7d035b426ee14aefc4e0ea01a984e9',
    '4.3.4': '412c9e1cc337b965327779d1fd4188026c1ed8c6',
    '4.3.5': '78b43dc70e817b7ab5c4968010b4d00eb1d02d5c',
    '4.3.6': '444b4cb0526edf585f25fb6e210fb38e481e1d78',
    '4.3.7': '213be6504947f6a73e3a3c74e4d95e25d058bbbd',
    '4.4.0': '36a3c8b3c6f69e3bc440d575f4d0a103fa47037d',
    '4.4.1': '043e12980b1285376f141520885f0af32bfc0052',
    '4.5.0': 'a6fd70e1d85c552ff5c3e76c5035a3892c6a5389',
    '4.5.1': 'c67d2f2b51db5dddd247163b590ca5eef8d3ce32',
    '4.6.0': 'add0f1f7de4f288897981c9fcfd709113f3adeb1',
    '4.6.1': '6f5d504dcd8bba5c438b82d014b314b11f49ae01',
}
CONSTANT = {
    'electron-builder.json': '21abb71605752517a2bf81161adf1b7446a4b33a0f271aa33147c583cb8caae5',
    'electron/installer.nsh': '37af9935c914154f07bd1d3dac5a929d7811ffdd11b27297cf5dfda4a94422d0',
    'electron/portable-update-helper.ps1': '11f3b3df6858926078573239ff8ac5278e678a7d3c04c87694fc40936140e1cd',
    'src/services/update.ts': '41542f98920013d534acc9b024cc4c5a461eb851c131bd23e444cf76ef5d323d',
}
MANAGERS = ['09aea20296872aa9654218d40c3977b9f6d656fe217097701d3b8fadcad589a8',
            '5ceba7906ffc4d0c209a58e444ce97b1e50140c6b022bf918672f3bd58de6573']
EXTRACTORS = ['4f29e329fda13e56e839d60dd5851a2e39f37d55d795c5a3dacdc45e39d60136',
              '82b04e42d1610c7fa5b4d20f1a0d3e33f4eb9a7d4fd77e700057ac0d629bc18f']
INTEGRITY = 'sha512-ZhVxM9iGONUpZGI1FxdMRgJjUFXi7AYGVa5PwKlO1tV1/4zDxQmfKpXOHVztKrd6L9rLcFjERvi1Mf2vxyTkig=='

JS = r"""
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {shouldOfferUpdate} from './update.mts'
import {parsePortableUpdateManifest as parse, portableUpdateUrl as url} from './parser.mts'
const meta=JSON.parse(readFileSync('offer.json','utf8'))
const current=process.argv[2], base='http://127.0.0.1:1/isolated/'
const result=parse(meta)
assert.equal(url(base,result),base+meta.filename)
assert.equal(result.sha256, meta.sha256)
assert.equal(result.size,meta.size)
assert.equal(shouldOfferUpdate(current,result),true)
for(const v of [{isDraft:true},{isPrerelease:true},{version:meta.version+'-rc.1'},
                 {version:current},{version:'3.99.99'},{version:'invalid'}]){
  assert.equal(shouldOfferUpdate(current,{...result,...v}),false)
}
for(const v of [{size:0},{sha256:'xyz'},{filename:'../other.zip'}])
  assert.throws(()=>parse({...meta,...v}))
"""


def git(*args, data=None):
    return subprocess.check_output(['git', *args], cwd=ROOT, input=data, timeout=15,
                                   env=dict(os.environ, GIT_NO_LAZY_FETCH='1', GIT_NO_REPLACE_OBJECTS='1'))


def inspect_tag(version, revision, *, entry_points=False):
    require(git('rev-parse', f'v{version}^{{commit}}').decode().strip()==revision, 'Unexpected tag '+version)
    if version in SOURCES:
        require(revision==SOURCES[version]['revision'],'Wrong archived family')
    manager = int(version.startswith('4.6.'))
    extractor = int(version=='4.6.1')
    expected = {**CONSTANT,'electron/updateManager.ts':MANAGERS[manager],
                'electron/portableUpdate.ts':EXTRACTORS[extractor]}
    paths = [*expected,'package.json','package-lock.json']
    if entry_points:
        paths.extend(['electron/distributionMode.ts','electron/main.ts'])
    buf = git('cat-file','--batch',data=''.join(f'{revision}:{f}\n' for f in paths).encode())
    files = {}
    for path in paths:
        header,buf=buf.split(b'\n',1)
        _,kind,n=header.split()
        require(kind==b'blob' and buf[int(n):int(n)+1]==b'\n','Missing tagged file')
        files[path],buf=buf[:int(n)],buf[int(n)+1:]
        if path in expected:
            require(sha(files[path])==expected[path], f'Review {path} in {version}')
    require(not buf,'Unexpected remaining data')
    pkg=json.loads(files['package.json'])
    require((pkg['version'],pkg['name'])==(version,'uefn-entitlement-manager'),'App data key or version changed')
    cfg=json.loads(files['electron-builder.json'])
    require(cfg['appId']==APP_ID and cfg['productName']==cfg['executableName']==cfg['nsis']['shortcutName']==NAME
            and cfg['publish'][0]['url']==CHANNEL and cfg['nsis']['oneClick'] and not cfg['nsis']['perMachine']
            and not cfg['nsis']['deleteAppDataOnUninstall'],'Review installation details')
    updater=json.loads(files['package-lock.json'])['packages']['node_modules/electron-updater']
    require(updater['version']=='6.8.9' and updater['integrity']==INTEGRITY,'Updater dependency changed')
    return files, manager, extractor


def metadata(path):
    if path is None:
        return dict(version='5.0.0',filename='UTM-local-test.zip',path='UTM-local-test.zip',
                    sha256='c'*64,size=24)
    p=path.resolve(strict=True)
    require(p.is_relative_to(ROOT/'next/target') and p.name=='assembly.json','Use a local assembly receipt')
    receipt=json.loads(p.read_bytes())
    require(receipt['lane']=='windows-portable' and receipt['publicUpdateEnabled'] is False,'Private portable only')
    meta=json.loads((p.parent/'portable-latest.json').read_bytes())
    name=receipt['name']
    require(re.fullmatch(r'[a-zA-Z0-9._-]+\.zip',name) and name==meta['filename']==meta['path'],'Private file name')
    package=p.parent/name
    require(not package.is_symlink() and package.stat().st_size==meta['size']==receipt['bytes'] and
            hash_file(package).hexdigest()==meta['sha256']==receipt['sha256'] and
            meta['version']==receipt['distributionVersion'] and meta['sourceRevision']==receipt['sourceRevision'],
            'Review offer and assembly')
    return meta


def check_record(receipt,assembly):
    """A resumed run needs the entire recorded decision matrix for this exact portable offer."""
    decisions={v:dict(revision=rev,updateManager=int(v.startswith('4.6.')),portableExtractor=int(v=='4.6.1'),
                      versionDecisions=7,invalidManifestsRefused=3) for v,rev in REVISIONS.items()}
    expected=dict(format='utm.legacy.source-check.1',fromTags=decisions,commonInputs=CONSTANT,
                  managers=MANAGERS,extractors=EXTRACTORS,updater='6.8.9',appId=APP_ID,
                  metadata='private archive',offerVersion=assembly['distributionVersion'],
                  offerSha256=assembly['sha256'],networkRequests=0,applicationLaunches=0,installerExecutions=0)
    require(json.dumps(receipt,sort_keys=True)==json.dumps(expected,sort_keys=True),
            'Different source decisions or package identity')


def verify(path):
    offer=metadata(path)
    results={}
    with tempfile.TemporaryDirectory(prefix='utm-old-decisions-') as tmp:
        folder=Path(tmp)
        (folder/'check.mjs').write_text(JS,encoding='utf8',newline='\n')
        (folder/'offer.json').write_text(json.dumps(offer),encoding='utf8')
        for version,revision in REVISIONS.items():
            files,manager,extractor=inspect_tag(version,revision)
            (folder/'update.mts').write_bytes(files['src/services/update.ts'])
            raw=files['electron/portableUpdate.ts']
            require(raw.count(b'../src/services/update.js')==1,'Review TypeScript imports')
            (folder/'parser.mts').write_bytes(raw.replace(b'../src/services/update.js',b'./update.mts'))
            subprocess.run(['node','check.mjs',version],cwd=folder,timeout=15,check=True,
                           env={k:v for k,v in os.environ.items() if k.upper() in (
                               'PATH','SYSTEMROOT','WINDIR','PATHEXT','COMSPEC','TEMP','TMP','LANG')})
            results[version]=dict(revision=revision,updateManager=manager,portableExtractor=extractor,
                                  versionDecisions=7,invalidManifestsRefused=3)
    return dict(format='utm.legacy.source-check.1',fromTags=results,commonInputs=CONSTANT,
                managers=MANAGERS,extractors=EXTRACTORS,updater='6.8.9',appId=APP_ID,
                metadata='fixture' if path is None else 'private archive',
                offerVersion=offer['version'],offerSha256=offer['sha256'] if path else None,
                networkRequests=0,applicationLaunches=0,installerExecutions=0)


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--assembly',type=Path)
    print(json.dumps(verify(parser.parse_args().assembly),indent=2))
