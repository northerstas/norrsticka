use crate::detect::{inspect_image, StickInfo};
use crate::error::{Error, Result};
use crate::exfat;
use crate::image::Image;
use crate::layout::{fresh_layout, Layout};
use crate::mbr::build_mbr;
use crate::p2::{load_payload, patch_hidden};
use crate::progress::{report, ProgressSink, Stage};
use crate::SECTOR;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallMode {
    /// Update if a valid Norrsticka layout is present, otherwise fresh install.
    Auto,
    /// Always rewrite the whole image, even if Norrsticka is already present.
    Fresh,
    /// Rewrite only P2. Refuse if the stick is not a valid Norrsticka layout.
    UpdateOnly,
}

pub struct InstallRequest<'a> {
    pub image: &'a Path,
    pub payload_xz: &'a Path,
    pub mode: InstallMode,
    /// Loop devices are refused unless this test-only flag is set.
    pub allow_virtual: bool,
    /// When set, the opened Windows disk handle must still match this identity.
    pub expected_size: Option<u64>,
    pub expected_model: Option<String>,
    pub expected_serial: Option<String>,
    /// Fresh installs write GPT when this is set. Updates keep the existing table.
    pub gpt: bool,
}

#[derive(Clone, Debug)]
pub struct InstallResult {
    pub updated: bool,
    pub layout: Layout,
    pub previous: Option<StickInfo>,
}

pub fn install(req: InstallRequest<'_>, progress: &mut dyn ProgressSink) -> Result<InstallResult> {
    let mut img = Image::open_rw(req.image)?;
    install_image(req, &mut img, progress)
}

/// Write a validated image file or block device.
/// A block device is refused unless it is USB, or a virtual disk with the test switch, and not the system disk.
/// Loop devices need `allow_virtual`. The default `install()` path still refuses device paths.
pub fn install_target(req: InstallRequest<'_>, progress: &mut dyn ProgressSink) -> Result<InstallResult> {
    crate::device_guard::allow_block_target(req.image, req.allow_virtual)?;
    let mut img = Image::open_rw_target(req.image)?;
    #[cfg(windows)]
    crate::device_guard::verify_windows_write_handle(&img, req.image, &req)?;
    install_image(req, &mut img, progress)
}

fn install_image(
    req: InstallRequest<'_>,
    img: &mut Image,
    progress: &mut dyn ProgressSink,
) -> Result<InstallResult> {
    report(progress, Stage::Inspect, 0);
    let payload = load_payload(req.payload_xz)?;
    let previous = inspect_image(img)?;
    if req.mode == InstallMode::UpdateOnly && !previous.valid {
        return Err(Error::msg("update refused: the stick is not a valid Norrsticka layout"));
    }
    let do_update = (req.mode == InstallMode::Auto || req.mode == InstallMode::UpdateOnly) && previous.valid;
    if do_update {
        update_boot(img, &previous, &payload, progress)?;
        report(progress, Stage::Done, 100);
        Ok(InstallResult {
            updated: true,
            layout: Layout {
                disk_sectors: img.sectors(),
                p1_start: previous.p1_start,
                p1_count: previous.p1_count,
                p2_start: previous.p2_start,
                p2_count: previous.p2_count,
                cluster_bytes: 0,
            },
            previous: Some(previous),
        })
    } else {
        let layout = if req.gpt {
            crate::layout::fresh_layout_gpt(img.size)?
        } else {
            fresh_layout(img.size)?
        };
        fresh_install(img, &layout, &payload, progress, req.gpt)?;
        report(progress, Stage::Done, 100);
        Ok(InstallResult {
            updated: false,
            layout,
            previous: if previous.valid { Some(previous) } else { None },
        })
    }
}

