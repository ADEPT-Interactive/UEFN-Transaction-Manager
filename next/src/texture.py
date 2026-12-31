# Fixed editor operation. No agent-supplied source code or file destinations.
import hashlib, json, os, tempfile, unreal

def run(job):
    library = unreal.EditorAssetLibrary
    mount = job["mount"]
    project = unreal.get_editor_subsystem(unreal.ValkyrieProjectManager).get_main_opened_project()
    world = unreal.get_editor_subsystem(unreal.UnrealEditorSubsystem).get_editor_world()
    probe = job.get("wineProbe") is True
    if ((not probe and os.getpid() != job["pid"]) or not project or not world
            or not os.path.samefile(project.get_project_file_name(), job["project"])
            or library.get_project_root_asset_directory().strip("/") != mount[1:]
            or not world.get_path_name().startswith(mount + "/")):
        return "EDITOR_PROJECT_MISMATCH"

    if probe:
        if set(job) != {"mount", "project", "check", "wineProbe"} or job["check"] != []:
            return "EDITOR_PROJECT_MISMATCH"
        return "VERIFIED:" + str(os.getpid())

    def texture(path):
        if not path.startswith(mount + "/") or not library.does_asset_exist(path):
            raise ValueError("MISSING_EDITOR_ASSET")
        obj = library.load_asset(path)
        if not obj or obj.get_class().get_name() != "Texture2D" or obj.get_path_name() != path:
            raise ValueError("EXPECTED_TEXTURE2D")
        return obj

    for path in job["check"]:
        texture(path)
    local = job.get("png")
    if not local and "source" not in job:
        return "VERIFIED"
    obj = None if local else texture(job["source"])
    target = job["target"]
    if not target.startswith(mount+"/") or target.count(".")!=1 or ".." in target or "\\" in target:
        return "EDITOR_PROJECT_MISMATCH"
    if target.split(".")[0].rsplit("/",1)[-1] != target.rsplit(".",1)[-1]:
        return "INVALID_TEXTURE_PATH"
    if library.does_asset_exist(target):
        return "TARGET_EXISTS"
    folder, name = target.split(".")[0].rsplit("/", 1)
    with tempfile.TemporaryDirectory(prefix="utm-adopt-") as tmp:
        png = os.path.join(tmp, name + ".png")
        if local:
            # A reviewed, SHA-256 bound UTM copy. Never pass an arbitrary file to the importer.
            if not os.path.isabs(local) or os.path.basename(local)!=name+".png" or os.path.islink(local):
                return "INVALID_TEXTURE_PATH"
            with open(local,"rb") as stream:
                data=stream.read(24*1024*1024+1)
            if len(data)>24*1024*1024 or hashlib.sha256(data).hexdigest()!=job.get("digest"):
                return "CHANGED_PNG"
            with open(png,"xb") as f:
                f.write(data)
        else:
            export = unreal.AssetExportTask()
            export.object = obj
            export.filename = png
            export.exporter = unreal.TextureExporterPNG()
            export.automated = True
            export.prompt = False
            if not unreal.Exporter.run_asset_export_task(export):
                return "EXPORT_FAILED"
        with open(png, "rb") as f:
            h = f.read(33)
        if len(h) != 33 or h[:8] != bytes.fromhex("89504e470d0a1a0a") or h[12:16] != b"IHDR" or h[25] != 6:
            return "RGBA_PNG_REQUIRED"
        if local:
            sizes=[int.from_bytes(h[i:i+4],"big") for i in (16,20)]
            if h[24]!=8 or any(n<1 or n>4096 or n & (n-1) for n in sizes):
                return "UNSUPPORTED_PNG"
        if library.does_asset_exist(target):
            return "TARGET_EXISTS"
        task = unreal.AssetImportTask()
        task.filename = png
        task.destination_path = folder
        task.destination_name = name
        task.replace_existing = False
        task.automated = True
        task.save = True
        unreal.AssetToolsHelpers.get_asset_tools().import_asset_tasks([task])
        if [str(p) for p in task.imported_object_paths] != [target]:
            return "CHECK_IMPORT_RESULT"
        texture(target)
    return "IMPORTED"

try:
    result = run(job)
except ValueError as exc:
    result = str(exc)
except Exception as exc:
    unreal.log_warning("UTM Texture2D operation: " + str(exc))
    result = "EDITOR_TEXTURE_FAILED"
result
