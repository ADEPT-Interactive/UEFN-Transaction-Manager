"""Offline tests for the retained 4.x protocol fixture. Does not execute either updater."""
import hashlib,json,sys,tempfile
from pathlib import Path as P
HERE=P(__file__).resolve().parents[1]
sys.path.insert(0,str(HERE/'bridge'))
from assemble import BUILD,TAG,FEED,ONLINE,OFFLINE,verify_metadata
from provenance import archive_bytes,build,digest,members,verify_bundle,verify_identity

def denied(test):
    try:test()
    except ValueError:return
    raise AssertionError('Unexpected acceptance')

def self_test():
    sample={'next/fixtures/proof.txt':b'source A\r\n','next/empty.md':b'','next/tool.sh':b'#!/bin/sh\n'}
    data,index=archive_bytes(sample)
    revision,packed=build(data)
    assert build(data)==(revision,packed)
    changed,_=archive_bytes({**sample,'next/empty.md':b'\n'})
    assert build(changed)[0]!=revision
    for bad in ('../outside','next/.GIT/config','next/name\ncommit refs/heads/test'):
        denied(lambda:members(archive_bytes({bad:b''})[0]))
    with tempfile.TemporaryDirectory() as folder:
        f=P(folder)/'private.bundle'
        f.write_bytes(packed)
        denied(lambda:verify_bundle(f,revision,members(changed),P(folder)))
    meta=dict(version=BUILD,sourceRevision=revision)
    package='resources/app/package.json'
    version='resources/app/version.json'
    provider='resources/app-update.yml'
    tree={package:json.dumps({'version':BUILD}).encode(),version:json.dumps(meta).encode(),provider:FEED.format(OFFLINE).encode()}
    verify_metadata(tree.__getitem__,list(tree),'windows-installed',revision)
    marker=dict(meta,schemaVersion=1,distribution='portable',managedFiles=sorted([*tree,'portable.json']))
    tree['portable.json']=json.dumps(marker).encode()
    def validate(files):
        verify_metadata(files.__getitem__,list(files),'windows-portable',revision)
    validate(tree)
    denied(lambda:verify_metadata(tree.__getitem__,list(tree),'windows-installed',revision))
    denied(lambda:verify_metadata(tree.__getitem__,list(tree),'windows-portable',TAG))
    for key,value in ((package,b'{"version":"4.6.1"}'),(version,json.dumps(dict(meta,sourceRevision=TAG))),
            ('portable.json',json.dumps(dict(marker,sourceRevision=TAG))),
            ('portable.json',json.dumps(dict(marker,schemaVersion=2))),
            ('portable.json',json.dumps(dict(marker,managedFiles=marker['managedFiles']+[version]))),
            (provider,FEED.format(ONLINE).encode()),('unlisted.txt',b'extra')):
        denied(lambda:validate({**tree,key:value}))
    print('PASS exact offline Git bundle, independent byte/mode check, changed source, paths, '
          'provider, versions, revision, schema and managed file refusals.')

def verify_receipt(path):
    meta=json.loads(path.read_bytes())
    s=meta['privateSource']
    assert meta['testOnly'] and not meta['publicUpdateEnabled'] and not s['upstream']
    bundle_revision=verify_identity(s)
    assert meta['sourceRevision']==s['revision']!=meta['hostBase']==TAG
    assert meta['distributionVersion']==BUILD and meta['privateUpdateUrl']==OFFLINE
    def readbase(name,sha,size):
        assert name==P(name).name and ':' not in name
        data=(HERE/'target'/name).read_bytes()
        assert digest(data)==sha and len(data)==size
        return data
    source=readbase(s['source'],s['sha256'],s['bytes'])
    entries=members(source)
    assert len(entries)==s['entries']+1
    index=entries['SHA256SUMS'][1]
    assert digest(index)==s['manifestSha256'] and index==''.join(
        digest(body)+'  '+name+'\n' for name,(_,body) in sorted(entries.items()) if name!='SHA256SUMS').encode()
    for module,sha in meta['bridgeModules'].items():assert digest(entries['next/bridge/'+module+'.cjs'][1])==sha
    with tempfile.TemporaryDirectory() as folder:
        f=P(folder)/'offline.bundle'
        f.write_bytes(readbase(s['bundle'],s['bundleSha256'],s['bundleBytes']))
        verify_bundle(f,bundle_revision,entries,P(folder))
    assert P(meta['name']).name==meta['name']
    package=path.parent/meta['name']
    assert package.stat().st_size==meta['bytes']
    with package.open('rb') as f:assert hashlib.file_digest(f,'sha256').hexdigest()==meta['sha256']
    if meta['lane']=='windows-portable':
        assert json.loads((path.parent/'portable-latest.json').read_bytes())==dict(version=BUILD,sourceRevision=s['revision'],
            filename=package.name,path=package.name,sha256=meta['sha256'],size=meta['bytes'])
    else:
        assert meta['lane']=='windows-installed' and not meta['installerExecuted'] and not meta['registrationTested']
        yml=(path.parent/'latest.yml').read_text()
        assert all(item in yml for item in ('version: '+BUILD,meta['sha512'],package.name,'size: '+str(meta['bytes'])))
    print('PASS',meta['lane'],s['revision'],s['entries'],'sanitized sources, module bytes and feed metadata')
    return s
if __name__=='__main__':
    self_test()
    proven=[verify_receipt(P(arg)) for arg in sys.argv[1:]]
    if proven:assert all(item==proven[0] for item in proven)
