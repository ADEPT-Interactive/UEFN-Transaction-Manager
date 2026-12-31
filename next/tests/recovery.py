"""Offline migration acceptance, independent of legacy launcher process lifetime."""
import base64,json,pathlib,subprocess,sys,tempfile
P=pathlib.Path
binary=P(sys.argv[1]).resolve()
def command(*args):
    return json.loads(subprocess.check_output([binary,*args],timeout=15))
def verify(source,prefs,snapshot):
    expected=json.loads(prefs.read_bytes())
    saved=json.loads(snapshot.read_bytes())
    if saved["preferences"]!=expected or base64.b64decode(saved["originalBase64"],validate=True)!=source.read_bytes():
        return False
    # Fresh processes read both sides. Check every field including public identities,
    # retired names, binding flags, order and generated module configuration.
    original=command("export",source)
    if saved["catalog"]!=original or command("export",snapshot)!=original:
        return False
    if not command("validate",snapshot)["valid"]:
        return False
    args=["--storefront-binding"] if expected["config"]["generateStorefrontBinding"] else []
    return command("generate",snapshot,*args)["verse"]==source.read_text(encoding="utf8")
with tempfile.TemporaryDirectory(prefix="utm-recovery-") as folder:
    root=P(folder)
    for kind in ("static","dynamic","storefront"):
        source=root/(kind+".verse")
        data=P(__file__).with_name(kind+".fixture").read_bytes()
        source.write_bytes(data)
        prefs=root/(kind+".json")
        prefs.write_text(json.dumps(dict(config=dict(generateStorefrontBinding=kind=="storefront"),dismissedWarnings=["sample"])))
        target=root/(kind+".snapshot")
        assert command("migrate","apply",source,target,prefs)["status"]=="created"
        assert verify(source,prefs,target)
        good=target.read_bytes()
        for fault in ("preferences","key","module","original"):
            test=json.loads(good)
            if fault=="preferences":test["preferences"]["dismissedWarnings"]=[]
            if fault=="key":test["catalog"]["entitlements"][0]["verseKey"]="changed"
            if fault=="module":test["catalog"]["generatedModuleConfiguration"]["deviceClassName"]="changed"
            if fault=="original":test["originalBase64"]="AA=="
            target.write_text(json.dumps(test))
            assert not verify(source,prefs,target)
            assert source.read_bytes()==data
        target.write_bytes(good)
        assert command("migrate","apply",source,target,prefs)["status"]=="unchanged"
        assert verify(source,prefs,target)
        print(kind,"fresh reopen and regeneration passed; 4 faults blocked, original retained")
