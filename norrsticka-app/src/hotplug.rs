//! Device arrival and removal. The window debounces the refresh.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub fn start() -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));
    #[cfg(windows)]
    windows_watch(flag.clone());
    #[cfg(target_os = "linux")]
    linux_watch(flag.clone());
    flag
}

#[cfg(windows)]
fn windows_watch(flag: Arc<AtomicBool>) {
    use std::thread;
    thread::spawn(move || {
        if let Err(err) = windows_register(flag) {
            crate::logfile::write(&format!("hotplug windows: {err}"));
        }
    });
}

#[cfg(windows)]
fn windows_register(flag: Arc<AtomicBool>) -> Result<(), String> {
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Register_Notification, CM_NOTIFY_ACTION, CM_NOTIFY_EVENT_DATA, CM_NOTIFY_FILTER,
        CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE, CR_SUCCESS,
    };
    use windows_sys::core::GUID;

    // GUID_DEVINTERFACE_DISK
    const DISK_INTERFACE: GUID = GUID {
        data1: 0x53f56307,
        data2: 0xb6bf,
        data3: 0x11d0,
        data4: [0x94, 0xf2, 0x00, 0xa0, 0xc9, 0x1e, 0xfb, 0x8b],
    };

    unsafe extern "system" fn callback(
        _notify: windows_sys::Win32::Devices::DeviceAndDriverInstallation::HCMNOTIFICATION,
        context: *const core::ffi::c_void,
        _action: CM_NOTIFY_ACTION,
        _event: *const CM_NOTIFY_EVENT_DATA,
        _size: u32,
    ) -> u32 {
        if !context.is_null() {
            let flag = &*(context as *const AtomicBool);
            flag.store(true, Ordering::SeqCst);
        }
        0
    }

    let mut filter = unsafe { std::mem::zeroed::<CM_NOTIFY_FILTER>() };
    filter.cbSize = std::mem::size_of::<CM_NOTIFY_FILTER>() as u32;
    filter.FilterType = CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE;
    filter.u.DeviceInterface.ClassGuid = DISK_INTERFACE;
    let mut handle: windows_sys::Win32::Devices::DeviceAndDriverInstallation::HCMNOTIFICATION =
        std::ptr::null_mut();
    let leaked = Arc::into_raw(flag);
    let cr = unsafe {
        CM_Register_Notification(&filter, leaked as *const _, Some(callback), &mut handle)
    };
    if cr != CR_SUCCESS {
        unsafe {
            drop(Arc::from_raw(leaked));
        }
        return Err(format!("CM_Register_Notification {cr}"));
    }
    // Keep the registration for the life of the process.
    let _ = handle;
    Ok(())
}

#[cfg(target_os = "linux")]
fn linux_watch(flag: Arc<AtomicBool>) {
    use std::thread;
    thread::spawn(move || {
        if let Err(err) = linux_monitor(flag) {
            crate::logfile::write(&format!("hotplug linux: {err}"));
        }
    });
}

#[cfg(target_os = "linux")]
fn linux_monitor(flag: Arc<AtomicBool>) -> Result<(), String> {
    const AF_NETLINK: i32 = 16;
    const SOCK_RAW: i32 = 3;
    const NETLINK_KOBJECT_UEVENT: i32 = 15;
    #[repr(C)]
    struct SockAddrNl {
        nl_family: u16,
        nl_pad: u16,
        nl_pid: u32,
        nl_groups: u32,
    }
    let fd = unsafe { libc::socket(AF_NETLINK, SOCK_RAW, NETLINK_KOBJECT_UEVENT) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let addr = SockAddrNl {
        nl_family: AF_NETLINK as u16,
        nl_pad: 0,
        nl_pid: 0,
        nl_groups: 1,
    };
    let rc = unsafe {
        libc::bind(
            fd,
            &addr as *const _ as *const libc::sockaddr,
            std::mem::size_of::<SockAddrNl>() as u32,
        )
    };
    if rc != 0 {
        let err = std::io::Error::last_os_error().to_string();
        unsafe { libc::close(fd) };
        return Err(err);
    }
    let mut buf = [0u8; 8192];
    loop {
        let n = unsafe { libc::recv(fd, buf.as_mut_ptr() as *mut _, buf.len(), 0) };
        if n <= 0 {
            continue;
        }
        let text = String::from_utf8_lossy(&buf[..n as usize]);
        if text.contains("SUBSYSTEM=block") || text.contains("DEVTYPE=disk") || text.contains("DEVTYPE=partition")
        {
            flag.store(true, Ordering::SeqCst);
        }
    }
}
