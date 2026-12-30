use crate::error::{Error, Result};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

pub struct Image {
    file: File,
    pub size: u64,
}

impl Image {
    pub fn open_rw(path: &Path) -> Result<Self> {
        refuse_device(path)?;
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        let size = file.metadata()?.len();
        if size < 512 {
            return Err(Error::msg("image is too small"));
        }
        Ok(Self { file, size })
    }

    pub fn open_ro(path: &Path) -> Result<Self> {
        refuse_device(path)?;
        let file = File::open(path)?;
        let size = file.metadata()?.len();
        Ok(Self { file, size })
    }

    pub fn sectors(&self) -> u64 {
        self.size / crate::SECTOR
    }

    pub fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<()> {
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.read_exact(buf)?;
        Ok(())
    }

    pub fn write_at(&mut self, offset: u64, buf: &[u8]) -> Result<()> {
        self.file.seek(SeekFrom::Start(offset))?;
        self.file.write_all(buf)?;
        Ok(())
    }

    pub fn flush(&mut self) -> Result<()> {
        self.file.flush()?;
        self.file.sync_all()?;
        Ok(())
    }
}

fn refuse_device(path: &Path) -> Result<()> {
    let s = path.to_string_lossy();
    let lower = s.to_ascii_lowercase();
    if lower.starts_with("/dev/")
        || lower.starts_with("\\\\.\\physicaldrive")
        || lower.starts_with("\\\\.\\")
    {
        return Err(Error::msg("refusing to write a device path; image files only"));
    }
    if path.exists() {
        let meta = std::fs::metadata(path)?;
        if !meta.is_file() {
            return Err(Error::msg("target is not a regular image file"));
        }
    }
    Ok(())
}
