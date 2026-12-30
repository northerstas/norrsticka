use crate::error::{Error, Result};
use crate::image::Image;
use crate::layout::Layout;
use crate::{EXFAT_SERIAL, P1_LABEL, SECTOR};

const UPCASE: &[u8] = include_bytes!("upcase.bin");

pub fn format_p1(img: &mut Image, layout: &Layout, progress: &mut dyn FnMut(u8)) -> Result<()> {
    let ss = SECTOR;
    let sz_vol = layout.p1_count as u64;
    let b_vol = layout.p1_start as u64;
    let sz_au = (layout.cluster_bytes as u64) / ss;
    if sz_au == 0 || layout.cluster_bytes as u64 % ss != 0 {
        return Err(Error::msg("invalid cluster size"));
    }
    let sz_blk = 8u64;
    let b_fat = b_vol + 32;
    let sz_fat = ((sz_vol / sz_au + 2) * 4 + ss - 1) / ss;
    let b_data = (b_fat + sz_fat + sz_blk - 1) & !(sz_blk - 1);
    if b_data - b_vol >= sz_vol / 2 {
        return Err(Error::msg("P1 is too small for exFAT"));
    }
    let n_clst = ((sz_vol - (b_data - b_vol)) / sz_au) as u32;
    if n_clst < 16 {
        return Err(Error::msg("P1 has too few clusters"));
    }

    let szb_bit = (n_clst + 7) / 8;
    let bitmap_clusters = (szb_bit as u64 + sz_au * ss - 1) / (sz_au * ss);
    // FatFs records 4104 even though 4106 table bytes are written.
    let upcase_bytes = 4104u64;
    let upcase_clusters = (upcase_bytes + sz_au * ss - 1) / (sz_au * ss);
    let root_cluster = 2 + bitmap_clusters + upcase_clusters;

    progress(10);
    write_upcase(img, b_data, bitmap_clusters, sz_au, ss)?;
    progress(30);
    write_bitmap(img, b_data, szb_bit, bitmap_clusters + upcase_clusters + 1, ss)?;
    progress(50);
    write_fat(
        img,
        b_fat,
        sz_fat,
        bitmap_clusters as u32,
        upcase_clusters as u32,
        ss,
    )?;
    progress(70);
    write_root(
        img,
        b_data,
        bitmap_clusters,
        upcase_clusters,
        sz_au,
        ss,
        szb_bit,
        upcase_bytes as u32,
    )?;
    progress(85);
    write_vbrs(
        img,
        b_vol,
        sz_vol,
        b_fat,
        sz_fat,
        b_data,
        n_clst,
        root_cluster as u32,
        ss,
        sz_au,
    )?;
    progress(100);
    Ok(())
}

fn write_upcase(img: &mut Image, b_data: u64, bitmap_clusters: u64, sz_au: u64, ss: u64) -> Result<()> {
    let start = b_data + sz_au * bitmap_clusters;
    let table = &UPCASE[..4104];
    let mut off = 0usize;
    let mut sect = start;
    while off < table.len() {
        let mut buf = vec![0u8; ss as usize];
        let n = (table.len() - off).min(ss as usize);
        buf[..n].copy_from_slice(&table[off..off + n]);
        img.write_at(sect * ss, &buf)?;
        off += n;
        sect += 1;
    }
    Ok(())
}

fn write_bitmap(
    img: &mut Image,
    b_data: u64,
    szb_bit: u32,
    used_clusters: u64,
    ss: u64,
) -> Result<()> {
    let nsect = (szb_bit as u64 + ss - 1) / ss;
    let mut remaining = used_clusters;
    for i in 0..nsect {
        let mut buf = vec![0u8; ss as usize];
        for b in buf.iter_mut() {
            if remaining >= 8 {
                *b = 0xFF;
                remaining -= 8;
            } else if remaining > 0 {
                let mut v = 0u8;
                for bit in 0..remaining {
                    v |= 1 << bit;
                }
                *b = v;
                remaining = 0;
                break;
            } else {
                break;
            }
        }
        img.write_at((b_data + i) * ss, &buf)?;
    }
    Ok(())
}

