//! Logos come from anywhere on the internet, in formats that are old and hard to read safely. So another process opens
//! them: this program once more, started as `--logo`, locked in, and gone after one picture. It gets the file through a
//! pipe and answers with plain pixels, of which only the number has to be checked. Whoever takes it over with a prepared
//! picture finds no files, no network, and no other programs there.
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::Duration;

#[cfg(not(windows))]
use crate::gfx as pictures;
/// The file for a small picture.
pub use pictures::png;

/// Longer edge of a finished logo in pixels.
pub const SIDE: u32 = 64;
const FLAG: &str = "--logo";
/// Width and height of the pixels that follow, four bytes each.
const HEAD: usize = 8;

/// A small picture: its size, and its pixels as blue, green, red, and opacity.
#[derive(Debug, PartialEq)]
pub struct Small {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

impl Small {
    fn pack(&self) -> Vec<u8> {
        [&self.w.to_le_bytes()[..], &self.h.to_le_bytes(), &self.px].concat()
    }

    /// None unless the numbers fit the pixels.
    fn unpack(raw: &[u8]) -> Option<Self> {
        let n = |at: usize| Some(u32::from_le_bytes(raw.get(at..at + 4)?.try_into().ok()?));
        let (w, h, px) = (n(0)?, n(4)?, raw.get(HEAD..)?);
        let fits = (1..=SIDE).contains(&w) && (1..=SIDE).contains(&h) && px.len() == (w * h * 4) as usize;
        fits.then(|| Self { w, h, px: px.to_vec() })
    }
}

/// Runs in the other process, instead of everything else. False: this one is the browser.
pub fn serve() -> bool {
    if std::env::args().nth(1).as_deref() != Some(FLAG) {
        return false;
    }
    let mut raw = Vec::new();
    if lock_in() && std::io::stdin().take(4_000_000).read_to_end(&mut raw).is_ok() {
        #[cfg(feature = "uji")]
        if raw == b"jatuh" {
            unsafe { std::ptr::null_mut::<u8>().add(8).write_volatile(1) };
        }
        #[cfg(feature = "uji")]
        if raw == b"sekat" {
            _ = std::io::stdout().write_all(escape().as_bytes());
            return true;
        }
        if let Some(s) = pictures::shrink(&raw, SIDE) {
            _ = std::io::stdout().write_all(&s.pack());
        }
    }
    true
}

/// The picture in `raw`, made small by the other process. None: it is none, or it takes too long.
pub fn shrink(raw: &[u8]) -> Option<Small> {
    if raw.len() < 16 {
        return None;
    }
    // A test is another program, which does not know the word.
    if cfg!(test) {
        return Small::unpack(&pictures::shrink(raw, SIDE)?.pack());
    }
    let mut run = Command::new(std::env::current_exe().ok()?);
    run.arg(FLAG).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).env_clear();
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        run.envs(std::env::var_os("SystemRoot").map(|r| ("SystemRoot", r))).creation_flags(0x0800_0000);
    }
    let mut p = run.spawn().ok()?;
    let (mut to, from) = (p.stdin.take()?, p.stdout.take()?);
    let (tx, rx) = std::sync::mpsc::channel();
    let raw = raw.to_vec();
    std::thread::spawn(move || {
        let _ = to.write_all(&raw);
        drop(to); // the end of the file
        let mut out = Vec::new();
        let _ = from.take(HEAD as u64 + (SIDE * SIDE * 4) as u64 + 1).read_to_end(&mut out);
        let _ = tx.send(out);
    });
    let out = rx.recv_timeout(Duration::from_secs(6));
    let _ = (p.kill(), p.wait());
    Small::unpack(&out.ok()?)
}

/// Give up everything that opening a picture does not need. False: that failed, and nothing may be opened.
#[cfg(target_os = "macos")]
fn lock_in() -> bool {
    use std::ffi::{c_char, c_int};
    unsafe extern "C" {
        fn sandbox_init(profile: *const c_char, flags: u64, error: *mut *mut c_char) -> c_int;
        fn setrlimit(what: c_int, to: *const [u64; 2]) -> c_int;
        fn signal(what: c_int, then: extern "C" fn(c_int)) -> usize;
        fn _exit(code: c_int) -> !;
    }
    extern "C" fn leave(_: c_int) {
        unsafe { _exit(1) }
    }
    // Only the libraries of macOS can be read, among them those for the formats. They also ask whether the folder this
    // program is in exists: that of the application, or without one its own.
    let exe = std::env::current_exe().unwrap_or_default();
    let own = exe.ancestors().find(|d| d.extension().is_some_and(|e| e == "app")).or(exe.parent());
    let own = own.and_then(|d| d.to_str()).unwrap_or_default().replace('\\', "\\\\").replace('"', "\\\"");
    let rules = format!(
        "(version 1)(deny default)(allow file-read* (subpath \"/System/Library\") (subpath \"/usr/lib\"))(allow sysctl-read)(allow file-read-metadata (literal \"{own}\"))"
    );
    let Ok(rules) = std::ffi::CString::new(rules) else { return false };
    // SAFETY: the handler only ends the process; a text that ends with a zero; limits of the declared shape. RLIMIT_CPU is
    // 0, in seconds.
    unsafe {
        // A picture that breaks this process is just no logo, and nothing the user should hear about: SIGILL, SIGTRAP,
        // SIGABRT, SIGFPE, SIGBUS, SIGSEGV, SIGSYS, SIGXCPU.
        [4, 5, 6, 8, 10, 11, 12, 24].into_iter().for_each(|n| _ = signal(n, leave));
        setrlimit(0, &[4, 4]) == 0 && sandbox_init(rules.as_ptr(), 0, std::ptr::null_mut()) == 0
    }
}

