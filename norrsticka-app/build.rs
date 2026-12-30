use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let cargo_toml = manifest_dir.join("Cargo.toml");
    println!("cargo:rerun-if-changed={}", cargo_toml.display());
    println!("cargo:rerun-if-changed=ui/app.slint");

    // One version source: package.version in Cargo.toml.
    let version = env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    println!("cargo:rustc-env=NORR_VERSION={version}");

    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("Slint compile failed");

    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::write(out.join("norr_version.txt"), version.as_bytes()).unwrap();
}
