"""Reconcile private manual-download observations offline. Never execute code from an archive."""
import argparse
import json
from pathlib import Path
import sys

import candidate as c
from candidate import PIN, parse, read, require, sha
import downloads
import manual as m
import manual_check as checks
import windows_manual as win

sys.path.insert(0, str(c.NEXT / 'tests'))
from paired_metrics import summarize

LINUX = ('cli','x11','agent-x11','wayland','measure')
WINDOWS = ('cli',*win.CASES,'measure')


def require_equal(actual,expected,reason):
    # Distinguish JSON numbers and booleans, and refuse nonfinite values.
    def encode(value):
        return json.dumps(value,sort_keys=True,allow_nan=False,separators=(',',':'))
    require(encode(actual)==encode(expected),reason)


def cli(data,record,source,windows):
    sdk = data['stdioSdk']
    require(sdk in (None,'1.32.1'),'Unexpected CLI SDK')
    template = checks.recipe(source, 'powershell' if windows else 'sh')
    example = dict(catalog=sha(source[m.SAMPLE+'catalog.json']),guideSha256=sha(template.encode()),
                   firstGrant=1,firstSpend=750,ownerReason='already_owned',ownerGrant=0,ownerSpend=0,
                   matched=3,newlyAffected=2,unaffected=1,projectWrites=False,realTransactions=False)
    updates = dict(manifest=record['nativeManifest'],files=record['baseline']['files']+1,
                   bytes=record['unpackedNativeBytes'],projectWrites=False,verified=True,signatureVerified=False,
                   reused=True,selected=True,damagedValid=False,rollbackSequence=2,emptyAfterRollback=True)
    require_equal(data,dict(example=example,updates=updates,agent=True,catalogReview=True,
                            stdioSdk=sdk,userMenuTest=not windows),'Missing example, agent or rollback results')
    return dict(stdioSdk=sdk,example=example)


def sdk(phase,data):
    expected = dict(sdk='1.32.1',case=phase,revoked=True)
    if phase=='absent':
        expected.update(mutationRefused=True)
    else:
        require(downloads.digest(data['revisionSha256']),'Missing SDK revision digest')
        expected.update(revisionSha256=data['revisionSha256'])
        if phase in ('standard','custom'):
            expected.update(price=650,recorded=12,replayed=12,customTarget=phase=='custom')
        elif phase=='first':
            expected.update(price=750)
        elif phase=='migration':
            require(type(data['price']) is int and 0<data['price']<=5000,'Missing migrated offer')
            expected.update(price=data['price'],identities=10,retired=6)
    require_equal(data,expected,'Different SDK scenario or missing endpoint revocation')
    return dict(httpSdk=expected['sdk'])


def windows_metrics(data,src):
    legacy = data['legacy']
    old = downloads.existing_clients()['portable']
    require(legacy['sha256']==old['sha256'] and legacy['archiveBytes']==old['bytes'] and
            legacy['unpackedBytes']>old['bytes'] and downloads.digest(legacy['originalMain']) and
            downloads.digest(legacy['isolatedMain']) and legacy['isolatedMain']!=legacy['originalMain'],
            'Expected the isolated 4.6.1 baseline')
    require(data['observer']==sha(src['next/studio/benchmark-ready.ps1']) and
            data['runner']==sha(src['next/studio/benchmark.py']) and
            data['fixture']==sha(src['next/tests/static.fixture']),'Different observer, runner or catalog')
    win.complete(data['samples'])
    medians = summarize(data['samples'])
    require_equal(data['medians'],medians,'Medians differ from the 12 paired starts')
    return dict(launches=12,medians=medians)


def frames(directory,names):
    captures = {name:read(directory/name,16*2**20) for name in names}
    require(all(body.startswith(b'\x89PNG\r\n\x1a\n') for body in captures.values()),'Expected PNG observations')
    return {key:sha(value) for key,value in captures.items()}


