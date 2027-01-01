"""Run stock 4.6.1 validation and the native CLI against matching, synthetic catalogs.
Requires the existing local tag object and tsx for the comparison. Use --offline
with the portable corpus when neither Git nor Node is available.
"""
import argparse, copy, io, json, os, subprocess, tempfile, zipfile
from pathlib import Path as P
from tagged_adoption import tag, root

folder=P(__file__).resolve().parent
def cases():
    base=json.loads((folder/'catalog.json').read_bytes())
    # The source generator fixture deliberately inherits its API stem. The
    # legacy project validator expects explicit adoptions to contain every stem.
    base["entitlements"][0]["publicIdentity"]["apiStem"]="VipPass"
    def case(name, rule, native=None):
        v=copy.deepcopy(base)
        entries.append(dict(case=name,rule=rule,native=native or rule,catalog=v))
        return v
    entries=[]
    case("unchanged",None)
    v=case("empty","entitlements_min")
    v.update(entitlements=[],bundles=[],storefrontMembership={"allOffers":[],"focused":[]})
    for key,field,val,ts,rs in [
        ("display","name","🦀"*51,"name_length","required_or_too_long"),
        ("exact Unicode length","name","🦀"*50,None,None),
        ("short","shortDescription","x"*101,"short_description_length","required_or_too_long"),
        ("duration","description","Access for 12 hours","duration_disclosure",None),
        ("timer","description","Access valid 7-day","duration_disclosure",None),
        ("wheel","shortDescription","Spin  THE Wheel","prize_wheel_restriction",None),
        ("text","name","Get XP","restricted_monetization_term",None),
        ("accent","description","Visit the cásiño","moderation_gambling",None),
        ("obfuscation","description","Try p.0.k.e.r","moderation_gambling",None),
        ("compatibility","shortDescription","ＭＯＲＥ ＰＯＫＥＲ","moderation_gambling",None),
        ("boundaries","name","Express train to the bay",None,None),
        ("contact","shortDescription","Follow me","moderation_external_contact",None),
        ("payout","description","Earn money","moderation_deceptive_or_real_world_value",None),
        ("age","offerRestrictions",{"minimumPurchaseAge":-1},"minimum_purchase_age",None),
        ("platform","offerRestrictions",{"blockedPlatformFamilies":["Tablet"]},"platform_family",None),
        ("country","offerRestrictions",{"blockedCountryCodes":["XX"]},"country_code",None),
        ("duplicate","offerRestrictions",{"blockedCountryCodes":["CA","CA"]},"restriction_duplicate",None),
        ("durable","maxCount",2,"durable_maxcount_one","invalid_type_or_count"),
        ("consume","autoConsume",True,"durable_not_consumable",None),
    ]:
        item=case(key,ts,rs)["entitlements"][0]
        item[field]=val
    for label,n in [("quantity",5),("overflow",9007199254740991)]:
        rule="bundle_effective_quantity" if n==5 else "bundle_effective_quantity_overflow"
        v=case(label,rule)
        v["bundles"][0]["items"]=[{"entitlementId":"box","quantity":2}]
        v["bundles"].append(dict(v["bundles"][0],verseKey="combo",id="combo",items=[{"bundleId":"kit","quantity":n},{"entitlementId":"box","quantity":1}]))
    v=case("cycle","bundle_cycle","bundle_cycle_or_depth")
    v["bundles"][0]["items"]=[{"bundleId":"kit","quantity":1}]
    v=case("runtime bundle","dynamic_bundle_storefront_unsupported")
    v["bundles"][0]["dynamicOffer"]={"priceBehavior":"runtime"}
    v=case("empty store","all_offers_empty")
    v["storefrontMembership"]["allOffers"]=[]
    v=case("extended text","description_length","generated_description_length")
    v["entitlements"][0].update(description="x"*490,durationDescription="Limited to one day")
    v=case("odds","random_item_description_length","generated_description_length")
    v["entitlements"][1]["description"]="x"*484
    v=case("nested odds","bundle_random_item_description_length","generated_description_length")
    v["bundles"][0]["description"]="x"*485
    v=case("missing odds","paid_random_odds_required")
    v["entitlements"][1]["flags"]["paidRandomItemOdds"]=""
    v=case("variant","duration_disclosure")
    v["entitlements"][0]["alternateOffers"][0]["description"]="A temporary pass"
    v=case("config symbol","generated_symbol_unique")
    v["generatedModuleConfiguration"]["deviceClassName"]="GetBoxCount"
    v=case("device symbol","generated_symbol_unique")
    v["bundles"][0]["verseKey"]="OpenBoxPurchase"
    v=case("retired","retired_verse_key_reuse","invalid_duplicate_or_retired")
    v["retiredVerseKeys"]=["BOX"]
    v=case("identity","public_identity_unique")
    v["entitlements"][1]["publicIdentity"]={"apiStem":"Box","metadataStem":"OriginalPass","entitlementStem":"box","priceStem":"box","offerStem":"box"}
    return entries

