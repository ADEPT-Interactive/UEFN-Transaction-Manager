"""Construct or check the two private 4.x handoff directories, without publishing.

The 4.x NSIS downloader can take a fatal shutdown path on truncated multipart
transfers. Keep differential maps in the build area for investigation, never
in this allowlist. An absent new blockmap selects the updater's own verified
full download. This is an offline fixture. It has no network or registry code.
"""
import argparse
import base64
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import stat
import tempfile

from assemble import BUILD, OFFLINE, TAG
from provenance import verify_identity

APP_ID='AD3PTInteractive.UEFNEntitlementManager'
PRODUCT='UEFN-Transaction-Manager'
CHANNELS={
    'portable':('portable-latest.json',f'{PRODUCT}-{BUILD}-Portable.zip'),
    'installed':('latest.yml',f'{PRODUCT}-Setup-{BUILD}.exe'),
}


def require(ok,description):
    if not ok:
        raise ValueError(description)


def canonical(data):
    return (json.dumps(data,sort_keys=True,indent=2)+'\n').encode('utf8')


def no_duplicates(pairs):
    out={}
    for key,value in pairs:
        require(key not in out,'Duplicate JSON property')
        out[key]=value
    return out


def plain(path,directory=False):
    info=path.lstat()
    require(not getattr(info,'st_file_attributes',0)&stat.FILE_ATTRIBUTE_REPARSE_POINT,
            'Refuse redirected file or directory')
    if directory:
        require(stat.S_ISDIR(info.st_mode),'Expected a plain directory')
    else:
        require(stat.S_ISREG(info.st_mode) and info.st_nlink==1,'Expected one ordinary file')
    return path


def private_file(path,base):
    root=plain(base,True).resolve(strict=True)
    value=path.absolute()
    require(value.is_relative_to(root) and '..' not in value.parts,'Use a local private build')
    for parent in value.parents:
        if parent==root:break
        plain(parent,True)
    require(value.resolve(strict=True)==value,'Use the original private build')
    return plain(value)


def document(path):
    require(plain(path).stat().st_size<=1024*1024,'Unexpected metadata size')
    return json.loads(path.read_bytes(),object_pairs_hook=no_duplicates)


def payload(path,*,installed_sha512=None,retain=False):
    """One pass over the same open file for both digests and the guest's immutable response."""
    before=plain(path).lstat()
    def same(st):
        require(os.path.samestat(before,st) and st.st_nlink==1 and st.st_size==before.st_size and
                st.st_mtime_ns==before.st_mtime_ns,'Private file changed during verification')
    if retain:
        require(installed_sha512 is not None and 0<before.st_size<=192*1024**2,
                'Only retain one bounded installed update')
    sha256=hashlib.sha256()
    sha512=hashlib.sha512() if installed_sha512 is not None else None
    count=0
    body=None
    with path.open('rb') as f:
        same(os.fstat(f.fileno()))
        if retain:
            body=f.read(before.st_size+1)
        for chunk in ((body,) if retain else iter(lambda:f.read(256*1024),b'')):
            count+=len(chunk)
            require(count<=before.st_size,'Private file grew during verification')
            sha256.update(chunk)
            if sha512 is not None:sha512.update(chunk)
        same(os.fstat(f.fileno()))
    same(plain(path).lstat())
    require(count==before.st_size,'Truncated private payload')
    if sha512 is not None:
        require(base64.b64encode(sha512.digest()).decode()==installed_sha512,'Installer SHA-512 mismatch')
    return dict(bytes=count,sha256=sha256.hexdigest()),body


def record(path):
    return payload(path)[0]


def verify_manifest(lane,raw,info):
    name=CHANNELS[lane][1]
    require(len(raw)<16384 and info['name']==name and type(info['bytes']) is int and info['bytes']>0,
            'Unexpected payload identity')
    if lane=='portable':
        require(json.loads(raw,object_pairs_hook=no_duplicates)==dict(
                version=BUILD,sourceRevision=info['sourceRevision'],filename=name,path=name,
                sha256=info['sha256'],size=info['bytes']),'Unexpected portable manifest')
        return
    # Match the entire tagged builder serialization. Do not reinterpret or
    # rewrite YAML, allow duplicate fields, add mirror URLs or inline a map.
    body=raw.decode('ascii').replace('\r\n','\n')
    value=info['sha512']
    size=info['bytes']
    expected=(f'version: {BUILD}\nfiles:\n  - url: {name}\n    sha512: {value}\n'
              f'    size: {size}\npath: {name}\nsha512: {value}\nreleaseDate: ')
    require(body.startswith(expected) and
            re.fullmatch(r"'\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}Z'\n",body[len(expected):]),
            'Unexpected installed manifest')


def inventory(root):
    result={}
    plain(root,True)
    require(sorted(p.name for p in root.iterdir())==sorted([*CHANNELS,'review.json']),
            'Unexpected private handoff contents')
    for lane,files in CHANNELS.items():
        child=plain(root/lane,True)
        require(sorted(p.name for p in child.iterdir())==sorted(files),
                f'Check {lane} files. Extra files and block maps are refused')
        result[lane]={name:record(child/name) for name in files}
    return result


