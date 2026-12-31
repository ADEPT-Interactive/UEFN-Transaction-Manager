"""Snapshot guide bytes as written by the historical installers, without user data.

--refresh is only for the Windows private review owner with both pinned inputs.
The portable suite consumes these files as data. It never executes old JS/EXEs.
"""
import hashlib,json,os,subprocess,tempfile
from pathlib import Path as P
from native_pair import unpack
BASE=P(__file__).resolve().parents[1]
TAG='6f5d504dcd8bba5c438b82d014b314b11f49ae01'
NATIVE='7f7c2ee991c0031ff09d33d4017814050e0038799f3e4d8ee3efed190ceb6c6b'
NAME='uefn-transaction-manager'
RECEIPT=P(__file__).with_name('guide-history.json')
CLIENTS=[('codex','.agents'),('claude','.claude'),('cursor','.cursor')]

def capture(folder):
    return {p.relative_to(folder).as_posix():p.read_bytes().decode('utf-8') for p in sorted(folder.rglob('*')) if p.is_file()}

def pin(files):
    body=b''.join(k.encode()+b'\0'+v.encode()+b'\0' for k,v in sorted(files.items()) if k!='.utm-install.json')
    return hashlib.sha256(body).hexdigest()

def validated():
    record=json.loads(RECEIPT.read_bytes())
    assert record['revision']==TAG and record['priorPackage']==NATIVE
    keys={'.utm-install.json',*capture(BASE/'agent-skill')}
    for kind,digest in [('legacy','6ad8069cae58902a71ad5edd81566039aa05c64a3d74b26a4fbc4daeffa1768a'),
                        ('earlier','b1bf0796e37520e5709eb201f14d4626461158684d825cf9469ebd6779d11afe')]:
        guide=record[kind]
        assert set(guide)==keys and pin(guide)==digest
        manifest=json.loads(guide['.utm-install.json'])
        assert manifest==dict(schemaVersion=1,product=NAME,sourceFingerprint=digest,files=sorted(keys-{'.utm-install.json'}))
    return record

def tagged(home,env):
    def git(name):
        return subprocess.check_output(['git','-C',BASE.parent,'show',TAG+':'+name])
    source=home/'legacy-source'
    for name in capture(BASE/'agent-skill'):
        dest=source/name
        dest.parent.mkdir(exist_ok=True,parents=True)
        dest.write_bytes(git('skills/'+NAME+'/'+name))
    (home/'install.mts').write_bytes(git('server/agentSetup.ts')+b"""
for(const id of supportedAgentIds()){
 const result=installAgentSkill(process.argv[2],id,process.argv[3]);
 if(!result.upToDate || !result.changed) throw Error('Legacy skill not installed')
}
""")
    subprocess.run(['node',home/'install.mts',source,home],cwd=home,env=env,check=True,timeout=20)

def original(kind,home):
    env={k:v for k,v in os.environ.items() if k.upper() in ('SYSTEMROOT','PATH','WINDIR','PATHEXT','COMSPEC')}
    env.update({k:str(home) for k in ('APPDATA','LOCALAPPDATA','HOME','USERPROFILE','TEMP','TMP','UEM_AGENT_HOME')})
    if kind=='legacy':
        tagged(home,env)
    else:
        archive=BASE/('target/utm5-private-x86_64-pc-windows-gnu-'+NATIVE[:16]+'.zip')
        receipt=json.loads(P(str(archive)+'.json').read_bytes())
        assert receipt['sha256']==NATIVE
        app=home/'test-binary'
        unpack(archive,app,receipt)
        def run(*args):
            return json.loads(subprocess.check_output([app/'utm.exe','skill',*args],cwd=home,env=env,timeout=12))
        for client,directory in CLIENTS:
            step=run('inspect',client)
            assert step['action']=='install' and P(step['targetPath'])==home/directory/'skills'/NAME
            assert run('install',client,'--review',step['review'])['upToDate']
    outputs=[capture(home/directory/'skills'/NAME) for client,directory in CLIENTS]
    assert len(outputs[0])==11 and outputs[0]==outputs[1]==outputs[2]
    return outputs[0]

def rehearsal(directory,verify=False):
    directory=directory.absolute()
    assert directory.name.startswith(('ux-','utm-linux-ui-'))
    assert directory.resolve()==directory and directory!=P.home().resolve()
    if directory.name.startswith('ux-'):
        assert directory.parent.resolve()==(BASE/'studio/target').resolve()
        assert (directory/'DISPOSABLE-UTM-CAPTURE').read_text()==directory.name
    record=validated()
    for client,kind in [('.claude','legacy'),('.cursor','earlier')]:
        root=directory/client
        target=root/'skills'/NAME
        previous=root/'.utm-skill-recovery/previous'
        if not verify:
            root.mkdir()
            for folder,version in ([(target,kind),(previous,'legacy')] if kind=='earlier' else [(target,kind)]):
                for file,body in record[version].items():
                    p=folder/file
                    p.parent.mkdir(parents=True,exist_ok=True)
                    with p.open('xb') as f:f.write(body.encode())
        else:
            assert capture(target)==record['legacy'] and not previous.exists()
            retained=[capture(p) for p in previous.parent.glob('.retained-*/'+NAME)]
            assert any(pin(guide)==pin(capture(BASE/'agent-skill')) for guide in retained)
            if kind=='earlier':assert record['earlier'] in retained

if __name__=='__main__':
    import argparse
    parser=argparse.ArgumentParser()
    parser.add_argument('--refresh',action='store_true')
    parser.add_argument('--seed',type=P)
    parser.add_argument('--verify',type=P)
    args=parser.parse_args()
    if args.seed or args.verify:
        rehearsal(args.seed or args.verify,bool(args.verify))
        print('Historical guide fixtures checked' if args.verify else 'Prepared two historical clients')
        raise SystemExit(0)
    if args.refresh:
        record=dict(revision=TAG,priorPackage=NATIVE)
        for kind in ('legacy','earlier'):
            with tempfile.TemporaryDirectory(prefix='utm-guide-oracle-') as d:
                record[kind]=original(kind,P(d).resolve())
        RECEIPT.write_text(json.dumps(record,sort_keys=True,ensure_ascii=False,indent=2)+'\n','utf-8',newline='\n')
    record=validated()
    print('4.6.1 and previous native guide manifests and all original bytes verified',pin(record['legacy']),pin(record['earlier']))
