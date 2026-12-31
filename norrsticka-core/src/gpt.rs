//! GPT with a protective MBR. P1 and P2 keep the Norrsticka sizes.
//! The backup header and entries occupy the last 33 sectors, so on a disk
//! whose MBR layout uses the whole disk, P2 sits just before that tail.

use crate::error::{Error, Result};
use crate::image::Image;
use crate::layout::Layout;
use crate::SECTOR;

pub const BASIC_DATA: [u8; 16] = [
    0xA2, 0xA0, 0xD0, 0xEB, 0xE5, 0xB9, 0x33, 0x44, 0x87, 0xC0, 0x68, 0xB6, 0xB7, 0x26, 0x99, 0xC7,
];
pub const EFI_SYSTEM: [u8; 16] = [
    0x28, 0x73, 0x2A, 0xC1, 0x1F, 0xF8, 0xD2, 0x11, 0xBA, 0x4B, 0x00, 0xA0, 0xC9, 0x3E, 0xC9, 0x3B,
];

const ENTRY_COUNT: u32 = 128;
const ENTRY_SIZE: u32 = 128;
const ENTRY_SECTORS: u64 = 32;

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

pub fn protective_mbr(disk_sectors: u64, disk_guid: [u8; 16]) -> [u8; 512] {
    let mut mbr = [0u8; 512];
    // GRUB on NORREFI checks the UUID at byte 384 and the signature at byte 440.
    // Boot code stays zero. The check requires that.
    mbr[384..400].copy_from_slice(&disk_guid);
    mbr[440..444].copy_from_slice(&disk_guid[12..16]);
    let start = 1u32;
    let count = if disk_sectors > 0x1_0000_0000 {
        0xFFFF_FFFF
    } else {
        (disk_sectors - 1) as u32
    };
    mbr[446] = 0x00;
    mbr[450] = 0xEE;
    mbr[454..458].copy_from_slice(&start.to_le_bytes());
    mbr[458..462].copy_from_slice(&count.to_le_bytes());
    mbr[510] = 0x55;
    mbr[511] = 0xAA;
    mbr
}

pub fn write_gpt(img: &mut Image, layout: &Layout, disk_guid: [u8; 16], p1_guid: [u8; 16], p2_guid: [u8; 16]) -> Result<()> {
    let sectors = layout.disk_sectors;
    if sectors < 68 {
        return Err(Error::msg("disk is too small for GPT"));
    }
    let entries = build_entries(layout, p1_guid, p2_guid);
    let entries_crc = crc32(&entries);
    let backup_header_lba = sectors - 1;
    let backup_entries_lba = sectors - 1 - ENTRY_SECTORS;
    let primary = build_header(1, backup_header_lba, 2, disk_guid, entries_crc, sectors);
    let backup = build_header(
        backup_header_lba,
        1,
        backup_entries_lba,
        disk_guid,
        entries_crc,
        sectors,
    );
    img.write_at(0, &protective_mbr(sectors, disk_guid))?;
    img.write_at(SECTOR, &primary)?;
    img.write_at(2 * SECTOR, &entries)?;
    img.write_at(backup_entries_lba * SECTOR, &entries)?;
    img.write_at(backup_header_lba * SECTOR, &backup)?;
    Ok(())
}

pub struct GptParts {
    pub p1_start: u32,
    pub p1_count: u32,
    pub p2_start: u32,
    pub p2_count: u32,
    pub disk_guid: [u8; 16],
}

