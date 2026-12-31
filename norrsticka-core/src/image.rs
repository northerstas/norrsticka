use crate::error::{Error, Result};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

pub struct Image {
    file: File,
    pub size: u64,
    /// Set for a Windows raw PhysicalDrive handle. Reads and writes then go
    /// through the sector-aligned I/O layer.
    raw_sector: Option<u32>,
}

impl Image {
    pub fn open_rw(path: &Path) -> Result<Self> {
        refuse_device(path)?;
        Self::open_rw_target(path)
    }

    pub fn open_ro(path: &Path) -> Result<Self> {
        refuse_device(path)?;
        Self::open_ro_target(path)
    }

    /// Open a regular image file or a block device that the caller has already validated.
    pub fn open_rw_target(path: &Path) -> Result<Self> {
        let file = open_target(path, true)?;
        let size = target_size(&file, path)?;
        if size < 512 {
            return Err(Error::msg("image is too small"));
        }
        let raw_sector = raw_sector_size(&file, path)?;
        // A SetLength image on NTFS is sparse. The first write past the valid
        // data length would otherwise zero-fill every byte up to that offset.
        #[cfg(windows)]
        if raw_sector.is_none() {
            mark_sparse(&file);
        }
        Ok(Self {
            file,
            size,
            raw_sector,
        })
    }

    pub fn open_ro_target(path: &Path) -> Result<Self> {
        let file = open_target(path, false)?;
        let size = target_size(&file, path)?;
        let raw_sector = raw_sector_size(&file, path)?;
        Ok(Self {
            file,
            size,
            raw_sector,
        })
    }

    pub fn sectors(&self) -> u64 {
        self.size / crate::SECTOR
    }

    pub fn file(&self) -> &File {
        &self.file
    }

    pub fn raw_sector(&self) -> Option<u32> {
        self.raw_sector
    }

    pub fn seek_read(&mut self, offset: u64) -> Result<()> {
        use std::io::{Seek, SeekFrom};
        self.file.seek(SeekFrom::Start(offset))?;
        Ok(())
    }

    pub fn read_next(&mut self, buf: &mut [u8]) -> Result<()> {
        use std::io::Read;
        if self.raw_sector.is_some() {
            let offset = {
                use std::io::{Seek, SeekFrom};
                self.file.seek(SeekFrom::Current(0))?
            };
            return self.read_at(offset, buf);
        }
        self.file.read_exact(buf)?;
        Ok(())
    }

    pub fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<()> {
        if self.raw_sector.is_some() {
            return crate::aligned_io::read_aligned(&mut ImageSectors { img: self }, offset, buf);
        }
        self.read_direct(offset, buf)
    }

    pub fn write_at(&mut self, offset: u64, buf: &[u8]) -> Result<()> {
        if self.raw_sector.is_some() {
            return crate::aligned_io::write_aligned(&mut ImageSectors { img: self }, offset, buf);
        }
        self.write_direct(offset, buf)
    }

    fn read_direct(&mut self, offset: u64, buf: &mut [u8]) -> Result<()> {
        if let Err(e) = self.file.seek(SeekFrom::Start(offset)) {
            diag_io("seek", offset, 0, &e);
            return Err(e.into());
        }
        if let Err(e) = self.file.read_exact(buf) {
            diag_io("ReadFile", offset, buf.len(), &e);
            return Err(e.into());
        }
        Ok(())
    }

    fn write_direct(&mut self, offset: u64, buf: &[u8]) -> Result<()> {
        if let Err(e) = self.file.seek(SeekFrom::Start(offset)) {
            diag_io("seek", offset, 0, &e);
            return Err(e.into());
        }
        if let Err(e) = self.file.write_all(buf) {
            diag_io("WriteFile", offset, buf.len(), &e);
            return Err(e.into());
        }
        Ok(())
    }

    pub fn flush(&mut self) -> Result<()> {
        if let Err(e) = self.file.sync_all() {
            diag_io("sync_all", 0, 0, &e);
            return Err(e.into());
        }
        Ok(())
    }
}

