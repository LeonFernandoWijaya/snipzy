//! Menanam ikon, manifest, dan metadata versi ke `snipzy.exe`.

fn main() -> std::io::Result<()> {
    println!("cargo::rerun-if-changed=snipzy.manifest");
    println!("cargo::rerun-if-changed=../../assets/icons/snipzy.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return Ok(());
    }
    winresource::WindowsResource::new()
        .set_icon("../../assets/icons/snipzy.ico")
        .set_manifest_file("snipzy.manifest")
        .set("ProductName", "Snipzy")
        .set("FileDescription", "Snipzy")
        .compile()
}
