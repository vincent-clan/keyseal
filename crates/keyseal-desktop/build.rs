fn main() {
    println!("cargo:rerun-if-env-changed=KEYSEAL_BUILD_VERSION");
    let version = std::env::var("KEYSEAL_BUILD_VERSION")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
    println!("cargo:rustc-env=KEYSEAL_VERSION={version}");
}
