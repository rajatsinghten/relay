fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // Windows MSVC defaults to a 1 MiB main stack. The unoptimized CLI
    // dispatcher can exhaust that reserve before the first IPC request.
    // Reserve 8 MiB of virtual address space, committed on demand.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        println!("cargo:rustc-link-arg-bin=relay=/STACK:8388608");
    }
}
