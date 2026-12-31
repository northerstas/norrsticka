use norrsticka_core::{inspect, install, InstallMode, InstallRequest};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

fn payload() -> PathBuf {
    if let Ok(p) = std::env::var("NORR_P2_XZ") {
        return PathBuf::from(p);
    }
    let candidates = [
        "payload/norr.disk.img.xz",
        "../payload/norr.disk.img.xz",
        "/tmp/norr-today/payload/norr.disk.img.xz",
    ];
    for c in candidates {
        let p = PathBuf::from(c);
        if p.exists() {
            return p;
        }
    }
    panic!("P2 payload not found; set NORR_P2_XZ");
}

fn scratch(name: &str, bytes: u64) -> PathBuf {
    let dir = std::env::temp_dir().join("norrsticka-core-tests");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    let f = File::create(&path).unwrap();
    f.set_len(bytes).unwrap();
    path
}

fn sha256_file_range(path: &Path, off: u64, len: u64) -> String {
    let mut f = File::open(path).unwrap();
    f.seek(SeekFrom::Start(off)).unwrap();
    let mut left = len;
    let mut buf = vec![0u8; 1024 * 1024];
    let mut h = sha2_ctx();
    while left > 0 {
        let n = left.min(buf.len() as u64) as usize;
        f.read_exact(&mut buf[..n]).unwrap();
        h.update(&buf[..n]);
        left -= n as u64;
    }
    h.hex()
}

struct sha2_ctx {
    inner: sha2::Sha256,
}
fn sha2_ctx() -> sha2_ctx {
    use sha2::Digest;
    sha2_ctx {
        inner: sha2::Sha256::new(),
    }
}
impl sha2_ctx {
    fn update(&mut self, d: &[u8]) {
        use sha2::Digest;
        self.inner.update(d);
    }
    fn hex(self) -> String {
        use sha2::Digest;
        format!("{:x}", self.inner.finalize())
    }
}

fn p1_offset_and_len(path: &Path) -> (u64, u64) {
    let mut f = File::open(path).unwrap();
    let mut mbr = [0u8; 512];
    f.read_exact(&mut mbr).unwrap();
    let start = u32::from_le_bytes(mbr[454..458].try_into().unwrap()) as u64;
    let count = u32::from_le_bytes(mbr[458..462].try_into().unwrap()) as u64;
    (start * 512, count * 512)
}

fn extract_p1(img: &Path, dest: &Path) {
    let (off, len) = p1_offset_and_len(img);
    let mut inf = File::open(img).unwrap();
    inf.seek(SeekFrom::Start(off)).unwrap();
    let mut out = File::create(dest).unwrap();
    let mut left = len;
    let mut buf = vec![0u8; 1024 * 1024];
    while left > 0 {
        let n = left.min(buf.len() as u64) as usize;
        inf.read_exact(&mut buf[..n]).unwrap();
        out.write_all(&buf[..n]).unwrap();
        left -= n as u64;
    }
}

fn fsck_p1(img: &Path) {
    let p1 = img.with_extension("p1");
    extract_p1(img, &p1);
    let out = Command::new("fsck.exfat")
        .args(["-n", p1.to_str().unwrap()])
        .output();
    let _ = fs::remove_file(&p1);
    match out {
        Ok(o) => {
            let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
            assert!(o.status.success(), "fsck.exfat failed: {text}");
        }
        Err(_) => {
            eprintln!("fsck.exfat not installed; skipped");
        }
    }
}

fn write_p1_marker(img: &Path, name: &str, data: &[u8]) {
    exfat_write_root_file(img, name, data);
}

fn read_p1_marker(img: &Path, name: &str) -> Option<Vec<u8>> {
    exfat_read_root_file(img, name)
}

fn u16le(b: &[u8]) -> u16 {
    u16::from_le_bytes(b.try_into().unwrap())
}
fn u32le(b: &[u8]) -> u32 {
    u32::from_le_bytes(b.try_into().unwrap())
}

