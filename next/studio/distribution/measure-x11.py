"""Run only in a private X11 session. Args: extracted candidate directory and evidence directory."""
import hashlib,json,os,subprocess,sys,tempfile,time
from pathlib import Path
from process_metrics import cpu_fields, cpu_interval, cpu_sample, summarize
app,out=map(lambda s:Path(s).resolve(),sys.argv[1:])
out.mkdir(exist_ok=True)
if sys.platform != 'linux' or os.getuid() == 0 or not __debug__:
    raise SystemExit('Requires an ordinary Linux desktop user with assertions enabled')
ticks=os.sysconf('SC_CLK_TCK')
def package_id():
    return {name:hashlib.sha256((app/name).read_bytes()).hexdigest()
            for name in ('SHA256SUMS','native/UTM-RELEASE.json','native/utm-desktop','utm-studio')}
identity=package_id()
def call(*cmd):
    return subprocess.check_output(cmd,timeout=15)
def sample(pid, start, memory):
    if not (Path('/proc',str(pid),'exe')).samefile(app/'native/utm-desktop'):
        raise RuntimeError('Wrong desktop process')
    parents={}
    for row in call("ps","-e","-o","pid=,ppid=").splitlines():
        child,parent=map(int,row.split())
        parents.setdefault(parent,[]).append(child)
    rows=[]
    def visit(p, parent=None):
        root=Path('/proc',str(p))
        before=cpu_fields((root/'stat').read_text(),p,parent)
        name=(root/'comm').read_text().strip()
        stats={}
        if memory:
            stats={line.split(':')[0]:int(line.split()[1]) for line in (root/'smaps_rollup').read_text().splitlines() if line.startswith(('Pss:','Rss:'))}
        now=cpu_fields((root/'stat').read_text(),p,parent)
        if now['start_ticks'] != before['start_ticks']:
            raise RuntimeError('Process changed during observation')
        rows.append(dict(pid=p,name=name,**stats,**now))
        for child in parents.get(p,[]):visit(child, p)
    visit(pid)
    return rows,cpu_sample(rows,time.monotonic()-start,ticks)
results=[]
for i in range(1,4):
    with tempfile.TemporaryDirectory(prefix='utm-x11-') as tmp:
        env=dict(os.environ,HOME=tmp,GDK_BACKEND='x11')
        for key in ['XDG_STATE_HOME','XDG_DATA_HOME','XDG_CONFIG_HOME','XDG_CACHE_HOME']:
            env[key]=tmp+'/'+key
        start=time.monotonic()
        with subprocess.Popen([app/'utm-studio','--example'],cwd=tmp,env=env) as p:
            try:
                win=call('xdotool','search','--sync','--onlyvisible','--pid',str(p.pid),'--name','UEFN Transaction Manager').splitlines()[0].decode()
                mapped=time.monotonic()-start
                while time.monotonic()-start<30:
                    raw=call('import','-window',win,'-depth','8','gray:-')
                    if raw and max(raw)-min(raw)>100 and sum(x>100 for x in raw)>5000:break
                    time.sleep(.1)
                else:raise RuntimeError('No nonblank capture')
                paint=time.monotonic()-start
                time.sleep(10)
                idle_tree,first=sample(p.pid,start,False)
                time.sleep(5)
                tree,last=sample(p.pid,start,True)
                record=dict(trial=i,window_s=round(mapped,3),nonblank_s=round(paint,3),
                            sample_s=last['sample_s'],processes=tree,idle_start=idle_tree,
                            idle_start_s=first['sample_s'],cpu=cpu_interval(first,last),
                            pss_kib=sum(r['Pss'] for r in tree),rss_kib=sum(r['Rss'] for r in tree))
                print(json.dumps(record),flush=True)
                results.append(record)
                call('import','-window',win,str(out/f'example-{i}.png'))
                assert p.poll() is None
            finally:
                if p.poll() is None:p.terminate()
                try:p.wait(timeout=8)
                except subprocess.TimeoutExpired:p.kill()
summary=summarize(results)
assert package_id()==identity
with (out/'metrics.json').open('x',encoding='utf-8') as f:
    json.dump(dict(format='utm.linux.metrics.2',package=identity,trials=results,median=summary),f,indent=2)
print('Median',summary)
