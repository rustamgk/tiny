//! The settings file `%APPDATA%\Timy\timy.ini`, and starting with Windows.

use std::{env, fs, io, path::PathBuf};

use timy_core::config::Config;
use windows_sys::Win32::System::Registry::*;

use crate::win::{reg_string, wide};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "Timy";

fn file() -> io::Result<PathBuf> {
    let base = env::var_os("APPDATA").ok_or_else(|| io::Error::other("APPDATA is not set"))?;
    Ok(PathBuf::from(base).join("Timy").join("timy.ini"))
}

/// The saved settings, or `None` on the first start.
pub fn load() -> Option<Config> {
    let bytes = fs::read(file().ok()?).ok()?;
    Some(Config::parse(&String::from_utf8_lossy(&bytes)))
}

pub fn save(config: &Config) -> io::Result<()> {
    let path = file()?;
    fs::create_dir_all(path.parent().expect("the file is in a folder"))?;
    // Written next to the old file and then renamed, so a crash cannot leave half a file.
    let new = path.with_extension("new");
    fs::write(&new, config.serialize())?;
    fs::rename(&new, &path)
}

pub fn starts_with_windows() -> bool {
    reg_string(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE).is_some()
}

pub fn set_start_with_windows(on: bool) -> io::Result<()> {
    let (key, value) = (wide(RUN_KEY), wide(RUN_VALUE));
    let status = if on {
        let command = wide(&format!("\"{}\"", env::current_exe()?.display()));
        let size = size_of_val(&command[..]) as u32;
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                REG_SZ,
                command.as_ptr().cast(),
                size,
            )
        }
    } else if starts_with_windows() {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr()) }
    } else {
        0
    };
    if status == 0 { Ok(()) } else { Err(io::Error::from_raw_os_error(status as i32)) }
}
