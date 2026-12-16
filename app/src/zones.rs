//! Time zones and names from Windows, so daylight saving rules stay current through Windows Update.

use std::ptr::null;

use timy_core::format::{Moment, Names};
use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::Globalization::*;
use windows_sys::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows_sys::Win32::System::SystemInformation::GetSystemTime;
use windows_sys::Win32::System::Time::*;

use crate::win;

const ZONES_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Time Zones";

/// A time zone to choose in Settings.
pub struct Choice {
    pub key: String,
    pub label: String,
}

/// The rules of one configured time zone.
pub enum Zone {
    ThisPc,
    Rules(Box<DYNAMIC_TIME_ZONE_INFORMATION>),
    Unknown,
}

fn installed() -> impl Iterator<Item = DYNAMIC_TIME_ZONE_INFORMATION> {
    (0..).map_while(|index| {
        let mut info = DYNAMIC_TIME_ZONE_INFORMATION::default();
        (unsafe { EnumDynamicTimeZoneInformation(index, &mut info) } == 0).then_some(info)
    })
}

/// Every time zone Windows knows, from west to east, after "this PC".
pub fn choices() -> Vec<Choice> {
    let mut zones: Vec<(i32, Choice)> = installed()
        .map(|info| {
            let key = win::narrow(&info.TimeZoneKeyName);
            let path = format!(r"{ZONES_KEY}\{key}");
            let label = win::reg_translated(HKEY_LOCAL_MACHINE, &path, "MUI_Display")
                .or_else(|| win::reg_string(HKEY_LOCAL_MACHINE, &path, "Display"))
                .unwrap_or_else(|| key.clone());
            (-info.Bias, Choice { key, label })
        })
        .collect();
    zones.sort_by(|a, b| (a.0, &a.1.label).cmp(&(b.0, &b.1.label)));

    let this_pc = Choice { key: String::new(), label: "Time zone of this PC".into() };
    std::iter::once(this_pc).chain(zones.into_iter().map(|(_, choice)| choice)).collect()
}

impl Zone {
    pub fn find(key: &str) -> Self {
        if key.is_empty() {
            return Self::ThisPc;
        }
        installed()
            .find(|info| win::narrow(&info.TimeZoneKeyName).eq_ignore_ascii_case(key))
            .map_or(Self::Unknown, |info| Self::Rules(Box::new(info)))
    }

    pub fn at(&self, utc: &SYSTEMTIME) -> Option<Moment> {
        let rules = match self {
            Self::ThisPc => null(),
            Self::Rules(info) => &raw const **info,
            Self::Unknown => return None,
        };
        let mut local = SYSTEMTIME::default();
        (unsafe { SystemTimeToTzSpecificLocalTimeEx(rules, utc, &mut local) } != 0).then_some(Moment {
            year: local.wYear,
            month: local.wMonth,
            day: local.wDay,
            weekday: local.wDayOfWeek,
            hour: local.wHour,
            minute: local.wMinute,
            second: local.wSecond,
        })
    }
}

pub fn utc_now() -> SYSTEMTIME {
    let mut now = SYSTEMTIME::default();
    unsafe { GetSystemTime(&mut now) };
    now
}

/// Day and month names in the regional format chosen in Windows.
pub fn names() -> Names {
    let text = |kind: u32| {
        let mut buffer = [0u16; 80];
        // A null locale name means the user's own.
        unsafe { GetLocaleInfoEx(null(), kind, buffer.as_mut_ptr(), buffer.len() as i32) };
        win::narrow(&buffer)
    };
    let or = |value: String, fallback: &str| if value.is_empty() { fallback.into() } else { value };
    // Windows starts its list of days at Monday, and its times at Sunday.
    let days = |first: u32| (0..7).map(|day| text(first + (day + 6) % 7)).collect();
    let months = |first: u32| (0..12).map(|month| text(first + month)).collect();
    Names {
        days: days(LOCALE_SDAYNAME1),
        days_short: days(LOCALE_SABBREVDAYNAME1),
        months: months(LOCALE_SMONTHNAME1 | LOCALE_RETURN_GENITIVE_NAMES),
        months_short: months(LOCALE_SABBREVMONTHNAME1 | LOCALE_RETURN_GENITIVE_NAMES),
        am: or(text(LOCALE_SAM), "AM"),
        pm: or(text(LOCALE_SPM), "PM"),
    }
}
