fn main() {
    println!("cargo:rerun-if-env-changed=ATOMIC_RELEASE_BUILD");
    let build=std::env::var("ATOMIC_RELEASE_BUILD").unwrap_or_else(|_| "809".into());
    let number=build.parse::<u64>().expect("numeric Atomic build");
    assert!(number > 0 && build == number.to_string());
    println!("cargo:rustc-env=ATOMIC_RELEASE_BUILD={number}");
    println!("cargo:rerun-if-changed=assets/atomic.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("assets/atomic.ico")
        .set("ProductName", "Atomic Core")
        .set("FileDescription", "Atomic Core launcher")
        .compile()
        .expect("embed Atomic Core executable icon");
    #[cfg(not(windows))]
    {
        if std::env::var("TARGET").as_deref() != Ok("x86_64-pc-windows-gnu") {
            panic!("Windows cross build requires x86_64-pc-windows-gnu");
        }
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
        let rc = out.join("atomic-icon.rc");
        let object = out.join("atomic-icon.o");
        std::fs::write(&rc, "1 ICON \"assets/atomic.ico\"\n").expect("write resources");
        let status = std::process::Command::new("x86_64-w64-mingw32-windres")
            .arg("--preprocessor=x86_64-w64-mingw32-gcc")
            .args(["--preprocessor-arg=-E", "--preprocessor-arg=-xc-header", "--preprocessor-arg=-DRC_INVOKED"])
            .args(["-O", "coff", "-i"])
            .arg(&rc)
            .arg("-o")
            .arg(&object)
            .status()
            .expect("run x86_64-w64-mingw32-windres");
        assert!(status.success(), "embed Atomic Core executable icon");
        println!("cargo:rustc-link-arg-bin=Atomic={}", object.display());
    }
}
