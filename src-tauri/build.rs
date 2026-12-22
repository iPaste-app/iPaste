fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-lib=framework=Vision");
        let encoder = "src/capture/live/mp4/macos/encoder.m";
        println!("cargo:rerun-if-changed={encoder}");
        cc::Build::new()
            .file(encoder)
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .flag("-fobjc-exceptions")
            .flag("-fobjc-arc-exceptions")
            .compile("ipaste_mp4");
    }
    tauri_build::build()
}