pub fn read_gpt(img: &mut Image) -> Result<Option<GptParts>> {
    let mut header = [0u8; 512];
    img.read_at(SECTOR, &mut header)?;
    if &header[0..8] != b"EFI PART" {
        return Ok(None);
    }
    let header_size = u32::from_le_bytes(header[12..16].try_into().unwrap()) as usize;
    if header_size < 92 || header_size > 512 {
        return Ok(None);
    }
    let stored = u32::from_le_bytes(header[16..20].try_into().unwrap());
    let mut check = header[..header_size].to_vec();
    check[16..20].fill(0);
    if crc32(&check) != stored {
        return Ok(None);
    }
    let entry_lba = u64::from_le_bytes(header[72..80].try_into().unwrap());
    let entry_count = u32::from_le_bytes(header[80..84].try_into().unwrap());
    let entry_size = u32::from_le_bytes(header[84..88].try_into().unwrap());
    let entries_crc = u32::from_le_bytes(header[88..92].try_into().unwrap());
    if entry_count == 0 || entry_size < 128 || entry_count > 128 {
        return Ok(None);
    }
    let bytes = entry_count as usize * entry_size as usize;
    let mut entries = vec![0u8; bytes];
    img.read_at(entry_lba * SECTOR, &mut entries)?;
    if crc32(&entries) != entries_crc {
        return Ok(None);
    }
    let mut p1 = None;
    let mut p2 = None;
    for i in 0..entry_count as usize {
        let e = &entries[i * entry_size as usize..i * entry_size as usize + 128];
        if e[0..16].iter().all(|&b| b == 0) {
            continue;
        }
        let first = u64::from_le_bytes(e[32..40].try_into().unwrap());
        let last = u64::from_le_bytes(e[40..48].try_into().unwrap());
        if last < first || first > u32::MAX as u64 {
            continue;
        }
        let count = (last - first + 1) as u32;
        if e[0..16] == BASIC_DATA {
            p1 = Some((first as u32, count));
        } else if e[0..16] == EFI_SYSTEM {
            p2 = Some((first as u32, count));
        }
    }
    let (Some(p1), Some(p2)) = (p1, p2) else {
        return Ok(None);
    };
    let mut disk_guid = [0u8; 16];
    disk_guid.copy_from_slice(&header[56..72]);
    Ok(Some(GptParts {
        p1_start: p1.0,
        p1_count: p1.1,
        p2_start: p2.0,
        p2_count: p2.1,
        disk_guid,
    }))
}

fn build_entries(layout: &Layout, p1_guid: [u8; 16], p2_guid: [u8; 16]) -> Vec<u8> {
    let mut entries = vec![0u8; (ENTRY_COUNT * ENTRY_SIZE) as usize];
    fill_entry(
        &mut entries[0..128],
        &BASIC_DATA,
        &p1_guid,
        layout.p1_start as u64,
        layout.p1_start as u64 + layout.p1_count as u64 - 1,
        "Norrsticka",
    );
    fill_entry(
        &mut entries[128..256],
        &EFI_SYSTEM,
        &p2_guid,
        layout.p2_start as u64,
        layout.p2_start as u64 + layout.p2_count as u64 - 1,
        "NORREFI",
    );
    // Bit 62 hidden, bit 63 no default drive letter. P1 stays basic data.
    let attrs = (1u64 << 62) | (1u64 << 63);
    entries[128 + 48..128 + 56].copy_from_slice(&attrs.to_le_bytes());
    entries
}

fn fill_entry(entry: &mut [u8], typ: &[u8; 16], guid: &[u8; 16], first: u64, last: u64, name: &str) {
    entry[0..16].copy_from_slice(typ);
    entry[16..32].copy_from_slice(guid);
    entry[32..40].copy_from_slice(&first.to_le_bytes());
    entry[40..48].copy_from_slice(&last.to_le_bytes());
    for (i, ch) in name.encode_utf16().enumerate() {
        let at = 56 + i * 2;
        if at + 2 <= 128 {
            entry[at..at + 2].copy_from_slice(&ch.to_le_bytes());
        }
    }
}

