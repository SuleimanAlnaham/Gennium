//! Local time, and dates in the interface language. Which languages the system can write a date in depends on what is
//! installed, so the names come from `dates.txt`.
use crate::base::{Text, FILETIME, PCWSTR, SYSTEMTIME};
use gtk4::glib;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ENUM_DATE_FORMATS_FLAGS(pub u32);
pub const DATE_LONGDATE: ENUM_DATE_FORMATS_FLAGS = ENUM_DATE_FORMATS_FLAGS(2);

const EPOCH: u64 = 11_644_473_600;

fn parts(d: &glib::DateTime) -> SYSTEMTIME {
    SYSTEMTIME {
        wYear: d.year() as u16,
        wMonth: d.month() as u16,
        wDayOfWeek: (d.day_of_week() % 7) as u16,
        wDay: d.day_of_month() as u16,
        wHour: d.hour() as u16,
        wMinute: d.minute() as u16,
        wSecond: d.second() as u16,
        wMilliseconds: 0,
    }
}

pub unsafe fn GetLocalTime() -> SYSTEMTIME {
    glib::DateTime::now_local().map(|d| parts(&d)).unwrap_or_default()
}

/// The two steps of Windows (to universal time, then to local time) are one here: the first already gives the time
/// of this place, and the second passes it on.
pub unsafe fn FileTimeToSystemTime(f: &FILETIME, out: &mut SYSTEMTIME) -> crate::base::Result<()> {
    let secs = ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) / 10_000_000;
    *out = glib::DateTime::from_unix_local(secs.saturating_sub(EPOCH) as i64).map(|d| parts(&d)).unwrap_or_default();
    Ok(())
}

pub unsafe fn SystemTimeToTzSpecificLocalTime(_zone: Option<*const std::ffi::c_void>, t: &SYSTEMTIME, out: &mut SYSTEMTIME) -> crate::base::Result<()> {
    *out = *t;
    Ok(())
}

/// A date in a pattern of the Unicode standard, of which only these letters occur.
fn write(locale: &str, t: &SYSTEMTIME, long: bool) -> Option<String> {
    let all = || include_str!("dates.txt").lines().filter(|l| !l.starts_with('#')).map(|l| l.split('|').collect::<Vec<_>>());
    let row = all().find(|r| r[0] == locale).or_else(|| all().next())?;
    // A Sunday comes first; the day of the week follows from the date when it is not given.
    let day = glib::DateTime::from_local(t.wYear.into(), t.wMonth.into(), t.wDay.into(), 12, 0, 0.0).ok()?.day_of_week() as usize % 7;
    let name = |list: usize, n: usize| row[list].split(',').nth(n).unwrap_or("");
    let mut out = String::new();
    let mut p = row[if long { 1 } else { 2 }].chars().peekable();
    while let Some(c) = p.next() {
        if c == '\'' {
            out.extend(p.by_ref().take_while(|c| *c != '\''));
            continue;
        }
        let mut n = 1;
        while c.is_ascii_alphabetic() && p.next_if_eq(&c).is_some() {
            n += 1;
        }
        match (c, n) {
            ('E', _) => out += name(3, day),
            ('M', 4) => out += name(4, t.wMonth as usize - 1),
            ('M', 3) => out += name(5, t.wMonth as usize - 1),
            ('M', _) => out += &t.wMonth.to_string(),
            ('d', 2) => out += &format!("{:02}", t.wDay),
            ('d', _) => out += &t.wDay.to_string(),
            ('y', _) => out += &t.wYear.to_string(),
            (c, _) => out.push(c),
        }
    }
    Some(out)
}

/// Returns the length with the closing zero, like Windows.
pub unsafe fn GetDateFormatEx(
    locale: impl Text, _flags: ENUM_DATE_FORMATS_FLAGS, t: Option<&SYSTEMTIME>, pattern: impl MaybeText, out: Option<&mut [u16]>, _calendar: Option<PCWSTR>,
) -> i32 {
    let (Some(t), Some(out)) = (t, out) else { return 0 };
    let Some(s) = write(&locale.text(), t, pattern.maybe().is_none()) else { return 0 };
    let s: Vec<u16> = s.encode_utf16().chain([0]).take(out.len()).collect();
    out[..s.len()].copy_from_slice(&s);
    s.len() as i32
}

/// A text, or `None` where Windows takes a null pointer.
pub trait MaybeText {
    fn maybe(&self) -> Option<String>;
}
impl MaybeText for PCWSTR {
    fn maybe(&self) -> Option<String> {
        (!self.0.is_null()).then(|| self.text())
    }
}
impl MaybeText for Option<PCWSTR> {
    fn maybe(&self) -> Option<String> {
        self.map(|p| p.text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        let t = SYSTEMTIME { wYear: 2026, wMonth: 12, wDay: 28, ..Default::default() };
        for (l, long, short) in [
            ("en-US", "Monday, December 28, 2026", "Dec 28"), ("id-ID", "Senin, 28 Desember 2026", "28 Des"), ("es-ES", "lunes, 28 de diciembre de 2026", "28 dic"),
            ("zh-CN", "2026年12月28日 星期一", "12月28日"), ("th-TH", "วันจันทร์ที่ 28 ธันวาคม ค.ศ. 2026", "28 ธ.ค."), ("xx", "Monday, December 28, 2026", "Dec 28"),
        ] {
            assert_eq!((write(l, &t, true).unwrap().as_str(), write(l, &t, false).unwrap().as_str()), (long, short));
        }
        for l in include_str!("dates.txt").lines().skip(1) {
            let r: Vec<_> = l.split('|').collect();
            assert!(r.len() == 6 && r[3].split(',').count() == 7 && r[4].split(',').count() == 12 && r[5].split(',').count() == 12, "{l}");
        }
    }
}
