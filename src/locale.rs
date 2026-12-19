//! The `Date/Time` column, formatted by the operating system rather than by a table in this
//! program. The original asked Windows for both halves (`sub_140004ad8`):
//! `GetDateFormatW(LOCALE_USER_DEFAULT, 1, ..)` at `0x140004f5d`/`0x140004f61`, one space
//! (`0x140035434`) appended at `0x140004f75`, then `GetTimeFormatW(LOCALE_USER_DEFAULT, 0, ..)`
//! at `0x140004f9e`. The flag comes from `lea edx,[r14-0x27]` with `r14d = 0x28`, so it is
//! **1 = `DATE_SHORTDATE`** (a note here once called it the long date: `DATE_LONGDATE` is 2),
//! and the time flag is 0 = the locale's long time. Neither milliseconds nor the zone tail
//! reach the column. On an en-US Windows machine that is `12/17/2026 9:15:12 AM`.
//!
//! Portable form: ask the running system the same question. Windows answers through the two
//! calls above; every other system answers through the C library's `%x` (local short date) and
//! `%X` (local long time), which is what Linux, macOS and the BSDs use for the same purpose.
//! If the system declines, the fixed shape this build used before is the fallback, so the
//! column is never blank because a locale is missing.

/// `(year, month, day, hour, minute, second)`, numbered the way `SYSTEMTIME` numbers them.
pub type Stamp = (u16, u16, u16, u16, u16, u16);

/// Run once before the first frame. Windows needs nothing; elsewhere this switches the C
/// library to the locale the desktop configured (`LANG`, `LC_TIME`), which `%x` and `%X` read.
pub fn init() {
    os::init();
}

/// The date half of the column.
pub fn date(stamp: Stamp) -> String {
    os::date(stamp).unwrap_or_else(|| {
        let (y, m, d, _, _, _) = stamp;
        format!("{m:02}-{d:02}-{y:04}")
    })
}

/// The time half of the column.
pub fn time(stamp: Stamp) -> String {
    os::time(stamp).unwrap_or_else(|| {
        let (_, _, _, h, mi, s) = stamp;
        format!("{h:02}:{mi:02}:{s:02}")
    })
}

/// Both halves, joined by the single space the original appends.
pub fn date_time(stamp: Stamp) -> String {
    format!("{} {}", date(stamp), time(stamp))
}

/// The Date/Time text the **clipboard** gets, which is not the local one: the copy formatter
/// asks `GetDateFormatW(0x400, 1, …)` at `0x140003ccf` and `GetTimeFormatW(0x400, 0, …)` at
/// `0x140003d2c` (`sub_140003b98`), and `0x400` is `LOCALE_NEUTRAL` - the invariant locale -
/// while the list asks `LOCALE_USER_DEFAULT`. Measured against Windows on 2026-12-18, the
/// neutral answers for 17 July 2026 13:45:22 are `7/17/2026` and `1:45:22 PM`: no leading
/// zeros on month, day or hour, two digits on minute and second, upper-case `AM`/`PM`, with
/// the halves joined by the space at `0x1400351b4` (appended at `0x140003ce6`). Written out
/// here instead of asked of a library, so every platform hands over what Windows does.
pub fn date_time_neutral(stamp: Stamp) -> String {
    let (year, month, day, hour, minute, second) = stamp;
    let (hour12, half) = match hour {
        0 => (12, "AM"),
        12 => (12, "PM"),
        13.. => (hour - 12, "PM"),
        _ => (hour, "AM"),
    };
    format!("{month}/{day}/{year} {hour12}:{minute:02}:{second:02} {half}")
}

/// The month names a legacy log's month token is matched against, mapped to `1..=12`.
///
/// The original builds this table once, when a log window is created, in `sub_140008c0c`:
/// it walks the nine locale ids stored at `0x1400359e0` - `0x800` (the machine's own),
/// `0x804` and `0x404` (Chinese), `0x409` (English), `0x40c` (French), `0x407` (German),
/// `0x11` (Japanese), `0x19` (Russian), `0x40a` (Spanish) - and asks each one, with
/// `GetLocaleInfoW` (import `0x140039e70`), for `lctype = 0x44 + index` with the index under
/// `0xd`: `0x44` is `LOCALE_SABBREVMONTHNAME1`, so the twelve real names go in and a thirteenth
/// ask comes back empty. `0x44` is the **abbreviated** names: the long ones sit at `0x38`
/// (`LOCALE_SMONTHNAME1`) and the original never asks for them, so `December` is not a month
/// and such a line keeps an empty Date/Time cell, here as there. Reading nine locales rather
/// than one is what lets a log written in English show its times on a German or Chinese
/// machine, and an id the system cannot answer simply moves the walk to the next one.
///
/// A log's token is looked up by the FNV-1a hash of its bytes (`sub_1400022bc` at
/// `0x140002772`) taken **without** lowering the case, unlike the keyword tests, so the
/// match here is case-sensitive too. The month names that do sit in the shipped file, at
/// `0x14002f73c` and `0x14002f8e8` next to the weekdays, `AM`/`PM` and `MM/dd/yy`, are the C
/// runtime's own default-locale data, which nothing in the parser reads.
pub fn month_number(name: &str) -> Option<u16> {
    with_months(|months| {
        months
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, month)| *month)
    })
}

