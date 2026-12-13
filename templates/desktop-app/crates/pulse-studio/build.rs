#![forbid(unsafe_code)]

fn main() {
    // Rune's unoptimized render path can exhaust the default Windows main stack.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
        println!("cargo:rustc-link-arg-examples=/STACK:8388608");
    }
}
