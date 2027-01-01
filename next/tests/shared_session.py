"""Two local MCP clients and a real system web view on one disposable draft.

Python stdlib only. Use the configuration rendered by the GUI, require the
disposable descriptor before any mutation and return no endpoint or tokens.
"""
from contextlib import ExitStack
import hashlib,http.client,json,re,time

from pathlib import Path as P

FIXTURE=P(__file__).with_name('static.fixture')
TITLE='Cloudline Station'
REFERENCE=P(__file__).with_name('legacy-mcp-config.json')

def archived_config(refresh=False):
    """Run only the tagged pure client-config formatter with a fixed synthetic port."""
    import os,subprocess,tempfile
    tag='6f5d504dcd8bba5c438b82d014b314b11f49ae01'
    source=subprocess.check_output(['git','-C',P(__file__).resolve().parents[2],'show',tag+':server/index.ts']).decode()
    formatter=re.search(r'^function mcpClientConfiguration\(\): Record<string, unknown> \{\n.*?^\}',source,re.M|re.S)[0]
    assert len(formatter)<255 and formatter.count('agentIntegration.port')==1
    with tempfile.TemporaryDirectory(prefix='utm-legacy-config-') as folder:
        base=P(folder)
        env={k:v for k,v in os.environ.items() if k.upper() in ('SYSTEMROOT','PATH','WINDIR','PATHEXT','COMSPEC')}
        env.update({k:str(base) for k in ('HOME','APPDATA','LOCALAPPDATA','USERPROFILE','TMP','TEMP')})
        script='const agentIntegration={port:51234}\n'+formatter+'\nprocess.stdout.write(JSON.stringify(mcpClientConfiguration()))\n'
        (base/'formatter.mts').write_text(script,'utf-8')
        sample=json.loads(subprocess.check_output(['node','formatter.mts'],env=env,cwd=base,timeout=10))
    assert sample=={'mcpServers':{'utm-mcp':{'type':'http','url':'http://127.0.0.1:51234/mcp'}}}
    result=dict(revision=tag,source='server/index.ts',formatterSha256=hashlib.sha256(formatter.encode()).hexdigest(),sample=sample)
    if refresh:REFERENCE.write_text(json.dumps(result,indent=2,sort_keys=True)+'\n','utf-8',newline='\n')
    assert result==json.loads(REFERENCE.read_bytes())
    print('Tagged client configuration matched',result['formatterSha256'])

def project(root):
    root=root.absolute()
    assert root.name.startswith(('ux-','utm-linux-ui-')) and root.resolve()==root
    descriptor=root/'Pine Ridge'/'PineRidge.uefnproject'
    content=descriptor.parent/'Content'
    source=content/'managed_transactions.verse'
    assert source.resolve()==source and source.read_bytes()==FIXTURE.read_bytes()
    assert json.loads(descriptor.read_bytes())['title']=='Pine Ridge'
    return descriptor,content

def prepare(root):
    _,c=project(root)
    (c/'Icons').mkdir()
    (c/'Icons'/'Pass.uasset').write_bytes(b'Package-presence fixture only. No editor or texture.')

def fingerprint(root):
    descriptor,c=project(root)
    files={p.relative_to(descriptor.parent).as_posix():hashlib.sha256(p.read_bytes()).hexdigest()
           for p in descriptor.parent.rglob('*') if p.is_file()}
    assert len(files)==3
    return files

def wait_for(root,key,seconds):
    events=root/'UTM-Studio'/'acceptance.jsonl'
    end=time.monotonic()+seconds
    while time.monotonic()<end:
        if events.is_file():
            for line in events.read_bytes().splitlines():
                if not line.endswith(b'}'):continue
                item=json.loads(line)
                if item.get('error'):raise AssertionError('Renderer failed before '+key)
                if key in item:return item[key]
        time.sleep(.06)
    raise TimeoutError('No desktop receipt for '+key)

class Client:
    def __init__(self,port,route):
        self.port,self.route=port,route
        self.token=None
        self.i=0
        info=self.rpc('initialize',{'protocolVersion':'2025-06-18','capabilities':{},
                                     'clientInfo':{'name':'utm-acceptance','version':'1'}})
        assert self.token and info['serverInfo']['name']=='utm-mcp'
        self.rpc('notifications/initialized',{},notify=True)

    def send(self,body):
        http_client=http.client.HTTPConnection('127.0.0.1',self.port,timeout=8)
        try:
            headers={'Content-Type':'application/json','Accept':'application/json, text/event-stream'}
            if self.token:headers.update({'Mcp-Session-Id':self.token,'MCP-Protocol-Version':'2025-06-18'})
            http_client.request('DELETE' if body is None else 'POST',self.route,body,headers)
            res=http_client.getresponse()
            if not self.token:self.token=res.getheader('Mcp-Session-Id')
            data=res.read(4<<20)
            assert res.getheader('Cache-Control')=='no-store'
            return res.status,json.loads(data) if data else None
        finally:http_client.close()

    def rpc(self,method,params=None,notify=False):
        self.i+=1
        msg={'jsonrpc':'2.0','method':method,'params':params or {}}
        if not notify:msg['id']=self.i
        code,reply=self.send(json.dumps(msg).encode())
        if notify:
            assert code==202
            return
        assert code==200 and reply['id']==self.i and 'result' in reply,method
        return reply['result']

    def call(self,tool,deny=False,**args):
        result=self.rpc('tools/call',{'name':tool,'arguments':args})
        data=result['structuredContent']
        assert bool(result.get('isError'))==deny,(tool,data.get('error',{}).get('code'))
        return data

    def close(self):
        if self.token:
            try:assert self.send(None)[0]==200
            finally:self.token=None