fn update_boot(
    img: &mut Image,
    info: &StickInfo,
    payload: &[u8],
    progress: &mut dyn ProgressSink,
) -> Result<()> {
    report(progress, Stage::Prepare, 10);
    let mut mbr = [0u8; 512];
    img.read_at(0, &mut mbr)?;
    let uuid = info.uuid;
    // Update does not hash all of P1. It records the P1 partition entry and the
    // exFAT boot, backup, and checksum sectors. A failed read refuses the update.
    let p1_before = read_p1_guard(img, info)?;
    report(progress, Stage::Prepare, 28);

    report(progress, Stage::WriteP2, 30);
    let mut p2 = payload.to_vec();
    patch_hidden(&mut p2, info.p2_start);
    let p2_off = info.p2_start as u64 * SECTOR;
    let chunk = 2 * 1024 * 1024;
    let mut written = 0usize;
    while written < p2.len() {
        let n = (p2.len() - written).min(chunk);
        img.write_at(p2_off + written as u64, &p2[written..written + n])
            .map_err(|e| Error::msg(format!("P2 update failed, P1 left unchanged: {e}")))?;
        written += n;
        let pct = 30 + ((written as u64 * 49) / p2.len() as u64) as u8;
        report(progress, Stage::WriteP2, pct.min(79));
    }

    report(progress, Stage::WriteMbr, 80);
    if info.gpt {
        // Keep the GPT headers. Do not rewrite P1.
        let zero_from = 34 * SECTOR;
        let zero_len = (2048 * SECTOR).saturating_sub(zero_from);
        if zero_len > 0 {
            img.write_at(zero_from, &vec![0u8; zero_len as usize])?;
        }
        // Hide NORREFI and restore the UUID bytes GRUB checks. P2 bytes stay as written.
        crate::gpt::hide_p2(img)?;
        let mut pmbr = [0u8; 512];
        img.read_at(0, &mut pmbr)?;
        pmbr[384..400].copy_from_slice(&uuid);
        pmbr[440..444].copy_from_slice(&uuid[12..16]);
        img.write_at(0, &pmbr)?;
    } else {
        let zero = vec![0u8; 2047 * 512];
        img.write_at(512, &zero)?;
        // Keep type 0xEF. Hidden FAT16 0x16 fails the GRUB partition-entry check.
        // An update writes 0xEF if an older table used another type. P1 is untouched.
        if mbr[466] != 0xEF {
            mbr[466] = 0xEF;
            img.write_at(0, &mbr)?;
        }
    }
    // Keep UUID. Do not rewrite P1.
    let mut now = [0u8; 512];
    img.read_at(0, &mut now)?;
    if !info.gpt {
        let mut expect = mbr;
        expect[466] = 0xEF;
        if now != expect {
            return Err(Error::msg("MBR changed unexpectedly during update"));
        }
        if now[384..400] != uuid {
            return Err(Error::msg("UUID changed unexpectedly during update"));
        }
    }
    if info.gpt {
        let parts = crate::gpt::read_gpt(img)?
            .ok_or_else(|| Error::msg("GPT changed unexpectedly during update"))?;
        if parts.disk_guid != uuid {
            return Err(Error::msg("UUID changed unexpectedly during update"));
        }
    }
    report(progress, Stage::WriteMbr, 90);
    let p1_after = read_p1_guard(img, info)?;
    if p1_before != p1_after {
        return Err(Error::msg("P1 changed unexpectedly during update"));
    }
    report(progress, Stage::WriteMbr, 96);
    img.flush()?;
    Ok(())
}

/// Main boot region is 12 sectors. The backup boot region is the next 12.
const P1_BOOT_SECTORS: u64 = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
struct P1Guard {
    start: u32,
    count: u32,
    typ: u8,
    boot_sha256: String,
}

fn read_p1_guard(img: &mut Image, info: &StickInfo) -> Result<P1Guard> {
    use sha2::{Digest, Sha256};
    let (start, count, typ) = if info.gpt {
        let parts = crate::gpt::read_gpt(img)?
            .ok_or_else(|| Error::msg("P1 partition entry could not be read"))?;
        (parts.p1_start, parts.p1_count, 0x07)
    } else {
        let mut raw = [0u8; 512];
        img.read_at(0, &mut raw)
            .map_err(|_| Error::msg("P1 partition entry could not be read"))?;
        let mbr = crate::mbr::Mbr::parse(raw);
        let p1 = mbr.part(0);
        if p1.typ != 0x07 {
            return Err(Error::msg("P1 partition type is not 0x07"));
        }
        (p1.start, p1.count, p1.typ)
    };
    if start != info.p1_start || count != info.p1_count || start == 0 || count == 0 {
        return Err(Error::msg("P1 partition entry changed"));
    }
    let mut boot = vec![0u8; (P1_BOOT_SECTORS * SECTOR) as usize];
    img.read_at(start as u64 * SECTOR, &mut boot)
        .map_err(|_| Error::msg("P1 boot region could not be read"))?;
    let mut hasher = Sha256::new();
    hasher.update(&boot);
    Ok(P1Guard {
        start,
        count,
        typ,
        boot_sha256: crate::p2::hex(&hasher.finalize()),
    })
}

