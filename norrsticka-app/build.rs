use sha2::{Digest, Sha256};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const P2_XZ_SHA256: &str = "56a26fc0755089061ab4a256e2f8ce35a275bd99144596db71319fd311152d20";

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let cargo_toml = manifest_dir.join("Cargo.toml");
    println!("cargo:rerun-if-changed={}", cargo_toml.display());
    println!("cargo:rerun-if-changed=ui/app.slint");

    let version = env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    println!("cargo:rustc-env=NORR_VERSION={version}");
    let display = if env::var("NORR_RELEASE").ok().as_deref() == Some("1") {
        version.clone()
    } else {
        format!("{version}-dev")
    };
    println!("cargo:rustc-env=NORR_DISPLAY_VERSION={display}");
    let commit = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=NORR_COMMIT={commit}");
    println!("cargo:rerun-if-env-changed=NORR_RELEASE");

    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("Slint compile failed");

    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::write(out.join("norr_version.txt"), version.as_bytes()).unwrap();

    let tgz = manifest_dir.join("../norrdisk/Norrdisk_src.tgz");
    println!("cargo:rerun-if-changed={}", tgz.display());
    let extract_dir = out.join("payload-extract");
    let _ = fs::remove_dir_all(&extract_dir);
    fs::create_dir_all(&extract_dir).unwrap();
    let status = Command::new("tar")
        .args([
            "-xzf",
            tgz.to_str().unwrap(),
            "-C",
            extract_dir.to_str().unwrap(),
            "Norrdisk/Res/embedded/norr.disk.img.xz",
        ])
        .status()
        .expect("tar payload");
    if !status.success() {
        panic!("could not extract the P2 payload");
    }
    let extracted = extract_dir.join("Norrdisk/Res/embedded/norr.disk.img.xz");
    let bytes = fs::read(&extracted).expect("read payload");
    let hash = hex(&Sha256::digest(&bytes));
    if hash != P2_XZ_SHA256 {
        panic!("P2 payload sha256 mismatch: {hash}");
    }
    fs::write(out.join("norr.disk.img.xz"), bytes).unwrap();

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let icon = manifest_dir.join("windows/norr.ico");
        let manifest = manifest_dir.join("windows/norrsticka.manifest");
        println!("cargo:rerun-if-changed={}", icon.display());
        println!("cargo:rerun-if-changed={}", manifest.display());
        let mut res = winres::WindowsResource::new();
        if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
            res.set_windres_path("x86_64-w64-mingw32-windres");
            res.set_ar_path("x86_64-w64-mingw32-ar");
        }
        res.set_icon(icon.to_str().unwrap());
        res.set_manifest_file(manifest.to_str().unwrap());
        res.set("ProductName", "Norrsticka");
        res.set("FileDescription", "Norrsticka");
        res.set("InternalName", "Norrsticka");
        res.set("OriginalFilename", "Norrsticka.exe");
        res.set("FileVersion", &version);
        res.set("ProductVersion", &version);
        res.compile().expect("embed Windows icon, manifest, and version");
        // GNU ld drops an unreferenced static resource library. Link the object into the exe.
        let resource_obj = PathBuf::from(env::var("OUT_DIR").unwrap()).join("resource.o");
        if resource_obj.exists() {
            println!("cargo:rustc-link-arg-bins={}", resource_obj.display());
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0F) as usize] as char);
    }
    s
}