fn p1_geom(img: &Path) -> (u64, u32, u32, u32, u32) {
    let (off, _) = p1_offset_and_len(img);
    let mut f = File::open(img).unwrap();
    f.seek(SeekFrom::Start(off)).unwrap();
    let mut vbr = [0u8; 512];
    f.read_exact(&mut vbr).unwrap();
    let heap = u32le(&vbr[88..92]);
    let root = u32le(&vbr[96..100]);
    let spc = 1u32 << vbr[109];
    let clusters = u32le(&vbr[92..96]);
    (off, heap, root, spc, clusters)
}

fn cluster_off(p1_off: u64, heap: u32, cluster: u32, spc: u32) -> u64 {
    p1_off + (heap as u64 + (cluster as u64 - 2) * spc as u64) * 512
}

fn entry_set_checksum(entries: &[u8]) -> u16 {
    let mut sum = 0u16;
    for (i, &b) in entries.iter().enumerate() {
        if i == 2 || i == 3 {
            continue;
        }
        sum = sum.rotate_right(1).wrapping_add(b as u16);
    }
    sum
}

fn name_hash(name: &str) -> u16 {
    let mut hash = 0u16;
    for ch in name.encode_utf16() {
        let up = if (b'a' as u16..=b'z' as u16).contains(&ch) {
            ch - 32
        } else {
            ch
        };
        hash = hash.rotate_right(1).wrapping_add(up & 0xFF);
        hash = hash.rotate_right(1).wrapping_add(up >> 8);
    }
    hash
}

fn exfat_write_root_file(img: &Path, name: &str, data: &[u8]) {
    let (p1_off, heap, root, spc, _) = p1_geom(img);
    let cluster_bytes = spc as usize * 512;
    assert!(data.len() <= cluster_bytes);
    let file_clus = root + 1;
    let mut f = OpenOptions::new().read(true).write(true).open(img).unwrap();

    // bitmap: mark file cluster in use (cluster 2 is bit 0)
    let bit = file_clus - 2;
    let bitmap_off = cluster_off(p1_off, heap, 2, spc) + (bit / 8) as u64;
    f.seek(SeekFrom::Start(bitmap_off)).unwrap();
    let mut b = [0u8; 1];
    f.read_exact(&mut b).unwrap();
    b[0] |= 1 << (bit % 8);
    f.seek(SeekFrom::Start(bitmap_off)).unwrap();
    f.write_all(&b).unwrap();

    // FAT[file_clus] = EOC. FAT starts at sector fat_ofs from P1.
    f.seek(SeekFrom::Start(p1_off)).unwrap();
    let mut vbr = [0u8; 512];
    f.read_exact(&mut vbr).unwrap();
    let fat_ofs = u32le(&vbr[80..84]);
    let fat_ent = p1_off + fat_ofs as u64 * 512 + file_clus as u64 * 4;
    f.seek(SeekFrom::Start(fat_ent)).unwrap();
    f.write_all(&0xFFFFFFFFu32.to_le_bytes()).unwrap();

    // file data
    let data_off = cluster_off(p1_off, heap, file_clus, spc);
    f.seek(SeekFrom::Start(data_off)).unwrap();
    f.write_all(data).unwrap();

    // directory entries after the three system entries
    let mut entries = vec![0u8; 96];
    entries[0] = 0x85;
    entries[1] = 2; // secondary count
    entries[4] = 0x20; // archive
    entries[32] = 0xC0;
    entries[33] = 0x03; // allocation possible + no fat chain? keep fat chain: 0x01
    entries[33] = 0x01;
    entries[35] = name.encode_utf16().count() as u8;
    let nh = name_hash(name);
    entries[36..38].copy_from_slice(&nh.to_le_bytes());
    entries[40..48].copy_from_slice(&(data.len() as u64).to_le_bytes());
    entries[52..56].copy_from_slice(&file_clus.to_le_bytes());
    entries[56..64].copy_from_slice(&(data.len() as u64).to_le_bytes());
    entries[64] = 0xC1;
    for (i, ch) in name.encode_utf16().enumerate() {
        entries[66 + i * 2..68 + i * 2].copy_from_slice(&ch.to_le_bytes());
    }
    let csum = entry_set_checksum(&entries);
    entries[2..4].copy_from_slice(&csum.to_le_bytes());

    let dir_off = cluster_off(p1_off, heap, root, spc) + 96;
    f.seek(SeekFrom::Start(dir_off)).unwrap();
    f.write_all(&entries).unwrap();
}

