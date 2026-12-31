import pathlib,sys,tempfile,json,subprocess
P=pathlib.Path
with tempfile.TemporaryDirectory() as d:
    root=P(d)
    src=root/"catalog.json"
    data=(P(__file__).parent/"catalog.json").read_bytes()
    src.write_bytes(data)
    out=root/"draft.json"
    with subprocess.Popen([sys.argv[1],"mcp",src,"--export",out],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,encoding="utf8") as app:
        def call(tool,**arguments):
            req=dict(jsonrpc="2.0",id=1,method="tools/call",params=dict(name=tool,arguments=arguments))
            app.stdin.write(json.dumps(req)+"\n")
            app.stdin.flush()
            return json.loads(app.stdout.readline())
        assert call("utm_context")["result"]["structuredContent"]["draftExport"]
        assert "error" in call("utm_export_proposal",proposal=1,path="other")
        templates=call("utm_templates")["result"]["structuredContent"]
        assert templates["templates"]==json.loads(subprocess.check_output([sys.argv[1],"templates"]))
        request={"template":"timed","name":"Upper Lodge","durationDescription":"Access lasts 24 hours from purchase."}
        path=root/"template.json"
        path.write_text(json.dumps(request))
        proposed=call("utm_templates",**request)["result"]["structuredContent"]
        assert proposed==json.loads(subprocess.check_output([sys.argv[1],"template-preview",src,path]))
        assert proposed["dryRun"] and proposed["agentOperation"]["type"]=="create_entitlement"
        assert call("utm_templates",template="random",name="Box")["result"]["isError"]
        assert not out.exists() and src.read_bytes()==data
        doctor=call("utm_diagnostics")["result"]["structuredContent"]
        assert doctor==json.loads(subprocess.check_output([sys.argv[1],"doctor",src])) and not doctor["editorProbed"]
        assert "error" in call("utm_diagnostics",path="other")
        for action,scenario in [("preview",dict(inventory={"box":9})),("matrix",dict(age=18,country="US")),("audit",{}),("simulate",dict(offerId="pass",outcome="duplicate"))]:
            report=call("utm_lab",action=action,scenario=scenario)["result"]["structuredContent"]
            sp=root/"scenario.json"
            sp.write_text(json.dumps(scenario))
            raw=json.loads(subprocess.check_output([sys.argv[1],"lab",action,src,sp]))
            assert report==raw and report["environment"]=="local-simulation" and not report["realTransactions"]
        player=dict(age=18,country="CA",platform="Windows")
        grid=call('utm_lab',action='matrix',scenario=player)['result']['structuredContent']
        cells=[dict(offerId=c['offerId'],case=c['case']) for c in grid['cases'] if c['passed'] and c['case'] in ('success','cancel','capacity')]
        assert len(cells)>=6
        selection=dict(scenario=player,cases=cells)
        sp.write_text(json.dumps(selection),encoding='utf-8-sig')
        grouped=call('utm_lab',action='record_matrix',**selection)['result']['structuredContent']
        assert grouped==json.loads(subprocess.check_output([sys.argv[1],'lab','record_matrix',src,sp]))
        assert grouped['recorded']==len(cells) and not grouped['projectWrites'] and not grouped['realTransactions']
        sp.write_text(json.dumps(grouped),encoding='utf-8')
        replay=call('utm_lab',action='check',suite=grouped['suite'])['result']['structuredContent']
        assert replay==json.loads(subprocess.check_output([sys.argv[1],'lab','check',src,sp,'--fail-on-change']))
        assert replay['matched']==len(cells) and replay['ok']
        for invalid in [dict(cases=cells*2),dict(cases=cells,expected={'price':0}),dict(cases=cells,operations=[]),
                        dict(cases=[dict(offerId="pass",case="missing")]),dict(cases=cells,scenario=dict(storefront=''))]:
            assert call('utm_lab',action='record_matrix',**invalid)['result']['isError']
        assert src.read_bytes()==data and not out.exists()
        print("Matrix check suite agrees across CLI and stdio. Replayed",len(cells),"ordered expectations.")
        actor=dict(offerId="pass",delivery="direct",outcome="cancel")
        sp.write_text(json.dumps(actor),encoding='utf-8-sig')
        baseline=call('utm_lab',action='record',scenario=actor)['result']['structuredContent']
        assert baseline==json.loads(subprocess.check_output([sys.argv[1],'lab','record',src,sp]))
        suite=baseline['suite']
        assert suite['checks'][0]['expected']['simulatedVBucks']==0
        sp.write_text(json.dumps(baseline),encoding='utf-8-sig')
        report=call('utm_lab',action='check',suite=suite)['result']['structuredContent']
        assert report['ok'] and report['matched']==1
        assert report==json.loads(subprocess.check_output([sys.argv[1],'lab','check',src,sp,'--fail-on-change']))
        assert call('utm_lab',action='check',suite=suite,path='other')['result']['isError']
        ops=[dict(op='update',group='entitlements',id='pass',value=dict(priceVBucks=750))]
        patch=root/'projected-price.json'
        patch.write_text(json.dumps(ops),encoding='utf-8-sig')
        impact=call('utm_lab',action='check',suite=suite,operations=ops)['result']['structuredContent']
        assert impact['dryRun'] and impact['projection']['newlyAffected']==1 and impact['projection']['resolved']==0
        assert impact['projection']['current']['matched']==1 and impact['changed']==1
        assert impact['projection']['transitions']==[dict(index=0,kind='introduced',to='changed',fields=['price'],
            values=[dict(field='price',expected=500,current=500,proposed=750)],**{'from':'matched'})]
        result=subprocess.run([sys.argv[1],'lab','check',src,sp,'--patch',patch,'--fail-on-change'],capture_output=True)
        assert result.returncode==1 and impact==json.loads(result.stdout)
        plan=root/'batch-price-plan.json'
        plan.write_text(json.dumps(dict(ids=['pass'],action='set',amount=750)),encoding='utf-8-sig')
        dry=json.loads(subprocess.check_output([sys.argv[1],'batch',src,plan]))
        assert dry['format']=='utm.review.1' and not dry['projectWrites']
        dry['changes']=[]  # an attached diff is never trusted
        patch.write_text(json.dumps(dry),encoding='utf-8-sig')
        assert json.loads(subprocess.check_output([sys.argv[1],'lab','check',src,sp,'--patch',patch]))==impact
        assert call('utm_lab',action='check',suite=suite)['result']['structuredContent']==report
        assert not out.exists() and data==src.read_bytes()
        assert call('utm_lab',action='record',scenario=actor,operations=ops)['result']['isError']
        assert call('utm_lab',action='check',suite=suite,operations=[])['result']['isError']
        revised=json.loads(data)
        revised['entitlements'][0]['priceVBucks']=750
        changed=root/'revised.json'
        changed.write_text(json.dumps(revised))
        # Exercise the largest accepted suite. The matched total stays fixed
        # even though 16 checks now fail and 16 others have been repaired.
        full=dict(format=suite['format'],checks=[])
        for i in range(64):
            item=json.loads(json.dumps(suite['checks'][0]))
            item['label']='Synthetic case '+str(i)
            item['scenario']['age']=18+i
            item['expected']['price']=(500,750,700,500)[i%4]
            if i%4==3:item['scenario']['offerId']='retired_example'
            full['checks'].append(item)
        projected=call('utm_lab',action='check',suite=full,operations=ops)['result']['structuredContent']
        assert projected['projection']['current']==dict(matched=16,changed=32,unavailable=16)
        assert projected['matched']==projected['unavailable']==16 and projected['changed']==32
        d=projected['projection']
        assert d['newlyAffected']==d['resolved']==16 and 'Synthetic case' not in json.dumps(d)
        assert [move['index'] for move in d['transitions']]==list(range(64))
        assert [move['kind'] for move in d['transitions']]==['introduced','resolved','revised','existing']*16
        assert d['transitions'][-1]['to']=='unavailable'
        large=root/'all-cases.json'
        large.write_text(json.dumps(full),encoding='utf8')
        def compare_cli(*args):
            return json.loads(subprocess.check_output([sys.argv[1],'lab','check',*args]))
        assert compare_cli(src,large,'--patch',patch)==projected
        assert compare_cli(changed,large)['checks']==projected['checks']
        assert src.read_bytes()==data and not out.exists()
        full['checks'].append(dict(full['checks'][0],scenario=dict(actor,age=82)))
        assert call('utm_lab',action='check',suite=full,operations=ops)['result']['isError']
        print('PASS all 64 projected checks, unchanged totals, independent CLI evaluation, and refusal of 65')
        cmd=[sys.argv[1],'lab','check',changed,sp]
        receipt=subprocess.run([*cmd,'--fail-on-change'],capture_output=True)
        assert receipt.returncode==1 and not receipt.stderr
        result=json.loads(receipt.stdout)
        assert result==json.loads(subprocess.check_output(cmd))
        assert result['changed']==1 and result['checks'][0]['differences']==[dict(field='price',expected=500,actual=750)]
        sp.write_text(json.dumps(dict(checks=[])))
        bad=subprocess.run([*cmd,'--fail-on-change'],capture_output=True)
        assert bad.returncode==2 and not bad.stdout and 'error' in json.loads(bad.stderr)
        assert src.read_bytes()==data and not out.exists()
        print("Saved checks agree across CLI and stdio. Unchanged, changed and invalid exit codes 0, 1 and 2 passed.")
        assert call("utm_lab",action="simulate",scenario=dict(offerId="missing"))["result"]["isError"]
        contract=call("describe_integration_contract")["result"]["structuredContent"]
        assert contract["entitlements"][0]["primaryPurchaseHelper"]["name"]=="OpenVipPassPurchase"
        def preview():
            ops=[dict(op="update",id="pass",group="entitlements",value=dict(name="Via agent"))]
            return call("utm_patch_preview",operations=ops)["result"]["structuredContent"]["proposal"]
        first=preview()
        src.write_bytes(data+b" ")
        assert call("utm_export_proposal",proposal=first)["result"]["isError"] and not out.exists()
        second=preview()
        assert call("utm_export_proposal",proposal=first)["result"]["isError"] and not out.exists()
        assert call("utm_export_proposal",proposal=second)["result"]["structuredContent"]["saved"]
        assert call("utm_export_proposal",proposal=second)["result"]["isError"]
        assert json.loads(out.read_bytes())["entitlements"][0]["name"]=="Via agent"
        assert src.read_bytes()==data+b" "
        app.stdin.close()
        assert app.wait(timeout=5)==0
    print("Agent preview, stale-source guard, superseded proposal, exclusive export and replay refusal passed")
