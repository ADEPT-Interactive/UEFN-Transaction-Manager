"""Compare visible Windows GUIs on the same disposable 4.x managed project.

Start from next in a normal desktop session with psutil and PowerShell 7.
Read-only archive inputs. The disposable Electron main suppresses only the
automatic update request. Startup and CPU are uninstrumented observer samples.
"""
import argparse,hashlib,json,os,platform,queue,shutil,subprocess,sys,tempfile,threading,time,zipfile
from pathlib import Path as P
import psutil
ROOT=P(__file__).resolve().parent
NEXT=ROOT.parent
sys.path.insert(0,str(NEXT/'tests'))
from native_pair import unpack
from paired_metrics import summarize
ZIP='18c7823eaee9b8ac68b077b3eaf6838a307fd59b5bbc9b6b3af69d7af46d83dc'
SEED=NEXT/'tests/static.fixture'
START=time.perf_counter
def sha(file):
    with file.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()

def legacy_app(path,root):
    assert sha(path)==ZIP and path.stat().st_size==155889071
    with zipfile.ZipFile(path) as z:
        assert not any(P(n).is_absolute() or '..' in P(n).parts or P(n).drive for n in z.namelist())
        size=sum(i.file_size for i in z.infolist())
        z.extractall(root)
    base=root/'UEFN Transaction Manager'
    main=base/'resources/app/dist-electron/main.cjs'
    orig=main.read_bytes()
    before=sha(main)
    call=b'updateManager.check(false)'
    if orig.count(call)!=1:raise RuntimeError('Unknown update flow')
    main.write_bytes(orig.replace(call,b'Promise.resolve()'.ljust(len(call))))
    return base/'UEFN Transaction Manager.exe',dict(sha256=ZIP,archiveBytes=path.stat().st_size,unpackedBytes=size,
          originalMain=before,isolatedMain=sha(main),change='automatic check replaced with resolved promise in temporary copy')

class Observer:
    def __init__(self):
        self.proc=subprocess.Popen(['pwsh','-NoProfile','-NonInteractive','-File',str(ROOT/'benchmark-ready.ps1')],
            stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,encoding='utf8')
        self.output=queue.Queue()
        def read():
            for line in self.proc.stdout:
                self.output.put(json.loads(line))
        threading.Thread(target=read,daemon=True).start()
        assert self.output.get(timeout=30)['kind']=='observer'
    def attach(self,pid):
        self.proc.stdin.write(str(pid)+'\n')
        self.proc.stdin.flush()
    def close(self):
        self.proc.stdin.close()
        try:self.proc.wait(timeout=5)
        except subprocess.TimeoutExpired:self.proc.terminate()

def environment(profile):
    env={k:os.environ[k] for k in ['SystemRoot','SystemDrive','WINDIR','COMSPEC','PROCESSOR_ARCHITECTURE','NUMBER_OF_PROCESSORS','PATHEXT'] if k in os.environ}
    env.update({k:str(profile) for k in ['APPDATA','LOCALAPPDATA','TEMP','TMP','USERPROFILE','HOME','UEM_AGENT_HOME','PROGRAMDATA','ALLUSERSPROFILE']})
    env.update(PATH=os.path.join(env['SystemRoot'],'System32'),UEM_TEST_MODE='1',
               UEM_TEST_NO_GLOBAL_UEFN_PROBE='1',UEM_TEST_AUTO_CONFIRM='1')
    return env

class Tree:
    def __init__(self,proc):
        self.root=proc
        self.seen={}
        self.processes={}
        self.peak=0
    def read(self):
        rss=private=count=0
        for p in [self.root,*self.root.children(recursive=True)]:
            try:
                with p.oneshot():
                    key=p.pid,p.create_time()
                    mem=p.memory_info()
                    cpu=p.cpu_times()
                    self.seen[key]=max(self.seen.get(key,0),cpu.user+cpu.system)
                    self.processes[key]=p
                rss+=mem.rss
                private+=mem.private
                count+=1
            except psutil.NoSuchProcess:pass
        self.peak=max(self.peak,rss)
        return dict(processes=count,sumWorkingSet=rss,privateBytes=private,cpuMs=round(1000*sum(self.seen.values()),3))
    def close(self,p):
        if p.poll() is None:
            subprocess.run(['pwsh','-NoProfile','-NonInteractive','-Command',
                '$p=Get-Process -Id '+str(p.pid)+';if ($p.MainWindowHandle){[void]$p.CloseMainWindow()}'],capture_output=True,timeout=15)
        ok=True
        try:p.wait(timeout=9)
        except subprocess.TimeoutExpired:
            ok=False
            p.terminate()
            p.wait(timeout=10)
        children=[child for child in self.processes.values() if child.pid!=p.pid]
        _,alive=psutil.wait_procs(children,timeout=6)
        for child in alive:
            if child.is_running():
                ok=False
                child.terminate()
        psutil.wait_procs(alive,timeout=3)
        return ok

