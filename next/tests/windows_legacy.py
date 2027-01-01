"""Sequential private version-skipping regression. No registration or public feed.

Consumes exact release downloads. The starting installers are only unpacked.
The only NSIS execution uses tests/nsis_payload.py's guarded file-only script.
"""
import argparse
import json
import os
from pathlib import Path as P
import re
import shutil
import subprocess
import sys
import tempfile

from legacy_sources import SOURCES, CHANNEL_ARTIFACTS, hash_file, require, selected_downloads
from legacy_lineage import check_record
from interactive_bridge import check_assembly
from legacy_shortcuts import MAKENSIS

HERE=P(__file__).resolve().parent
NEXT=HERE.parent
ROLES=tuple(CHANNEL_ARTIFACTS)
SEVEN='223b873c50380fe9a39f1a22b6abf8d46db506e1c08d08312902f6f3cd1f7ac3'


def inputs(args):
    current=json.loads((NEXT/'target/native-package.json').read_bytes())
    require(current['release'] is False and current['target']=='x86_64-pc-windows-gnu','Expected a private GNU pair')
    parts={}
    for lane in ROLES:
        path=getattr(args,lane).resolve(strict=True)
        record,package=check_assembly(path)
        require(record['lane']=='windows-'+lane and record['testOnly'] is True
                and record['publicUpdateEnabled'] is False and record['privateSource']['upstream'] is False,
                'Use an unregistered private fixture')
        require(record['pairSha256']==current['sha256'] and record['pairManifest']==current['manifestSha256']
                and package.stat().st_size==record['bytes'],'Package differs from the current native pair')
        parts[lane]=(record,path)
    a,b=[parts[lane][0] for lane in ROLES]
    require(all(a[k]==b[k] for k in ['privateSource','sourceRevision','distributionVersion','files','bridgeModules']),
            'Different source, host or program. Assemble both lanes from one source.')
    files=selected_downloads(args)
    require(hash_file(args.makensis).hexdigest()==MAKENSIS,'Use the reviewed NSIS compiler')
    require(hash_file(args.seven).hexdigest()==SEVEN,'Use the reviewed 7-Zip extractor')
    return parts,files


def confirm_download(lines,version,lane,app):
    results=[json.loads(row) for row in lines if row.startswith('{')]
    installed=lane=='installed'
    expected=['ok','digest']+(['publisher'] if installed else [])
    require([r['case'] for r in results]==expected,'Missing, repeated or reordered updater checks')
    key='/latest.yml' if installed else '/portable-latest.json'
    for row in results:
        require((row['from'],row['lane'],row['to'])==(version,lane,app['distributionVersion'])
                and row['sha256']==app['sha256'] and row['originalMain']==SOURCES[version]['main']
                and row['observer']==hash_file(HERE/'archived-updater.cjs').hexdigest(),'Wrong archived program or probe')
        status='downloaded' if row['case']=='ok' else 'error'
        states=(['checking'] if installed else [])+['available','downloading',status]
        require(row['status']==status and row['states']==states,'Unexpected archived update state')
        requests=row['requests']
        require(requests[0]==key and requests.count('/'+app['name'])==1 and all(
            path in (key,'/'+app['name'],'/'+app['name']+'.blockmap') for path in requests),
            'Unexpected private request')
        if status=='downloaded':
            require(row['digest']==app['sha256'] and row['bytes']==app['bytes'],'Different downloaded package')
            if not installed:require(row['files']==app['portableFiles'],'Wrong portable inventory')
        else:
            reason=('ERR_UPDATER_INVALID_SIGNATURE' if row['case']=='publisher' else
                    'ERR_CHECKSUM_MISMATCH' if installed else 'portable digest')
            require(reason in row['reasons'] and 'digest' not in row,'Unexpected reason for refusal')
    return dict(electron=results[0]['electron'],checks=expected)


def confirm_transfer(lines,version,lane,app):
    evidence=[json.loads(row.split('Historical origin ',1)[1]) for row in lines if row.startswith('Historical origin ')]
    require([r['op'] for r in evidence]==['seed','retained','return'] and
            all(r['version']==version and r['values']==6 and r['isolated'] and r['separatePort'] and
                r['digest']==evidence[0]['digest'] and re.fullmatch('[a-f0-9]{64}',r['digest']) for r in evidence),
            'Missing or changed prior-origin records')
    report='\n'.join(lines)
    checks=['Normal host passed windows-'+lane+' '+app['sha256'],
            'Tagged names, target, retired key and explicitly chosen saved binding survived.',
            'Interrupted native start diagnosed.', 'Changed staged snapshot refused',
            'Revoke approval','Stay in 4.x', 'explicit approval, two native openings, editable undo, restart, revoke, legacy retention, exact recovery']
    if lane=='portable':
        checks+=['Private version jump from real '+version+' to '+app['distributionVersion'],
                 'Using exact packaged '+version+' portable helper',
                 'independent complete legacy recovery copy verified.']
    else:
        checks+=['Isolated file-only NSIS exercise from '+version+' to '+app['distributionVersion'],
                 'interrupt recovery and missing sentinel passed',
                 'Exact old provider, private loopback override and unchanged cache identity and publisher policy verified.',
                 'Duplicate blocked, exact rollback, both disposable links resolve before and after.']
    for msg in checks:require(msg in report, 'Missing test marker '+msg)
    return dict(separateOriginDenied=True,priorOriginValues=evidence[0]['values'],profileDigest=evidence[0]['digest'],
                route='file-only NSIS' if lane=='installed' else 'tagged portable helper',
                restored=True,registered=False)