def configurations(configs):
    parsed={}
    for key in ('legacy','scoped'):
        config=configs[key]
        url=config['mcpServers']['utm-mcp']['url']
        assert config=={'mcpServers':{'utm-mcp':{'type':'http','url':url}}}
        m=re.fullmatch(r'http://127\.0\.0\.1:([1-9]\d{0,4})(/mcp(?:/project/[0-9a-f]{24})?)',url)
        assert m and 1024<int(m[1])<=65535
        parsed[key]=(int(m[1]),m[2])
    assert parsed['legacy'][0]==parsed['scoped'][0] and parsed['legacy'][1]=='/mcp'
    assert parsed['scoped'][1].startswith('/mcp/project/')
    original=json.loads(REFERENCE.read_bytes())['sample']
    record=original['mcpServers']['utm-mcp']
    record['url']=record['url'].replace(':51234/',':'+str(parsed['legacy'][0])+'/')
    assert original==configs['legacy']
    return parsed

def rejected(client,tool,expected,**arguments):
    data=client.call(tool,deny=True,**arguments)
    # An expired lease, unknown tool or malformed argument must never count
    # as evidence that the intended authorization boundary rejected an edit.
    assert data.get('error',{}).get('code')==expected,'Expected '+expected+' from '+tool
    return data

def verify_undo(first,edited,restored):
    # The saved revision advances too when Undo restores a clean draft.
    assert restored['revision'] not in (first['revision'],edited['revision'])
    assert restored['savedRevision']==restored['revision'] and not restored['dirty']
    assert {**restored,'revision':first['revision'],'savedRevision':first['savedRevision']}==first