fn exfat_read_root_file(img: &Path, name: &str) -> Option<Vec<u8>> {
    let (p1_off, heap, root, spc, _) = p1_geom(img);
    let mut f = File::open(img).unwrap();
    let dir_off = cluster_off(p1_off, heap, root, spc);
    f.seek(SeekFrom::Start(dir_off)).unwrap();
    let mut dir = vec![0u8; spc as usize * 512];
    f.read_exact(&mut dir).unwrap();
    let mut i = 0;
    while i + 96 <= dir.len() {
        if dir[i] == 0 {
            break;
        }
        if dir[i] == 0x85 && dir[i + 32] == 0xC0 && dir[i + 64] == 0xC1 {
            let nlen = dir[i + 35] as usize;
            let mut u = Vec::new();
            for k in 0..nlen {
                u.push(u16le(&dir[i + 66 + k * 2..i + 68 + k * 2]));
            }
            let got = String::from_utf16_lossy(&u);
            if got.eq_ignore_ascii_case(name) {
                let size = u64::from_le_bytes(dir[i + 56..i + 64].try_into().unwrap()) as usize;
                let clus = u32le(&dir[i + 52..i + 56]);
                let mut data = vec![0u8; size];
                f.seek(SeekFrom::Start(cluster_off(p1_off, heap, clus, spc))).unwrap();
                f.read_exact(&mut data).unwrap();
                return Some(data);
            }
        }
        i += 32;
    }
    None
}

#[test]
fn fresh_install_4g_fsck_and_layout() {
    let img = scratch("fresh-4g.img", 4 * 1024 * 1024 * 1024);
    let req = InstallRequest {
        image: &img,
        payload_xz: &payload(),
        allow_virtual: false,
        mode: InstallMode::Fresh,
        expected_size: None,
    expected_model: None,
    expected_serial: None,
        gpt: false,
};
    let r = install(req, &mut ()).expect("install");
    assert!(!r.updated);
    assert_eq!(r.layout.p1_start, 2048);
    assert_eq!(r.layout.p2_count, 65536);
    assert_eq!(r.layout.p2_start % 8, 0);
    let info = inspect(&img).unwrap();
    assert!(info.valid);
    assert_eq!(info.label.as_deref(), Some("Norrsticka"));
    // P2 hidden sectors = P2 start
    let mut f = File::open(&img).unwrap();
    f.seek(SeekFrom::Start(info.p2_start as u64 * 512 + 0x1C)).unwrap();
    let mut hid = [0u8; 4];
    f.read_exact(&mut hid).unwrap();
    assert_eq!(u32::from_le_bytes(hid), info.p2_start);
    fsck_p1(&img);
}