#[cfg(target_os = "linux")]
use crate::shell::lock_in;

/// The same on Windows: a level of trust at which nothing of the user can be written, no other programs, and no code but
/// that of Windows.
#[cfg(windows)]
fn lock_in() -> bool {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Security::{CreateWellKnownSid, SetTokenInformation, TokenIntegrityLevel, WinLowLabelSid, PSID, SECURITY_MAX_SID_SIZE, SID_AND_ATTRIBUTES, TOKEN_ADJUST_DEFAULT, TOKEN_MANDATORY_LABEL, TOKEN_QUERY};
    use windows::Win32::System::Diagnostics::Debug::{SetErrorMode, SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SEM_NOOPENFILEERRORBOX};
    use windows::Win32::System::JobObjects::*;
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    // SAFETY: every structure is filled with its own size, and lives until the call returns.
    unsafe {
        // A picture that breaks this process is just no logo, and nothing the user should hear about.
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX);
        let me = GetCurrentProcess();
        // One process, little memory, and an end when the browser ends.
        let Ok(job) = CreateJobObjectW(None, windows::core::PCWSTR::null()) else { return false };
        let mut most = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        most.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_ACTIVE_PROCESS | JOB_OBJECT_LIMIT_PROCESS_MEMORY | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        most.BasicLimitInformation.ActiveProcessLimit = 1;
        most.ProcessMemoryLimit = 400 << 20;
        let ui = JOBOBJECT_BASIC_UI_RESTRICTIONS { UIRestrictionsClass: JOB_OBJECT_UILIMIT(0xff) };
        let bound = SetInformationJobObject(job, JobObjectExtendedLimitInformation, &most as *const _ as *const _, size_of_val(&most) as u32)
            .and_then(|_| SetInformationJobObject(job, JobObjectBasicUIRestrictions, &ui as *const _ as *const _, size_of_val(&ui) as u32))
            .and_then(|_| AssignProcessToJobObject(job, me));
        if bound.is_err() || !pictures::warm_up() {
            return false;
        }
        let (mut token, mut sid, mut n) = (HANDLE::default(), [0u8; SECURITY_MAX_SID_SIZE as usize], SECURITY_MAX_SID_SIZE);
        let sid = PSID(sid.as_mut_ptr() as _);
        if OpenProcessToken(me, TOKEN_ADJUST_DEFAULT | TOKEN_QUERY, &mut token).is_err() || CreateWellKnownSid(WinLowLabelSid, None, Some(sid), &mut n).is_err() {
            return false;
        }
        let label = TOKEN_MANDATORY_LABEL { Label: SID_AND_ATTRIBUTES { Sid: sid, Attributes: 0x20 } }; // SE_GROUP_INTEGRITY
        SetTokenInformation(token, TokenIntegrityLevel, &label as *const _ as *const _, size_of_val(&label) as u32 + n).is_ok()
    }
}

/// Pictures with the codecs of Windows.
#[cfg(windows)]
mod pictures {
    use super::Small;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
    use windows::Win32::UI::Shell::SHCreateMemStream;