/// That table itself, spelled the way the running system spells it. The tests and
/// `--mechanics-check` ask for it: a log's month token has to match one of these entries
/// exactly to be understood. The machine's own locale comes first, so where two of the nine
/// spell a month alike the local spelling wins.
pub fn month_names() -> Vec<(String, u16)> {
    with_months(|months| months.to_vec())
}

/// Built once per run: reading twelve locale strings is start-up work, and legacy logs are
/// re-read every update interval while a task sequence writes them.
fn with_months<R>(use_months: impl FnOnce(&[(String, u16)]) -> R) -> R {
    static NAMES: std::sync::OnceLock<Vec<(String, u16)>> = std::sync::OnceLock::new();
    use_months(NAMES.get_or_init(os::month_names))
}

/// The desktop's own dark or light preference, for the systems that never report one to the
/// window layer. Read once, `None` when nothing can be asked, which leaves the classic light
/// palette the way it was before.
pub fn desktop_prefers_dark() -> Option<bool> {
    os::desktop_prefers_dark()
}

#[cfg(windows)]
mod os {
    use super::Stamp;
    use windows::Win32::Foundation::SYSTEMTIME;
    use windows::Win32::Globalization::{
        DATE_SHORTDATE, GetDateFormatW, GetLocaleInfoW, GetTimeFormatW, LOCALE_SABBREVMONTHNAME1,
        LOCALE_USER_DEFAULT,
    };
    use windows::core::PCWSTR;

    pub fn init() {}

    /// The nine locale ids the original walks (`0x1400359e0`), in its order: `0x800` is
    /// `LOCALE_SYSTEM_DEFAULT`, then Chinese (PRC and Taiwan), English, French, German,
    /// Japanese (`0x11` answers as `0x411` does), Russian (`0x19`, as `0x419`) and Spanish.
    const LCIDS: [u32; 9] = [0x800, 0x804, 0x404, 0x409, 0x40c, 0x407, 0x11, 0x19, 0x40a];

    /// One locale string: `lctype` `0x44` (`LOCALE_SABBREVMONTHNAME1`) plus the month offset.
    fn one(lcid: u32, lctype: u32) -> Option<String> {
        let mut buffer = [0u16; 64];
        let len = unsafe { GetLocaleInfoW(lcid, lctype, Some(&mut buffer)) };
        // The length includes the terminating NUL, which is the whole answer when a locale
        // has no name for that month - which is also how the original ends its walk.
        if len < 2 {
            return None;
        }
        Some(String::from_utf16_lossy(&buffer[..len as usize - 1]))
    }

    /// The twelve abbreviated month names of each of the nine locales, the local one first,
    /// with a spelling kept only once so the local one wins. The long names are at `0x38`
    /// (`LOCALE_SMONTHNAME1`, `January`) and the original never asks for them.
    pub fn month_names() -> Vec<(String, u16)> {
        let mut names = Vec::with_capacity(108);
        for lcid in LCIDS {
            for month in 0..12u32 {
                let Some(name) = one(lcid, LOCALE_SABBREVMONTHNAME1 + month) else {
                    break;
                };
                if !names.iter().any(|(known, _)| known == &name) {
                    names.push((name, (month + 1) as u16));
                }
            }
        }
        names
    }

    /// Nothing to ask for: on Windows the window layer already watches `WM_SETTINGCHANGE` and
    /// hands the theme over the moment it changes, so this must not override it.
    pub fn desktop_prefers_dark() -> Option<bool> {
        None
    }

    fn system_time(stamp: Stamp) -> SYSTEMTIME {
        let (y, m, d, h, mi, s) = stamp;
        SYSTEMTIME {
            wYear: y,
            wMonth: m,
            wDay: d,
            wHour: h,
            wMinute: mi,
            wSecond: s,
            ..Default::default()
        }
    }

    /// Both formatters return the length written, or 0 when the date is outside their range.
    fn taken(len: i32, buffer: &[u16]) -> Option<String> {
        (len > 0).then(|| String::from_utf16_lossy(&buffer[..len as usize]))
    }

