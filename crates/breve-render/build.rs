fn main() {
    let dir = std::env::var("VEROVIO_LIB_DIR").unwrap_or_else(|_| "/usr/local/lib".into());
    println!("cargo:rustc-link-search=native={dir}");
    println!("cargo:rustc-link-lib=dylib=verovio");
    println!("cargo:rerun-if-env-changed=VEROVIO_LIB_DIR");
    // An installed archive keeps libverovio in `lib/` beside `bin/` (story
    // 098); the dev image's /usr/local/lib is still found after it.
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("linux") => println!("cargo:rustc-link-arg-bins=-Wl,-rpath,$ORIGIN/../lib"),
        Ok("macos") => println!("cargo:rustc-link-arg-bins=-Wl,-rpath,@executable_path/../lib"),
        _ => {}
    }
}