struct ImageSectors<'a> {
    img: &'a mut Image,
}

impl crate::aligned_io::SectorIo for ImageSectors<'_> {
    fn sector_size(&self) -> u64 {
        self.img.raw_sector.unwrap_or(512) as u64
    }

    fn size(&self) -> u64 {
        self.img.size
    }

    fn read_sectors(&mut self, offset: u64, buf: &mut [u8]) -> Result<()> {
        self.img.read_direct(offset, buf)
    }

    fn write_sectors(&mut self, offset: u64, buf: &[u8]) -> Result<()> {
        self.img.write_direct(offset, buf)
    }
}

fn raw_sector_size(file: &File, path: &Path) -> Result<Option<u32>> {
    #[cfg(windows)]
    {
        let lower = path.to_string_lossy().to_ascii_lowercase();
        if lower.starts_with("\\\\.\\physicaldrive") {
            return Ok(Some(drive_sector_size(file)?));
        }
    }
    let _ = (file, path);
    Ok(None)
}

#[cfg(windows)]
fn mark_sparse(file: &File) {
    use std::os::windows::io::AsRawHandle;
    const FSCTL_SET_SPARSE: u32 = 0x0009_00C4;
    let mut returned = 0u32;
    let ok = unsafe {
        windows_sys::Win32::System::IO::DeviceIoControl(
            file.as_raw_handle() as _,
            FSCTL_SET_SPARSE,
            std::ptr::null(),
            0,
            std::ptr::null_mut(),
            0,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 && std::env::var_os("NORR_DIAG").is_some() {
        let e = std::io::Error::last_os_error();
        eprintln!(
            "diag FSCTL_SET_SPARSE failed: win32={} {e}",
            e.raw_os_error().unwrap_or(-1)
        );
    }
}

fn diag_io(call: &str, offset: u64, length: usize, err: &std::io::Error) {
    if std::env::var_os("NORR_DIAG").is_some() {
        eprintln!(
            "diag {call} offset={offset} length={length} failed: win32={} {err}",
            err.raw_os_error().unwrap_or(-1)
        );
    }
}

fn open_target(path: &Path, write: bool) -> Result<File> {
    let mut opts = OpenOptions::new();
    opts.read(true).write(write);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let lower = path.to_string_lossy().to_ascii_lowercase();
        if lower.starts_with("\\\\.\\physicaldrive") {
            opts.share_mode(0x1 | 0x2);
        }
    }
    match opts.open(path) {
        Ok(file) => Ok(file),
        Err(e) => {
            if std::env::var_os("NORR_DIAG").is_some() {
                eprintln!(
                    "diag open {} write={write} failed: win32={} {e}",
                    path.display(),
                    e.raw_os_error().unwrap_or(-1)
                );
            }
            Err(e.into())
        }
    }
}

fn target_size(file: &File, path: &Path) -> Result<u64> {
    // GetFileInformationByHandle is not valid on a raw PhysicalDrive handle.
    // Real USB disks use the same path form, so size comes from the length IOCTL.
    #[cfg(windows)]
    {
        let lower = path.to_string_lossy().to_ascii_lowercase();
        if lower.starts_with("\\\\.\\physicaldrive") {
            return block_size(file, path);
        }
    }
    let meta = file.metadata()?;
    if meta.is_file() {
        return Ok(meta.len());
    }
    if is_block_target(&meta, path) {
        return block_size(file, path);
    }
    Err(Error::msg("target is not a regular image file or a block device"))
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

#[cfg(unix)]
fn is_block_target(meta: &std::fs::Metadata, _path: &Path) -> bool {
    use std::os::unix::fs::FileTypeExt;
    meta.file_type().is_block_device()
}

#[cfg(windows)]
fn is_block_target(meta: &std::fs::Metadata, path: &Path) -> bool {
    if meta.is_file() {
        return false;
    }
    let lower = path.to_string_lossy().to_ascii_lowercase();
    lower.starts_with("\\\\.\\physicaldrive")
}

#[cfg(not(any(unix, windows)))]
fn is_block_target(_meta: &std::fs::Metadata, _path: &Path) -> bool {
    false
}

#[cfg(unix)]
fn block_size(file: &File, _path: &Path) -> Result<u64> {
    use std::os::unix::io::AsRawFd;
    let mut size: u64 = 0;
    // Linux BLKGETSIZE64 = _IOR(0x12, 114, size_t)
    const BLKGETSIZE64: libc::Ioctl = 0x8008_1272;
    let rc = unsafe { libc::ioctl(file.as_raw_fd(), BLKGETSIZE64, &mut size) };
    if rc != 0 {
        return Err(Error::from(std::io::Error::last_os_error()));
    }
    Ok(size)
}

#[cfg(windows)]
fn block_size(file: &File, path: &Path) -> Result<u64> {
    use std::os::windows::io::AsRawHandle;
    let _ = path;
    #[repr(C)]
    struct GetLengthInformation {
        length: i64,
    }
    const IOCTL_DISK_GET_LENGTH_INFO: u32 = 0x0007_405C;
    let mut info = GetLengthInformation { length: 0 };
    let mut returned = 0u32;
    let ok = unsafe {
        windows_sys::Win32::System::IO::DeviceIoControl(
            file.as_raw_handle() as _,
            IOCTL_DISK_GET_LENGTH_INFO,
            std::ptr::null(),
            0,
            &mut info as *mut _ as *mut _,
            std::mem::size_of::<GetLengthInformation>() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        let e = std::io::Error::last_os_error();
        if std::env::var_os("NORR_DIAG").is_some() {
            eprintln!(
                "diag IOCTL_DISK_GET_LENGTH_INFO failed: win32={} {e}",
                e.raw_os_error().unwrap_or(-1)
            );
        }
        return Err(Error::from(e));
    }
    if info.length < 0 {
        return Err(Error::msg("device length is invalid"));
    }
    Ok(info.length as u64)
}

#[cfg(windows)]
fn drive_sector_size(file: &File) -> Result<u32> {
    use std::os::windows::io::AsRawHandle;
    // DISK_GEOMETRY_EX starts with DISK_GEOMETRY. BytesPerSector is the DWORD
    // at offset 20. The IOCTL needs a buffer large enough for the geometry
    // plus the partition information that follows it.
    const IOCTL_DISK_GET_DRIVE_GEOMETRY_EX: u32 = 0x0007_00A0;
    let mut buf = [0u8; 256];
    let mut returned = 0u32;
    let ok = unsafe {
        windows_sys::Win32::System::IO::DeviceIoControl(
            file.as_raw_handle() as _,
            IOCTL_DISK_GET_DRIVE_GEOMETRY_EX,
            std::ptr::null(),
            0,
            buf.as_mut_ptr() as *mut _,
            buf.len() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        let e = std::io::Error::last_os_error();
        if std::env::var_os("NORR_DIAG").is_some() {
            eprintln!(
                "diag IOCTL_DISK_GET_DRIVE_GEOMETRY_EX failed: win32={} {e}",
                e.raw_os_error().unwrap_or(-1)
            );
        }
        return Err(Error::from(e));
    }
    if returned < 24 {
        return Err(Error::msg("drive geometry is too short"));
    }
    let sector = u32::from_le_bytes(buf[20..24].try_into().unwrap());
    if sector < 512 || !sector.is_power_of_two() {
        return Err(Error::msg(format!("logical sector size {sector} is invalid")));
    }
    if std::env::var_os("NORR_DIAG").is_some() {
        eprintln!("diag IOCTL_DISK_GET_DRIVE_GEOMETRY_EX sector={sector}");
    }
    Ok(sector)
}

#[cfg(not(any(unix, windows)))]
fn block_size(_file: &File, _path: &Path) -> Result<u64> {
    Err(Error::msg("block devices are not supported on this system"))
}
