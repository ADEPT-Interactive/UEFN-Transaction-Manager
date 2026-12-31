"""Behavior against a synthetic canonical catalog exported by tests/oracle.ts."""
import json, pathlib, subprocess, sys, tempfile, unittest

exe=pathlib.Path(sys.argv.pop(1)).resolve()
root=pathlib.Path(__file__).parent

class Catalog(unittest.TestCase):
    def setUp(self):
        folder=tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.file=pathlib.Path(folder.name)/"catalog.json"
        self.data=json.loads((root/"catalog.json").read_bytes())

    def run_cli(self,command,ops=None,fail=False):
        original=json.dumps(self.data).encode()
        self.file.write_bytes(original)
        cmd=[exe,command,self.file]
        if ops is not None:
            path=self.file.with_name("patch.json")
            path.write_text(json.dumps(ops))
            cmd.append(path)
        result=subprocess.run(cmd,capture_output=True,timeout=5)
        self.assertEqual(result.returncode,2 if fail else 0,result.stderr)
        self.assertEqual(self.file.read_bytes(),original)
        return json.loads(result.stderr if fail else result.stdout)

    def test_verse(self):
        output=self.run_cli("verse-preview")
        self.assertEqual(output["verse"],(root/"static.golden").read_text(encoding="utf8"))
        self.data["entitlements"][0]["dynamicOffer"]={"priceBehavior":"runtime"}
        self.assertIn("MakeVipPassDynamicOffer",self.run_cli("verse-preview")["verse"])

    def test_dynamic_reference(self):
        fixture=root/"dynamic.fixture"
        source=fixture.read_text(encoding="utf8")
        expected=source[source.index("IslandInfo<public> := module:"):source.index("# Generated editable metadata")]
        actual=json.loads(subprocess.check_output([exe,"verse-preview",fixture]))
        self.assertEqual(actual["verse"],expected)
        self.assertEqual(len(actual["dynamicPurchaseMethods"]),6)
        for method in actual["dynamicPurchaseMethods"]:
            self.assertIn(method,source)
        self.data=json.loads(subprocess.check_output([exe,"export",fixture]))
        self.data["bundles"][1]["dynamicOffer"]={"priceBehavior":"runtime"}
        self.assertFalse(self.run_cli("validate")["valid"])

    def test_marketplace(self):
        record=self.data["entitlements"][0]
        record.update(autoConsume=True,offerRestrictions={"blockedCountryCodes":["ZZ"],"blockedPlatformFamilies":["other"]})
        rules={x["rule"] for x in self.run_cli("validate")["issues"]}
        self.assertTrue({"country_code","platform_family","durable_not_consumable"}<=rules)
        record.update(autoConsume=False,offerRestrictions={"blockedCountryCodes":["CA","CA"],"blockedPlatformFamilies":["Windows"]})
        record["flags"]["paidRandomItem"]=True
        result=self.run_cli("validate")
        self.assertTrue(result["valid"])
        self.assertTrue({"restriction_duplicate","paid_random_odds_required"}<={x["rule"] for x in result["warnings"]})

    def test_complete_managed(self):
        for name in ("static","dynamic","storefront"):
            source=root/(name+".fixture")
            args=["--storefront-binding"] if name=="storefront" else []
            result=json.loads(subprocess.check_output([exe,"generate",source,*args]))
            self.assertFalse(result["compiled"])
            self.assertEqual(result["verse"],source.read_text(encoding="utf8"))
            self.file.write_text(result["verse"],encoding="utf8")
            self.assertEqual(json.loads(subprocess.check_output([exe,"export",source])),
                             json.loads(subprocess.check_output([exe,"export",self.file])))

    def test_updates(self):
        ops=[dict(op="update",group="alternateOffers",parentId="pass",id="alt",value={"priceVBucks":300}),
             dict(op="update",group="entitlements",id="pass",value={"name":"Renamed"})]
        catalog=self.run_cli("patch",ops)["catalog"]
        self.data["entitlements"][0]["name"]="Renamed"
        self.data["entitlements"][0]["alternateOffers"][0]["priceVBucks"]=300
        self.assertEqual(catalog,self.data)
        for key in ["id","verseKey","publicIdentity","alternateOffers"]:
            ops[1]["value"]={key:"other"}
            self.run_cli("patch",ops,True)

    def test_membership(self):
        ops=[dict(op="delete",group="bundles",id="kit")]
        self.assertNotIn("catalog",self.run_cli("patch",ops))
        ops.append(dict(op="set",group="allOffers",value=[{"entitlementId":"pass"}]))
        ops.append(dict(op="create",group="focused",value=dict(id="shop",verseKey="shop",name="Shop",
                   entries=[{"entitlementId":"box"}],generateTriggerBinding=True)))
        draft=self.run_cli("patch",ops)["catalog"]
        self.assertEqual(draft["retiredVerseKeys"],["starter_kit"])
        self.assertEqual(draft["storefrontMembership"]["focused"][0]["id"],"shop")
        ops.append(dict(op="create",group="bundles",value=self.data["bundles"][0]))
        self.assertNotIn("catalog",self.run_cli("patch",ops))

    def test_constraints(self):
        for group,record,field,bad in [
            ("entitlements","pass","maxCount",2),("entitlements","pass","priceVBucks",125),
            ("entitlements","pass","iconTexture","Icons.Bad()"),
            ("bundles","kit","items",[dict(bundleId="kit",quantity=1)]),
            ("bundles","kit","items",[dict(entitlementId="pass",quantity=2)]),
            ("bundles","kit","items",[dict(entitlementId="box",offerVerseKey="pass_alt",quantity=1)])]:
            result=self.run_cli("patch",[dict(op="update",group=group,id=record,value={field:bad})])
            self.assertNotIn("catalog",result)
            self.assertTrue(result["validation"]["issues"])

    def test_mcp(self):
        ops=[dict(op="update",group="bundles",id="kit",value={"priceVBucks":450})]
        expected=self.run_cli("patch",ops)
        self.assertEqual(len(expected["review"]["changes"]),1)
        calls=[("utm_patch_preview",{"operations":ops}),("utm_validate",{}),("utm_verse_preview",{}),("utm_generate",{})]
        frames=[dict(jsonrpc="2.0",id=i,method="tools/call",params=dict(name=n,arguments=a)) for i,(n,a) in enumerate(calls)]
        data="".join(json.dumps(f)+"\n" for f in frames).encode()
        replies=subprocess.check_output([exe,"mcp",self.file],input=data,timeout=5).splitlines()
        values=[json.loads(line)["result"]["structuredContent"] for line in replies]
        self.assertEqual(values,[expected,self.run_cli("validate"),self.run_cli("verse-preview"),self.run_cli("generate")])

if __name__=="__main__":
    unittest.main()
