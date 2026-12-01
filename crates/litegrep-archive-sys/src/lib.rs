//! Read-only libarchive adapter. Entry readers borrow the active archive handle.
use std::{
    ffi::{c_char, c_int, c_void, CStr},
    io::{self, Read},
    path::Path,
    ptr::NonNull,
};

#[cfg(any(windows, target_os = "macos"))]
type Mode = u16;
#[cfg(not(any(windows, target_os = "macos")))]
type Mode = u32;

extern "C" {
    fn archive_read_new() -> *mut c_void;
    fn archive_read_support_format_rar(a: *mut c_void) -> c_int;
    fn archive_read_support_format_rar5(a: *mut c_void) -> c_int;
    #[cfg(unix)]
    fn archive_read_open_filename(a: *mut c_void, path: *const c_char, block: usize) -> c_int;
    #[cfg(windows)]
    fn archive_read_open_filename_w(a: *mut c_void, path: *const u16, block: usize) -> c_int;
    fn archive_read_next_header(a: *mut c_void, entry: *mut *mut c_void) -> c_int;
    fn archive_entry_pathname_utf8(entry: *mut c_void) -> *const c_char;
    fn archive_entry_pathname(entry: *mut c_void) -> *const c_char;
    fn archive_entry_filetype(entry: *mut c_void) -> Mode;
    fn archive_entry_is_encrypted(entry: *mut c_void) -> c_int;
    fn archive_read_data(a: *mut c_void, buffer: *mut c_void, len: usize) -> isize;
    fn archive_error_string(a: *mut c_void) -> *const c_char;
    fn archive_read_free(a: *mut c_void) -> c_int;
}
pub struct Rar(NonNull<c_void>);
impl Drop for Rar {
    fn drop(&mut self) {
        unsafe {
            archive_read_free(self.0.as_ptr());
        }
    }
}
impl Rar {
    fn error(&self) -> io::Error {
        let message = unsafe {
            archive_error_string(self.0.as_ptr())
                .as_ref()
                .map(|s| CStr::from_ptr(s).to_string_lossy().into_owned())
        };
        io::Error::other(message.unwrap_or_else(|| "RAR 解码失败".into()))
    }
    pub fn open(path: &Path) -> io::Result<Self> {
        let handle = Self(
            NonNull::new(unsafe { archive_read_new() })
                .ok_or_else(|| io::Error::other("libarchive allocation"))?,
        );
        let a = handle.0.as_ptr();
        unsafe {
            if archive_read_support_format_rar(a) < 0 || archive_read_support_format_rar5(a) < 0 {
                return Err(handle.error());
            }
            #[cfg(unix)]
            let result = {
                use std::os::unix::ffi::OsStrExt;
                let name = std::ffi::CString::new(path.as_os_str().as_bytes())?;
                archive_read_open_filename(a, name.as_ptr(), 65536)
            };
            #[cfg(windows)]
            let result = {
                use std::os::windows::ffi::OsStrExt;
                let name: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
                archive_read_open_filename_w(a, name.as_ptr(), 65536)
            };
            if result < 0 {
                return Err(handle.error());
            }
        }
        Ok(handle)
    }
    pub fn next_member(&mut self) -> io::Result<Option<(String, bool, Entry<'_>)>> {
        let mut e = std::ptr::null_mut();
        unsafe {
            let rc = archive_read_next_header(self.0.as_ptr(), &mut e);
            if rc == 1 {
                return Ok(None);
            }
            if rc < 0 || e.is_null() {
                return Err(self.error());
            }
            if archive_entry_is_encrypted(e) > 0 {
                return Err(io::Error::other("RAR 条目已加密"));
            }
            let mut name = archive_entry_pathname_utf8(e);
            if name.is_null() {
                name = archive_entry_pathname(e)
            }
            if name.is_null() {
                return Err(io::Error::other("RAR 条目缺少名称"));
            }
            Ok(Some((
                CStr::from_ptr(name).to_string_lossy().into_owned(),
                archive_entry_filetype(e) == 0o100000,
                Entry(self),
            )))
        }
    }
}
pub struct Entry<'a>(&'a mut Rar);
impl Read for Entry<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n =
            unsafe { archive_read_data(self.0 .0.as_ptr(), buf.as_mut_ptr().cast(), buf.len()) };
        if n < 0 {
            Err(self.0.error())
        } else {
            Ok(n as usize)
        }
    }
}