fn write_fat(
    img: &mut Image,
    b_fat: u64,
    sz_fat: u64,
    bitmap_clusters: u32,
    upcase_clusters: u32,
    ss: u64,
) -> Result<()> {
    let mut chains = Vec::new();
    chains.push((2u32, bitmap_clusters));
    chains.push((2 + bitmap_clusters, upcase_clusters));
    chains.push((2 + bitmap_clusters + upcase_clusters, 1));

    let entries_per_sec = (ss / 4) as u32;
    let mut fat = vec![0u8; ss as usize];
    let mut written_sec = 0u64;
    // FAT[0], FAT[1]
    fat[0..4].copy_from_slice(&0xFFFFFFF8u32.to_le_bytes());
    fat[4..8].copy_from_slice(&0xFFFFFFFFu32.to_le_bytes());
    let mut cl = 2u32;
    let mut chain_i = 0usize;
    let mut left = chains[0].1;
    let mut next = chains[0].0 + 1;

    let total_entries = 2 + bitmap_clusters + upcase_clusters + 1;
    while cl < total_entries {
        let idx = (cl % entries_per_sec) as usize * 4;
        if left > 1 {
            fat[idx..idx + 4].copy_from_slice(&next.to_le_bytes());
            next += 1;
            left -= 1;
        } else {
            fat[idx..idx + 4].copy_from_slice(&0xFFFFFFFFu32.to_le_bytes());
            chain_i += 1;
            if chain_i < chains.len() {
                left = chains[chain_i].1;
                next = chains[chain_i].0 + 1;
            }
        }
        cl += 1;
        if cl % entries_per_sec == 0 {
            img.write_at((b_fat + written_sec) * ss, &fat)?;
            written_sec += 1;
            fat.fill(0);
        }
    }
    if cl % entries_per_sec != 0 {
        img.write_at((b_fat + written_sec) * ss, &fat)?;
        written_sec += 1;
    }
    let zero = vec![0u8; ss as usize];
    while written_sec < sz_fat {
        img.write_at((b_fat + written_sec) * ss, &zero)?;
        written_sec += 1;
    }
    Ok(())
}

fn write_root(
    img: &mut Image,
    b_data: u64,
    bitmap_clusters: u64,
    upcase_clusters: u64,
    sz_au: u64,
    ss: u64,
    szb_bit: u32,
    upcase_bytes: u32,
) -> Result<()> {
    let root_clus_index = bitmap_clusters + upcase_clusters; // cluster 2 is first
    let sect = b_data + sz_au * root_clus_index;
    let mut cluster = vec![0u8; (sz_au * ss) as usize];

    // Volume label
    cluster[0] = 0x83;
    cluster[1] = 10;
    for (i, ch) in P1_LABEL.encode_utf16().enumerate() {
        cluster[2 + i * 2..4 + i * 2].copy_from_slice(&ch.to_le_bytes());
    }
    // Bitmap
    cluster[32] = 0x81;
    cluster[52..56].copy_from_slice(&2u32.to_le_bytes());
    cluster[56..64].copy_from_slice(&(szb_bit as u64).to_le_bytes());
    // Upcase
    cluster[64] = 0x82;
    let sum = upcase_checksum(&UPCASE[..4104]);
    cluster[68..72].copy_from_slice(&sum.to_le_bytes());
    cluster[84..88].copy_from_slice(&(2 + bitmap_clusters as u32).to_le_bytes());
    cluster[88..96].copy_from_slice(&(upcase_bytes as u64).to_le_bytes());

    for i in 0..sz_au {
        let o = (i * ss) as usize;
        img.write_at((sect + i) * ss, &cluster[o..o + ss as usize])?;
    }
    Ok(())
}

fn upcase_checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    for &b in data {
        sum = xsum32(b, sum);
    }
    sum
}

fn xsum32(dat: u8, sum: u32) -> u32 {
    ((sum & 1) * 0x8000_0000) + (sum >> 1) + dat as u32
}