def linux(phase,data,src,layout,directory):
    if phase=='agent-x11':
        expected = checks.agent_result(directory,src)
    elif phase=='x11':
        images = frames(directory,('menu.png','menu-shortcuts.png'))
        require(len(set(images.values()))==2,'Expected separate menu views')
        expected = dict(menuId=m.LINUX_ID,repaired=True,statePreserved=True,captures=images)
    elif phase=='wayland':
        log = read(directory/'weston.log')
        require(log,'Missing private compositor log')
        expected = dict(weston=True,accessibleOffers=True,accessibleStorePreview=True,westonLogSha256=sha(log))
    else:
        expected = checks.metric_summary(read(directory/'metrics.json'),layout)
        expected['captures'] = frames(directory,('example-1.png','example-2.png','example-3.png'))
    require_equal(data,expected,'Mismatch in private '+phase+' observations')
    return ({key:expected[key] for key in ('median','freshProfiles','stableCpuIntervals')}
            if phase=='measure' else {})


def collect(record,source,phases,layout=None):
    windows = 'windows' in record['target']
    expected = WINDOWS if windows else LINUX
    archive = record['identical'][record['name']]
    native = archive if windows else record['identical'][m.PREFIX+'-Linux-x86_64-native.tar.xz']
    seen = {}
    for pin, directory in phases:
        require(directory.is_dir() and directory.resolve(strict=True)==directory.absolute(),
                'Use the original private observation directory')
        raw = read(directory/'phase.json')
        require(sha(raw)==pin,'Phase digest differs from the independent run log')
        report = parse(raw)
        phase = report['phase']
        require(phase in expected and phase not in seen,'Unexpected, incomplete or repeated phase')
        common = dict(phase=phase,source=PIN['sha256'],original=record['original'],archive=archive,
                      review=record['reviewSha256'])
        if windows and phase!='cli':
            common.update(format='utm.qa.windows-manual.1',driver=sha(source['scripts/utm5-release/windows_manual.py']),
                          registered=False,production=False,binaryFiles=record['binaries'],
                          archiveBytes=record['archiveBytes'],unpackedBytes=record['unpackedNativeBytes'])
        else:
            common.update(format='utm.qa.manual.1',driver=sha(source['scripts/utm5-release/manual_check.py']),
                          execution=True,publication=False,target=record['target'],native=native,
                          nativeManifest=record['nativeManifest'])
        data = report.pop('result')
        require_equal(report,common,'Different package, source, driver or execution identity')
        if phase=='cli':
            result = cli(data,record,source,windows)
        elif windows:
            result = windows_metrics(data,source) if phase=='measure' else sdk(phase,data)
        else:
            result = linux(phase,data,source,layout,directory)
        seen[phase] = dict(phaseSha256=pin,**result)
    missing = [phase for phase in expected if phase not in seen]
    return dict(format='utm.manual.observations.1',source=PIN['sha256'],target=record['target'],
                archive=archive,review=record['reviewSha256'],phases=seen,missing=missing,
                registeredInstallChecked=False,editorChecked=False,publicationAuthorized=False)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('archive',type=Path)
    p.add_argument('--comparison',type=Path,required=True)
    p.add_argument('--comparison-sha256',required=True)
    p.add_argument('--phase',nargs=2,action='append',metavar=('SHA256','DIRECTORY'),required=True)
    p.add_argument('--source',type=Path,default=c.TARGET/PIN['archive'])
    p.add_argument('--extracted',action='store_true')
    args=p.parse_args()
    source=c.source(args.source,checkout=not args.extracted,extracted=args.extracted)
    raw=read(args.comparison)
    kind='windows' if args.archive.name==m.WINDOWS_NAME else 'linux'
    asset=downloads.asset(kind,raw,args.comparison_sha256,args.archive,source)
    layout=None
    if kind=='linux':
        data=read(args.archive,32*2**20)
        require(sha(data)==asset['sha256'],'Changed desktop archive')
        layout=c.entries(data,False,prefix=m.LINUX_NAME+'/',executable=m.delivery.EXEC)
    index=collect(parse(raw),source,[(key,Path(directory)) for key,directory in args.phase],layout)
    print(json.dumps(index,indent=2,sort_keys=True,allow_nan=False))
    if index['missing']:
        raise SystemExit(1)


if __name__=='__main__':
    main()
