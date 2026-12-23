fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    #[cfg(windows)]
    embed_icon_and_version();
}

/// The icon has id 1, which GPUI also shows in the title bar and the taskbar.
#[cfg(windows)]
fn embed_icon_and_version() {
    let project_dir = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR");
    let version = std::env::var("CARGO_PKG_VERSION").expect("cargo sets CARGO_PKG_VERSION");
    let icon_file = format!("{project_dir}/resources/windows/bugbell.ico").replace('\\', "/");
    let version_numbers = format!("{},0", version.replace('.', ","));
    let resource_text = format!(
        r#"1 ICON "{icon_file}"
1 VERSIONINFO
FILEVERSION {version_numbers}
PRODUCTVERSION {version_numbers}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "ProductName", "Bugbell"
      VALUE "FileDescription", "Bugbell"
      VALUE "OriginalFilename", "Bugbell.exe"
      VALUE "FileVersion", "{version}"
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
    println!("cargo::rerun-if-changed={icon_file}");
    let resource_file = std::path::Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("bugbell.rc");
    std::fs::write(&resource_file, resource_text).expect("write bugbell.rc");
    embed_resource::compile(&resource_file, embed_resource::NONE)
        .manifest_required()
        .expect("compile bugbell.rc");
}