fn build_header(
    current: u64,
    backup: u64,
    entries_lba: u64,
    disk_guid: [u8; 16],
    entries_crc: u32,
    disk_sectors: u64,
) -> [u8; 512] {
    let mut h = [0u8; 512];
    h[0..8].copy_from_slice(b"EFI PART");
    h[8..12].copy_from_slice(&0x0001_0000u32.to_le_bytes());
    h[12..16].copy_from_slice(&92u32.to_le_bytes());
    h[24..32].copy_from_slice(&current.to_le_bytes());
    h[32..40].copy_from_slice(&backup.to_le_bytes());
    h[40..48].copy_from_slice(&34u64.to_le_bytes());
    h[48..56].copy_from_slice(&(disk_sectors - 34).to_le_bytes());
    h[56..72].copy_from_slice(&disk_guid);
    h[72..80].copy_from_slice(&entries_lba.to_le_bytes());
    h[80..84].copy_from_slice(&ENTRY_COUNT.to_le_bytes());
    h[84..88].copy_from_slice(&ENTRY_SIZE.to_le_bytes());
    h[88..92].copy_from_slice(&entries_crc.to_le_bytes());
    let crc = crc32(&h[..92]);
    h[16..20].copy_from_slice(&crc.to_le_bytes());
    h
}

/// Set GPT attribute bits 62 and 63 on NORREFI. Leaves P1 and every P2 byte unchanged.
pub fn hide_p2(img: &mut Image) -> Result<()> {
    let mut header = [0u8; 512];
    img.read_at(SECTOR, &mut header)?;
    if &header[0..8] != b"EFI PART" {
        return Err(Error::msg("GPT header missing"));
    }
    let header_size = u32::from_le_bytes(header[12..16].try_into().unwrap()) as usize;
    if header_size < 92 || header_size > 512 {
        return Err(Error::msg("GPT header size is invalid"));
    }
    let entry_lba = u64::from_le_bytes(header[72..80].try_into().unwrap());
    let entry_count = u32::from_le_bytes(header[80..84].try_into().unwrap());
    let entry_size = u32::from_le_bytes(header[84..88].try_into().unwrap());
    if entry_count == 0 || entry_size < 128 || entry_count > 128 {
        return Err(Error::msg("GPT entry array is invalid"));
    }
    let bytes = entry_count as usize * entry_size as usize;
    let mut entries = vec![0u8; bytes];
    img.read_at(entry_lba * SECTOR, &mut entries)?;
    let mut found = false;
    for i in 0..entry_count as usize {
        let at = i * entry_size as usize;
        if entries[at..at + 16] == EFI_SYSTEM {
            let attrs = (1u64 << 62) | (1u64 << 63);
            entries[at + 48..at + 56].copy_from_slice(&attrs.to_le_bytes());
            found = true;
        }
    }
    if !found {
        return Err(Error::msg("NORREFI GPT entry missing"));
    }
    let entries_crc = crc32(&entries);
    header[88..92].copy_from_slice(&entries_crc.to_le_bytes());
    header[16..20].fill(0);
    let header_crc = crc32(&header[..header_size]);
    header[16..20].copy_from_slice(&header_crc.to_le_bytes());

    let backup_lba = u64::from_le_bytes(header[32..40].try_into().unwrap());
    let mut backup = [0u8; 512];
    img.read_at(backup_lba * SECTOR, &mut backup)?;
    if &backup[0..8] != b"EFI PART" {
        return Err(Error::msg("backup GPT header missing"));
    }
    let backup_entries_lba = u64::from_le_bytes(backup[72..80].try_into().unwrap());
    backup[88..92].copy_from_slice(&entries_crc.to_le_bytes());
    let backup_size = u32::from_le_bytes(backup[12..16].try_into().unwrap()) as usize;
    if backup_size < 92 || backup_size > 512 {
        return Err(Error::msg("backup GPT header size is invalid"));
    }
    backup[16..20].fill(0);
    let backup_crc = crc32(&backup[..backup_size]);
    backup[16..20].copy_from_slice(&backup_crc.to_le_bytes());

    img.write_at(SECTOR, &header)?;
    img.write_at(entry_lba * SECTOR, &entries)?;
    img.write_at(backup_entries_lba * SECTOR, &entries)?;
    img.write_at(backup_lba * SECTOR, &backup)?;
    Ok(())
}
