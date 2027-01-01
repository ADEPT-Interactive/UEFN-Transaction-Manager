"""Separate Windows startup CPU diagnosis, using only the packaged app and a disposable fixture.

Run from next with python -B tests/startup_roles.py. Extra sampling makes this
a diagnostic. Keep the main twelve-launch comparison uninstrumented.
"""
import argparse, json, math, sys, tempfile
from pathlib import Path
import psutil
sys.path.insert(0,str(Path('studio').resolve(strict=True)))
import benchmark as bench


def role(p,root):
    if p.pid==root.pid:return 'native-host'
    try:
        if p.name().lower()!='msedgewebview2.exe':return 'other'
        flags=p.cmdline()
    except (psutil.Error,OSError):
        return 'unobserved'
    # Never retain arguments, executable paths, profile IDs, or PIDs.
    for kind in ('renderer','gpu-process','crashpad-handler'):
        if '--type='+kind in flags:return kind
    if '--type=utility' in flags:
        for kind,code in (('network','network.mojom.NetworkService'),('storage','storage.mojom.StorageService'),
                          ('audio','audio.mojom.AudioService'),('data-decoder','data_decoder.mojom.DataDecoderService')):
            if '--utility-sub-type='+code in flags:return kind
        return 'other-utility'
    return 'browser' if not any(s.startswith('--type=') for s in flags) else 'webview-other'


class Trace(bench.Tree):
    def __init__(self,proc):
        super().__init__(proc)
        self.tags={}
    def read(self):
        point=super().read()
        costs={}
        for key,cpu in self.seen.items():
            if key not in self.tags:self.tags[key]=role(self.processes[key],self.root)
            name=self.tags[key]
            costs[name]=round(costs.get(name,0)+1000*cpu,3)
        assert math.isclose(sum(costs.values()),point['cpuMs'],abs_tol=.02)
        point['roleCpuMs']=costs
        return point


def run():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--runs',type=int,choices=range(1,5),default=2)
    args=parser.parse_args()
    assert sys.platform=='win32' and __debug__
    native=json.loads(Path('target/native-package.json').read_bytes())
    assert native['target']=='x86_64-pc-windows-gnu' and not native['release']
    data=dict(format='utm.cpu.roles.1',privatePackageSha256=native['sha256'],
              fixtureSha256=bench.sha(bench.SEED),benchmark=bench.sha(Path(bench.__file__)),
              diagnostic=bench.sha(Path(__file__)),samples=[])
    out=Path('studio/target')/('startup-roles-'+native['sha256'][:16]+'.json')
    assert not out.exists()
    with tempfile.TemporaryDirectory(prefix='utm-role-sample-') as tmp:
        root=Path(tmp)
        stage=root/'Private UTM'
        bench.unpack(Path('target')/native['name'],stage,native)
        bench.Tree=Trace
        observe=bench.Observer()
        try:
            for i in range(args.runs):
                for warm in (False,True):
                    assert psutil.virtual_memory().available>7*1024**3
                    row=bench.measure(stage/'utm-desktop.exe',root/('profile-'+str(i)),False,warm,observe,2)
                    row.update(index=i,reused=warm)
                    data['samples'].append(row)
                    print(i,warm,row['settled']['roleCpuMs'],flush=True)
        finally:
            observe.close()
    with out.open('x',encoding='utf8',newline='\n') as f:f.write(json.dumps(data,indent=2)+'\n')


if __name__=='__main__':run()