def verify(root,*,configs=None,observe=None,undo=None):
    before=fingerprint(root)
    project_file,_=project(root)
    assert (configs is None)==(observe is None)==(undo is None)
    parsed=configurations(wait_for(root,'localPeer',40) if configs is None else configs)
    with ExitStack() as stack:
        old=Client(*parsed['legacy'])
        stack.callback(old.close)
        scoped=Client(*parsed['scoped'])
        stack.callback(scoped.close)
        names=set(t['name'] for t in old.rpc('tools/list')['tools'])
        assert {'describe_operation_contract','utm_templates','apply_catalog_patch'}<=names
        old.call('describe_operation_contract')
        ctx=old.call('get_project_context')
        requested={key:ctx[key] for key in ('projectRoot','projectFile','assetMount','contentRoot','projectName')}
        assert P(ctx['projectFile']).samefile(project_file)
        assert P(scoped.call('get_project_context')['projectFile']).samefile(project_file)
        first=scoped.call('get_catalog_snapshot')
        proposal=scoped.call('utm_templates',template='access',name_for_test=True,deny=True)
        assert proposal.get('error')
        # An offer name is a normal MCP argument, kept separate from the tool's name.
        proposal=scoped.call('utm_templates',template='access',name=TITLE,priceVBucks=250,iconTexture='Icons.Pass')
        assert proposal['dryRun'] and proposal['revision']==first['revision']
        operation='catalog-edit'
        bad=rejected(old,'preflight_operation','PROJECT_IDENTITY_MISMATCH',
                     operation=operation,requestedProject={**requested,'assetMount':'/Unrelated'})
        assert not bad.get('preflightToken')
        gate=old.call('preflight_operation',operation=operation,requestedProject=requested)
        assert gate['safeToMutate']
        auth=dict(operation=operation,mode='mutating',preflightToken=gate['preflightToken'])
        rejected(scoped,'begin_activity','OPERATION_PREFLIGHT_REQUIRED',**auth)
        activity=old.call('begin_activity',**auth)
        scope=dict(activityId=activity['activityId'],preflightToken=gate['preflightToken'])
        data=dict(expectedRevision=first['revision'],operations=[proposal['agentOperation']])
        dry=old.call('apply_catalog_patch',**data)
        assert dry['dryRun'] and scoped.call('get_catalog_snapshot')['revision']==first['revision']
        rejected(scoped,'apply_catalog_patch','CALLER_ACTIVITY_REQUIRED',**scope,**data,dryRun=False)
        update=old.call('apply_catalog_patch',**scope,**data,dryRun=False)
        rejected(old,'apply_catalog_patch','CATALOG_REVISION_CONFLICT',**scope,**data,dryRun=False)
        snapshot=scoped.call('get_catalog_snapshot')
        assert update['revision']==snapshot['revision']!=first['revision']
        added=[item for item in snapshot['entitlements'] if item['name']==TITLE]
        assert len(added)==1 and added[0]['flags']['paidArea'] and added[0]['priceVBucks']==250
        assert len(snapshot['entitlements'])==len(first['entitlements'])+1
        scenario=dict(offerId=added[0]['id'],delivery='direct',outcome='cancel')
        saved=old.call('utm_lab',action='record',scenario=scenario)
        assert saved['revision']==snapshot['revision'] and saved['suite']['checks'][0]['expected']['price']==250
        player=dict(age=18,country='CA',platform='Windows',offerId=added[0]['id'])
        grid=scoped.call('utm_lab',action='matrix',scenario=player)
        cells=[dict(offerId=c['offerId'],case=c['case']) for c in grid['cases'] if c['passed'] and c['case'] in ('cancel','success','restore')]
        assert len(cells)==3 and grid['revision']==snapshot['revision']
        grouped=old.call('utm_lab',action='record_matrix',scenario=player,cases=cells)
        assert grouped['recorded']==len(cells) and grouped['revision']==snapshot['revision']
        assert not grouped['projectWrites'] and not grouped['realTransactions']
        replay=scoped.call('utm_lab',action='check',suite=grouped['suite'])
        assert replay['revision']==snapshot['revision'] and replay['ok'] and replay['matched']==len(cells)
        old.call('utm_lab',action='record_matrix',scenario=player,cases=cells*2,deny=True)
        comparison=scoped.call('utm_lab',action='check',suite=saved['suite'])
        assert comparison['revision']==saved['revision'] and comparison['ok'] and comparison['matched']==1
        proposed=scoped.call('utm_lab',action='check',suite=saved['suite'],operations=[
            dict(op='update',group='entitlements',id=added[0]['id'],value=dict(priceVBucks=350))])
        assert proposed['revision']==saved['revision'] and proposed['dryRun'] and proposed['changed']==1
        assert proposed['projection']['newlyAffected']==1 and not proposed['projectWrites']
        transitions=proposed['projection']['transitions']
        assert len(transitions)==1 and transitions[0]['kind']=='introduced'
        assert transitions[0]['values'][0]['current']==250
        assert transitions[0]['fields']==['price']
        assert proposed['checks'][0]['differences']==[dict(field='price',expected=250,actual=350)]
        assert old.call('utm_lab',action='check',suite=saved['suite'])==comparison
        saved['suite']['checks'][0]['expected']['price']=350
        drift=scoped.call('utm_lab',action='check',suite=saved['suite'])
        assert drift['changed']==1 and drift['checks'][0]['differences']==[dict(field='price',expected=350,actual=250)]
        assert not drift['projectWrites'] and not drift['realTransactions']
        changes=scoped.call('utm_changes',includeVerse=True)
        assert changes['revision']==snapshot['revision'] and changes['timeline'][-1]['actor']=='agent'
        assert changes['verse']['added']>0
        rejected(old,'save_catalog','HUMAN_SAVE_APPROVAL_REQUIRED',**scope,expectedRevision=snapshot['revision'])
        old.call('end_activity',activityId=scope['activityId'],status='success')
        visible=wait_for(root,'sharedDraft',12) if observe is None else observe(snapshot['revision'])
        assert visible==dict(name=TITLE,revision=snapshot['revision'])
        assert old.call('get_catalog_snapshot')['revision']==snapshot['revision']
        if undo:
            undo()
            restored=old.call('get_catalog_snapshot')
            assert restored==scoped.call('get_catalog_snapshot')
            verify_undo(first,snapshot,restored)
            rejected(old,'apply_catalog_patch','CATALOG_REVISION_CONFLICT',**data)
    assert fingerprint(root)==before
    return dict(legacy=True,scoped=True,stage='draft only',tools=len(names),checkedRevision=visible['revision'],
                foreignCallerRefused=True,wrongProjectRefused=True,staleRefused=True,checksAtVisibleRevision=True,simulatedPatchReadOnly=True,matrixChecksReplayed=len(cells),
                unauthorizedSaveRefused=True,originalHashes=before,
                humanUndoCheckedByBoth=undo is not None)

if __name__=='__main__':
    import sys
    if sys.argv[1]=='--tagged':
        archived_config('--refresh' in sys.argv)
        raise SystemExit(0)
    root=P(sys.argv[2])
    if sys.argv[1]=='prepare':prepare(root)
    elif sys.argv[1]=='verify':print(json.dumps(verify(root)))
    else:raise SystemExit('prepare or verify')
