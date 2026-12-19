fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    println!("cargo:rerun-if-changed=inspector.rc");
    println!("cargo:rerun-if-changed=inspector.manifest");
    let obj = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("dialog.o");
    let status = std::process::Command::new(
        std::env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into()),
    )
    .args(["-O", "coff", "-i", "inspector.rc", "-o"])
    .arg(&obj)
    .status()
    .unwrap();
    assert!(status.success());
    println!(
        "cargo:rustc-link-arg-bin=pengvin-inspector={}",
        obj.display()
    );
}
