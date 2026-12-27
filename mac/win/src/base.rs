//! Plain types: strings, handles, and results, with the names and shapes the `windows` crate gives them.
use std::ffi::c_void;
use std::fmt;

/// Length of a text in UTF-16, for `w!`.
pub const fn wide_len(s: &str) -> usize {
    let b = s.as_bytes();
    let (mut i, mut n) = (0, 0);
    while i < b.len() {
        assert!(b[i] < 128, "w! only takes ASCII here");
        i += 1;
        n += 1;
    }
    n
}

pub const fn widen<const N: usize>(s: &str) -> [u16; N] {
    let b = s.as_bytes();
    let mut out = [0; N];
    let mut i = 0;
    while i < b.len() {
        out[i] = b[i] as u16;
        i += 1;
    }
    out
}

#[macro_export]
macro_rules! w {
    ($s:literal) => {{
        const W: &[u16] = &$crate::base::widen::<{ $crate::base::wide_len($s) + 1 }>($s);
        $crate::base::PCWSTR(W.as_ptr())
    }};
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct BOOL(pub i32);

impl BOOL {
    pub fn as_bool(self) -> bool {
        self.0 != 0
    }
}

impl From<bool> for BOOL {
    fn from(b: bool) -> Self {
        Self(b as i32)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PCWSTR(pub *const u16);

impl PCWSTR {
    pub const fn null() -> Self {
        Self(std::ptr::null())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PWSTR(pub *mut u16);

/// A text that ends with a zero.
#[derive(Clone, PartialEq, Eq)]
pub struct HSTRING(Vec<u16>);

impl HSTRING {
    pub fn from_wide(w: &[u16]) -> Self {
        Self(w.iter().copied().chain([0]).collect())
    }
    pub fn as_ptr(&self) -> *const u16 {
        self.0.as_ptr()
    }
}

impl From<&str> for HSTRING {
    fn from(s: &str) -> Self {
        Self(s.encode_utf16().chain([0]).collect())
    }
}
impl From<String> for HSTRING {
    fn from(s: String) -> Self {
        s.as_str().into()
    }
}
impl From<&String> for HSTRING {
    fn from(s: &String) -> Self {
        s.as_str().into()
    }
}
impl From<&std::path::Path> for HSTRING {
    fn from(p: &std::path::Path) -> Self {
        p.to_string_lossy().as_ref().into()
    }
}

/// Anything a function takes as text.
pub trait Text {
    fn text(&self) -> String;
}

impl Text for PCWSTR {
    fn text(&self) -> String {
        if self.0.is_null() {
            return String::new();
        }
        // SAFETY: made by `w!` or from an `HSTRING`, both of which end with a zero.
        unsafe {
            let n = (0..).take_while(|i| *self.0.add(*i) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(self.0, n))
        }
    }
}
impl Text for HSTRING {
    fn text(&self) -> String {
        PCWSTR(self.as_ptr()).text()
    }
}
impl<T: Text> Text for &T {
    fn text(&self) -> String {
        (**self).text()
    }
}

/// What went wrong, in words.
#[derive(Clone, Debug, PartialEq)]
pub struct Error(pub String);

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

macro_rules! handles {
    ($($n:ident)*) => {$(
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub struct $n(pub *mut c_void);
        impl Default for $n {
            fn default() -> Self {
                Self(std::ptr::null_mut())
            }
        }
        impl $n {
            pub fn is_invalid(&self) -> bool {
                self.0.is_null()
            }
        }
    )*};
}
handles!(HWND HDC HBRUSH HFONT HMENU HINSTANCE HGDIOBJ HMONITOR);

impl From<HBRUSH> for HGDIOBJ {
    fn from(b: HBRUSH) -> Self {
        Self(b.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct WPARAM(pub usize);
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct LPARAM(pub isize);
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct LRESULT(pub isize);
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct COLORREF(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[allow(non_snake_case)]
#[derive(Clone, Copy, Default, Debug)]
pub struct SYSTEMTIME {
    pub wYear: u16,
    pub wMonth: u16,
    pub wDayOfWeek: u16,
    pub wDay: u16,
    pub wHour: u16,
    pub wMinute: u16,
    pub wSecond: u16,
    pub wMilliseconds: u16,
}

#[allow(non_snake_case)]
#[derive(Clone, Copy, Default, Debug)]
pub struct FILETIME {
    pub dwLowDateTime: u32,
    pub dwHighDateTime: u32,
}
