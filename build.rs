//! Adds the icon, and app.manifest, which makes Windows ask for administrator rights at start.
fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=app.ico");
    println!("cargo:rerun-if-env-changed=AUSPEX_RES");
    let env = |name: &str| std::env::var(name).unwrap_or_default();
    if env("CARGO_CFG_TARGET_ENV") == "msvc" {
        let manifest = std::path::Path::new(&env("CARGO_MANIFEST_DIR")).join("app.manifest");
        embed_resource::compile("app.rc", embed_resource::NONE).manifest_required().expect("app.rc compiles");
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:NO");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", manifest.display());
    } else if !env("AUSPEX_RES").is_empty() {
        // Other toolchains: a compiled resource file made beforehand.
        println!("cargo:rustc-link-arg-bins={}", env("AUSPEX_RES"));
    }
}
