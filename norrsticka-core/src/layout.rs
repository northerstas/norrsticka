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
