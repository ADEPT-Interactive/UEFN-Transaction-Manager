"""Offline acceptance suite. Pass a built utm executable. No editor or network."""
import base64, json, pathlib, subprocess, sys, tempfile, unittest

exe = pathlib.Path(sys.argv.pop(1)).resolve()


class Offline(unittest.TestCase):
    def test_command_discovery_without_side_effects(self):
        def invoke(*args,success=True):
            result=subprocess.run([exe,*args],cwd=self.root,capture_output=True,timeout=8)
            if success:
                self.assertEqual(result.returncode,0,result.stderr)
                self.assertFalse(result.stderr)
                return result.stdout
            self.assertEqual(result.returncode,2)
            self.assertFalse(result.stdout)
            self.assertTrue(json.loads(result.stderr)['error'])
        initial={p.name:p.read_bytes() for p in self.root.iterdir()}
        index=json.loads(invoke('help','--json'))
        self.assertEqual(index['format'],'utm.commands.1')
        self.assertEqual(index['version'],json.loads(invoke('version'))['version'])
        self.assertIn(index['version'].encode(),invoke('--version'))
        data={r['name']:r for r in index['commands']}
        self.assertEqual(len(data),len(index['commands']))
        self.assertEqual(data['sync']['effect'],'project')
        self.assertEqual(data['template-preview']['effect'],'preview')
        self.assertEqual(data['mcp']['effect'],'optional-export')
        self.assertNotIn('private-setup',data)
        self.assertEqual('wine-workflow' in data,index['platform']=='linux')
        self.assertEqual('workflow' in data,index['platform']=='windows')
        self.assertIn(b'template-preview',invoke('--help'))
        self.assertEqual(invoke('sync','--help'),invoke('help','sync'))
        self.assertEqual(json.loads(invoke('sync','--help','--json'))['commands'],[data['sync']])
        invoke('help','missing',success=False)
        invoke('sync',success=False)
        self.assertEqual({p.name:p.read_bytes() for p in self.root.iterdir()},initial)

    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = pathlib.Path(folder.name)
        self.source = self.root / "data.json"
        self.data = dict(schemaVersion=4, entitlements=[
            dict(id="a", verseKey="Keep", name="Étoile", publicIdentity={"apiStem":"Historic"},
                 alternateOffers=[dict(id="b", verseKey="Alt", name="Alt")])],
            bundles=[], retiredVerseKeys=["Gone"], future=123456789012345678901234)
        self.save()

    def save(self):
        self.source.write_text(json.dumps(self.data), encoding="utf8")

    def cli(self, *args, fail=False):
        p = subprocess.run([exe, *args], capture_output=True, timeout=10)
        self.assertEqual(p.returncode, 2 if fail else 0, p.stderr)
        return json.loads(p.stderr if fail else p.stdout)

    def test_roundtrip(self):
        for version in [2,3,4]:
            self.data["schemaVersion"] = version
            self.save()
            enc = base64.b64encode(self.source.read_bytes()).decode()
            text = ("# UEFN_ENTITLEMENT_MANAGER_DATA_BEGIN\n# UEM_DATA " + enc[:100]
                    + "\n# UEM_DATA " + enc[100:] + "\n# UEFN_ENTITLEMENT_MANAGER_DATA_END\n")
            self.source.write_text(text)
            self.assertEqual(self.cli("export",self.source),self.data)
            self.source.write_text(text*2)
            self.cli("export",self.source,fail=True)
        self.data["schemaVersion"]=5
        self.save()
        self.cli("export",self.source,fail=True)

    def test_edit(self):
        original = self.source.read_bytes()
        changed = self.cli("rename",self.source,"b","New")
        self.data["entitlements"][0]["alternateOffers"][0]["name"]="New"
        self.assertEqual(changed,self.data)
        self.assertEqual(original,self.source.read_bytes())
        self.data["retiredVerseKeys"]=["KEEP"]
        self.save()
        self.assertTrue(self.cli("inspect",self.source)["issues"])
        self.cli("rename",self.source,"b","New",fail=True)

    def test_no_nested_or_unreadable_snapshots(self):
        bom = b'\xef\xbb\xbf'
        original = bom + self.source.read_bytes()
        self.source.write_bytes(original)
        prefs = self.root/'settings.json'
        prefs.write_bytes(bom + b'{"dismissedWarnings":["old"]}')
        first, second = self.root/'first', self.root/'second'
        self.assertEqual(self.cli("migrate","apply",self.source,first,prefs)["status"],"created")
        archive = first.read_bytes()
        self.assertEqual(base64.b64decode(json.loads(archive)['originalBase64']),original)
        self.assertEqual(json.loads(archive)['preferences'],{"dismissedWarnings":["old"]})
        for contents in [archive, bom + archive, b"  " + archive,
                         b"# UEFN_ENTITLEMENT_MANAGER_DATA_BEGIN\n# UEM_DATA " +
                         base64.b64encode(archive) + b"\n# UEFN_ENTITLEMENT_MANAGER_DATA_END\n"]:
            first.write_bytes(contents)
            self.assertEqual(self.cli("export",first),self.data)
            for action in ("plan","apply","rollback"):
                result = self.cli("migrate",action,first,second,fail=True)
                self.assertIn("already a snapshot",result["error"])
                self.assertFalse(second.exists())
                self.assertEqual(first.read_bytes(),contents)
        self.assertEqual(self.source.read_bytes(),original)
        # A crafted wrapper must never be decoded as a regular inner catalog.
        outer = json.loads(archive)
        inner = dict(self.data,format="utm5.snapshot.1")
        outer.update(originalBase64=base64.b64encode(json.dumps(inner).encode()).decode(),catalog=inner)
        first.write_text(json.dumps(outer),encoding="utf8")
        self.cli("export",first,fail=True)
        try:
            second.symlink_to(self.root/"missing")
        except (OSError,NotImplementedError):
            return
        for action in ("plan","apply","rollback"):
            self.cli("migrate",action,self.source,second,fail=True)
        self.assertTrue(second.is_symlink())
        self.assertFalse((self.root/"missing").exists())

    def test_migration(self):
        prefs = self.root/"prefs.json"
        prefs.write_text('{"dismissedWarnings":["old"]}')
        target = self.root/"draft"
        def migrate(action,fail=False):
            return self.cli("migrate",action,self.source,target,prefs,fail=fail)
        self.assertEqual(migrate("plan")["status"],"would-create")
        self.assertFalse(target.exists())
        self.assertEqual(migrate("apply")["status"],"created")
        original = target.read_bytes()
        self.assertEqual(self.cli("export",target),self.data)
        self.assertEqual(migrate("apply")["status"],"unchanged")
        self.assertEqual(base64.b64decode(json.loads(original)["originalBase64"]),self.source.read_bytes())
        self.assertEqual(json.loads(original)["preferences"],json.loads(prefs.read_bytes()))
        target.write_bytes(b"unrelated")
        migrate("apply",True)
        migrate("rollback",True)
        self.assertEqual(target.read_bytes(),b"unrelated")
        target.write_bytes(original)
        self.assertEqual(migrate("rollback")["status"],"removed")
        self.assertFalse(target.exists())
        self.assertEqual(migrate("rollback")["status"],"absent")

    def test_host(self):
        project = self.root/"drive_c"/"My Island"
        content = project/"Plugins"/"Custom"/"Content"
        content.mkdir(parents=True)
        (project/"Island.uefnproject").write_text('{"plugins":[{"name":"Custom","bIsRoot":true}]}')
        (content/"managed_transactions.verse").touch()
        found = self.cli("discover",project)["projects"]
        self.assertEqual(pathlib.Path(found[0]["managed"]).parent,content)
        self.assertTrue(pathlib.Path(self.cli("wine-path",self.root,r"C:\My Island")["path"]).samefile(project))
        check=self.cli("preflight",content,r"C:\My Island\Plugins\Custom\Content",self.root)
        self.assertTrue(check["contentMatches"])
        self.assertFalse(check["writeAllowed"])
        self.assertFalse(self.cli("preflight",content,project)["contentMatches"])
        self.cli("wine-path",self.root,r"C:\..\My Island",fail=True)

    def test_461_discovery(self):
        guid="12345678-abcd-1234-9876-001122334455"
        project=self.root/"Map.uefnproject"
        plugin=dict(name=guid,bIsRoot=True)
        project.write_text(json.dumps(dict(plugins=[plugin])),encoding="utf-8-sig")
        (self.root/"Plugins"/guid/"Content").mkdir(parents=True)
        self.assertEqual(self.cli("discover",self.root)["projects"][0]["assetMount"],guid)
        project.write_text(json.dumps(dict(plugins=[plugin,plugin])))
        self.cli("discover",self.root,fail=True)
        log=self.root/"editor.log"
        content=b"Successfully opened project 'Map.uefnproject'\n"+b"filler\n"*150000
        for suffix,state in [(b"","opened"),(b"Opening project file: New.uefnproject","opening"),
            (b"Current project was closed","closed"),(b"LogInit: Running DelayedAutoRegister Phase StartOfEnginePreInit","starting")]:
            log.write_bytes(content+suffix)
            self.assertEqual(self.cli("editor-log",log)["state"],state)

    def test_mcp_frame_boundaries(self):
        ping = b'{"jsonrpc":"2.0","method":"ping","id":"ok"}'
        limit = 8*1024*1024
        data = [b'\xff',b'[]',b'{"id":1,"method":"ping"}',b'{"jsonrpc":"2.0","method":"ping","id":null}',
                ping.ljust(limit),ping.ljust(limit+1),ping.ljust(limit+6)+ping,ping]
        for version in ["2025-11-25","2025-06-18","2025-03-26","unspecified"]:
            data.append(json.dumps(dict(jsonrpc="2.0",method="initialize",params=dict(protocolVersion=version),id=version)).encode())
        res = subprocess.check_output([exe,"mcp",self.source],input=b'\r\n'.join(data),timeout=20)
        rows = list(map(json.loads,res.splitlines()))
        self.assertEqual(len(data),len(rows))
        self.assertEqual([r.get("error",{}).get("code") for r in rows[:8]],
                         [-32700,-32600,-32600,-32600,None,-32600,-32600,None])
        self.assertEqual(rows[4],dict(jsonrpc="2.0",id="ok",result={}))
        self.assertEqual(rows[7],rows[4])
        for row in rows[8:]:
            self.assertEqual(row["result"]["protocolVersion"],"2025-06-18" if row["id"]=="unspecified" else row["id"])

    def test_mcp(self):
        calls = [("initialize",{}),("notifications/initialized",{}),("tools/list",{}),
                 ("tools/call",{"name":"utm_snapshot"}),("tools/call",{"name":"utm_snapshot","arguments":{"path":"other"}})]
        frames = [dict(jsonrpc="2.0",method=k,params=v,**({"id":i} if i!=1 else {})) for i,(k,v) in enumerate(calls)]
        data = "".join(json.dumps(f)+"\n" for f in frames).encode()
        results = list(map(json.loads,subprocess.check_output([exe,"mcp",self.source],input=data,timeout=10).splitlines()))
        self.assertEqual([r["id"] for r in results],[0,2,3,4])
        self.assertEqual(json.loads(results[2]["result"]["content"][0]["text"]),self.data)
        self.assertEqual(results[-1]["error"]["code"],-32602)


if __name__=="__main__":
    unittest.main()
