//! The shared library names itself for where apps find it: on macOS by
//! `@rpath` (beside the app, or wherever its run paths say), not the folder
//! it was built in; on Linux by its file name (its SONAME), not its path.
fn main() {
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    match os.as_str() {
        "macos" => println!("cargo:rustc-cdylib-link-arg=-Wl,-install_name,@rpath/libzgx_c.dylib"),
        "linux" | "freebsd" => println!("cargo:rustc-cdylib-link-arg=-Wl,-soname,libzgx_c.so"),
        _ => {}
    }
}
