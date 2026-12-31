//! Sector-aligned raw-disk I/O.
//! Windows raw disks reject reads and writes whose offset or length is not a
//! multiple of the logical sector size. Callers still pass ordinary offsets.

use crate::error::{Error, Result};

pub(crate) trait SectorIo {
    fn sector_size(&self) -> u64;
    fn size(&self) -> u64;
    fn read_sectors(&mut self, offset: u64, buf: &mut [u8]) -> Result<()>;
    fn write_sectors(&mut self, offset: u64, buf: &[u8]) -> Result<()>;
}

struct AlignedBuf {
    storage: Vec<u8>,
    start: usize,
    len: usize,
}

impl AlignedBuf {
    fn new(len: usize, align: usize) -> Result<Self> {
        if align == 0 || len == 0 {
            return Err(Error::msg("aligned buffer needs a sector size and a length"));
        }
        let storage = vec![0u8; len.saturating_add(align)];
        let addr = storage.as_ptr() as usize;
        let start = (align - (addr % align)) % align;
        if start + len > storage.len() {
            return Err(Error::msg("aligned buffer is too small"));
        }
        Ok(Self {
            storage,
            start,
            len,
        })
    }

    fn as_slice(&self) -> &[u8] {
        &self.storage[self.start..self.start + self.len]
    }

    fn as_mut_slice(&mut self) -> &mut [u8] {
        &mut self.storage[self.start..self.start + self.len]
    }
}

fn span(io: &dyn SectorIo, offset: u64, len: usize) -> Result<(u64, u64, usize, u64)> {
    let sector = io.sector_size();
    if sector == 0 || !sector.is_power_of_two() {
        return Err(Error::msg("logical sector size is invalid"));
    }
    if len == 0 {
        return Ok((offset, offset, 0, sector));
    }
    let end = offset
        .checked_add(len as u64)
        .ok_or_else(|| Error::msg("disk I/O range overflow"))?;
    if end > io.size() {
        return Err(Error::msg("disk I/O past end of target"));
    }
    let start = offset / sector * sector;
    let aligned_end = end
        .checked_add(sector - 1)
        .ok_or_else(|| Error::msg("disk I/O range overflow"))?
        / sector
        * sector;
    if aligned_end > io.size() {
        return Err(Error::msg("aligned disk I/O past end of target"));
    }
    Ok((start, aligned_end, (offset - start) as usize, sector))
}

pub(crate) fn read_aligned(io: &mut dyn SectorIo, offset: u64, buf: &mut [u8]) -> Result<()> {
    if buf.is_empty() {
        return Ok(());
    }
    let (start, aligned_end, skip, sector) = span(io, offset, buf.len())?;
    let mut tmp = AlignedBuf::new((aligned_end - start) as usize, sector as usize)?;
    io.read_sectors(start, tmp.as_mut_slice())?;
    buf.copy_from_slice(&tmp.as_slice()[skip..skip + buf.len()]);
    Ok(())
}

