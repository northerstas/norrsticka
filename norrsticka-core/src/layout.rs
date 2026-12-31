use crate::error::{Error, Result};
use crate::{P1_START, P2_SECTORS, SECTOR};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub disk_sectors: u64,
    pub p1_start: u32,
    pub p1_count: u32,
    pub p2_start: u32,
    pub p2_count: u32,
    pub cluster_bytes: u32,
}

pub fn fresh_layout(disk_bytes: u64) -> Result<Layout> {
    if disk_bytes % SECTOR != 0 {
        return Err(Error::msg("image size must be a multiple of 512 bytes"));
    }
    let sectors = disk_bytes / SECTOR;
    if sectors > 0xFFFF_FFFF {
        return Err(Error::msg("MBR cannot address this image"));
    }
    if sectors < (P1_START as u64) + 2048 + (P2_SECTORS as u64) {
        return Err(Error::msg("image is too small for Norrsticka"));
    }
    let mut reserved = 0u32;
    if sectors % 8 != 0 {
        reserved += (sectors % 8) as u32;
    }
    let p1_count = (sectors as u32)
        .checked_sub(reserved)
        .and_then(|v| v.checked_sub(P2_SECTORS))
        .and_then(|v| v.checked_sub(P1_START))
        .ok_or_else(|| Error::msg("image is too small for Norrsticka"))?;
    let p2_start = P1_START + p1_count;
    if p2_start % 8 != 0 {
        return Err(Error::msg("P2 start is not 4K aligned"));
    }
    Ok(Layout {
        disk_sectors: sectors,
        p1_start: P1_START,
        p1_count,
        p2_start,
        p2_count: P2_SECTORS,
        cluster_bytes: default_cluster_bytes(disk_bytes),
    })
}

/// GPT keeps P1 at sector 2048 and P2 at 32 MiB.
/// The backup header and entries need the last 33 sectors. If the MBR layout
/// already leaves that tail, P2 stays at the MBR position. Otherwise P2 moves
/// back far enough for the backup table, and the start stays 4K aligned.
pub fn fresh_layout_gpt(disk_bytes: u64) -> Result<Layout> {
    let mut layout = fresh_layout(disk_bytes)?;
    let sectors = layout.disk_sectors;
    let backup = 33u64;
    let p2_end = layout.p2_start as u64 + layout.p2_count as u64;
    if p2_end + backup <= sectors {
        return Ok(layout);
    }
    let last_usable = sectors
        .checked_sub(1 + backup)
        .ok_or_else(|| Error::msg("image is too small for GPT"))?;
    let mut p2_start = last_usable
        .checked_add(1)
        .and_then(|end| end.checked_sub(layout.p2_count as u64))
        .ok_or_else(|| Error::msg("image is too small for GPT"))?;
    p2_start -= p2_start % 8;
    if p2_start <= layout.p1_start as u64 + 2048 {
        return Err(Error::msg("image is too small for GPT"));
    }
    layout.p2_start = p2_start as u32;
    layout.p1_count = layout.p2_start - layout.p1_start;
    Ok(layout)
}

pub fn default_cluster_bytes(disk_bytes: u64) -> u32 {
    // Same rule as today's Windows tool: whole-disk GiB, 32 KiB through 32 GiB.
    if disk_bytes / 1024 / 1024 / 1024 <= 32 {
        32768
    } else {
        131072
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_gib_matches_linux_and_windows_plan() {
        let l = fresh_layout(4 * 1024 * 1024 * 1024).unwrap();
        assert_eq!(l.p1_start, 2048);
        assert_eq!(l.p1_count, 8321024);
        assert_eq!(l.p2_start, 8323072);
        assert_eq!(l.cluster_bytes, 32768);
    }

    #[test]
    fn unaligned_tail_keeps_p2_on_4k() {
        let l = fresh_layout(4 * 1024 * 1024 * 1024 + 512).unwrap();
        assert_eq!(l.p2_start, 8323072);
        assert_eq!(l.p2_start % 8, 0);
    }

    #[test]
    fn cluster_switches_above_32_gib() {
        assert_eq!(default_cluster_bytes(32 * 1024 * 1024 * 1024), 32768);
        assert_eq!(default_cluster_bytes(33 * 1024 * 1024 * 1024), 131072);
    }
}
