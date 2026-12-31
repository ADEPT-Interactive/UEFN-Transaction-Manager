import pathlib,sys,tempfile,json,subprocess
P=pathlib.Path
for name in ["static","dynamic","storefront"]:
    with tempfile.TemporaryDirectory() as d:
        root=P(d)
        content=root/"Content"
        content.mkdir()
        path=content/"managed_transactions.verse"
        before=(P(__file__).parent/(name+".fixture")).read_bytes()
        path.write_bytes(before)
        data=json.loads(subprocess.check_output([sys.argv[1],"export",path]))
        for row in data["entitlements"]+data["bundles"]:
            for r in [row]+row.get("alternateOffers",[]):
                package=content.joinpath(*r["iconTexture"].split(".")).with_suffix(".uasset")
                package.parent.mkdir(parents=True,exist_ok=True)
                package.write_bytes(b"synthetic package presence only")
        ops=root/"ops.json"
        ops.write_text(json.dumps([dict(op="update",group="entitlements",id=data["entitlements"][0]["id"],value={"name":"Updated"})]))
        backup=root/"original.utmbak"
        def run(action,fail=False):
            p=subprocess.run([sys.argv[1],"sync",action,path,ops,backup],capture_output=True,timeout=10)
            if fail:
                assert p.returncode==2,p.stdout[:100]
                return
            assert not p.returncode,p.stderr
            return json.loads(p.stdout)["state"]
        assert run("plan")=="preview" and not backup.exists() and path.read_bytes()==before
        assert run("apply")=="applied" and backup.read_bytes()==before
        after=path.read_bytes()
        assert before!=after and run("apply")=="unchanged"
        path.write_bytes(after+b"# concurrent change")
        run("rollback",True)
        assert path.read_bytes().endswith(b"concurrent change")
        path.write_bytes(after)
        assert run("rollback")=="restored" and run("rollback")=="unchanged"
        assert before==path.read_bytes()==backup.read_bytes()
        print(name,"plan, apply, replay, conflict guard, exact restore passed")
