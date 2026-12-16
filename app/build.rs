//! Adds the icon, the manifest and the version information to timy.exe.

use std::{env, fs, path::Path};

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=res");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let numbers = version.split(['.', '-']).take(3).collect::<Vec<_>>().join(",");
    let res = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("res");
    let res = res.display().to_string().replace('\\', "/");
    let script = format!(
        r#"1 ICON "{res}/timy.ico"
1 24 "{res}/timy.manifest"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "Rustam Galimyanov"
      VALUE "FileDescription", "Timy"
      VALUE "FileVersion", "{version}"
      VALUE "OriginalFilename", "timy.exe"
      VALUE "ProductName", "Timy"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let path = Path::new(&env::var("OUT_DIR").unwrap()).join("timy.rc");
    fs::write(&path, script).unwrap();
    embed_resource::compile(&path, embed_resource::NONE).manifest_required().unwrap();
}
