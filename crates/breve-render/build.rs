fn main() {
    let dir = std::env::var("VEROVIO_LIB_DIR").unwrap_or_else(|_| "/usr/local/lib".into());
    println!("cargo:rustc-link-search=native={dir}");
    println!("cargo:rustc-link-lib=dylib=verovio");
    println!("cargo:rerun-if-env-changed=VEROVIO_LIB_DIR");
}
