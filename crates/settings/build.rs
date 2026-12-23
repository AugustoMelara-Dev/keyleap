//! Asks Windows for the current version of its controls. `/MANIFESTDEPENDENCY`
//! needs no extra tool, so it also links from Linux.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let controls = "type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' \
                        processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'";
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTDEPENDENCY:{controls}");
    }
}