fn write_vbrs(
    img: &mut Image,
    b_vol: u64,
    sz_vol: u64,
    b_fat: u64,
    sz_fat: u64,
    b_data: u64,
    n_clst: u32,
    root_cluster: u32,
    ss: u64,
    sz_au: u64,
) -> Result<()> {
    for copy in 0..2u64 {
        let mut sect = b_vol + copy * 12;
        let mut vbr = [0u8; 512];
        vbr[0..3].copy_from_slice(&[0xEB, 0x76, 0x90]);
        vbr[3..11].copy_from_slice(b"EXFAT   ");
        vbr[64..72].copy_from_slice(&b_vol.to_le_bytes());
        vbr[72..80].copy_from_slice(&sz_vol.to_le_bytes());
        vbr[80..84].copy_from_slice(&((b_fat - b_vol) as u32).to_le_bytes());
        vbr[84..88].copy_from_slice(&(sz_fat as u32).to_le_bytes());
        vbr[88..92].copy_from_slice(&((b_data - b_vol) as u32).to_le_bytes());
        vbr[92..96].copy_from_slice(&n_clst.to_le_bytes());
        vbr[96..100].copy_from_slice(&root_cluster.to_le_bytes());
        vbr[100..104].copy_from_slice(&EXFAT_SERIAL.to_le_bytes());
        vbr[104..106].copy_from_slice(&0x0100u16.to_le_bytes());
        vbr[108] = ss.trailing_zeros() as u8;
        vbr[109] = sz_au.trailing_zeros() as u8;
        vbr[110] = 1;
        vbr[111] = 0x80;
        vbr[120] = 0xEB;
        vbr[121] = 0xFE;
        vbr[510] = 0x55;
        vbr[511] = 0xAA;

        let mut sum = 0u32;
        for (i, &b) in vbr.iter().enumerate() {
            if i != 106 && i != 107 && i != 112 {
                sum = xsum32(b, sum);
            }
        }
        img.write_at(sect * ss, &vbr)?;
        sect += 1;

        for _ in 1..9 {
            let mut ext = [0u8; 512];
            ext[510] = 0x55;
            ext[511] = 0xAA;
            for &b in &ext {
                sum = xsum32(b, sum);
            }
            img.write_at(sect * ss, &ext)?;
            sect += 1;
        }
        for _ in 9..11 {
            let oem = [0u8; 512];
            for &b in &oem {
                sum = xsum32(b, sum);
            }
            img.write_at(sect * ss, &oem)?;
            sect += 1;
        }
        let mut chk = [0u8; 512];
        for i in (0..512).step_by(4) {
            chk[i..i + 4].copy_from_slice(&sum.to_le_bytes());
        }
        img.write_at(sect * ss, &chk)?;
    }
    Ok(())
}

pub fn read_label(img: &mut Image, p1_start: u32) -> Result<Option<String>> {
    let mut vbr = [0u8; 512];
    img.read_at(p1_start as u64 * SECTOR, &mut vbr)?;
    if &vbr[3..11] != b"EXFAT   " {
        return Ok(None);
    }
    let heap = u32::from_le_bytes(vbr[88..92].try_into().unwrap());
    let root = u32::from_le_bytes(vbr[96..100].try_into().unwrap());
    let spc = 1u32 << vbr[109];
    let off = (p1_start as u64 + heap as u64 + (root as u64 - 2) * spc as u64) * SECTOR;
    let mut dir = [0u8; 32];
    img.read_at(off, &mut dir)?;
    if dir[0] == 0x83 {
        let n = dir[1] as usize;
        let mut u = Vec::new();
        for i in 0..n {
            u.push(u16::from_le_bytes(dir[2 + i * 2..4 + i * 2].try_into().unwrap()));
        }
        return Ok(Some(String::from_utf16_lossy(&u)));
    }
    if dir[0] == 0x03 {
        return Ok(Some(String::new()));
    }
    Ok(None)
}
