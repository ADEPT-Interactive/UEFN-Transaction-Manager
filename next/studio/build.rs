// Check the renderer and compile native resources offline. No new dependencies.
mod renderer_names;
// MSVC accepts .res directly. GNU uses the Windows-provided COFF converter.
use std::{env,path::{Path,PathBuf},process::Command};
fn main(){
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=renderer_names.rs");
    // A newly added source file must invalidate the check as well.
    println!("cargo:rerun-if-changed=src");
    renderer_names::check_sources().expect("Check the Studio renderer");
    if env::var("CARGO_CFG_TARGET_OS").as_deref()!=Ok("windows"){return;}
    println!("cargo:rerun-if-changed=../brand/utm.ico");
    println!("cargo:rerun-if-env-changed=UTM_RC");
    println!("cargo:rerun-if-env-changed=UTM_CVTRES");
    let out=PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let icon=Path::new("../brand/utm.ico").canonicalize().expect("UTM icon");
    let rc=env::var_os("UTM_RC").map(PathBuf::from).or_else(||{
        let kits=PathBuf::from(env::var_os("ProgramFiles(x86)")?).join("Windows Kits/10/bin");
        std::fs::read_dir(kits).ok()?.flatten().map(|d|d.path().join("x64/rc.exe")).filter(|f|f.is_file()).max()
    }).unwrap_or_else(||PathBuf::from("rc.exe"));
    let config=out.join("utm.rc");
    let res=out.join("utm.res");
    let version=env!("CARGO_PKG_VERSION");
    let parts=[env!("CARGO_PKG_VERSION_MAJOR"),env!("CARGO_PKG_VERSION_MINOR"),
               env!("CARGO_PKG_VERSION_PATCH")].map(|p|p.parse::<u16>().expect("Windows version component"));
    let preview=env!("CARGO_PKG_VERSION_PRE");
    let build=if preview.is_empty(){0}else{
        preview.rsplit('.').next().unwrap().parse::<u16>().expect("Numeric preview suffix")
    };
    let numeric=format!("{},{},{},{}",parts[0],parts[1],parts[2],build);
    let flags=if preview.is_empty(){"0x0L"}else{"0x2L"};
    let icon=icon.to_string_lossy().trim_start_matches(r"\\?\").replace('\\',"/");
    std::fs::write(&config,format!(r#"#pragma code_page(65001)
101 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numeric}
PRODUCTVERSION {numeric}
FILEFLAGSMASK 0x3fL
FILEFLAGS {flags}
FILEOS 0x40004L
FILETYPE 0x1L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "ADEPT Interactive\0"
      VALUE "FileDescription", "UEFN Transaction Manager\0"
      VALUE "FileVersion", "{version}\0"
      VALUE "OriginalFilename", "utm-desktop.exe\0"
      VALUE "ProductName", "UEFN Transaction Manager\0"
      VALUE "ProductVersion", "{version}\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#)).unwrap();
    assert!(Command::new(rc).args(["/nologo","/fo"]).arg(&res).arg(config).status().expect("Use a Windows SDK prompt or set UTM_RC").success(),"Windows resource compilation failed");
    let link=if env::var("CARGO_CFG_TARGET_ENV").as_deref()==Ok("gnu"){
        let exe=env::var_os("UTM_CVTRES").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env::var_os("SystemRoot").unwrap_or_default()).join("Microsoft.NET/Framework64/v4.0.30319/cvtres.exe"));
        let obj=out.join("utm.obj");
        let arch=match env::var("CARGO_CFG_TARGET_ARCH").as_deref(){Ok("x86_64")=>"X64",Ok("x86")=>"X86",_=>panic!("Use MSVC for Windows ARM64")};
        assert!(Command::new(exe).arg("/NOLOGO").arg(format!("/MACHINE:{arch}")).arg(format!("/OUT:{}",obj.display())).arg(res).status().expect("Set UTM_CVTRES to cvtres.exe").success());
        obj
    }else{res};
    println!("cargo:rustc-link-arg-bin=utm-desktop={}",link.display());
}