#[test]
fn update_keeps_p1_file_mbr_uuid() {
    let img = scratch("update-4g.img", 4 * 1024 * 1024 * 1024);
    install(
        InstallRequest {
            image: &img,
            payload_xz: &payload(),
            allow_virtual: false,
            mode: InstallMode::Fresh,
            expected_size: None,
    expected_model: None,
    expected_serial: None,
        gpt: false,
},
        &mut (),
    )
    .unwrap();
    write_p1_marker(&img, "KEEP.TXT", b"keep-me");
    assert_eq!(
        read_p1_marker(&img, "KEEP.TXT").as_deref(),
        Some(&b"keep-me"[..])
    );
    fsck_p1(&img);
    let before = inspect(&img).unwrap();
    let p1_hash = {
        let (off, _) = p1_offset_and_len(&img);
        sha256_file_range(&img, off, 8 * 1024 * 1024)
    };
    let mut mbr_before = [0u8; 512];
    File::open(&img).unwrap().read_exact(&mut mbr_before).unwrap();

    let r = install(
        InstallRequest {
            image: &img,
            payload_xz: &payload(),
            allow_virtual: false,
            mode: InstallMode::Auto,
            expected_size: None,
    expected_model: None,
    expected_serial: None,
        gpt: false,
},
        &mut (),
    )
    .unwrap();
    assert!(r.updated);
    let after = inspect(&img).unwrap();
    assert_eq!(before.uuid, after.uuid);
    let mut mbr_after = [0u8; 512];
    File::open(&img).unwrap().read_exact(&mut mbr_after).unwrap();
    assert_eq!(mbr_before, mbr_after);
    let p1_hash_after = {
        let (off, _) = p1_offset_and_len(&img);
        sha256_file_range(&img, off, 8 * 1024 * 1024)
    };
    assert_eq!(p1_hash, p1_hash_after);
    let data = read_p1_marker(&img, "KEEP.TXT").expect("marker file missing after update");
    assert_eq!(data, b"keep-me");
    fsck_p1(&img);
}

fn p1_entry(path: &Path) -> (u8, u32, u32) {
    let mut mbr = [0u8; 512];
    File::open(path).unwrap().read_exact(&mut mbr).unwrap();
    let start = u32::from_le_bytes(mbr[454..458].try_into().unwrap());
    let count = u32::from_le_bytes(mbr[458..462].try_into().unwrap());
    (mbr[450], start, count)
}

fn p1_boot_region(path: &Path) -> Vec<u8> {
    let (off, _) = p1_offset_and_len(path);
    let mut f = File::open(path).unwrap();
    f.seek(SeekFrom::Start(off)).unwrap();
    let mut boot = vec![0u8; 24 * 512];
    f.read_exact(&mut boot).unwrap();
    boot
}

#[test]
fn update_keeps_p1_entry_and_exfat_boot_region() {
    let img = scratch("update-boot-4g.img", 4 * 1024 * 1024 * 1024);
    install(
        InstallRequest {
            image: &img,
            payload_xz: &payload(),
            allow_virtual: false,
            mode: InstallMode::Fresh,
            expected_size: None,
            expected_model: None,
            expected_serial: None,
            gpt: false,
        },
        &mut (),
    )
    .unwrap();
    let entry_before = p1_entry(&img);
    let boot_before = p1_boot_region(&img);
    assert_eq!(entry_before.0, 0x07);
    let r = install(
        InstallRequest {
            image: &img,
            payload_xz: &payload(),
            allow_virtual: false,
            mode: InstallMode::Auto,
            expected_size: None,
            expected_model: None,
            expected_serial: None,
            gpt: false,
        },
        &mut (),
    )
    .unwrap();
    assert!(r.updated);
    assert_eq!(p1_entry(&img), entry_before);
    assert_eq!(p1_boot_region(&img), boot_before);
}

#[test]
fn update_refuses_when_p1_boot_region_cannot_be_read() {
    let img = scratch("update-short-boot.img", 4 * 1024 * 1024 * 1024);
    install(
        InstallRequest {
            image: &img,
            payload_xz: &payload(),
            allow_virtual: false,
            mode: InstallMode::Fresh,
            expected_size: None,
            expected_model: None,
            expected_serial: None,
            gpt: false,
        },
        &mut (),
    )
    .unwrap();
    let (off, _) = p1_offset_and_len(&img);
    // Keep the main boot sector so a later layout check can still see exFAT,
    // but drop the backup boot and checksum sectors.
    OpenOptions::new()
        .write(true)
        .open(&img)
        .unwrap()
        .set_len(off + 12 * 512)
        .unwrap();
    let err = install(
        InstallRequest {
            image: &img,
            payload_xz: &payload(),
            allow_virtual: false,
            mode: InstallMode::UpdateOnly,
            expected_size: None,
            expected_model: None,
            expected_serial: None,
            gpt: false,
        },
        &mut (),
    )
    .unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("P1") || msg.contains("boot") || msg.contains("read") || msg.contains("refused"),
        "{msg}"
    );
}

