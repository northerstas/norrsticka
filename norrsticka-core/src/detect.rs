use crate::error::Result;
use crate::exfat;
use crate::fat16;
use crate::image::Image;
use crate::mbr::Mbr;
use crate::{P1_START, P2_SECTORS, SECTOR};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VersionKind {
    Current(String),
    Legacy,
    Unknown,
}

#[derive(Clone, Debug)]
pub struct StickInfo {
    pub valid: bool,
    pub version: VersionKind,
    pub version_raw: Option<String>,
    pub p1_start: u32,
    pub p1_count: u32,
    pub p2_start: u32,
    pub p2_count: u32,
    pub reserved_bytes_after_p2: u64,
    pub uuid: [u8; 16],
    pub label: Option<String>,
}

pub fn inspect(path: &Path) -> Result<StickInfo> {
    let mut img = Image::open_ro(path)?;
    inspect_image(&mut img)
}

pub fn inspect_target(path: &Path) -> Result<StickInfo> {
    let mut img = Image::open_ro_target(path)?;
    inspect_image(&mut img)
}

pub fn inspect_image(img: &mut Image) -> Result<StickInfo> {
    let mut raw = [0u8; 512];
    img.read_at(0, &mut raw)?;
    let mbr = Mbr::parse(raw);
    let empty = StickInfo {
        valid: false,
        version: VersionKind::Unknown,
        version_raw: None,
        p1_start: 0,
        p1_count: 0,
        p2_start: 0,
        p2_count: 0,
        reserved_bytes_after_p2: 0,
        uuid: [0; 16],
        label: None,
    };
    if !mbr.valid_sig() {
        return Ok(empty);
    }
    let p1 = mbr.part(0);
    let p2 = mbr.part(1);
    if p1.start != P1_START || p1.typ != 0x07 || p1.count == 0 {
        return Ok(empty);
    }
    if p2.start != p1.start + p1.count || p2.count != P2_SECTORS || p2.typ != 0xEF {
        return Ok(empty);
    }
    let p2_end = (p2.start as u64 + p2.count as u64) * SECTOR;
    if p2_end > img.size {
        return Ok(empty);
    }
    let mut p1boot = [0u8; 512];
    img.read_at(p1.start as u64 * SECTOR, &mut p1boot)?;
    if &p1boot[3..11] != b"EXFAT   " {
        return Ok(empty);
    }
    let mut p2boot = [0u8; 512];
    img.read_at(p2.start as u64 * SECTOR, &mut p2boot)?;
    if !fat16::p2_looks_like_norrefi(&p2boot) {
        return Ok(empty);
    }
    let mut p2img = vec![0u8; p2.count as usize * 512];
    img.read_at(p2.start as u64 * SECTOR, &mut p2img)?;
    let version_raw = fat16::version_from_p2(&p2img);
    let version = classify(version_raw.as_deref());
    let label = exfat::read_label(img, p1.start)?;
    Ok(StickInfo {
        valid: true,
        version,
        version_raw,
        p1_start: p1.start,
        p1_count: p1.count,
        p2_start: p2.start,
        p2_count: p2.count,
        reserved_bytes_after_p2: img.size.saturating_sub(p2_end),
        uuid: mbr.uuid(),
        label,
    })
}

fn classify(raw: Option<&str>) -> VersionKind {
    match raw {
        Some(v) if is_legacy(v) => VersionKind::Legacy,
        Some(v) if !v.is_empty() => VersionKind::Current(v.to_string()),
        _ => VersionKind::Unknown,
    }
}

fn is_legacy(v: &str) -> bool {
    let b = v.as_bytes();
    b.len() == 6 && b[0] == b'1' && b[1] == b'.' && b[2] == b'1' && b[3] == b'.' && b[4] == b'1' && b[5] == b'8'
}
