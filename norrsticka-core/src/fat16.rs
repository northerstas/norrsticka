/// Minimal search of a FAT16 NORREFI image for the version string in grub.cfg.
pub fn version_from_p2(p2: &[u8]) -> Option<String> {
    let needle = b"NORR_VERSION=";
    let pos = p2.windows(needle.len()).position(|w| w == needle)?;
    let mut rest = &p2[pos + needle.len()..];
    if rest.first() == Some(&b'"') {
        rest = &rest[1..];
    }
    let end = rest
        .iter()
        .position(|&b| b == b'"' || b == b'\r' || b == b'\n' || b == 0)
        .unwrap_or(rest.len().min(64));
    let s = std::str::from_utf8(&rest[..end]).ok()?.trim();
    if s.is_empty() {
        None
    } else {
        Some(s.to_string())
    }
}

pub fn p2_looks_like_norrefi(boot: &[u8]) -> bool {
    boot.len() >= 512
        && boot[510] == 0x55
        && boot[511] == 0xAA
        && &boot[0x2B..0x32] == b"NORREFI"
        && u32::from_le_bytes(boot[0x27..0x2B].try_into().unwrap()) == 0x4E4F_5252
}
