//! Local time and dates in the interface language.
use crate::base::{Text, FILETIME, PCWSTR, SYSTEMTIME};
use objc2_foundation::{NSCalendar, NSCalendarUnit, NSDate, NSDateFormatter, NSDateFormatterStyle, NSDateComponents, NSLocale, NSString};

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ENUM_DATE_FORMATS_FLAGS(pub u32);
pub const DATE_LONGDATE: ENUM_DATE_FORMATS_FLAGS = ENUM_DATE_FORMATS_FLAGS(2);

const EPOCH: u64 = 11_644_473_600;

fn parts(d: &NSDate) -> SYSTEMTIME {
    let want = NSCalendarUnit::Year | NSCalendarUnit::Month | NSCalendarUnit::Day | NSCalendarUnit::Weekday | NSCalendarUnit::Hour | NSCalendarUnit::Minute | NSCalendarUnit::Second;
    let c = NSCalendar::initWithCalendarIdentifier(objc2::AnyThread::alloc(), unsafe { objc2_foundation::NSCalendarIdentifierGregorian })
        .unwrap_or_else(NSCalendar::currentCalendar)
        .components_fromDate(want, d);
    SYSTEMTIME {
        wYear: c.year() as u16,
        wMonth: c.month() as u16,
        wDayOfWeek: (c.weekday() - 1).max(0) as u16,
        wDay: c.day() as u16,
        wHour: c.hour() as u16,
        wMinute: c.minute() as u16,
        wSecond: c.second() as u16,
        wMilliseconds: 0,
    }
}

fn date(t: &SYSTEMTIME) -> Option<objc2::rc::Retained<NSDate>> {
    let c = NSDateComponents::new();
    c.setYear(t.wYear as isize);
    c.setMonth(t.wMonth as isize);
    c.setDay(t.wDay as isize);
    c.setHour(t.wHour as isize);
    c.setMinute(t.wMinute as isize);
    c.setSecond(t.wSecond as isize);
    NSCalendar::initWithCalendarIdentifier(objc2::AnyThread::alloc(), unsafe { objc2_foundation::NSCalendarIdentifierGregorian })?.dateFromComponents(&c)
}

pub unsafe fn GetLocalTime() -> SYSTEMTIME {
    parts(&NSDate::now())
}

/// The two steps of Windows (to universal time, then to local time) are one here: the first already gives the time
/// of this place, and the second passes it on.
pub unsafe fn FileTimeToSystemTime(f: &FILETIME, out: &mut SYSTEMTIME) -> crate::base::Result<()> {
    let secs = ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) / 10_000_000;
    *out = parts(&NSDate::dateWithTimeIntervalSince1970(secs.saturating_sub(EPOCH) as f64));
    Ok(())
}

pub unsafe fn SystemTimeToTzSpecificLocalTime(_zone: Option<*const std::ffi::c_void>, t: &SYSTEMTIME, out: &mut SYSTEMTIME) -> crate::base::Result<()> {
    *out = *t;
    Ok(())
}

/// Returns the length with the closing zero, like Windows.
pub unsafe fn GetDateFormatEx(
    locale: impl Text, _flags: ENUM_DATE_FORMATS_FLAGS, t: Option<&SYSTEMTIME>, pattern: impl MaybeText, out: Option<&mut [u16]>, _calendar: Option<PCWSTR>,
) -> i32 {
    let (Some(t), Some(out)) = (t, out) else { return 0 };
    let Some(d) = date(t) else { return 0 };
    let f = NSDateFormatter::new();
    f.setLocale(Some(&NSLocale::localeWithLocaleIdentifier(&NSString::from_str(&locale.text()))));
    match pattern.maybe() {
        Some(p) => f.setLocalizedDateFormatFromTemplate(&NSString::from_str(&p)),
        None => {
            f.setDateStyle(NSDateFormatterStyle::FullStyle);
            f.setTimeStyle(NSDateFormatterStyle::NoStyle);
        }
    }
    let s: Vec<u16> = f.stringFromDate(&d).to_string().encode_utf16().chain([0]).take(out.len()).collect();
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
