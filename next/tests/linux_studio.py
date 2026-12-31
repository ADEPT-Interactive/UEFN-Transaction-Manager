"""Exercise the real embedded renderer in a disposable user directory, one window at a time.
Requires a non-root Linux graphical session. No editor, external requests or browser automation."""
import argparse,json,os,re,shutil,subprocess,tempfile,time
from pathlib import Path as P
from replay import prepare
NEXT=P(__file__).resolve().parents[1]
from studio_modes import COMMON as MODES

def failure_stage(rows):
    # Report only stages owned by the synthetic renderer. Never dump a raw
    # browser receipt, project path, URL or the agent's loopback address.
    labels=[s for r in rows if r.get('capture') and
            re.fullmatch(r'[a-z0-9-]{1,50}',s:=str(r.get('label','')))]
    info={'last':labels[-3:],'events':len(rows)}
    for row in rows:
        if row.get('error'):
            reason=str(row['error'])
            code=(NEXT/'studio/src/acceptance.js').read_text('utf-8')
            info['assertion']=reason if reason in code and len(reason)<130 else 'renderer check'
            info['location']=re.findall(r':(\d{1,6}:\d{1,5})\b',str(row.get('stack','')))[:5]
            break
        if row.get('overflow'):
            info['overflow']=[str(key)[:60] for key,_,_ in row['overflow']
                              if re.fullmatch(r'[-A-Za-z0-9_ ]+',str(key))]
            break
    return json.dumps(info)

def verify_saved(mode,rows):
    if mode=='themefailure':
        if [r for r in rows if r.get('themeRefused')]!=[dict(themeRefused=True,preview='light',retained='dark')]:
            raise RuntimeError('Missing refused appearance write and rollback')
    if mode.startswith('matrixpages'):
        proof=[r for r in rows if r.get('matrixPages')]
        expected=['first-page','selection','all-pages','complete','saved-search']
        if (proof!=[dict(matrixPages=3,grid=238,optional=13,search=3,added=63,combined=64,undo=63,
                        preservedScenario=True,unchangedDraft=True)]
                or [r['label'] for r in rows if r.get('capture')]!=expected):
            raise RuntimeError('Incomplete multi-page selection and saved-check proof')
    if mode in ('lab','labcompact','labmedium'):
        required={'matrix-grid','matrix','matrix-available','matrix-owned','matrix-pick','matrix-review','matrix-saved','matrix-blocked','matrix-light','matrix-pick-light'}
        if not required.issubset({r['label'] for r in rows if r.get('capture')}):
            raise RuntimeError('Missing matrix replay or grouped save proof')
    if mode not in ('saved','savedcompact'):return
    proof=[r for r in rows if r.get('savedChecks')]
    if proof!=[dict(savedChecks=True,impact=True,accepted=1,changed=2,edits=1,matched=3,repeatStore=True,restored=3)]:
        raise RuntimeError('Missing saved-check comparison, change, undo or exact storefront replay')
    expected=['empty','record','import','matched','batch-impact','projected-result','restoring','draft-impact','price-change','confirm','impact-groups','light','restored','route','full-impact']
    if [r['label'] for r in rows if r.get('capture')]!=expected:
        raise RuntimeError('Incomplete saved-check visual record')

