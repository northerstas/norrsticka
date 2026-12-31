//! Embedded P2 payload. Hash-checked before any write.

use norrsticka_core::{verify_and_unpack, P2_XZ_SHA256};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::PathBuf;

pub const EMBEDDED_XZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/norr.disk.img.xz"));

pub fn check_embedded() -> Result<(), String> {
    let hash = hex(&Sha256::digest(EMBEDDED_XZ));
    if hash != P2_XZ_SHA256 {
        return Err(format!("embedded P2 xz sha256 mismatch: {hash}"));
    }
    verify_and_unpack(EMBEDDED_XZ).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn write_temp_payload() -> Result<PathBuf, String> {
    check_embedded()?;
    let dir = std::env::temp_dir().join("norrsticka-payload");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("norr.disk.img.xz");
    let mut f = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    f.write_all(EMBEDDED_XZ).map_err(|e| e.to_string())?;
    f.sync_all().map_err(|e| e.to_string())?;
    Ok(path)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_payload_matches_pins() {
        check_embedded().unwrap();
    }
}