#[test]
fn explicit_fresh_rewrites() {
    let img = scratch("fresh-again.img", 512 * 1024 * 1024);
    install(
        InstallRequest {
            image: &img,
            payload_xz: &payload(),
            allow_virtual: false,
            mode: InstallMode::Fresh,
            expected_size: None,
    expected_model: None,
    expected_serial: None,
        gpt: false,
},
        &mut (),
    )
    .unwrap();
    let u1 = inspect(&img).unwrap().uuid;
    install(
        InstallRequest {
            image: &img,
            payload_xz: &payload(),
            allow_virtual: false,
            mode: InstallMode::Fresh,
            expected_size: None,
    expected_model: None,
    expected_serial: None,
        gpt: false,
},
        &mut (),
    )
    .unwrap();
    let u2 = inspect(&img).unwrap().uuid;
    assert_ne!(u1, u2);
}

#[test]
fn refuse_bad_payload() {
    let img = scratch("bad-payload.img", 256 * 1024 * 1024);
    let bad = std::env::temp_dir().join("norrsticka-core-tests/bad.xz");
    fs::write(&bad, b"not-an-xz").unwrap();
    let err = install(
        InstallRequest {
            image: &img,
            payload_xz: &bad,
            allow_virtual: false,
            mode: InstallMode::Fresh,
            expected_size: None,
    expected_model: None,
    expected_serial: None,
        gpt: false,
},
        &mut (),
    )
    .unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("mismatch") || msg.contains("sha256"), "{msg}");
}

#[test]
fn reserved_space_layout_is_detected() {
    let img = scratch("reserved.img", 4 * 1024 * 1024 * 1024);
    install(
        InstallRequest {
            image: &img,
            payload_xz: &payload(),
            allow_virtual: false,
            mode: InstallMode::Fresh,
            expected_size: None,
    expected_model: None,
    expected_serial: None,
        gpt: false,
},
        &mut (),
    )
    .unwrap();
    // Simulate an older stick with reserved free space: shrink P1 and move P2 back by 8 MiB,
    // keeping P2 immediately after P1. Copy P2 to the new start and patch hidden sectors.
    let mut f = OpenOptions::new().read(true).write(true).open(&img).unwrap();
    let mut mbr = [0u8; 512];
    f.read_exact(&mut mbr).unwrap();
    let p1_count = u32::from_le_bytes(mbr[458..462].try_into().unwrap());
    let p2_start = u32::from_le_bytes(mbr[470..474].try_into().unwrap());
    let shrink = 16384u32; // 8 MiB
    let new_p1 = p1_count - shrink;
    let new_p2 = 2048 + new_p1;
    assert_eq!(new_p2 % 8, 0);
    let mut p2 = vec![0u8; 65536 * 512];
    f.seek(SeekFrom::Start(p2_start as u64 * 512)).unwrap();
    f.read_exact(&mut p2).unwrap();
    p2[0x1C..0x20].copy_from_slice(&new_p2.to_le_bytes());
    f.seek(SeekFrom::Start(new_p2 as u64 * 512)).unwrap();
    f.write_all(&p2).unwrap();
    mbr[458..462].copy_from_slice(&new_p1.to_le_bytes());
    mbr[470..474].copy_from_slice(&new_p2.to_le_bytes());
    f.seek(SeekFrom::Start(0)).unwrap();
    f.write_all(&mbr).unwrap();
    drop(f);

    let info = inspect(&img).unwrap();
    assert!(info.valid, "reserved-space stick should still be detected");
    assert!(info.reserved_bytes_after_p2 >= 8 * 1024 * 1024);
    let r = install(
        InstallRequest {
            image: &img,
            payload_xz: &payload(),
            allow_virtual: false,
            mode: InstallMode::Auto,
            expected_size: None,
    expected_model: None,
    expected_serial: None,
        gpt: false,
},
        &mut (),
    )
    .unwrap();
    assert!(r.updated);
    let after = inspect(&img).unwrap();
    assert_eq!(after.p2_start, new_p2);
    assert_eq!(after.uuid, info.uuid);
}

