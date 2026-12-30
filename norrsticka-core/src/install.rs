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

/// Write a validated image file or block device. The caller must already have
/// refused the system disk, internal disks, and any identity mismatch.
pub fn install_target(req: InstallRequest<'_>, progress: &mut dyn ProgressSink) -> Result<InstallResult> {
    let mut img = Image::open_rw_target(req.image)?;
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
        let layout = fresh_layout(img.size)?;
        fresh_install(img, &layout, &payload, progress)?;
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

    report(progress, Stage::WriteP2, 30);
    let mut p2 = payload.to_vec();
    patch_hidden(&mut p2, info.p2_start);
    img.write_at(info.p2_start as u64 * SECTOR, &p2)
        .map_err(|e| Error::msg(format!("P2 update failed, P1 left unchanged: {e}")))?;

    report(progress, Stage::WriteMbr, 80);
    let zero = vec![0u8; 2047 * 512];
    img.write_at(512, &zero)?;
    // Keep original MBR and UUID. Do not rewrite P1.
    let mut now = [0u8; 512];
    img.read_at(0, &mut now)?;
    if now != mbr {
        return Err(Error::msg("MBR changed unexpectedly during update"));
    }
    if now[384..400] != uuid {
        return Err(Error::msg("UUID changed unexpectedly during update"));
    }
    // Confirm P1 boot sector is still the same exFAT volume.
    let mut p1boot = [0u8; 512];
    img.read_at(info.p1_start as u64 * SECTOR, &mut p1boot)?;
    if &p1boot[3..11] != b"EXFAT   " {
        return Err(Error::msg("P1 changed unexpectedly during update"));
    }
    img.flush()?;
    Ok(())
}

fn fresh_install(
    img: &mut Image,
    layout: &Layout,
    payload: &[u8],
    progress: &mut dyn ProgressSink,
) -> Result<()> {
    report(progress, Stage::Prepare, 5);
    report(progress, Stage::FormatP1, 15);
    exfat::format_p1(img, layout, &mut |p| {
        report(progress, Stage::FormatP1, 15 + p / 3);
    })?;

    report(progress, Stage::WriteP2, 55);
    let mut p2 = payload.to_vec();
    patch_hidden(&mut p2, layout.p2_start);
    img.write_at(layout.p2_start as u64 * SECTOR, &p2)?;

    report(progress, Stage::WriteMbr, 85);
    let zero = vec![0u8; 2047 * 512];
    img.write_at(512, &zero)?;
    let uuid = random_uuid()?;
    let mbr = build_mbr(layout, uuid);
    img.write_at(0, &mbr)?;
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
