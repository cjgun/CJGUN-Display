use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=ui/display.ico");
    if env::var("TARGET").unwrap() != "x86_64-pc-windows-gnu" {
        return;
    }
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let numeric = ["MAJOR", "MINOR", "PATCH"]
        .map(|part| env::var(format!("CARGO_PKG_VERSION_{part}")).unwrap())
        .join(",");
    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::copy("ui/display.ico", path.join("display.ico")).unwrap();
    fs::write(
        path.join("app.rc"),
        format!(
            r#"1 ICON "display.ico"
1 VERSIONINFO
FILEVERSION {numeric},0
PRODUCTVERSION {numeric},0
FILEOS 0x40004
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "CompanyName", "CJGUN"
   VALUE "FileDescription", "CJGUN Display"
   VALUE "FileVersion", "{version}"
   VALUE "ProductName", "CJGUN Display"
   VALUE "ProductVersion", "{version}"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#
        ),
    )
    .unwrap();
    assert!(Command::new("x86_64-w64-mingw32-windres")
        .current_dir(&path)
        .args([
            "--preprocessor=x86_64-w64-mingw32-gcc",
            "--preprocessor-arg=-E",
            "--preprocessor-arg=-xc",
            "app.rc",
            "-O",
            "coff",
            "-o",
            "icon.o"
        ])
        .status()
        .unwrap()
        .success());
    println!("cargo:rustc-link-arg={}", path.join("icon.o").display());
}