def measure(exe,profile,old,warm,observer,hold):
    project=profile/'Aurora'
    source=project/'Content/managed_transactions.verse'
    descriptor=project/'Aurora.uefnproject'
    if not warm:
        source.parent.mkdir(parents=True)
        descriptor.write_text('{"title":"Aurora","plugins":[{"name":"Aurora","bIsRoot":true}]}')
        shutil.copyfile(SEED,source)
    if sha(source)!=sha(SEED):raise ValueError('Fixture drift')
    env=environment(profile)
    args=[f'--user-data-dir={profile/"data"}','--disable-background-networking','--project',str(descriptor)] if old else [str(descriptor)]
    free=psutil.virtual_memory().available
    psutil.cpu_percent(interval=None)
    start=START()
    p=subprocess.Popen([exe,*args],env=env,cwd=profile,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    tree=Tree(psutil.Process(p.pid))
    events={}
    try:
        observer.attach(p.pid)
        while START()-start<33 and p.poll() is None:
            try:
                notice=observer.output.get(timeout=.08)
                if notice['id']!=p.pid:raise RuntimeError('Observer identity')
                events[notice['kind']]=round(1000*(notice['time']-start),2)
                if notice['kind']=='timeout':raise RuntimeError('Missing catalog, UIA node count '+notice['detail'])
                if notice['kind']=='catalog':break
            except queue.Empty:
                if observer.proc.poll() is not None:raise RuntimeError("Observer exited")
            tree.read()
        if 'catalog' not in events:raise RuntimeError(f'No catalog marker, status={p.poll()} events={events}')
        ready=tree.read()
        systemLoad=psutil.cpu_percent(interval=None)
        time.sleep(2.)
        settled=tree.read()
        first=START()
        while START()-first<hold:
            time.sleep(.25)
            end=tree.read()
        wall=START()-first
        if tree.peak<=0 or not 0<events['visible']<=events['catalog']<30000:raise ValueError(events)
        out=dict(availableAtStart=free,systemLoadPctToMarker=systemLoad,systemLoadPctAfterMarker=psutil.cpu_percent(interval=None),visibleMs=events['visible'],catalogMs=events['catalog'],atCatalog=ready,settled=settled,
                 sampledPeakSumWorkingSet=tree.peak,idleCpuMs=round(end['cpuMs']-settled['cpuMs'],3),
                 idleSeconds=round(wall,3),processesSeen=len(tree.seen))
    finally:
        closed=tree.close(p)
    if not closed:raise RuntimeError('Expected graceful shutdown of all benchmark processes')
    if sha(source)!=sha(SEED):raise ValueError('Changed source')
    return out

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('legacy',type=P)
    parser.add_argument('--runs',type=int,default=3)
    parser.add_argument('--hold',type=float,default=5)
    parser.add_argument('--probe',action='store_true')
    args=parser.parse_args()
    assert sys.platform=='win32' and args.runs in range(1,12) and 1<=args.hold<=60
    record=json.loads((NEXT/'target/native-package.json').read_bytes())
    stem='benchmark-probe' if args.probe else 'windows-studio-'+record['sha256'][:16]
    output=ROOT/'target'/(stem+'.json')
    if output.exists() and not args.probe:
        output=output.with_name(stem+'-'+str(time.time_ns())+'.json')
    with tempfile.TemporaryDirectory(prefix='utm-load-test-') as temp:
        root=P(temp)
        native=root/'New UTM copy'
        unpack(NEXT/'target'/record['name'],native,record)
        old,legacy=legacy_app(args.legacy,root)
        apps={'legacy':old,'native':native/'utm-desktop.exe'}
        report=dict(version=2,observerSha256=sha(ROOT/'benchmark-ready.ps1'),runnerSha256=sha(P(__file__)),system=platform.version(),cpuThreads=os.cpu_count(),physicalRAM=psutil.virtual_memory().total,
            psutil=psutil.__version__,legacy=legacy,native=record,fixture=sha(SEED),
            method='Observer finds a visible window at least 400x300, then a visible VIP offer with positive dimensions in UI Automation. New profile and reuse, OS caches intact. No network update check. Sampled descendants, wall clock and cumulative CPU, settled 2s after catalog. Working sets double count shared pages. No signed installer or OS registration.',
            samples=[])
        observe=Observer()
        try:
            for i in range(1 if args.probe else args.runs):
                order=list(apps) if i%2==0 else list(reversed(apps))
                for key in order:
                    for warm in ([False] if args.probe else [False,True]):
                        if psutil.virtual_memory().available < 7*2**30:raise RuntimeError('Low available memory, pause comparison')
                        sample=measure(apps[key],root/(key+'-'+str(i)),key=='legacy',warm,observe,args.hold)
                        sample.update(app=key,index=i,profile='repeat' if warm else 'fresh')
                        print(key,i,sample['profile'],sample['visibleMs'],sample['catalogMs'],sample['settled'],flush=True)
                        report['samples'].append(sample)
                        report['medians']=summarize(report['samples'])
                        output.write_text(json.dumps(report,indent=2)+'\n',encoding='utf8',newline='\n')
                        time.sleep(.75)
        finally:observe.close()
    print('Wrote',output.name)
if __name__=='__main__':main()