pub(crate) fn write_aligned(io: &mut dyn SectorIo, offset: u64, buf: &[u8]) -> Result<()> {
    if buf.is_empty() {
        return Ok(());
    }
    let (start, aligned_end, skip, sector) = span(io, offset, buf.len())?;
    let aligned_len = (aligned_end - start) as usize;
    let mut tmp = AlignedBuf::new(aligned_len, sector as usize)?;
    let already_aligned = skip == 0 && buf.len() == aligned_len;
    if already_aligned {
        tmp.as_mut_slice().copy_from_slice(buf);
    } else {
        io.read_sectors(start, tmp.as_mut_slice())?;
        tmp.as_mut_slice()[skip..skip + buf.len()].copy_from_slice(buf);
    }
    io.write_sectors(start, tmp.as_slice())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::path::PathBuf;

    /// File-backed stand-in for a Windows raw disk: only sector-aligned I/O.
    struct FileDisk {
        file: File,
        sector: u64,
        size: u64,
    }

    impl FileDisk {
        fn create(name: &str, size: u64, sector: u64) -> (Self, PathBuf) {
            let dir = std::env::temp_dir().join("norrsticka-aligned-io");
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join(name);
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(true)
                .open(&path)
                .unwrap();
            file.set_len(size).unwrap();
            (
                Self {
                    file,
                    sector,
                    size,
                },
                path,
            )
        }

        fn reject_unaligned(&self, offset: u64, len: usize) -> Result<()> {
            if self.sector == 0 || offset % self.sector != 0 || (len as u64) % self.sector != 0 {
                return Err(Error::msg(format!(
                    "unaligned raw I/O offset={offset} length={len} sector={}",
                    self.sector
                )));
            }
            if (len as u64) > 0 && offset.saturating_add(len as u64) > self.size {
                return Err(Error::msg("raw I/O past end of disk"));
            }
            Ok(())
        }
    }

    impl SectorIo for FileDisk {
        fn sector_size(&self) -> u64 {
            self.sector
        }

        fn size(&self) -> u64 {
            self.size
        }

        fn read_sectors(&mut self, offset: u64, buf: &mut [u8]) -> Result<()> {
            self.reject_unaligned(offset, buf.len())?;
            if (buf.as_ptr() as usize) % (self.sector as usize) != 0 {
                return Err(Error::msg("raw read buffer is not sector-aligned"));
            }
            self.file.seek(SeekFrom::Start(offset))?;
            self.file.read_exact(buf)?;
            Ok(())
        }

        fn write_sectors(&mut self, offset: u64, buf: &[u8]) -> Result<()> {
            self.reject_unaligned(offset, buf.len())?;
            if (buf.as_ptr() as usize) % (self.sector as usize) != 0 {
                return Err(Error::msg("raw write buffer is not sector-aligned"));
            }
            self.file.seek(SeekFrom::Start(offset))?;
            self.file.write_all(buf)?;
            Ok(())
        }
    }

    fn fill_pattern(disk: &mut FileDisk) {
        let mut data = vec![0u8; disk.size as usize];
        for (i, b) in data.iter_mut().enumerate() {
            *b = (i % 251) as u8;
        }
        // Pattern fill is a multiple of the sector size, but the Vec may be unaligned.
        // Write through the aligned layer so the mock's buffer check stays honest.
        write_aligned(disk, 0, &data).unwrap();
    }

    #[test]
    fn unaligned_read_of_length_32_matches_file_bytes() {
        let sector = 512u64;
        let size = 2 * 1024 * 1024;
        let (mut disk, path) = FileDisk::create("read32.bin", size, sector);
        fill_pattern(&mut disk);

        // Same shape as the Windows update failure: aligned offset, length 32.
        let offset = 1_650_688u64;
        let mut got = [0u8; 32];
        read_aligned(&mut disk, offset, &mut got).expect("aligned layer should serve a 32-byte read");

        let mut file = File::open(&path).unwrap();
        file.seek(SeekFrom::Start(offset)).unwrap();
        let mut want = [0u8; 32];
        file.read_exact(&mut want).unwrap();
        assert_eq!(got, want);

        // Offset itself is also unaligned.
        let offset = 1_650_688u64 + 16;
        let mut got = [0u8; 32];
        read_aligned(&mut disk, offset, &mut got).expect("aligned layer should serve an unaligned offset");
        file.seek(SeekFrom::Start(offset)).unwrap();
        file.read_exact(&mut want).unwrap();
        assert_eq!(got, want);
    }

    #[test]
    fn unaligned_write_does_not_clobber_neighbors() {
        let sector = 512u64;
        let size = 4096u64;
        let (mut disk, path) = FileDisk::create("write32.bin", size, sector);
        fill_pattern(&mut disk);

        let offset = 512 + 8;
        let patch = [0xAAu8; 32];
        write_aligned(&mut disk, offset, &patch).expect("aligned layer should serve a 32-byte write");

        let mut file = File::open(&path).unwrap();
        let mut all = vec![0u8; size as usize];
        file.read_exact(&mut all).unwrap();
        for i in 0..size as usize {
            let expect = if i >= offset as usize && i < offset as usize + 32 {
                0xAA
            } else {
                (i % 251) as u8
            };
            assert_eq!(all[i], expect, "byte {i}");
        }
    }
}