fn fresh_install(
    img: &mut Image,
    layout: &Layout,
    payload: &[u8],
    progress: &mut dyn ProgressSink,
    gpt: bool,
) -> Result<()> {
    report(progress, Stage::Prepare, 5);
    report(progress, Stage::FormatP1, 15);
    exfat::format_p1(img, layout, &mut |p| {
        report(progress, Stage::FormatP1, 15 + p / 3);
    })?;

    report(progress, Stage::WriteP2, 55);
    let mut p2 = payload.to_vec();
    patch_hidden(&mut p2, layout.p2_start);
    let p2_off = layout.p2_start as u64 * SECTOR;
    let chunk = 2 * 1024 * 1024;
    let mut written = 0usize;
    while written < p2.len() {
        let n = (p2.len() - written).min(chunk);
        img.write_at(p2_off + written as u64, &p2[written..written + n])?;
        written += n;
        let pct = 55 + ((written as u64 * 30) / p2.len() as u64) as u8;
        report(progress, Stage::WriteP2, pct.min(84));
    }

    report(progress, Stage::WriteMbr, 85);
    let zero = vec![0u8; 2047 * 512];
    img.write_at(512, &zero)?;
    let uuid = random_uuid()?;
    if gpt {
        let p1 = random_uuid()?;
        let p2 = random_uuid()?;
        crate::gpt::write_gpt(img, layout, uuid, p1, p2)?;
    } else {
        let mbr = build_mbr(layout, uuid);
        img.write_at(0, &mbr)?;
    }
    img.flush()?;
    Ok(())
}

fn random_uuid() -> Result<[u8; 16]> {
    let mut u = [0u8; 16];
    getrandom::getrandom(&mut u).map_err(|e| Error::msg(format!("uuid: {e}")))?;
    u[6] = (u[6] & 0x0F) | 0x40;
    u[8] = (u[8] & 0x3F) | 0x80;
    Ok(u)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Image;
    use std::fs::File;
    use std::io::Write;

    fn short_image(name: &str, bytes: u64) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("norrsticka-core-unit");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        let mut f = File::create(&path).unwrap();
        f.write_all(&vec![0u8; bytes as usize]).unwrap();
        path
    }

    #[test]
    fn p1_guard_refuses_when_boot_region_cannot_be_read() {
        let path = short_image("short-boot.img", 2048 * 512 + 12 * 512);
        let mut mbr = [0u8; 512];
        mbr[450] = 0x07;
        mbr[454..458].copy_from_slice(&2048u32.to_le_bytes());
        mbr[458..462].copy_from_slice(&1000u32.to_le_bytes());
        mbr[510] = 0x55;
        mbr[511] = 0xAA;
        {
            let mut f = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
            f.write_all(&mbr).unwrap();
        }
        let mut img = Image::open_rw(&path).unwrap();
        let info = StickInfo {
            valid: true,
            version: crate::detect::VersionKind::Unknown,
            version_raw: None,
            p1_start: 2048,
            p1_count: 1000,
            p2_start: 3048,
            p2_count: 65536,
            reserved_bytes_after_p2: 0,
            uuid: [0; 16],
            label: None,
            gpt: false,
        };
        let err = read_p1_guard(&mut img, &info).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("could not be read"), "{msg}");
    }

    #[test]
    fn p1_guard_refuses_when_partition_type_is_not_exfat() {
        let path = short_image("bad-type.img", 2048 * 512 + 24 * 512);
        let mut mbr = [0u8; 512];
        mbr[450] = 0x0C;
        mbr[454..458].copy_from_slice(&2048u32.to_le_bytes());
        mbr[458..462].copy_from_slice(&1000u32.to_le_bytes());
        mbr[510] = 0x55;
        mbr[511] = 0xAA;
        {
            let mut f = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
            f.write_all(&mbr).unwrap();
        }
        let mut img = Image::open_rw(&path).unwrap();
        let info = StickInfo {
            valid: true,
            version: crate::detect::VersionKind::Unknown,
            version_raw: None,
            p1_start: 2048,
            p1_count: 1000,
            p2_start: 3048,
            p2_count: 65536,
            reserved_bytes_after_p2: 0,
            uuid: [0; 16],
            label: None,
            gpt: false,
        };
        let err = read_p1_guard(&mut img, &info).unwrap_err();
        assert!(err.to_string().contains("P1"), "{}", err);
    }
}
