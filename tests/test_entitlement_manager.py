import json
import os
import struct
import sys
import tempfile
import time
import types
import unittest
import zlib
from unittest import mock


def rgba_png(width, height, pixels):
    raw = b"".join(b"\x00" + bytes(channel for pixel in pixels[y * width:(y + 1) * width] for channel in pixel) for y in range(height))

    def chunk(kind, payload):
        return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", zlib.crc32(kind + payload) & 0xffffffff)

    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")


class EntitlementManagerPathTests(unittest.TestCase):
    def test_auto_connector_only_claims_the_matching_open_project(self):
        import uefn_auto_connector

        with tempfile.TemporaryDirectory() as temp_dir:
            active_content = os.path.join(temp_dir, "Active", "Content")
            other_content = os.path.join(temp_dir, "Other", "Content")
            os.makedirs(active_content)
            os.makedirs(other_content)
            connector = types.SimpleNamespace(
                get_uefn_content_dir=lambda: active_content,
                get_uefn_asset_mount=lambda: "/ActiveProject",
            )
            self.assertTrue(uefn_auto_connector._session_matches_this_project(connector, {
                "contentRoot": active_content,
                "assetMount": "/ActiveProject",
            }))
            self.assertFalse(uefn_auto_connector._session_matches_this_project(connector, {
                "contentRoot": other_content,
                "assetMount": "/OtherProject",
            }))

    def test_local_launcher_skips_editor_texture_callback_without_unreal(self):
        import entitlement_manager

        with mock.patch.dict(sys.modules, {"unreal": None}):
            self.assertIsNone(entitlement_manager.install_texture_import_bridge(43210, "editor-secret"))

    def test_uefn_mount_resolves_project_content_instead_of_host_content(self):
        import entitlement_manager

        with tempfile.TemporaryDirectory() as temp_dir:
            host_content = os.path.join(temp_dir, "FortniteGame", "Content")
            project_content = os.path.join(temp_dir, "UEFNProject", "Content")
            os.makedirs(host_content)
            os.makedirs(project_content)

            unreal = types.SimpleNamespace(
                Paths=types.SimpleNamespace(
                    project_content_dir=lambda: host_content,
                    project_dir=lambda: os.path.dirname(host_content),
                    convert_relative_path_to_full=lambda path: path,
                ),
                EditorAssetLibrary=types.SimpleNamespace(
                    get_project_root_asset_directory=lambda: "/UEFNProject/",
                ),
                PluginBlueprintLibrary=types.SimpleNamespace(
                    get_plugin_content_dir=lambda name: project_content if name == "UEFNProject" else None,
                ),
            )

            with mock.patch.dict(sys.modules, {"unreal": unreal}):
                self.assertEqual(entitlement_manager.get_uefn_content_dir(), os.path.normpath(project_content))

    def test_uefn_project_plugin_fallback_resolves_mount_when_root_reports_game(self):
        import entitlement_manager

        with tempfile.TemporaryDirectory() as temp_dir:
            project_dir = os.path.join(temp_dir, "Fortnite Projects", "UEFNProject")
            plugin_dir = os.path.join(project_dir, "Plugins", "UEFNProject")
            project_content = os.path.join(plugin_dir, "Content")
            host_content = os.path.join(temp_dir, "FortniteGame", "Content")
            os.makedirs(project_content)
            os.makedirs(host_content)
            open(os.path.join(project_dir, "UEFNProject.uefnproject"), "w").close()

            plugin_library = types.SimpleNamespace(
                get_enabled_plugin_names=lambda: ["UEFNProject"],
                get_plugin_base_dir=lambda name: plugin_dir if name == "UEFNProject" else None,
                get_plugin_content_dir=lambda name: project_content if name == "UEFNProject" else None,
            )
            unreal = types.SimpleNamespace(
                Paths=types.SimpleNamespace(
                    project_content_dir=lambda: host_content,
                    project_dir=lambda: os.path.dirname(host_content),
                    convert_relative_path_to_full=lambda path: path,
                ),
                EditorAssetLibrary=types.SimpleNamespace(get_project_root_asset_directory=lambda: "/Game/"),
                PluginBlueprintLibrary=plugin_library,
            )

            with mock.patch.dict(sys.modules, {"unreal": unreal}):
                self.assertEqual(entitlement_manager.get_uefn_content_dir(), os.path.normpath(project_content))
                self.assertEqual(entitlement_manager.get_uefn_asset_mount(), "/UEFNProject")

    def test_uefn_mount_normalizes_bare_project_root_reported_by_live_editor(self):
        import entitlement_manager

        unreal = types.SimpleNamespace(
            EditorAssetLibrary=types.SimpleNamespace(
                get_project_root_asset_directory=lambda: "Asset_Sandbox",
            ),
        )

        with mock.patch.dict(sys.modules, {"unreal": unreal}):
            self.assertEqual(entitlement_manager.get_uefn_asset_mount(), "/Asset_Sandbox")

    def test_editor_project_readiness_uses_mounted_world_when_host_project_dir_is_reported(self):
        import entitlement_manager

        world = types.SimpleNamespace(get_path_name=lambda: "/TaB/TaB.TaB")
        unreal = types.SimpleNamespace(
            Paths=types.SimpleNamespace(
                project_file_path=None,
                project_dir=lambda: "../../../FortniteGame/",
            ),
            EditorLevelLibrary=types.SimpleNamespace(get_editor_world=lambda: world),
        )

        self.assertTrue(entitlement_manager._editor_project_is_ready(unreal, r"C:\TaB\TaB.uefnproject", "/TaB"))

    def test_editor_project_readiness_fails_closed_without_a_mounted_project_world(self):
        import entitlement_manager

        unreal = types.SimpleNamespace(
            Paths=types.SimpleNamespace(project_file_path=None, project_dir=lambda: "../../../FortniteGame/"),
            EditorLevelLibrary=types.SimpleNamespace(get_editor_world=lambda: None),
        )

        self.assertFalse(entitlement_manager._editor_project_is_ready(unreal, r"C:\TaB\TaB.uefnproject", "/TaB"))

    def test_host_uproject_requires_exact_plugin_content_and_world(self):
        import entitlement_manager

        with tempfile.TemporaryDirectory() as content:
            unreal = types.SimpleNamespace(
                Paths=types.SimpleNamespace(project_file_path=lambda: "D:/Fortnite/FortniteGame/FortniteGame.uproject"),
                PluginBlueprintLibrary=types.SimpleNamespace(get_plugin_content_dir=lambda name: content if name == "TaB" else ""),
                EditorLevelLibrary=types.SimpleNamespace(get_editor_world=lambda: types.SimpleNamespace(get_path_name=lambda: "/TaB/TaB.TaB")),
            )
            result = entitlement_manager._editor_project_readiness(unreal, "C:/Projects/TaB.uefnproject", "/TaB", content)
            self.assertTrue(result["ready"])
            self.assertFalse(entitlement_manager._editor_project_readiness(unreal, "C:/Projects/TaB.uefnproject", "/TaB")["ready"])
            self.assertEqual(entitlement_manager._editor_project_readiness(unreal, "C:/Projects/TaB.uefnproject", "/TaB", content + '-other')["reason"], "project-content-mismatch")
            unreal.EditorLevelLibrary.get_editor_world = lambda: types.SimpleNamespace(get_path_name=lambda: "/Other/Other.Other")
            self.assertEqual(entitlement_manager._editor_project_readiness(unreal, "C:/Projects/TaB.uefnproject", "/TaB", content)["reason"], "editor-world-mount-mismatch")

    def test_editor_project_readiness_reports_path_and_mount_reasons(self):
        import entitlement_manager

        mismatch = types.SimpleNamespace(
            Paths=types.SimpleNamespace(project_file_path=lambda: r"C:\Other\Other.uefnproject"),
            EditorLevelLibrary=types.SimpleNamespace(get_editor_world=lambda: object()),
        )
        self.assertEqual(entitlement_manager._editor_project_readiness(mismatch, r"C:\TaB\TaB.uefnproject", "/TaB")["reason"], "project-path-mismatch")

        wrong_mount = types.SimpleNamespace(
            Paths=types.SimpleNamespace(project_file_path=None, project_dir=lambda: r"C:\TaB"),
            EditorLevelLibrary=types.SimpleNamespace(get_editor_world=lambda: types.SimpleNamespace(get_path_name=lambda: "/Other/Other.Other")),
        )
        readiness = entitlement_manager._editor_project_readiness(wrong_mount, r"C:\TaB\TaB.uefnproject", "/TaB")
        self.assertEqual(readiness["reason"], "editor-world-mount-mismatch")
        self.assertFalse(readiness["ready"])

    def test_editor_project_readiness_reports_exceptions_without_claiming_ready(self):
        import entitlement_manager

        broken = types.SimpleNamespace(
            Paths=types.SimpleNamespace(project_file_path=lambda: (_ for _ in ()).throw(RuntimeError("not loaded"))),
        )
        readiness = entitlement_manager._editor_project_readiness(broken, r"C:\TaB\TaB.uefnproject", "/TaB")
        self.assertEqual(readiness["reason"], "readiness-check-error")

    def test_project_browser_blocks_an_otherwise_ready_mounted_world(self):
        import entitlement_manager

        unreal = types.SimpleNamespace(Paths=types.SimpleNamespace(project_dir=lambda: "FortniteGame"))
        with mock.patch.object(entitlement_manager, "_editor_has_project_browser", return_value=True):
            readiness = entitlement_manager._editor_project_readiness(unreal, "Project.uefnproject", "/Project")
        self.assertEqual(readiness, {"ready": False, "reason": "project-browser-open"})
        self.assertFalse(readiness["ready"])

    def test_standard_unreal_project_uses_project_content_directory(self):
        import entitlement_manager

        with tempfile.TemporaryDirectory() as project_dir:
            project_content = os.path.join(project_dir, "Content")
            os.makedirs(project_content)
            unreal = types.SimpleNamespace(
                Paths=types.SimpleNamespace(
                    project_content_dir=lambda: project_content,
                    project_dir=lambda: project_dir,
                    convert_relative_path_to_full=lambda path: path,
                ),
                EditorAssetLibrary=types.SimpleNamespace(
                    get_project_root_asset_directory=lambda: "/Game/",
                ),
            )

            with mock.patch.dict(sys.modules, {"unreal": unreal}):
                self.assertEqual(entitlement_manager.get_uefn_content_dir(), os.path.normpath(project_content))

    def test_confirmed_texture_uses_editor_asset_tools_and_saves_content_browser_asset(self):
        import entitlement_manager

        with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as source:
            source.write(b"png")
            source_path = source.name

        imported_paths = []
        saved_paths = []
        synced_paths = []

        class AssetImportTask:
            imported_object_paths = []

        class EditorAssetLibrary:
            @staticmethod
            def get_project_root_asset_directory():
                return "/UEFNProject/"

            @staticmethod
            def make_directory(path):
                imported_paths.append(f"mkdir:{path}")

            @staticmethod
            def does_asset_exist(path):
                return path == "/UEFNProject/EntitlementIcons/VipPass.VipPass"

            @staticmethod
            def load_asset(path):
                return object() if path == "/UEFNProject/EntitlementIcons/VipPass.VipPass" else None

            @staticmethod
            def save_asset(path):
                saved_paths.append(path)
                return True

            @staticmethod
            def sync_browser_to_objects(paths):
                synced_paths.extend(paths)

        class AssetTools:
            @staticmethod
            def import_asset_tasks(tasks):
                tasks[0].imported_object_paths = ["/UEFNProject/EntitlementIcons/VipPass.VipPass"]

        unreal = types.SimpleNamespace(
            EditorAssetLibrary=EditorAssetLibrary,
            AssetImportTask=AssetImportTask,
            AssetToolsHelpers=types.SimpleNamespace(get_asset_tools=lambda: AssetTools()),
            log=lambda _message: None,
        )

        try:
            with mock.patch.dict(sys.modules, {"unreal": unreal}):
                result = entitlement_manager.import_texture_job({
                    "assetFolderName": "EntitlementIcons",
                    "assetName": "VipPass",
                    "sourcePath": source_path,
                })
            self.assertEqual(result["assetObjectPath"], "/UEFNProject/EntitlementIcons/VipPass.VipPass")
            self.assertEqual(imported_paths, ["mkdir:/UEFNProject/EntitlementIcons"])
            self.assertEqual(saved_paths, ["/UEFNProject/EntitlementIcons/VipPass.VipPass"])
            self.assertEqual(synced_paths, saved_paths)
        finally:
            os.unlink(source_path)

    def test_existing_texture_adoption_exports_through_unreal_before_import(self):
        import entitlement_manager

        with tempfile.TemporaryDirectory() as temp_dir:
            source_path = os.path.join(temp_dir, "adopted.png")
            imported_paths = []

            class TextureClass:
                @staticmethod
                def get_name():
                    return "Texture2D"

            class Texture:
                @staticmethod
                def get_class():
                    return TextureClass()

            class AssetImportTask:
                imported_object_paths = []

            class EditorAssetLibrary:
                @staticmethod
                def get_project_root_asset_directory():
                    return "/ProjectMount/"

                @staticmethod
                def load_asset(path):
                    return Texture() if path in {
                        "/ProjectMount/OldShopIcons/Vip.Vip",
                        "/ProjectMount/EntitlementIcons/VipPass.VipPass",
                    } else None

                @staticmethod
                def make_directory(_path):
                    pass

                @staticmethod
                def does_asset_exist(path):
                    return path.endswith("VipPass.VipPass")

                @staticmethod
                def save_asset(_path):
                    return True

                @staticmethod
                def sync_browser_to_objects(_paths):
                    pass

            class AssetTools:
                @staticmethod
                def import_asset_tasks(tasks):
                    tasks[0].imported_object_paths = ["/ProjectMount/EntitlementIcons/VipPass.VipPass"]
                    imported_paths.append(tasks[0].filename)

            class TextureExporterPNG:
                pass

            class AssetExportTask:
                pass

            class Exporter:
                @staticmethod
                def run_asset_export_task(task):
                    with open(task.filename, "wb") as exported:
                        exported.write(rgba_png(2, 1, [(242, 124, 18, 0), (242, 124, 18, 255)]))
                    return True

            unreal = types.SimpleNamespace(
                EditorAssetLibrary=EditorAssetLibrary,
                TextureExporterPNG=TextureExporterPNG,
                AssetExportTask=AssetExportTask,
                Exporter=Exporter,
                AssetImportTask=AssetImportTask,
                AssetToolsHelpers=types.SimpleNamespace(get_asset_tools=lambda: AssetTools()),
                log=lambda _message: None,
            )
            with mock.patch.dict(sys.modules, {"unreal": unreal}):
                result = entitlement_manager.import_texture_job({
                    "assetFolderName": "EntitlementIcons",
                    "assetName": "VipPass",
                    "sourcePath": source_path,
                    "sourceKind": "uefn-texture",
                    "sourceAssetPath": "/ProjectMount/OldShopIcons/Vip.Vip",
                })
            self.assertEqual(result["assetObjectPath"], "/ProjectMount/EntitlementIcons/VipPass.VipPass")
            self.assertEqual(imported_paths, [source_path])
            with open(source_path, "rb") as exported:
                exported_bytes = exported.read()
            self.assertEqual(exported_bytes[25], 6, "adopted Texture2D export must retain the PNG RGBA channel")

    def test_existing_texture_adoption_fails_closed_without_alpha_safe_png_exporter(self):
        import entitlement_manager

        with tempfile.TemporaryDirectory() as temp_dir:
            source_path = os.path.join(temp_dir, "adopted.png")

            class TextureClass:
                @staticmethod
                def get_name():
                    return "Texture2D"

            class Texture:
                @staticmethod
                def get_class():
                    return TextureClass()

            unreal = types.SimpleNamespace(
                EditorAssetLibrary=types.SimpleNamespace(load_asset=lambda _path: Texture()),
                RenderingLibrary=types.SimpleNamespace(export_texture2d=lambda *_args: None),
            )
            with mock.patch.dict(sys.modules, {"unreal": unreal}):
                with self.assertRaisesRegex(RuntimeError, "alpha-safe TextureExporterPNG"):
                    entitlement_manager.import_texture_job({
                        "assetFolderName": "EntitlementIcons",
                        "assetName": "VipPass",
                        "sourcePath": source_path,
                        "sourceKind": "uefn-texture",
                        "sourceAssetPath": "/ProjectMount/OldShopIcons/Vip.Vip",
                    })

    def test_editor_bridge_requests_use_the_editor_session_header(self):
        import entitlement_manager

        response = mock.MagicMock()
        response.__enter__.return_value = response
        response.read.return_value = b"{}"
        with mock.patch.object(entitlement_manager.urllib.request, "urlopen", return_value=response) as urlopen:
            entitlement_manager._bridge_request(43210, "editor-secret", "/api/texture/import/next")

        request = urlopen.call_args.args[0]
        self.assertEqual(request.get_header("X-uem-editor-token"), "editor-secret")
        self.assertIsNone(request.get_header("X-uem-token"))
        self.assertEqual(entitlement_manager.BRIDGE_REQUEST_TIMEOUT_SECONDS, 30.0)
        self.assertEqual(urlopen.call_args.kwargs["timeout"], entitlement_manager.BRIDGE_REQUEST_TIMEOUT_SECONDS)

    def test_python_connector_attaches_to_matching_standalone_session(self):
        import entitlement_manager

        with tempfile.TemporaryDirectory() as temp_dir:
            content_dir = os.path.join(temp_dir, "Project", "Content")
            state_dir = os.path.join(temp_dir, "UEFN Entitlement Manager")
            os.makedirs(content_dir)
            os.makedirs(state_dir)
            with open(os.path.join(state_dir, "active-session.json"), "w", encoding="utf-8") as session_file:
                json.dump({
                    "schemaVersion": 1,
                    "port": 43210,
                    "editorToken": "editor-secret".ljust(48, "x"),
                    "contentRoot": content_dir,
                    "assetMount": "/StandaloneTest",
                }, session_file)

            with mock.patch.dict(os.environ, {"LOCALAPPDATA": temp_dir}):
                with mock.patch.object(entitlement_manager, "verify_health", return_value=True):
                    with mock.patch.object(entitlement_manager, "install_texture_import_bridge", return_value="handle") as install:
                        self.assertTrue(entitlement_manager.attach_to_standalone_session(content_dir, "/StandaloneTest"))
                        install.assert_called_once_with(43210, "editor-secret".ljust(48, "x"), content_dir, "/StandaloneTest", "")

    def test_editor_tick_callback_is_retained_by_the_unreal_module(self):
        import entitlement_manager

        unreal = types.SimpleNamespace(
            register_slate_post_tick_callback=lambda callback: "callback-handle",
            log=lambda _message: None,
            log_warning=lambda _message: None,
        )
        with mock.patch.object(entitlement_manager, "_bridge_request", return_value={"job": None}):
            with mock.patch.dict(sys.modules, {"unreal": unreal}):
                self.assertEqual(entitlement_manager.install_texture_import_bridge(43210, "editor-secret"), "callback-handle")
                self.assertTrue(callable(unreal._uem_texture_import_callback))
                self.assertEqual(unreal._uem_texture_import_callback_handle, "callback-handle")
                unreal._uem_texture_import_stop_event.set()

    def test_editor_heartbeat_continues_while_texture_worker_waits_for_job(self):
        import entitlement_manager

        calls = []
        unreal = types.SimpleNamespace(
            register_slate_post_tick_callback=lambda _callback: "callback-handle",
            log=lambda _message: None,
            log_warning=lambda _message: None,
        )

        def bridge_request(_port, _token, endpoint, *_args, **_kwargs):
            calls.append(endpoint)
            if endpoint == "/api/texture/import/next":
                return {"job": {"jobId": "blocked-import"}}
            return {"success": True}

        with mock.patch.object(entitlement_manager, "_bridge_request", side_effect=bridge_request):
            with mock.patch.object(entitlement_manager, "EDITOR_HEARTBEAT_INTERVAL_SECONDS", 0.02):
                with mock.patch.dict(sys.modules, {"unreal": unreal}):
                    entitlement_manager.install_texture_import_bridge(43210, "editor-secret", "C:\\Project\\Content", "/Project", "C:\\Project\\Project.uefnproject")
                    time.sleep(0.1)
                    stop_event = unreal._uem_texture_import_stop_event
                    stop_event.set()
                    unreal._uem_texture_import_worker.join(timeout=1)
                    unreal._uem_texture_heartbeat_worker.join(timeout=1)

        session_reports = [endpoint for endpoint in calls if endpoint == "/api/editor/session"]
        self.assertGreaterEqual(len(session_reports), 2)
        self.assertIn("/api/texture/import/next", calls)

    def test_auto_connector_install_is_idempotent_for_repeated_startup_imports(self):
        import uefn_auto_connector
        import threading

        callbacks = []
        logs = []
        unregistered = []
        legacy_stop = threading.Event()
        unreal = types.SimpleNamespace(
            register_slate_post_tick_callback=lambda callback: callbacks.append(callback) or "auto-handle",
            unregister_slate_post_tick_callback=lambda handle: unregistered.append(handle),
            log=lambda message: logs.append(message),
            log_warning=lambda message: logs.append(message),
            _uem_auto_connector_thread=types.SimpleNamespace(is_alive=lambda: True),
            _uem_auto_connector_tick_handle="legacy-handle",
            _uem_auto_connector_stop_event=legacy_stop,
            _uem_auto_connector_runtime_version=1,
        )
        previous_unreal = uefn_auto_connector.unreal
        try:
            uefn_auto_connector.unreal = unreal
            self.assertTrue(uefn_auto_connector.install())
            self.assertTrue(uefn_auto_connector.install())
            self.assertTrue(legacy_stop.is_set())
            self.assertEqual(unregistered, ["legacy-handle"])
            self.assertEqual(unreal._uem_auto_connector_runtime_version, uefn_auto_connector.CONNECTOR_RUNTIME_VERSION)
            self.assertEqual(len(callbacks), 1)
            self.assertTrue(any("already monitoring" in message for message in logs))
            old_stop = unreal._uem_auto_connector_stop_event
            unreal._uem_auto_connector_source = "different portable copy"
            self.assertTrue(uefn_auto_connector.install())
            self.assertTrue(old_stop.is_set())
            self.assertEqual(len(callbacks), 2)
            unreal._uem_auto_connector_stop_event.set()
        finally:
            uefn_auto_connector.unreal = previous_unreal

    def test_auto_connector_reattaches_when_same_session_worker_stops(self):
        import uefn_auto_connector
        import threading

        unreal = types.SimpleNamespace(
            register_slate_post_tick_callback=lambda callback: "auto-handle",
            unregister_slate_post_tick_callback=lambda handle: None,
            log=lambda message: None,
            log_warning=lambda message: None,
        )
        state = {"desktopProcessId": 1, "port": 43210, "editorToken": "test", "connectorScript": "test", "contentRoot": "test", "assetMount": "/Test"}
        attached = []

        def attach(*args):
            attached.append(args)
            unreal._uem_texture_import_stop_event = threading.Event()
            unreal._uem_texture_import_worker = types.SimpleNamespace(is_alive=lambda: True)
            unreal._uem_texture_heartbeat_worker = types.SimpleNamespace(is_alive=lambda: True)

        connector = types.SimpleNamespace(install_texture_import_bridge=attach)
        with mock.patch.object(uefn_auto_connector, "unreal", unreal), mock.patch.object(uefn_auto_connector, "_read_ready_session", return_value=state), mock.patch.object(uefn_auto_connector, "_load_connector", return_value=connector), mock.patch.object(uefn_auto_connector, "_session_matches_this_project", return_value=True):
            uefn_auto_connector.install()
            try:
                deadline = time.monotonic() + 3
                while not attached and time.monotonic() < deadline:
                    unreal._uem_auto_connector_tick_callback(0.016)
                    time.sleep(0.02)
                self.assertEqual(len(attached), 1)
                time.sleep(1.1)
                unreal._uem_auto_connector_tick_callback(0.016)
                self.assertEqual(len(attached), 1)
                unreal._uem_texture_import_stop_event.set()
                deadline = time.monotonic() + 3
                while len(attached) == 1 and time.monotonic() < deadline:
                    unreal._uem_auto_connector_tick_callback(0.016)
                    time.sleep(0.02)
                self.assertEqual(len(attached), 2)
            finally:
                unreal._uem_auto_connector_stop_event.set()
                unreal._uem_auto_connector_thread.join(timeout=2)

    def test_network_heartbeat_revokes_readiness_when_editor_ticks_stop(self):
        import entitlement_manager

        reports = []
        unreal = types.SimpleNamespace(
            register_slate_post_tick_callback=lambda callback: "tick-handle",
            log=lambda message: None,
            log_warning=lambda message: None,
        )

        def request(port, token, endpoint, method=None, body=None):
            if endpoint == '/api/editor/session':
                reports.append(body)
            return {"job": None}

        with mock.patch.dict(sys.modules, {"unreal": unreal}), mock.patch.object(entitlement_manager, "_bridge_request", side_effect=request), mock.patch.object(entitlement_manager, "_editor_project_readiness", return_value={"ready": True, "reason": "verified"}), mock.patch.object(entitlement_manager, "EDITOR_HEARTBEAT_INTERVAL_SECONDS", 0.02), mock.patch.object(entitlement_manager, "EDITOR_TICK_MAX_AGE_SECONDS", 0.08):
            entitlement_manager.install_texture_import_bridge(43210, "test", "content", "/Test", "Test.uefnproject")
            try:
                unreal._uem_texture_import_callback(0.016)
                deadline = time.monotonic() + 1
                while not any(report['projectReady'] for report in reports) and time.monotonic() < deadline:
                    time.sleep(0.01)
                self.assertTrue(any(report['projectReady'] for report in reports))
                time.sleep(0.15)
                self.assertFalse(reports[-1]['projectReady'])
                self.assertEqual(reports[-1]['readinessReason'], 'editor-tick-stale')
            finally:
                unreal._uem_texture_import_stop_event.set()
                unreal._uem_texture_import_worker.join(timeout=1)
                unreal._uem_texture_heartbeat_worker.join(timeout=1)

    def test_editor_tick_bridge_replaces_previous_callback_without_network_on_tick(self):
        import entitlement_manager

        registered = []
        unregistered = []

        def register(callback):
            handle = f"callback-{len(registered) + 1}"
            registered.append((handle, callback))
            return handle

        unreal = types.SimpleNamespace(
            register_slate_post_tick_callback=register,
            unregister_slate_post_tick_callback=lambda handle: unregistered.append(handle),
            log=lambda _message: None,
            log_warning=lambda _message: None,
        )
        with mock.patch.object(entitlement_manager, "_bridge_request", return_value={"job": None}) as bridge_request:
            with mock.patch.dict(sys.modules, {"unreal": unreal}):
                entitlement_manager.install_texture_import_bridge(43210, "first-secret")
                first_stop = unreal._uem_texture_import_stop_event
                entitlement_manager.install_texture_import_bridge(43211, "second-secret")
                calls_before_tick = bridge_request.call_count
                unreal._uem_texture_import_callback(0.016)
                self.assertEqual(bridge_request.call_count, calls_before_tick)
                second_stop = unreal._uem_texture_import_stop_event

        self.assertEqual(unregistered, ["callback-1"])
        self.assertTrue(first_stop.is_set())
        second_stop.set()

    def test_editor_tick_readiness_check_is_throttled(self):
        import entitlement_manager

        unreal = types.SimpleNamespace(
            register_slate_post_tick_callback=lambda callback: "tick-handle",
            log=lambda _message: None,
            log_warning=lambda _message: None,
        )
        readiness = mock.Mock(return_value={"ready": True, "reason": "verified"})
        with mock.patch.dict(sys.modules, {"unreal": unreal}), mock.patch.object(entitlement_manager, "_bridge_request", return_value={"job": None}), mock.patch.object(entitlement_manager, "_editor_project_readiness", readiness):
            entitlement_manager.install_texture_import_bridge(43210, "test", "content", "/Test", "Test.uefnproject")
            try:
                for _ in range(60):
                    unreal._uem_texture_import_callback(0.016)
                # The readiness check enumerates desktop windows; it must not run every editor frame.
                self.assertEqual(readiness.call_count, 1)
            finally:
                unreal._uem_texture_import_stop_event.set()
                unreal._uem_texture_import_worker.join(timeout=1)
                unreal._uem_texture_heartbeat_worker.join(timeout=1)

    def test_auto_connector_only_loads_the_connector_shipped_beside_it(self):
        import uefn_auto_connector

        shipped = os.path.join(os.path.dirname(os.path.abspath(uefn_auto_connector.__file__)), "entitlement_manager.py")
        self.assertTrue(uefn_auto_connector._is_trusted_connector(shipped))
        with tempfile.TemporaryDirectory() as directory:
            planted = os.path.join(directory, "entitlement_manager.py")
            other = os.path.join(directory, "payload.py")
            for path in (planted, other):
                with open(path, "w", encoding="utf-8") as handle:
                    handle.write("raise SystemExit")
            self.assertFalse(uefn_auto_connector._is_trusted_connector(planted))
            self.assertFalse(uefn_auto_connector._is_trusted_connector(other))
        self.assertFalse(uefn_auto_connector._is_trusted_connector(None))


if __name__ == "__main__":
    unittest.main()