def verify(root,expected):
    require(inventory(root)==expected['channels'],'Private file hash mismatch')
    receipt=plain(root/'review.json')
    require(receipt.stat().st_size<65536 and receipt.read_bytes()==canonical(expected),
            'Unexpected private handoff receipt')


def _review(target,paths,retain):
    pair=document(private_file(target/'native-package.json',target))
    require(pair['release'] is False and pair['target']=='x86_64-pc-windows-gnu','Private Windows pair required')
    require(pair['name']==f'utm5-private-x86_64-pc-windows-gnu-{pair["sha256"][:16]}.zip','Different native file')
    require(record(private_file(target/pair['name'],target))==
            dict(bytes=pair['archiveBytes'],sha256=pair['sha256']),'Different native package')
    info={}
    files={}
    channels={}
    guest=None
    for lane,(manifest,name) in CHANNELS.items():
        path=private_file(paths[lane],target)
        meta=document(path)
        require(path.name=='assembly.json' and meta['lane']=='windows-'+lane and
            meta['testOnly'] is True and meta['publicUpdateEnabled'] is False and
            meta['privateUpdateUrl']==OFFLINE and meta['hostBase']==TAG and
            meta['distributionVersion']==BUILD and meta['pairSha256']==pair['sha256'] and
            meta['pairManifest']==pair['manifestSha256'] and meta['name']==name,
            'Expected a private compatibility rehearsal for this native build')
        source=meta['privateSource']
        verify_identity(source)
        require(source['revision']==meta['sourceRevision'] and
                source['source']==f'utm-source-{source["sha256"][:16]}.zip',
                'Different private source')
        info[lane]=meta
        package=private_file(path.parent/name,target)
        index=private_file(path.parent/manifest,target)
        require(index.stat().st_size<16384,'Unexpected manifest size')
        raw=index.read_bytes()
        verify_manifest(lane,raw,meta)
        checksum=None
        if lane=='installed':
            require(meta['appId']==APP_ID and meta['installerExecuted'] is False and meta['registrationTested'] is False,
                    'Different installation identity')
            checksum=meta['sha512']
        entry,body=payload(package,installed_sha512=checksum,retain=retain and lane=='installed')
        require(entry==dict(bytes=meta['bytes'],sha256=meta['sha256']),'Payload hash mismatch')
        if body is not None:guest=(raw,body,meta)
        files[lane]=[index,package]
        channels[lane]={manifest:dict(bytes=len(raw),sha256=hashlib.sha256(raw).hexdigest()),name:entry}
    for key in ['privateSource','bridgeModules','files','version','loader','arch']:
        require(info['installed'][key]==info['portable'][key],'Compatibility packages are not from the same inputs')
    require(record(private_file(target/source['source'],target))==dict(bytes=source['bytes'],sha256=source['sha256']),
            'Different source archive')
    result=dict(format='utm.private.channels.1',publishable=False,registration=False,blockmaps=False,
                distributionVersion=BUILD,sourceSha256=source['sha256'],sourceRevision=source['revision'],
                pairSha256=pair['sha256'],channels=channels)
    return files,result,guest


def review(target,paths):
    files,result,_=_review(target,paths,False)
    return files,result


def guest_snapshot(target,paths):
    _,result,guest=_review(target,paths,True)
    require(guest is not None,'Missing reviewed installed payload')
    return result,guest


def stage(target,paths,verify_only=False):
    files,result=review(target,paths)
    identifier=hashlib.sha256(canonical(result)).hexdigest()
    out=target/('private-legacy-handoff-'+identifier[:16])
    if not verify_only and not os.path.lexists(out):
        # Recheck every byte after copying. Rename within the same volume.
        # A failed staging attempt never replaces a prior handoff.
        with tempfile.TemporaryDirectory(prefix='private-delivery-',dir=target) as tmp:
            created=Path(tmp)/'candidate'
            created.mkdir()
            for lane,inputs in files.items():
                (created/lane).mkdir()
                for file in inputs:
                    shutil.copyfile(file,created/lane/file.name)
            (created/'review.json').write_bytes(canonical(result))
            verify(created,result)
            require(not os.path.lexists(out),'Concurrent handoff creation')
            created.rename(out)
    verify(out,result)
    return out,identifier


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for name in CHANNELS:
        p.add_argument('--'+name,type=Path,required=True)
    p.add_argument('--verify',action='store_true')
    args=p.parse_args()
    base=Path('target').absolute()
    require(Path('bridge/assemble.py').is_file() and base.is_dir(),'Run from next')
    out,digest=stage(base,{name:getattr(args,name) for name in CHANNELS},args.verify)
    print('Verified private offline handoff',out.name,digest)
    print('Separate manifests, full NSIS transfer, no map or redirect. Nothing published.')


if __name__=='__main__':
    main()