    pub fn date(stamp: Stamp) -> Option<String> {
        let when = system_time(stamp);
        let mut buffer = [0u16; 64];
        let len = unsafe {
            GetDateFormatW(
                LOCALE_USER_DEFAULT,
                DATE_SHORTDATE.0,
                Some(&when as *const SYSTEMTIME),
                PCWSTR::null(),
                Some(&mut buffer),
            )
        };
        taken(len, &buffer)
    }

    pub fn time(stamp: Stamp) -> Option<String> {
        let when = system_time(stamp);
        let mut buffer = [0u16; 64];
        let len = unsafe {
            GetTimeFormatW(
                LOCALE_USER_DEFAULT,
                0,
                Some(&when as *const SYSTEMTIME),
                PCWSTR::null(),
                Some(&mut buffer),
            )
        };
        taken(len, &buffer)
    }
}

#[cfg(unix)]
mod os {
    use super::Stamp;
    use std::ffi::CStr;

    /// Rust never calls `setlocale`, so a unix process starts in the "C" locale and `%x` would
    /// answer in English for everyone. `""` means: take it from the environment, as the
    /// desktop set it up.
    pub fn init() {
        // `c""`, not `b"".as_ptr()`: a zero-length byte array has no storage, so Rust is free to give
        // its address as an aligned dangling pointer, and glibc `strcmp`s whatever it is handed. The
        // first run on Linux segfaulted in `setlocale` before a window existed - `locale=0x1` in the
        // core dump - and no test had ever called `init`, only `date` and `month_names`, which ask for
        // a locale they build themselves.
        unsafe { libc::setlocale(libc::LC_TIME, c"".as_ptr()) };
        // Build the month table here, while the process is still single-threaded: reading it
        // switches `LC_TIME` (see `month_names`), which the whole process shares.
        super::month_names();
    }

    fn expanded(template: &CStr, stamp: Stamp) -> Option<String> {
        let (y, m, d, h, mi, s) = stamp;
        // `libc::tm` carries different trailing fields on every flavour, so start from zero
        // and set only the six that `%x` and `%X` read.
        let mut parts: libc::tm = unsafe { std::mem::zeroed() };
        parts.tm_year = y as i32 - 1900;
        parts.tm_mon = m as i32 - 1;
        parts.tm_mday = d as i32;
        parts.tm_hour = h as i32;
        parts.tm_min = mi as i32;
        parts.tm_sec = s as i32;
        parts.tm_isdst = -1;
        let mut buffer = [0u8; 128];
        let len = unsafe {
            libc::strftime(
                buffer.as_mut_ptr() as *mut libc::c_char,
                buffer.len(),
                template.as_ptr(),
                &parts,
            )
        };
        // 0 means it did not fit or the fields were refused; neither pattern is ever empty.
        (len > 0).then(|| String::from_utf8_lossy(&buffer[..len]).into_owned())
    }

    pub fn date(stamp: Stamp) -> Option<String> {
        expanded(c"%x", stamp)
    }

    pub fn time(stamp: Stamp) -> Option<String> {
        expanded(c"%X", stamp)
    }

    /// The nine locales the original folds into its month table (`sub_140008c0c`, the ids at
    /// `0x1400359e0`), spelled the way a C library names them: the desktop's own first, then
    /// Chinese (PRC and Taiwan), English, French, German, Japanese, Russian and Spanish. The
    /// "C" locale is added because every system has it and it answers in English, which is the
    /// English the original always had from `0x409`.
    const LOCALES: [&CStr; 10] = [
        c"",
        c"zh_CN.UTF-8",
        c"zh_TW.UTF-8",
        c"en_US.UTF-8",
        c"fr_FR.UTF-8",
        c"de_DE.UTF-8",
        c"ja_JP.UTF-8",
        c"ru_RU.UTF-8",
        c"es_ES.UTF-8",
        c"C",
    ];

    /// The twelve **abbreviated** month names of each locale that is installed, a spelling
    /// kept only once so the earlier - more local - spelling wins. `LC_TIME` is switched for
    /// the walk and handed back afterwards, which is why `init` builds this before the window
    /// exists: `setlocale` belongs to the whole process.
    pub fn month_names() -> Vec<(String, u16)> {
        let mut names = Vec::with_capacity(120);
        unsafe {
            let desktop = current_locale();
            for locale in LOCALES {
                // A locale this machine has not installed answers NULL, and is skipped as the
                // original skipped an id Windows had no names for.
                if libc::setlocale(libc::LC_TIME, locale.as_ptr()).is_null() {
                    continue;
                }
                for month in 1..=12u16 {
                    // `%b` and not `%B`: the original asks `0x44`, the short names, and never
                    // the long ones at `0x38`.
                    if let Some(name) = expanded(c"%b", (2000, month, 1, 12, 0, 0)) {
                        if !names.iter().any(|(known, _)| known == &name) {
                            names.push((name, month));
                        }
                    }
                }
            }
            if let Some(saved) = &desktop {
                libc::setlocale(libc::LC_TIME, saved.as_ptr());
            }
        }
        names
    }

