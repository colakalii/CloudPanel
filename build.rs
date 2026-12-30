mod icon;
fn main() {
    icon::generate();
    println!("cargo:rustc-check-cfg=cfg(standalone)");
    for file in ["src/usb.rs", "src/ports.rs", "src/guard.rs"] {
        println!("cargo:rerun-if-changed={file}");
    }
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("Guard.exe");
    assert!(
        std::process::Command::new(std::env::var_os("RUSTC").unwrap())
            .args([
                "--edition=2021",
                &format!(
                    "--remap-path-prefix={}=dev",
                    std::env::var("USERPROFILE").unwrap()
                ),
                "-C",
                "strip=symbols",
                "--cfg",
                "standalone",
                "-O",
                "src/guard.rs",
                "-o"
            ])
            .arg(out)
            .status()
            .unwrap()
            .success()
    );
}
