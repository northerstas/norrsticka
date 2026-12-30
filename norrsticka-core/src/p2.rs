use crate::error::{Error, Result};
use crate::{P2_BYTES, P2_LABEL, P2_RAW_SHA256, P2_SERIAL, P2_XZ_SHA256};
use sha2::{Digest, Sha256};
use std::io::Cursor;
use std::path::Path;

pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    hex(&h.finalize())
}

pub fn hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0F) as usize] as char);
    }
    s
}

pub fn load_payload(path: &Path) -> Result<Vec<u8>> {
    let xz = std::fs::read(path)?;
    verify_and_unpack(&xz)
}

pub fn verify_and_unpack(xz: &[u8]) -> Result<Vec<u8>> {
    let xz_hash = sha256_hex(xz);
    if xz_hash != P2_XZ_SHA256 {
        return Err(Error::msg(format!(
            "P2 xz sha256 mismatch: {xz_hash} != {P2_XZ_SHA256}"
        )));
    }
    let mut raw = Vec::new();
    lzma_rs::xz_decompress(&mut Cursor::new(xz), &mut raw)
        .map_err(|e| Error::msg(format!("P2 xz decompress failed: {e}")))?;
    if raw.len() as u64 != P2_BYTES {
        return Err(Error::msg(format!(
            "P2 raw size {} != {P2_BYTES}",
            raw.len()
        )));
    }
    let raw_hash = sha256_hex(&raw);
    if raw_hash != P2_RAW_SHA256 {
        return Err(Error::msg(format!(
            "P2 raw sha256 mismatch: {raw_hash} != {P2_RAW_SHA256}"
        )));
    }
    if &raw[0x2B..0x32] != P2_LABEL.as_bytes() {
        return Err(Error::msg("P2 label is not NORREFI"));
    }
    let serial = u32::from_le_bytes(raw[0x27..0x2B].try_into().unwrap());
    if serial != P2_SERIAL {
        return Err(Error::msg("P2 serial is not 4E4F5252"));
    }
    Ok(raw)
}

pub fn patch_hidden(raw: &mut [u8], p2_start: u32) {
    raw[0x1C..0x20].copy_from_slice(&p2_start.to_le_bytes());
}