def tagged(modules,cases):
    raw=subprocess.check_output(["git","archive","--format=zip",tag,"src","shared"],cwd=root)
    with tempfile.TemporaryDirectory(prefix="utm-tag-validation-") as d:
        with zipfile.ZipFile(io.BytesIO(raw)) as z:z.extractall(d)
        (P(d)/"probe.cjs").write_text("""
const {validateEntireProject}=require('./src/services/validator.ts')
const docs=JSON.parse(require("fs").readFileSync(0,"utf8"))
const run=v=>validateEntireProject(v.entitlements,v.bundles,{...v.generatedModuleConfiguration,generateStorefrontBinding:false,targetVerseFileName:'managed_transactions.verse'},v.storefrontMembership,v.retiredVerseKeys||[]).map(i=>[i.ruleName,i.severity])
process.stdout.write(JSON.stringify(docs.map(run)))
""")
        return json.loads(subprocess.check_output(["node","--require",str(modules/"tsx/dist/cjs/index.cjs"),"probe.cjs"],
            cwd=d,env=dict(os.environ,NODE_PATH=str(modules)),input=json.dumps([row["catalog"] for row in cases]).encode(),timeout=30))

def prove(rows,expected,cli):
    assert len(rows)==len(expected)
    results={}
    with tempfile.TemporaryDirectory(prefix='utm-validation-') as d:
        for row,legacy in zip(rows,expected):
            f=P(d)/"catalog.json"
            f.write_text(json.dumps(row["catalog"]),encoding="utf8")
            native=json.loads(subprocess.check_output([cli,"validate",str(f)],timeout=10))
            name=row["case"]
            target=row["rule"]
            severity=[s for k,s in legacy if k==target]
            if target:
                assert severity,(name,legacy)
                found=[issue.get("rule") for issue in native["issues" if severity[0]=="error" else "warnings"]]
                assert row["native"] in found,(name,found,legacy)
            else:
                assert not legacy and not native["warnings"],(name,legacy,native)
            assert native["valid"] == all(s!="error" for _,s in legacy),(name,legacy,native)
            results[name]=legacy
    return results

if __name__=="__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("--cli",type=P,required=True)
    group=parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--modules",type=P)
    group.add_argument("--offline",action="store_true")
    parser.add_argument("--record",action="store_true")
    args=parser.parse_args()
    rows=cases()
    receipt=folder/"validator-tag.json"
    if args.offline:
        saved=json.loads(receipt.read_bytes())
        assert saved["source"]==tag and list(saved["cases"])==[r["case"] for r in rows]
        proof=list(saved["cases"].values())
    else:proof=tagged(args.modules.resolve(),rows)
    result=prove(rows,proof,args.cli.resolve())
    expected={"source":tag,"cases":result}
    if args.record and not args.offline:receipt.write_text(json.dumps(expected,indent=2)+"\n",encoding='utf8')
    assert json.loads(receipt.read_bytes())==expected
    print(f"{len(rows)} validation cases passed (tagged {'receipts' if args.offline else 'TypeScript'} vs native CLI)")