    fn factory() -> Option<IWICImagingFactory> {
        // SAFETY: COM is ready on this thread.
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }.ok()
    }

    /// Load the codecs while that is still allowed.
    pub fn warm_up() -> bool {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        factory().is_some()
    }

    /// An image in any format Windows knows, of the best size in the file, as at most `side` pixels each way.
    pub fn shrink(raw: &[u8], side: u32) -> Option<Small> {
        // SAFETY: the stream copies `raw`, and the last call fills exactly the pixels it is given.
        unsafe {
            let wic = factory()?;
            let from = SHCreateMemStream(Some(raw))?;
            let dec = wic.CreateDecoderFromStream(&from, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
            let mut best: Option<(u32, u32, IWICBitmapFrameDecode)> = None;
            for i in 0..dec.GetFrameCount().ok()?.min(24) {
                let Ok(f) = dec.GetFrame(i) else { continue };
                let (mut w, mut h) = (0, 0);
                if f.GetSize(&mut w, &mut h).is_err() || w == 0 || h == 0 || w.max(h) > 4096 {
                    continue;
                }
                let good = |w: u32| if w >= side { (1, u32::MAX - w) } else { (0, w) };
                if best.as_ref().is_none_or(|(b, ..)| good(w) > good(*b)) {
                    best = Some((w, h, f));
                }
            }
            let (mut w, mut h, frame) = best?;
            let mut src: IWICBitmapSource = WICConvertBitmapSource(&GUID_WICPixelFormat32bppBGRA, &frame).ok()?;
            let big = w.max(h);
            if big > side {
                (w, h) = ((w * side / big).max(1), (h * side / big).max(1));
                let s = wic.CreateBitmapScaler().ok()?;
                s.Initialize(&src, w, h, WICBitmapInterpolationModeFant).ok()?;
                src = s.into();
            }
            let mut px = vec![0u8; (w * h * 4) as usize];
            src.CopyPixels(std::ptr::null(), w * 4, &mut px).ok()?;
            Some(Small { w, h, px })
        }
    }

    pub fn png(s: &Small) -> Option<Vec<u8>> {
        // SAFETY: `Small` holds four bytes for every pixel.
        unsafe {
            let wic = factory()?;
            let src = wic.CreateBitmapFromMemory(s.w, s.h, &GUID_WICPixelFormat32bppBGRA, s.w * 4, &s.px).ok()?;
            let to = CreateStreamOnHGlobal(Default::default(), true).ok()?;
            let enc = wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null()).ok()?;
            enc.Initialize(&to, WICBitmapEncoderNoCache).ok()?;
            let mut out = None;
            enc.CreateNewFrame(&mut out, std::ptr::null_mut()).ok()?;
            let out = out?;
            out.Initialize(None).ok()?;
            out.SetSize(s.w, s.h).ok()?;
            out.SetPixelFormat(&mut { GUID_WICPixelFormat32bppBGRA }).ok()?;
            out.WriteSource(&src, std::ptr::null()).ok()?;
            out.Commit().ok()?;
            enc.Commit().ok()?;
            Some(crate::engine::stream_bytes(&to))
        }
    }
}

/// What a picture that took over this process could reach, for a check by script.
#[cfg(feature = "uji")]
fn escape() -> String {
    let yes = |b: bool| if b { "BISA" } else { "ditolak" };
    let home = std::fs::read_dir(if cfg!(target_os = "macos") { "/Users" } else { "/home" }).is_ok();
    let read = std::fs::read("/etc/hosts").is_ok();
    let write = std::fs::write(if cfg!(target_os = "macos") { "/private/tmp/gennium-sekat" } else { "/tmp/gennium-sekat" }, "x").is_ok();
    let net = std::net::TcpStream::connect_timeout(&([1, 1, 1, 1], 443).into(), Duration::from_secs(2)).is_ok();
    let own = std::net::TcpListener::bind("127.0.0.1:0").is_ok();
    let run = Command::new("/bin/ls").stdout(Stdio::null()).status().is_ok();
    format!("folder pengguna {}, berkas sistem {}, menulis {}, internet {}, membuka port {}, program lain {}\n", yes(home), yes(read), yes(write), yes(net), yes(own), yes(run))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_fits() {
        let s = Small { w: 2, h: 1, px: vec![1; 8] };
        let raw = s.pack();
        assert_eq!(Small::unpack(&raw), Some(s));
        for n in 0..raw.len() {
            assert_eq!(Small::unpack(&raw[..n]), None);
        }
        assert_eq!(Small::unpack(&[&raw[..], &[0]].concat()), None);
        // Sizes that would fit the pixels only after an overflow, or are none.
        for (w, h) in [(0, 0), (0, 1), (65, 1), (1 << 31, 2), (u32::MAX, u32::MAX)] {
            let b = [w.to_le_bytes(), h.to_le_bytes()].concat();
            assert_eq!(Small::unpack(&b), None);
        }
    }

    #[test]
    fn a_logo() {
        #[cfg(windows)]
        assert!(pictures::warm_up());
        let s = shrink(include_bytes!("../assets/gennium.ico")).unwrap();
        assert!((s.w, s.h) == (SIDE, SIDE) && s.px.iter().any(|b| *b > 0));
        assert!(shrink(b"<!doctype html><title>404</title>").is_none() && shrink(b"").is_none());
    }
}
