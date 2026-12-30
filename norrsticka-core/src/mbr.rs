use crate::layout::Layout;

#[derive(Clone, Debug)]
pub struct Partition {
    pub active: u8,
    pub typ: u8,
    pub start: u32,
    pub count: u32,
}

#[derive(Clone, Debug)]
pub struct Mbr {
    pub bytes: [u8; 512],
}

impl Mbr {
    pub fn parse(bytes: [u8; 512]) -> Self {
        Self { bytes }
    }

    pub fn valid_sig(&self) -> bool {
        self.bytes[510] == 0x55 && self.bytes[511] == 0xAA
    }

    pub fn part(&self, i: usize) -> Partition {
        let o = 446 + i * 16;
        let e = &self.bytes[o..o + 16];
        Partition {
            active: e[0],
            typ: e[4],
            start: u32::from_le_bytes(e[8..12].try_into().unwrap()),
            count: u32::from_le_bytes(e[12..16].try_into().unwrap()),
        }
    }

    pub fn uuid(&self) -> [u8; 16] {
        self.bytes[384..400].try_into().unwrap()
    }

    pub fn signature(&self) -> [u8; 4] {
        self.bytes[440..444].try_into().unwrap()
    }
}

pub fn build_mbr(layout: &Layout, uuid: [u8; 16]) -> [u8; 512] {
    let mut mbr = [0u8; 512];
    mbr[384..400].copy_from_slice(&uuid);
    mbr[440..444].copy_from_slice(&uuid[12..16]);
    fill_entry(&mut mbr[446..462], 0x80, 0x07, layout.p1_start, layout.p1_count);
    fill_entry(&mut mbr[462..478], 0x00, 0xEF, layout.p2_start, layout.p2_count);
    mbr[510] = 0x55;
    mbr[511] = 0xAA;
    mbr
}

fn fill_entry(entry: &mut [u8], active: u8, typ: u8, start: u32, count: u32) {
    entry[0] = active;
    lba_to_chs(start, &mut entry[1..4]);
    entry[4] = typ;
    lba_to_chs(start + count - 1, &mut entry[5..8]);
    entry[8..12].copy_from_slice(&start.to_le_bytes());
    entry[12..16].copy_from_slice(&count.to_le_bytes());
}

fn lba_to_chs(mut lba: u32, out: &mut [u8]) {
    const H: u32 = 255;
    const S: u32 = 63;
    if lba / (H * S) > 1023 {
        lba = H * S * 1024 - 1;
    }
    let c = lba / (H * S);
    let h = (lba % (H * S)) / S;
    let s = lba % S + 1;
    out[0] = h as u8;
    out[1] = ((s & 0x3F) as u8) | (((c >> 2) & 0xC0) as u8);
    out[2] = (c & 0xFF) as u8;
}
