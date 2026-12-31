"""Exercise the exact embedded editor script with isolated doubles. No Unreal import."""
from pathlib import Path
import ast, os, sys, types, unittest, tempfile, hashlib, struct
from unittest.mock import patch

module=ast.parse((Path(__file__).parents[1]/'src/texture.py').read_text())
assert isinstance(module.body[-1],ast.Expr)
module.body[-1]=ast.Assign(targets=[ast.Name(id='response',ctx=ast.Store())],value=module.body[-1].value)
program=compile(ast.fix_missing_locations(module),'texture.py','exec')
NS=types.SimpleNamespace

class EditorScript(unittest.TestCase):
    def setUp(self):
        self.source='/Island/Icons/Source.Source'
        self.target='/Island/Store/Pass_Icon.Pass_Icon'
        self.job=dict(mount='/Island',project=__file__,pid=os.getpid(),check=[self.source],source=self.source,target=self.target)
        self.assets={self.source:'Texture2D'}
        self.imports=[]
        self.exported=[]
        self.color=6
        self.wrong_result=False
        def load(name):
            return NS(get_class=lambda:NS(get_name=lambda:self.assets[name]),get_path_name=lambda:name)
        lib=NS(does_asset_exist=lambda key:key in self.assets,load_asset=load,get_project_root_asset_directory=lambda:'Island')
        def export(task):
            self.exported.append(task.filename)
            Path(task.filename).write_bytes(bytes.fromhex('89504e470d0a1a0a')+bytes(4)+b'IHDR'+bytes(9)+bytes([self.color])+bytes(7))
            return True
        def create(tasks):
            for task in tasks:
                self.imports.append(task)
                self.assets[self.target]='Texture2D'
                task.imported_object_paths=[] if self.wrong_result else [self.target]
        project=NS(get_project_file_name=lambda:__file__)
        world=NS(get_path_name=lambda:'/Island/Level.Level')
        manager=NS(get_main_opened_project=lambda:project,get_editor_world=lambda:world)
        self.api=NS(EditorAssetLibrary=lib,AssetExportTask=NS,AssetImportTask=NS,TextureExporterPNG=NS,
            Exporter=NS(run_asset_export_task=export),AssetToolsHelpers=NS(get_asset_tools=lambda:NS(import_asset_tasks=create)),
            get_editor_subsystem=lambda _:manager,ValkyrieProjectManager=NS,UnrealEditorSubsystem=NS,log_warning=lambda _:None)
    def invoke(self):
        env={'job':self.job}
        with patch.dict(sys.modules,{'unreal':self.api}):
            exec(program,env)
        self.assertFalse(any(Path(name).exists() for name in self.exported))
        return env['response']
    def test_bound_png_and_destination(self):
        # Deliberately tiny stand-in data. This test covers the editor script's identity, digest
        # and import guards. Real decode and encoding are covered by the native codec tests.
        with tempfile.TemporaryDirectory() as folder:
            p=Path(folder)/"Pass_Icon.png"
            self.job.pop("source")
            self.job.update(png=str(p),digest="0"*64)
            data=bytes.fromhex("89504e470d0a1a0a")+bytes(4)+b"IHDR"+struct.pack(">II",256,256)+bytes([8,6])+bytes(7)
            p.write_bytes(data)
            self.assertEqual(self.invoke(),"CHANGED_PNG")
            self.job.update(digest=hashlib.sha256(data).hexdigest(),target="/Other/Store/Pass_Icon.Pass_Icon")
            self.assertEqual(self.invoke(),"EDITOR_PROJECT_MISMATCH")
            self.job.update(target=self.target)
            self.assertEqual(self.invoke(),"IMPORTED")
            self.assertEqual(self.invoke(),"TARGET_EXISTS")
            self.assertFalse(self.exported)
            self.assertEqual(len(self.imports),1)
            self.assertFalse(self.imports[0].replace_existing)
            self.assertEqual(p.read_bytes(),data)
    def test_invalid_prepared_dimensions(self):
        with tempfile.TemporaryDirectory() as folder:
            p=Path(folder)/"Pass_Icon.png"
            self.job.pop("source")
            for n in [0,95,4095,8192]:
                data=bytes.fromhex("89504e470d0a1a0a")+bytes(4)+b"IHDR"+struct.pack(">II",n,256)+bytes([8,6])+bytes(7)
                p.write_bytes(data)
                self.job.update(png=str(p),digest=hashlib.sha256(data).hexdigest())
                self.assertEqual(self.invoke(),"UNSUPPORTED_PNG")
                self.assertFalse(self.imports)
    def test_no_replacement(self):
        self.assertEqual(self.invoke(),'IMPORTED')
        task,=self.imports
        self.assertFalse(task.replace_existing)
        self.assertEqual(task.destination_name,'Pass_Icon')
        self.assertEqual(task.destination_path,'/Island/Store')
        self.assertEqual(self.invoke(),'TARGET_EXISTS')
        self.assertEqual(len(self.imports),1)
    def test_wrong_class(self):
        self.assets[self.source]='Material'
        self.assertEqual(self.invoke(),'EXPECTED_TEXTURE2D')
        self.assertFalse(self.exported)
    def test_foreign_session(self):
        self.job['pid']+=1
        self.assertEqual(self.invoke(),'EDITOR_PROJECT_MISMATCH')
        self.assertFalse(self.exported)
    def test_bad_alpha(self):
        self.color=2
        self.assertEqual(self.invoke(),'RGBA_PNG_REQUIRED')
        self.assertFalse(self.imports)
    def test_uncertain(self):
        self.wrong_result=True
        self.assertEqual(self.invoke(),'CHECK_IMPORT_RESULT')
        self.assertEqual(self.invoke(),'TARGET_EXISTS')
    def test_wine_read_only_handshake(self):
        self.job['wineProbe']=True
        self.assertEqual(self.invoke(),'EDITOR_PROJECT_MISMATCH')
        self.job={k:self.job[k] for k in ('mount','project','wineProbe')}
        self.job['check']=[]
        self.assertEqual(self.invoke(),'VERIFIED:'+str(os.getpid()))
        self.job['mount']='/Other'
        self.assertEqual(self.invoke(),'EDITOR_PROJECT_MISMATCH')
    def test_verification_only(self):
        del self.job['source']
        self.assertEqual(self.invoke(),'VERIFIED')
        del self.assets[self.source]
        self.assertEqual(self.invoke(),'MISSING_EDITOR_ASSET')
        self.assertFalse(self.exported)

if __name__=='__main__':unittest.main()