def test(exe,mode,backend,output,native=False):
    with tempfile.TemporaryDirectory(prefix='utm-linux-ui-') as temp:
        root=P(temp)
        keep=('DISPLAY','WAYLAND_DISPLAY','XDG_RUNTIME_DIR','XAUTHORITY','DBUS_SESSION_BUS_ADDRESS','LANG','LC_ALL','PATH','GSETTINGS_BACKEND')
        env={k:os.environ[k] for k in keep if k in os.environ}
        auth=P.home()/'.Xauthority'
        if backend=='x11' and 'XAUTHORITY' not in env and auth.is_file():env['XAUTHORITY']=str(auth)
        for key in ['HOME','TMPDIR','UEM_AGENT_HOME','XDG_STATE_HOME','XDG_CACHE_HOME','XDG_DATA_HOME','XDG_CONFIG_HOME']:
            env[key]=str(root)
        # WebKit subprocesses can still populate Mesa's disk cache after the
        # owned app exits. Keep this instrumented run's shader cache in memory.
        env.update(GDK_BACKEND=backend,UTM_STUDIO_TEST=mode,UTM_TEST_EXIT='1',UEM_TEST_NO_GLOBAL_UEFN_PROBE='1',
                   MESA_SHADER_CACHE_DISABLE='true')
        args=[exe]
        if mode.startswith(('developer','artwork','drafts','shared')):
            descriptor=prepare(root)
            args.append(descriptor)
            if mode=='shared':
                import shared_session
                shared_session.prepare(root)
            if mode.startswith('artwork'):
                from tagged_icons import fixture, inventory
                before=fixture(root)
                shutil.copyfile(NEXT.parent/'electron/assets/adept-insignia.png',root/'UTM-Studio/artwork.png')
        elif mode.startswith('settings'):
            from update_fixture import prepare as packages,packaged
            env['UTM_TEST_MANIFEST_SHA']=(packaged if native else packages)(root)
            print('desktop update', 'native' if native else 'fixture',env['UTM_TEST_MANIFEST_SHA'],flush=True)
            args.append('--example')
        elif mode.startswith('incoming'):
            from incoming_fixture import prepare as drops
            drops(root)
            args.append('--example')
        elif mode=='themefailure':
            (root/'UTM-Studio/studio.json').mkdir(parents=True)
            args.append('--example')
        elif mode.startswith('matrixpages'):
            from matrix_fixture import prepare as multi_page
            args.append(multi_page(root))
        elif mode.startswith('checks'):
            from validation_fixture import prepare as invalid
            args.append(invalid(root))
        elif mode!='ui':args.append('--example')
        if mode.startswith('guides'):
            from guide_history import rehearsal
            rehearsal(root)
        out=output/(backend+'-'+mode)
        start=time.monotonic()
        with out.with_suffix('.log').open('xb') as logfile:
            proc=subprocess.Popen(args,env=env,cwd=root,stdout=logfile,stderr=logfile,start_new_session=True)
            try:
                if mode=='shared':
                    proof=shared_session.verify(root)
                    out.with_suffix('.peer.json').write_text(json.dumps(proof,sort_keys=True))
                proc.wait(timeout=120)
            except subprocess.TimeoutExpired:
                proc.terminate()
                try:proc.wait(timeout=8)
                except subprocess.TimeoutExpired:proc.kill();proc.wait()
            finally:
                if proc.poll() is None:
                    proc.terminate()
                    try:proc.wait(timeout=8)
                    except subprocess.TimeoutExpired:proc.kill();proc.wait()
                for filename in ['trace.txt','acceptance.jsonl']:
                    file=root/'UTM-Studio'/filename
                    if not file.is_file():continue
                    if mode=='shared' and filename=='acceptance.jsonl':
                        # The session address is needed only while both clients are active.
                        out.with_suffix('.'+filename).write_bytes(b''.join(
                            line for line in file.read_bytes().splitlines(keepends=True) if b'"localPeer"' not in line))
                    else:shutil.copyfile(file,out.with_suffix('.'+filename))
                for image in (root/'UTM-Studio').glob('view-*.png'):
                    shutil.copyfile(image,out.with_suffix('.'+image.name))
        events=out.with_suffix('.acceptance.jsonl')
        if not events.exists():raise RuntimeError(f'No receipt for {mode}. Inspect {out}.log and {out}.trace.txt')
        rows=[json.loads(s) for s in events.read_text().splitlines()]
        if mode.startswith('guides'):rehearsal(root,True)
        if mode.startswith('artwork'):
            assert inventory(descriptor.parent/'Content')==before,'Original project files changed'
        bad=[r for r in rows if r.get('error') or r.get('overflow')]
        if proc.returncode or not rows or not rows[-1].get('done') or bad:
            raise RuntimeError(f'{backend} {mode} exited {proc.returncode}. {failure_stage(rows)}')
        verify_saved(mode,rows)
        platform=rows[0].get("runtime") or {}
        real=platform.get("backend","").lower()
        if backend not in real or not platform.get("gtk") or not platform.get("engine"):
            raise RuntimeError(f"Unproven display {backend} or runtime version. GTK reported {platform}")
        labels={r['label'] for r in rows if r.get('capture')}
        if not labels:raise RuntimeError("No capture records")
        for label in labels:
            image=out.with_suffix(f'.view-{label}.png')
            if image.stat().st_size<1024 or not image.read_bytes().startswith(b'\x89PNG\r\n\x1a\n'):
                raise RuntimeError(f'Empty or invalid WebKit snapshot {image}')
        print(backend,mode,platform,len(rows),'receipts',rows[0]['width'],rows[0]['height'],'in',round(time.monotonic()-start,1),'s',flush=True)
def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('exe',type=P)
    parser.add_argument('--backend',choices=['x11','wayland'],required=True)
    parser.add_argument('--modes',nargs='+',choices=MODES,default=MODES[:5]+['checks','incoming','settings'])
    parser.add_argument('--out',type=P,required=True)
    parser.add_argument('--all',action='store_true',help='all sizes and modes')
    parser.add_argument('--native',action='store_true',help='verify the packaged pair in the Settings cases')
    args=parser.parse_args()
    if os.getuid()==0:parser.error('Use an existing non-root graphical session. Keep WebKit sandboxing enabled.')
    if not os.getenv('WAYLAND_DISPLAY' if args.backend=='wayland' else 'DISPLAY'):parser.error('Missing selected display')
    args.out.mkdir(mode=0o700,parents=True,exist_ok=False)
    failures=[]
    for name in (MODES if args.all else args.modes):
        try:
            test(args.exe.resolve(strict=True),name,args.backend,args.out,args.native)
        except (RuntimeError, AssertionError) as error:
            if not args.all:raise
            print(f'FAILED {args.backend} {name}: {error}',flush=True)
            failures.append(name)
    if failures:raise RuntimeError('Failed '+args.backend+' modes: '+', '.join(failures))
if __name__=='__main__':main()
