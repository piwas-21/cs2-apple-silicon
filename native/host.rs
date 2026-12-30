//! Darwin arm64 interfaces from sys/sysctl.h, sys/statvfs.h and sys/event.h.
//! Keep process observation read-only. The launcher never signals a game PID.
use std::{
    ffi::{c_char, c_void, CStr, CString},
    io,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::ffi::OsStrExt,
    },
    path::Path,
    ptr,
    time::Duration,
};

#[repr(C)]
#[derive(Default)]
struct StatVfs {
    block_size: u64,
    fragment_size: u64,
    // Darwin fsblkcnt_t and fsfilcnt_t are unsigned int, even on arm64.
    blocks: u32,
    free: u32,
    available: u32,
    files: [u32; 3],
    fsid: u64,
    flags: u64,
    name_max: u64,
}

#[repr(C)]
#[derive(Default)]
struct Event {
    ident: u64,
    filter: i16,
    flags: u16,
    fflags: u32,
    data: i64,
    udata: u64,
    ext: [u64; 2],
}

#[repr(C)]
struct TimeSpec {
    seconds: i64,
    nanos: i64,
}

extern "C" {
    fn sysctlbyname(
        name: *const c_char,
        out: *mut c_void,
        size: *mut usize,
        input: *mut c_void,
        len: usize,
    ) -> i32;
    fn statvfs(path: *const c_char, output: *mut StatVfs) -> i32;
    fn kqueue() -> i32;
    fn kevent64(
        fd: i32,
        changes: *const Event,
        nchanges: i32,
        output: *mut Event,
        capacity: i32,
        flags: u32,
        timeout: *const TimeSpec,
    ) -> i32;
}

fn read<'a>(name: &CStr, buffer: &'a mut [u8]) -> Option<&'a [u8]> {
    let mut size = buffer.len();
    // The kernel receives the exact writable capacity. No new value is supplied.
    let result = unsafe {
        sysctlbyname(
            name.as_ptr(),
            buffer.as_mut_ptr().cast(),
            &mut size,
            ptr::null_mut(),
            0,
        )
    };
    if result != 0 {
        return None;
    }
    buffer.get(..size)
}

pub fn system_string(name: &CStr) -> Option<String> {
    let mut bytes = [0; 256];
    Some(
        CStr::from_bytes_until_nul(read(name, &mut bytes)?)
            .ok()?
            .to_str()
            .ok()?
            .to_owned(),
    )
}

pub fn memory() -> Option<u64> {
    let mut bytes = [0; 8];
    Some(u64::from_ne_bytes(
        read(c"hw.memsize", &mut bytes)?.try_into().ok()?,
    ))
}

pub fn free(home: &Path) -> Option<u64> {
    let path = CString::new(home.as_os_str().as_bytes()).ok()?;
    let mut volume = StatVfs::default();
    // Both arguments live through this call. Count space for an ordinary user.
    if unsafe { statvfs(path.as_ptr(), &mut volume) } != 0 || volume.fragment_size == 0 {
        return None;
    }
    volume.fragment_size.checked_mul(volume.available.into())
}

/// Wait in the kernel instead of launching ps and lsof every two seconds.
/// A timeout alone never proves identity. The caller must reverify both files.
pub fn stayed_open(pid: u32, duration: Duration) -> io::Result<bool> {
    const EVFILT_PROC: i16 = -5;
    const EV_ADD_ONESHOT: u16 = 0x11;
    const NOTE_EXIT: u32 = 0x80000000;
    const EV_ERROR: u16 = 0x4000;
    let fd = unsafe { kqueue() };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // kqueue returns a new descriptor owned by this invocation.
    let queue = unsafe { OwnedFd::from_raw_fd(fd) };
    let change = Event {
        ident: pid.into(),
        filter: EVFILT_PROC,
        flags: EV_ADD_ONESHOT,
        fflags: NOTE_EXIT,
        ..Default::default()
    };
    let mut event = Event::default();
    let timeout = TimeSpec {
        seconds: duration.as_secs() as i64,
        nanos: duration.subsec_nanos().into(),
    };
    // Exactly one input and output element. No process memory is accessed.
    match unsafe { kevent64(queue.as_raw_fd(), &change, 1, &mut event, 1, 0, &timeout) } {
        0 => Ok(true),
        1 if event.flags & EV_ERROR != 0 => Err(io::Error::from_raw_os_error(event.data as i32)),
        1 => Ok(false),
        _ => Err(io::Error::last_os_error()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arm64_layouts_and_host_information() {
        assert_eq!(std::mem::size_of::<StatVfs>(), 64);
        assert_eq!(std::mem::size_of::<Event>(), 48);
        assert!(memory().unwrap() > 0);
        assert!(system_string(c"kern.osproductversion")
            .unwrap()
            .contains('.'));
        assert!(system_string(c"cs2kit.unavailable").is_none());
        assert!(free(Path::new("/")).is_some());
        assert_eq!(free(Path::new("/path\0invalid")), None);
    }
    #[test]
    fn distinguishes_exit_from_timeout() {
        let mut child = std::process::Command::new("/bin/sleep")
            .arg("0.4")
            .spawn()
            .unwrap();
        let pid = child.id();
        assert!(stayed_open(pid, Duration::from_millis(5)).unwrap());
        assert!(!stayed_open(pid, Duration::from_secs(3)).unwrap());
        assert!(child.wait().unwrap().success());
    }
}
