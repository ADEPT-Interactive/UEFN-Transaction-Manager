"""Compare read-only reports to tagged 4.6.1 TypeScript, using synthetic data."""
import copy,json,pathlib,subprocess,sys,tempfile
P=pathlib.Path
exe=P(sys.argv[1]).resolve()
def pair(x):return dict(legacy=copy.deepcopy(x),proposed=copy.deepcopy(x))
runtime=dict(initialState=dict(source="AwaitPassReconciledEvent",mode="reconciliation"),
             liveChange=dict(source="SubscribePassGrantedEvent",mode="persistent-granted-event"),
             externalState=dict(description="door access",mode="mirrored"))
base=dict(legacySourceIdentity="pass.verse",proposedId="pass",kind="entitlement",status="confirmed")
base.update({k:pair(v) for k,v in dict(name="Pass",description="Door",shortDescription="Key",
    itemType="durable",maxCount=1,immediateConsume=False,autoConsume=False,priceVBucks=500,
    restrictions=dict(blockedCountryCodes=["US"]),iconSource="Icons.Pass",
    gameplayConsequence="Access",consequenceBoundary="grant",repeatedPurchaseBehavior="once",
    relationships="standalone",runtimePropagation=runtime).items()})
cases=[]
def add(row,valid,ops=None):
    cases.append((dict(entries=[row],operations=ops or []),valid))
add(base,True)
for status in ["ambiguous","absent","inferred"]:add(dict(base,status=status),status=="inferred")
for field in ["name","priceVBucks","restrictions","consequenceBoundary","immediateConsume","autoConsume"]:
    row=copy.deepcopy(base)
    row[field]["proposed"]={"name":"Other","priceVBucks":550,"restrictions":{},"consequenceBoundary":"other"}.get(field,True)
    add(row,False)
for side,key,val in [("initialState","source","joins"),("liveChange","mode","none"),("liveChange","source","GrantPass"),("liveChange","mode","persistent-granted-and-removed-events"),("externalState","description","")]:
    row=copy.deepcopy(base)
    row["runtimePropagation"]["proposed"][side][key]=val
    add(row,False)
use=dict(base,itemType=pair("consumable"),autoConsume=pair(True),immediateConsume=pair(True),consequenceBoundary=pair("successful-consumption"))
add(use,False)
good=copy.deepcopy(use)
good["runtimePropagation"]["proposed"]["liveChange"]=dict(mode="persistent-consumed-event",source="AwaitBoxConsumedEvent")
add(good,True)
add(base,False,[dict(type="update_entitlement",targetId="unknown")])
adopt=[dict(type="adopt_existing_identity",targetId="pass")]
add(base,False,adopt)
identity=dict(kind="entitlement",stableId="pass",verseKey="vip_pass",apiStem="VipPass",
              metadataStem="VipPass",priceStem="vip_pass",offerStem="vip_pass",entitlementStem="vip_pass",
              modules=dict(device="Device"),paths=dict(api="Device.VipPass"))
add(dict(base,publicIdentity=pair(identity)),True,adopt)
changed=pair(identity)
changed["proposed"]["verseKey"]="new_pass"
add(dict(base,publicIdentity=changed),False,adopt)
cases.extend([(dict(entries=[]),False),(dict(entries=[base,base]),False)])
with tempfile.TemporaryDirectory(prefix="utm-parity-") as temp:
    root=P(temp)
    source=root/"rows.json"
    results=[]
    for data,valid in cases:
        source.write_text(json.dumps(data))
        report=json.loads(subprocess.check_output([exe,"migration-parity",source],timeout=10))
        assert report["valid"]==valid,report
        results.append([report["valid"],report["confirmed"],len(report["warnings"])])
    if "--tag" in sys.argv:
        origin="6f5d504dcd8bba5c438b82d014b314b11f49ae01:src/services/migrationParity.ts"
        (root/"oracle.mts").write_bytes(subprocess.check_output(["git","show",origin]))
        (root/"run.mjs").write_text("""
import {validateMigrationParityTable as check} from './oracle.mts'
import {readFileSync} from 'node:fs'
console.log(JSON.stringify(JSON.parse(readFileSync('rows.json')).map(([args])=>{
const r=check(args.entries,args.operations)
return [r.valid,r.confirmed,r.warnings.length]
})))""")
        source.write_text(json.dumps(cases))
        old=json.loads(subprocess.check_output(["node","run.mjs"],cwd=root,timeout=20))
        assert old==results,[(i,a,b) for i,(a,b) in enumerate(zip(old,results)) if a!=b]
print(len(results),"migration parity reports passed", "against tagged TypeScript" if "--tag" in sys.argv else "")
