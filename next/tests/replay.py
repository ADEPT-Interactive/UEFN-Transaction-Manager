"""Build isolated Workflow streams from the *outcomes* recorded in LIVE.md.
These are reconstructions for parser/UX coverage, never captured network frames or a live editor.
Run from next: python tests/replay.py --cli target/debug/utm.exe
"""
import argparse,tempfile,subprocess,json,os
from pathlib import Path as P
def frame(value):
    data=json.dumps(value,ensure_ascii=False,separators=(',',':')).encode()
    return ('Content-Length: %d\r\n\r\n'%len(data)).encode()+data
def compile_response(errors=0,warnings=0):
    return frame(dict(type=2,command="compileProject",result=dict(numErrors=errors,numWarnings=warnings)))
def prepare(root):
    project=root/'Pine Ridge'
    content=project/'Content'
    content.mkdir(parents=True)
    source=content/'managed_transactions.verse'
    source.write_bytes((P(__file__).parent/'static.fixture').read_bytes())
    desc=project/'PineRidge.uefnproject'
    desc.write_text(json.dumps({"title":"Pine Ridge","plugins":[{"name":"PineRidge","bIsRoot":True}]}))
    folder=root/'UTM-Studio'
    folder.mkdir(exist_ok=True)
    opened='Successfully opened project: "'+str(desc)+'"\r\n'
    log=opened+'Closing project\r\nLogInit: Running DelayedAutoRegister Phase StartOfEnginePreInit\r\n'+opened
    (folder/'replay.log').write_bytes(log.encode())
    (folder/'closed.log').write_bytes((opened+'Successfully closed 1 project(s)\r\n').encode())
    msg={'type':3,'message':'An int value was supplied where the assignment expects a different type.',
         'severity':'Error','code':3509,'file':str(source),'line':1,'column':34}
    (folder/'failure.bin').write_bytes(frame(msg)+compile_response(1))
    (folder/'clean.bin').write_bytes(b''.join(frame({'type':3,'seq':n}) for n in range(5))+compile_response())
    return desc
def test(cli):
    with tempfile.TemporaryDirectory(prefix='utm-replay-') as tmp:
        root=P(tmp)
        desc=prepare(root)
        folder=root/'UTM-Studio'
        env=dict(os.environ,UEM_TEST_NO_GLOBAL_UEFN_PROBE='1')
        for key in ('UEM_VERSE_COMPILER_ENDPOINT','UEM_VERSE_WORKFLOW_HOST','UEM_VERSE_WORKFLOW_PORT'):
            env.pop(key,None)
        def request(*args,local=env):
            return subprocess.run([cli,'verse-compile',*args],capture_output=True,timeout=6,env=local)
        for action in ('discover','status','compile'):
            result=request(action,'--project',desc,'--process-id','9081','--json')
            assert result.returncode==1 and not result.stderr
            value=json.loads(result.stdout)
            assert 'disabled' in value['error']
            if action=='compile':
                assert not value['connected'] and not value['success'] and value['status']=='compile-request-failed'
            else:
                assert value['sessions']==[] and value['processes']==[]
        shown=request('--project',desc)
        assert shown.returncode==1 and shown.stdout.startswith(b'compiler-not-initialized')
        override=request('compile','--project',desc,'--json',local=dict(env,UEM_VERSE_COMPILER_ENDPOINT='127.0.0.1:1962'))
        assert override.returncode==1 and 'overrides' in json.loads(override.stdout)['error']
        for args in [('compile',),('bad','--project',desc),('status','--project',desc,'--project',desc),
                     ('status','--project',desc,'--process-id','0'),('discover','--project',folder/'replay.log')]:
            fail=request(*args)
            assert fail.returncode==2 and json.loads(fail.stderr)['error'] and not fail.stdout
        print('Legacy compiler options, disabled probe, status, text, endpoint refusal and exit codes passed.')
        def call(op,name):
            return json.loads(subprocess.check_output([cli,op,folder/name]))
        assert call('editor-log','replay.log')==dict(state='opened',project=str(desc))
        assert call('editor-log','closed.log')==dict(state='closed')
        bad=call('compile-report','failure.bin')
        assert not bad['clean'] and bad['errors']==1 and bad['diagnostics'][0]['code']==3509
        good=call('compile-report','clean.bin')
        assert good['clean'] and good['notifications']==5 and good['warnings']==0
        for sample in [b'',b'Content-Length: 9\r\n\r\n{}',compile_response()[:-1],frame({'type':3,'command':'compileProject','result':{'numErrors':0}})]:
            (folder/'partial.bin').write_bytes(sample)
            assert subprocess.run([cli,'compile-report',folder/'partial.bin'],capture_output=True).returncode
        print('Offline reconstruction passed · open, close, restart, compile success with five notifications, 3509, malformed and interrupted streams.')
if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--cli',type=P)
    parser.add_argument('--create',type=P)
    args=parser.parse_args()
    if args.cli:test(args.cli)
    elif args.create:
        assert args.create.name.startswith('ux-') and not (args.create/'Pine Ridge').exists()
        print(prepare(args.create))
    else:parser.error('Choose --cli or --create')
