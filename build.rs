//! Embeds the icon and version metadata into `quickres.exe`.
//!
//! Resource compilation needs `rc.exe` (MSVC) or `windres` (GNU). When
//! neither is available the build still succeeds, just without the icon.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("assets/icon.ico");
    resource.set("ProductName", "QuickRes");
    resource.set(
        "FileDescription",
        "QuickRes - display resolution switcher with global hotkeys",
    );
    resource.set("OriginalFilename", "quickres.exe");
    resource.set("LegalCopyright", "MIT licensed");

    if let Err(error) = resource.compile() {
        println!("cargo:warning=skipping Windows resources: {error}");
    }
}
