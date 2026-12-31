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
    let p1_before = hash_range(
        img,
        info.p1_start as u64 * SECTOR,
        info.p1_count as u64 * SECTOR,
        progress,
        10,
        28,
    )?;

    report(progress, Stage::WriteP2, 30);
    let mut p2 = payload.to_vec();
    patch_hidden(&mut p2, info.p2_start);
    img.write_at(info.p2_start as u64 * SECTOR, &p2)
        .map_err(|e| Error::msg(format!("P2 update failed, P1 left unchanged: {e}")))?;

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
    let p1_after = hash_range(
        img,
        info.p1_start as u64 * SECTOR,
        info.p1_count as u64 * SECTOR,
        progress,
        80,
        96,
    )?;
    if p1_before != p1_after {
        return Err(Error::msg("P1 changed unexpectedly during update"));
    }
    img.flush()?;
    Ok(())
}

fn hash_range(
    img: &mut Image,
    offset: u64,
    len: u64,
    progress: &mut dyn ProgressSink,
    pct_from: u8,
    pct_to: u8,
) -> Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::{Read, Seek, SeekFrom};
    use std::sync::mpsc;
    let stage = if pct_from < 40 {
        Stage::Prepare
    } else {
        Stage::WriteMbr
    };
    // Read every P1 byte and keep SHA-256 of that content. A failed read, or a
    // hash that differs after the write, refuses the update. The next chunk is
    // read while the current chunk is hashed. No byte is skipped.
    const CHUNK: usize = 8 * 1024 * 1024;
    let sector = img.raw_sector().unwrap_or(1) as usize;
    let mut reader = img.file().try_clone()?;
    let (free_tx, free_rx) = mpsc::sync_channel::<AlignedChunk>(2);
    let (full_tx, full_rx) = mpsc::sync_channel::<Result<AlignedChunk>>(2);
    for _ in 0..2 {
        free_tx
            .send(AlignedChunk::new(CHUNK, sector))
            .map_err(|_| crate::error::Error::msg("P1 read stopped"))?;
    }
    let reader_thread = std::thread::spawn(move || {
        let mut left = len;
        let mut at = offset;
        while left > 0 {
            let n = left.min(CHUNK as u64) as usize;
            let mut buf = match free_rx.recv() {
                Ok(buf) => buf,
                Err(_) => break,
            };
            if at % sector as u64 != 0 || n % sector != 0 {
                let _ = full_tx.send(Err(crate::error::Error::msg("P1 read is not sector aligned")));
                break;
            }
            buf.len = n;
            let read = reader
                .seek(SeekFrom::Start(at))
                .and_then(|_| reader.read_exact(buf.bytes_mut()).map(|_| buf));
            let failed = read.is_err();
            if full_tx.send(read.map_err(Into::into)).is_err() || failed {
                break;
            }
            at += n as u64;
            left -= n as u64;
        }
    });
    let mut hasher = Sha256::new();
    let mut done = 0u64;
    let mut last_pct = pct_from;
    let mut result = Ok(());
    while done < len {
        match full_rx.recv() {
            Ok(Ok(buf)) => {
                hasher.update(buf.bytes());
                done += buf.len as u64;
                if len > 0 {
                    let span = (pct_to - pct_from) as u64;
                    let pct = (pct_from + ((done * span) / len) as u8).min(pct_to);
                    if pct != last_pct {
                        report(progress, stage, pct);
                        last_pct = pct;
                    }
                }
                let _ = free_tx.send(buf);
            }
            Ok(Err(e)) => {
                result = Err(e);
                break;
            }
            Err(_) => {
                result = Err(crate::error::Error::msg("P1 read stopped"));
                break;
            }
        }
    }
    drop(free_tx);
    drop(full_rx);
    let _ = reader_thread.join();
    result?;
    Ok(crate::p2::hex(&hasher.finalize()))
}

struct AlignedChunk {
    storage: Vec<u8>,
    start: usize,
    len: usize,
}

impl AlignedChunk {
    fn new(len: usize, align: usize) -> Self {
        let align = align.max(1);
        let storage = vec![0u8; len + align];
        let addr = storage.as_ptr() as usize;
        let start = (align - (addr % align)) % align;
        Self {
            storage,
            start,
            len,
        }
    }

    fn bytes(&self) -> &[u8] {
        &self.storage[self.start..self.start + self.len]
    }

    fn bytes_mut(&mut self) -> &mut [u8] {
        let start = self.start;
        let len = self.len;
        &mut self.storage[start..start + len]
    }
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
