fn main() {
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/atomic.ico");
        winresource::WindowsResource::new()
            .set_icon("assets/atomic.ico")
            .set("ProductName", "Atomic Core")
            .set("FileDescription", "Atomic Core launcher")
            .compile().expect("embed Atomic Core executable icon");
    }
}
