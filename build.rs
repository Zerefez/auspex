//! Adds the icon, the details that Windows shows about each program, and app.manifest, which
//! makes Windows ask for administrator rights at start.

use std::path::Path;

/// The name of each program, and what it says about itself.
const PROGRAMS: [(&str, &str); 2] = [("zervitor", "Zervitor"), ("sensor_test", "Zervitor sensor test")];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=app.ico");
    println!("cargo:rerun-if-env-changed=ZERVITOR_RES");
    let env = |name: &str| std::env::var(name).unwrap_or_default();
    let folder = env("CARGO_MANIFEST_DIR");
    let folder = Path::new(&folder);
    if env("CARGO_CFG_TARGET_ENV") == "msvc" {
        for (program, description) in PROGRAMS {
            let file = Path::new(&env("OUT_DIR")).join(format!("{program}.rc"));
            let text = resources(program, description, &env("CARGO_PKG_VERSION"), &folder.join("app.ico"));
            std::fs::write(&file, text).expect("OUT_DIR can be written");
            embed_resource::compile_for(file, [program], embed_resource::NONE)
                .manifest_required()
                .expect("the resources compile");
        }
        // 0x800 is LOAD_LIBRARY_SEARCH_SYSTEM32. Windows then takes its libraries only from there,
        // and never a stray copy beside the program, which runs as administrator.
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:NO");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", folder.join("app.manifest").display());
    } else if !env("ZERVITOR_RES").is_empty() {
        // Other toolchains: a compiled resource file made beforehand.
        println!("cargo:rustc-link-arg-bins={}", env("ZERVITOR_RES"));
    }
}

/// 0x4 stands for Windows, 0x1 for a program, 0x0409 for US English and 1200 for Unicode.
fn resources(program: &str, description: &str, version: &str, icon: &Path) -> String {
    let numbers = version.replace('.', ",");
    let icon = icon.display().to_string().replace('\\', "\\\\");
    format!(
        r#"#pragma code_page(65001)
1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILEOS 0x4
FILETYPE 0x1
{{
    BLOCK "StringFileInfo"
    {{
        BLOCK "040904B0"
        {{
            VALUE "CompanyName", "Zerefez"
            VALUE "FileDescription", "{description}"
            VALUE "FileVersion", "{version}"
            VALUE "InternalName", "{program}"
            VALUE "LegalCopyright", "Copyright (c) 2026 Zerefez, MIT License"
            VALUE "OriginalFilename", "{program}.exe"
            VALUE "ProductName", "Zervitor"
            VALUE "ProductVersion", "{version}"
        }}
    }}
    BLOCK "VarFileInfo"
    {{
        VALUE "Translation", 0x409, 1200
    }}
}}
"#
    )
}
