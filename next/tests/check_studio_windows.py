"""Offline check for one Windows Studio capture label. Pillow is a reviewer tool only.
Read the native win32 driver receipts and PNGs. Never open or probe a live window.
"""
import argparse, hashlib, json, re, sys
from pathlib import Path as P
from PIL import Image
from linux_studio import verify_saved
from studio_modes import COMMON as MODES, WINDOWS_ONLY as WIN, WINDOWS_BENCH

ROOT=P(__file__).resolve().parents[1]
EXPECTED={
    ('ui','invalid'):'Set a price from 50 to 5,000 V-Bucks in steps of 50.',
    **{(m,'preserved'):'catalog.bundles[0].items[1] must be a reference to an offer or bundle.'
        for m in ['incoming','incomingcompact']},
    **{(m,'batch-invalid'):'Weekend Pass would cost 0 V-Bucks. Keep every price within 50–5,000.'
        for m in ['review','reviewcompact']},
}
def check(label,bench=False):
    assert __debug__ and re.fullmatch('[a-z0-9][-a-z0-9]{0,48}',label)
    base=ROOT/'studio/target'
    def path(s):return base/(label+'-'+s)
    report=dict(label=label,format='utm.capture.review.1',modes={},receiptCount=0,validatedMessages=0,images={})
    def capture(file):
        with Image.open(file) as im:
            im.verify()
        with Image.open(file) as im:
            im.load()
            assert im.format=='PNG' and im.width>300 and im.height>170 and im.convert('RGB').getcolors(32) is None,file
            report['images'][file.name]=dict(width=im.width,height=im.height,sha256=hashlib.sha256(file.read_bytes()).hexdigest())
            return im.size
    errors={}
    modes=WINDOWS_BENCH if bench else [*MODES,*WIN]
    report['scope']='test-bench' if bench else 'complete'
    for mode in modes:
        rows=list(map(json.loads,path(mode+'.jsonl').read_bytes().splitlines()))
        assert rows[-1]==dict(done=True,mode=mode),mode
        verify_saved(mode,rows)
        assert rows[0]['runtime']['backend']=='win32'
        # A late native resize must not turn a standard screenshot into a compact pass.
        viewport=(708,609) if mode.endswith('compact') else (1092,729) if mode.endswith('medium') else None
        if viewport:
            assert all(abs(rows[0][k]-v)<=2 for k,v in zip(('width','height'),viewport)),(mode,rows[0])
        report['receiptCount']+=len(rows)
        item=dict(captures=0,receipts=len(rows),engine=rows[0]['runtime']['engine'])
        for r in rows:
            assert not r.get('error') and not r.get('problems') and not r.get('overflow'),(mode,r.get('label'))
            if r.get('errors'):
                key=(mode,r['label'])
                assert key not in errors
                errors[key]=r['errors']
            if 'access' in r:item['access']=r['access']
            if 'controls' in r:item['controls']=r['controls']
            if 'sharedDraft' in r:
                assert mode=='shared'
                peer=json.loads(path('shared-peer.json').read_bytes())
                assert peer['checkedRevision']==r['sharedDraft']['revision']
                assert all(peer[k] for k in ['legacy','scoped','staleRefused','wrongProjectRefused','foreignCallerRefused','unauthorizedSaveRefused','checksAtVisibleRevision','simulatedPatchReadOnly'])
                assert peer['matrixChecksReplayed']==3
                item['verifiedSharedRevision']=peer['checkedRevision']
            if not r.get('capture'):continue
            assert re.fullmatch('[a-zA-Z0-9-]+',r['label'])
            file=path(mode+'-'+r['label']+'.png')
            size=capture(file)
            assert all(abs(a-b*r['pixelRatio'])<=2 for a,b in zip(size,(r['width'],r['height']))),(mode,file.name,size)
            item['captures']+=1
        assert item['captures']>0
        if mode=='shared':assert item.get('verifiedSharedRevision')
        if mode.startswith('access'):
            assert all(item['controls'].get(key) for key in ('matrix','matrixPick','matrixApproval'))
            assert item['controls'].get('template') and item['access']['forced']==mode.startswith('accesscontrast')
            if mode=='accessscale':assert item['access']['pixelRatio']>=1.5
        report['modes'][mode]=item
    assert errors=={k:v for k,v in EXPECTED.items() if k[0] in modes},errors.keys()
    report['validatedMessages']=len(errors)
    if bench:
        assert {p.name for p in base.glob(label+'-*.png')}==set(report['images'])
        return report
    trace=path('startupdead.log').read_text('utf-8').splitlines()
    assert [s for s in trace if s.startswith('startup ')]==['startup Ping','startup Reload','startup Explain']
    assert 'presented' not in trace
    assert 'dismissed the Windows diagnosis' in path('startupdead-run.log').read_text('utf-8')
    capture(path('startupdead-diagnosis.png'))
    report['modes']['startupdead']=dict(captures=1,diagnosis=True)
    assert {p.name for p in base.glob(label+'-*.png')}==set(report['images'])
    return report
if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('label')
    parser.add_argument('--bench',action='store_true',help='Targeted Test bench evidence only. Cannot produce a full acceptance receipt.')
    args=parser.parse_args()
    if sys.flags.optimize:raise RuntimeError('Enable assertions')
    report=check(args.label,args.bench)
    prefix='windows-bench-' if args.bench else 'windows-captures-'
    out=ROOT/'target'/(prefix+args.label+'.json')
    out.write_text(json.dumps(report,indent=2)+'\n','utf8',newline='\n')
    print('Verified',len(report['modes']),'modes,',report['receiptCount'],'renderer receipts,',
          report['validatedMessages'],'expected validation messages and',len(report['images']),'complete PNGs.')