#[test]
fn gpt_install_hides_norrefi_and_keeps_p2() {
    let img = scratch("fresh-gpt-4g.img", 4 * 1024 * 1024 * 1024);
    let req = InstallRequest {
        image: &img,
        payload_xz: &payload(),
        allow_virtual: false,
        mode: InstallMode::Fresh,
        expected_size: None,
        expected_model: None,
        expected_serial: None,
        gpt: true,
    };
    install(req, &mut ()).expect("gpt install");
    let info = inspect(&img).unwrap();
    assert!(info.valid);
    assert!(info.gpt);
    let mut f = File::open(&img).unwrap();
    let mut mbr = [0u8; 512];
    f.read_exact(&mut mbr).unwrap();
    assert_eq!(mbr[450], 0xEE);
    assert!(mbr[384..400].iter().any(|&b| b != 0));
    f.seek(SeekFrom::Start(2 * 512 + 128 + 48)).unwrap();
    let mut attrs = [0u8; 8];
    f.read_exact(&mut attrs).unwrap();
    let bits = u64::from_le_bytes(attrs);
    assert_eq!(bits, (1u64 << 62) | (1u64 << 63));
    f.seek(SeekFrom::Start(2 * 512 + 48)).unwrap();
    f.read_exact(&mut attrs).unwrap();
    assert_eq!(u64::from_le_bytes(attrs), 0);
    let p2_before = sha256_file_range(&img, info.p2_start as u64 * 512, info.p2_count as u64 * 512);
    let req = InstallRequest {
        image: &img,
        payload_xz: &payload(),
        allow_virtual: false,
        mode: InstallMode::Auto,
        expected_size: None,
        expected_model: None,
        expected_serial: None,
        gpt: false,
    };
    let updated = install(req, &mut ()).expect("gpt update");
    assert!(updated.updated);
    let p2_after = sha256_file_range(&img, info.p2_start as u64 * 512, info.p2_count as u64 * 512);
    assert_eq!(p2_before, p2_after);
    let mut f = File::open(&img).unwrap();
    f.seek(SeekFrom::Start(2 * 512 + 128 + 48)).unwrap();
    f.read_exact(&mut attrs).unwrap();
    assert_eq!(u64::from_le_bytes(attrs), (1u64 << 62) | (1u64 << 63));
}

#[test]
fn refuse_device_path() {
    let err = inspect(Path::new("/dev/sda")).unwrap_err();
    assert!(err.to_string().contains("device") || err.to_string().contains("regular") || err.to_string().contains("No such"));
}

#[test]
fn install_target_refuses_internal_disk() {
    let err = norrsticka_core::install_target(
        InstallRequest {
            image: Path::new("/dev/vdc"),
            payload_xz: Path::new("/tmp/does-not-matter.xz"),
            allow_virtual: true,
            mode: InstallMode::Fresh,
            expected_size: None,
    expected_model: None,
    expected_serial: None,
        gpt: false,
},
        &mut (),
    )
    .unwrap_err();
    let text = err.to_string();
    assert!(
        text.contains("system") || text.contains("USB") || text.contains("refusing"),
        "{text}"
    );
}