    /// The locale in force, copied out: the pointer `setlocale` answers with does not
    /// outlive the next call to it.
    fn current_locale() -> Option<std::ffi::CString> {
        let ptr = unsafe { libc::setlocale(libc::LC_TIME, std::ptr::null()) };
        (!ptr.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(ptr) }.to_owned())
    }

    /// macOS is watched by the window layer too (`effectiveAppearance`), so only the other
    /// systems need asking, and then once: GNOME and KDE answer `gsettings` on the session
    /// bus. A desktop without it keeps the classic light palette, as before. Live switching on
    /// these systems needs a settings listener, which nothing here has - see MECHANICS.md 10.
    pub fn desktop_prefers_dark() -> Option<bool> {
        if cfg!(target_os = "macos") {
            return None;
        }
        static ANSWER: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
        *ANSWER.get_or_init(|| {
            let out = std::process::Command::new("gsettings")
                .args(["get", "org.gnome.desktop.interface", "color-scheme"])
                .output()
                .ok()?;
            if !out.status.success() {
                return None;
            }
            Some(prefers_dark(&String::from_utf8_lossy(&out.stdout)))
        })
    }

    /// `gsettings` answers with the value in single quotes: `'prefer-dark'` or `'default'`.
    fn prefers_dark(answer: &str) -> bool {
        answer.to_lowercase().contains("prefer-dark")
    }

    #[cfg(test)]
    #[test]
    fn only_prefer_dark_is_dark() {
        assert!(prefers_dark("'prefer-dark'\n"));
        assert!(!prefers_dark("'default'\n"));
        assert!(!prefers_dark("high-contrast\n"));
    }
}

#[cfg(not(any(windows, unix)))]
mod os {
    use super::Stamp;

    pub fn init() {}

    pub fn date(_: Stamp) -> Option<String> {
        None
    }

    pub fn time(_: Stamp) -> Option<String> {
        None
    }

    pub fn month_names() -> Vec<(String, u16)> {
        Vec::new()
    }

    pub fn desktop_prefers_dark() -> Option<bool> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stamp_always_gets_both_halves() {
        // What the column promises is a shape, not a format: the machine's short date, one space,
        // the machine's long time. Asserting the year's width would assert this machine's locale
        // data, and in the C locale `%x` is a two-digit year, which is still correct.
        let when = (2026, 12, 17, 13, 45, 22);
        let (shown, d, t) = (date_time(when), date(when), time(when));
        assert_eq!(shown, format!("{d} {t}"), "{shown}");
        assert!(!d.is_empty() && !t.is_empty(), "{shown}");
        assert!(shown.contains("22"), "{shown}");
        assert!(!shown.contains(".22"), "{shown}");
    }

    #[cfg(unix)]
    #[test]
    fn switching_to_the_desktop_locale_survives_being_called() {
        // The thing `main` does first, on every unix platform, and until now the one call in this
        // module no test made: `init` passed a zero-length byte literal's address to `setlocale`,
        // which is a dangling pointer, and the first attempt to start this program on Linux died in
        // glibc's `strcmp` before a window existed. A segfault is not an assertion failure - it takes
        // the whole test binary with it - which is exactly what makes it worth having here: on a
        // pointer this bad, red CI is the only report anyone gets.
        init();
        let when = (2026, 12, 17, 13, 45, 22);
        assert!(!date(when).is_empty());
        assert!(!time(when).is_empty());
    }

    #[test]
    fn month_names_answer_for_the_running_locale() {
        let months = month_names();
        if months.is_empty() {
            // A stripped system image with no locale data: the month-name shape then simply
            // never matches, which is the documented fallback.
            return;
        }
        for month in 1..=12u16 {
            let names: Vec<&str> = months
                .iter()
                .filter(|(_, n)| *n == month)
                .map(|(name, _)| name.as_str())
                .collect();
            assert!(!names.is_empty(), "no name for month {month}");
            for name in names {
                assert_eq!(month_number(name), Some(month));
            }
        }
        assert_eq!(month_number("Not A Month"), None);
    }
}
