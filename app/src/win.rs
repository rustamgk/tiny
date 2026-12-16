//! Small helpers around Win32 strings and the registry.

use std::ptr::{null, null_mut};

use windows_sys::Win32::System::Registry::*;

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Text up to the first NUL.
pub fn narrow(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

pub fn reg_dword(root: HKEY, key: &str, value: &str) -> Option<u32> {
    let (mut data, mut size) = (0u32, 4u32);
    let status = unsafe {
        RegGetValueW(
            root,
            wide(key).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut data).cast(),
            &mut size,
        )
    };
    (status == 0).then_some(data)
}

pub fn reg_string(root: HKEY, key: &str, value: &str) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut size = size_of_val(&buffer) as u32;
    let status = unsafe {
        RegGetValueW(
            root,
            wide(key).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    };
    (status == 0).then(|| narrow(&buffer))
}

/// A registry string that Windows keeps translated in a DLL, such as a time zone name.
pub fn reg_translated(root: HKEY, key: &str, value: &str) -> Option<String> {
    let mut handle = null_mut();
    if unsafe { RegOpenKeyExW(root, wide(key).as_ptr(), 0, KEY_READ, &mut handle) } != 0 {
        return None;
    }
    let mut buffer = [0u16; 512];
    let status = unsafe {
        let size = size_of_val(&buffer) as u32;
        let status =
            RegLoadMUIStringW(handle, wide(value).as_ptr(), buffer.as_mut_ptr(), size, null_mut(), 0, null());
        RegCloseKey(handle);
        status
    };
    (status == 0).then(|| narrow(&buffer))
}