def run(args):
    import psutil
    require(sys.platform=='win32' and __debug__ and P.cwd()==NEXT,'Run from next on Windows with assertions.')
    require(re.fullmatch('[a-z0-9][a-z0-9-]{0,32}',args.label),'Use a short lower-case run label.')
    output=NEXT/'studio/target'
    require(not output.is_symlink() and output.resolve()==output,'Unexpected output directory')
    parts,files=inputs(args)
    native=parts['portable'][0]['pairSha256']
    source=parts['portable'][0]['privateSource']['sha256']
    lineage=NEXT/'target'/('legacy-lineage-'+args.label+'.json')
    stem='-'+args.label+'-bound.log'
    versions=[args.version] if args.version else list(SOURCES)
    lanes=[args.lane] if args.lane else list(ROLES)
    report=[]
    env=dict(os.environ,PYTHONUTF8='1',PYTHONDONTWRITEBYTECODE='1',UEM_TEST_NO_GLOBAL_UEFN_PROBE='1')

    def execute(name,cmd,confirm):
        file=output/(name+stem)
        if args.verify or (args.resume and file.exists()):
            require(file.is_file() and not file.is_symlink(),'Missing original result '+file.name)
        else:
            require(not file.exists(),'Recorded already. Verify or use a fresh label for '+file.name)
            require(psutil.virtual_memory().available>=7*2**30 and
                    min(shutil.disk_usage(p).free for p in [output,tempfile.gettempdir()])>=20*2**30,
                    'Resource floor reached. Defer this phase.')
            print('Testing',name,flush=True)
            # Only completed, validated steps get a final name. Failed logs
            # are retained separately so that --resume cannot mistake a
            # complete-looking traceback for a successful process exit.
            with tempfile.NamedTemporaryFile(prefix=file.stem+'-',suffix='.pending',
                                             dir=output,delete=False) as f:
                pending=P(f.name)
                subprocess.run([sys.executable,'-u','-B',*cmd],cwd=NEXT,env=env,check=True,
                               stdout=f,stderr=subprocess.STDOUT)
            confirm(pending.read_text('utf-8-sig').splitlines(),version,lane,record)
            pending.rename(file)
        lines=file.read_text('utf-8-sig').splitlines()
        result=confirm(lines,version,lane,record)
        report.append(dict(version=version,lane=lane,sha256=record['sha256'],evidence=file.name,
                           evidenceSha256=hash_file(file).hexdigest(),**result))
        print('Pass',name,flush=True)

    if not args.version and not args.lane and not args.transfer_only and not args.download_only:
        if not args.verify and not (args.resume and lineage.is_file()):
            line=subprocess.check_output([sys.executable,'-B',HERE/'legacy_lineage.py','--assembly',parts['portable'][1]],
                                         cwd=NEXT,env=env)
            with lineage.open('xb') as f:f.write(line)
        require(lineage.is_file() and not lineage.is_symlink(),'Missing original lineage')
        check=json.loads(lineage.read_bytes())
        check_record(check,parts['portable'][0])
    for version in versions:
        short=version.replace('.','')
        for lane in lanes:
            record,path=parts[lane]
            original=files[version,lane]
            if not args.transfer_only:
                execute(short+'-archived-'+lane,[HERE/'archived_updater.py',path,original,'--seven',args.seven],
                        confirm_download)
            if not args.download_only:
                common=['--plugin','--tagged-custom','--faults','--profile-roundtrip']
                if lane=='portable':
                    execute('skip-'+short,[HERE/'portable_normal.py',path,original,*common],confirm_transfer)
                else:
                    execute('nsis-skip-'+short,[HERE/'nsis_payload.py',path,original,args.seven,args.makensis,
                                                '--interactive',*common],confirm_transfer)
    result=dict(format='utm.legacy.run.1',sourceSha256=source,nativeSha256=native,
                registered=False,publicUpdate=False,programs=report)
    if len(report)==12:
        result['lineageSha256']=hash_file(lineage).hexdigest()
        record=NEXT/'target'/('legacy-rehearsal-'+args.label+'.json')
        body=(json.dumps(result,indent=2)+'\n').encode()
        if record.exists():require(record.read_bytes()==body,'Archived results changed')
        else:
            with record.open('xb') as f:f.write(body)
        print(record.name,hash_file(record).hexdigest())
    print('Verified',len(report),'steps with no shell registration or live installer execution.')


if __name__=='__main__':
    cli=argparse.ArgumentParser(description=__doc__)
    for option in ['portable','installed','seven','makensis']:
        cli.add_argument('--'+option,type=lambda p:P(p).resolve(strict=True),required=True)
    for v in SOURCES:
        cli.add_argument('--v'+v.replace('.',''),type=P)
    cli.add_argument('--label',required=True)
    cli.add_argument('--version',choices=SOURCES)
    cli.add_argument('--lane',choices=ROLES)
    restart=cli.add_mutually_exclusive_group()
    restart.add_argument('--resume',action='store_true',help='Recheck prior successful evidence and run missing steps.')
    restart.add_argument('--verify',action='store_true',help='Review complete logs without launching the archived clients.')
    actions=cli.add_mutually_exclusive_group()
    actions.add_argument('--download-only',action='store_true')
    actions.add_argument('--transfer-only',action='store_true')
    run(cli.parse_args())
