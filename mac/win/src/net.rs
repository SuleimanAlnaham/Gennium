//! WinHTTP on top of NSURLSession: a request is sent, its headers are read, and then its body piece by piece, all on
//! the calling thread, which waits. Proxies and certificates follow the settings of macOS.
use crate::base::{Error, Result, Text, PCWSTR};
use block2::DynBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, DefinedClass};
use objc2_foundation::*;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct WINHTTP_OPEN_REQUEST_FLAGS(pub u32);
pub const WINHTTP_FLAG_SECURE: WINHTTP_OPEN_REQUEST_FLAGS = WINHTTP_OPEN_REQUEST_FLAGS(0x0080_0000);
#[derive(Clone, Copy)]
pub struct WINHTTP_ACCESS_TYPE(pub u32);
pub const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: WINHTTP_ACCESS_TYPE = WINHTTP_ACCESS_TYPE(4);
pub const WINHTTP_QUERY_CONTENT_TYPE: u32 = 1;
pub const WINHTTP_QUERY_CONTENT_LENGTH: u32 = 5;
pub const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
pub const WINHTTP_QUERY_LOCATION: u32 = 33;
pub const WINHTTP_QUERY_CONTENT_RANGE: u32 = 53;
pub const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
pub const WINHTTP_OPTION_DISABLE_FEATURE: u32 = 63;
pub const WINHTTP_DISABLE_COOKIES: u32 = 1;
pub const WINHTTP_DISABLE_REDIRECTS: u32 = 2;
pub const WINHTTP_DISABLE_AUTHENTICATION: u32 = 4;

/// The port of the proxy on this computer through which all requests go, as those of web pages do. 0: none.
pub static PROXY: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);

#[link(name = "Network", kind = "framework")]
unsafe extern "C" {
    fn nw_endpoint_create_host(host: *const std::ffi::c_char, port: *const std::ffi::c_char) -> *mut AnyObject;
    fn nw_proxy_config_create_socksv5(at: *mut AnyObject) -> *mut AnyObject;
}

/// The setting that sends traffic through the proxy at `port`. The proxy looks up the names.
pub fn through(port: u16) -> Option<Retained<AnyObject>> {
    let port = std::ffi::CString::new(port.to_string()).ok()?;
    // SAFETY: both functions hand over what they make, and take texts that end with a zero.
    unsafe {
        let at = Retained::from_raw(nw_endpoint_create_host(c"127.0.0.1".as_ptr(), port.as_ptr()))?;
        Retained::from_raw(nw_proxy_config_create_socksv5(Retained::as_ptr(&at) as *mut _))
    }
}

/// The download pauses above this many waiting bytes and goes on below a quarter of it.
const ROOM: usize = 16 << 20;

#[derive(Default)]
struct State {
    code: Option<u32>,
    heads: Vec<(String, String)>,
    body: VecDeque<u8>,
    done: Option<std::result::Result<(), String>>,
    held: bool,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    news: Condvar,
    stay: std::sync::atomic::AtomicBool,
}

impl Shared {
    fn change(&self, f: impl FnOnce(&mut State)) {
        f(&mut self.state.lock().unwrap());
        self.news.notify_all();
    }
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and the class has no Drop of its own.
    #[unsafe(super(NSObject))]
    #[name = "GenniumRequest"]
    #[ivars = Arc<Shared>]
    struct Hear;

    unsafe impl NSObjectProtocol for Hear {}
    unsafe impl NSURLSessionDelegate for Hear {}

    unsafe impl NSURLSessionTaskDelegate for Hear {
        #[unsafe(method(URLSession:task:willPerformHTTPRedirection:newRequest:completionHandler:))]
        fn redirect(&self, _s: &NSURLSession, _t: &NSURLSessionTask, r: &NSHTTPURLResponse, to: &NSURLRequest, go: &DynBlock<dyn Fn(*mut NSURLRequest)>) {
            // From a secure address only to another one, as WinHTTP does.
            let stay = self.ivars().stay.load(std::sync::atomic::Ordering::Relaxed) || exposes(r.URL().as_deref(), to.URL().as_deref());
            go.call((if stay { std::ptr::null_mut() } else { to as *const _ as *mut _ },));
        }
        #[unsafe(method(URLSession:task:didCompleteWithError:))]
        fn done(&self, _s: &NSURLSession, _t: &NSURLSessionTask, e: Option<&NSError>) {
            self.ivars().change(|s| s.done = Some(e.map_or(Ok(()), |e| Err(e.localizedDescription().to_string()))));
        }
    }

    unsafe impl NSURLSessionDataDelegate for Hear {
        #[unsafe(method(URLSession:dataTask:didReceiveResponse:completionHandler:))]
        fn response(&self, _s: &NSURLSession, _t: &NSURLSessionDataTask, r: &NSURLResponse, go: &DynBlock<dyn Fn(NSURLSessionResponseDisposition)>) {
            if let Some(r) = r.downcast_ref::<NSHTTPURLResponse>() {
                let all = r.allHeaderFields();
                let names = all.allKeys();
                let heads = names.iter().filter_map(|k| {
                    let v = all.objectForKey(&k)?.downcast::<NSString>().ok()?;
                    Some((k.downcast::<NSString>().ok()?.to_string().to_ascii_lowercase(), v.to_string()))
                });
                let heads = heads.collect();
                self.ivars().change(|s| (s.code, s.heads) = (Some(r.statusCode() as u32), heads));
            }
            go.call((NSURLSessionResponseDisposition::Allow,));
        }
        #[unsafe(method(URLSession:dataTask:didReceiveData:))]
        fn data(&self, _s: &NSURLSession, t: &NSURLSessionDataTask, d: &NSData) {
            let d = d.to_vec();
            self.ivars().change(|s| {
                s.body.extend(d);
                if s.body.len() > ROOM && !s.held {
                    s.held = true;
                    t.suspend();
                }
            });
        }
    }
);

/// Going from `from` to `to` would give up the encryption.
fn exposes(from: Option<&NSURL>, to: Option<&NSURL>) -> bool {
    let safe = |u: Option<&NSURL>| u.and_then(|u| u.scheme()).is_some_and(|s| s.to_string().eq_ignore_ascii_case("https"));
    safe(from) && !safe(to)
}

struct Request {
    method: String,
    url: String,
    agent: String,
    wait: f64,
    shared: Arc<Shared>,
    run: Option<(Retained<NSURLSession>, Retained<NSURLSessionDataTask>)>,
}

/// What a handle stands for. A connection remembers its session, a request its connection.
enum Handle {
    Session { agent: String, wait: f64 },
    Connection { agent: String, wait: f64, host: String, port: u16 },
    Request(Box<Request>),
}

unsafe fn get<'a>(h: *mut c_void) -> Option<&'a mut Handle> {
    (h as *mut Handle).as_mut()
}

fn give(h: Handle) -> *mut c_void {
    Box::into_raw(Box::new(h)) as _
}

fn bad() -> Error {
    Error::new("koneksi")
}

pub unsafe fn WinHttpOpen(agent: impl Text, _kind: WINHTTP_ACCESS_TYPE, _proxy: PCWSTR, _pass: PCWSTR, _flags: u32) -> *mut c_void {
    give(Handle::Session { agent: agent.text(), wait: 15.0 })
}

pub unsafe fn WinHttpSetTimeouts(h: *mut c_void, _resolve: i32, _connect: i32, _send: i32, receive: i32) -> Result<()> {
    if let Some(Handle::Session { wait, .. }) = get(h) {
        *wait = receive as f64 / 1000.0;
    }
    Ok(())
}

pub unsafe fn WinHttpConnect(h: *mut c_void, host: impl Text, port: u16, _reserved: u32) -> *mut c_void {
    match get(h) {
        Some(Handle::Session { agent, wait }) => give(Handle::Connection { agent: agent.clone(), wait: *wait, host: host.text(), port }),
        _ => std::ptr::null_mut(),
    }
}

pub unsafe fn WinHttpOpenRequest(
    h: *mut c_void, method: impl Text, path: impl Text, _version: PCWSTR, _referrer: PCWSTR, _types: *const PCWSTR, flags: WINHTTP_OPEN_REQUEST_FLAGS,
) -> *mut c_void {
    let Some(Handle::Connection { agent, wait, host, port }) = get(h) else { return std::ptr::null_mut() };
    let tls = flags == WINHTTP_FLAG_SECURE;
    let at = if *port == if tls { 443 } else { 80 } { String::new() } else { format!(":{port}") };
    let url = format!("{}://{host}{at}{}", if tls { "https" } else { "http" }, path.text());
    give(Handle::Request(Box::new(Request { method: method.text(), url, agent: agent.clone(), wait: *wait, shared: Default::default(), run: None })))
}

pub unsafe fn WinHttpSetOption(h: Option<*const c_void>, option: u32, value: Option<&[u8]>) -> Result<()> {
    let (Some(Handle::Request(r)), WINHTTP_OPTION_DISABLE_FEATURE, Some(v)) = (h.and_then(|h| get(h as _)), option, value) else { return Err(bad()) };
    let off = v.first().copied().unwrap_or(0) as u32;
    r.shared.stay.store(off & WINHTTP_DISABLE_REDIRECTS != 0, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

pub unsafe fn WinHttpSendRequest(h: *mut c_void, heads: Option<&[u16]>, body: Option<*const c_void>, len: u32, _total: u32, _context: usize) -> Result<()> {
    let Some(Handle::Request(r)) = get(h) else { return Err(bad()) };
    let url = NSURL::URLWithString(&NSString::from_str(&r.url)).ok_or_else(|| Error::new("alamat"))?;
    let q = NSMutableURLRequest::requestWithURL(&url);
    q.setHTTPMethod(&NSString::from_str(&r.method));
    q.setTimeoutInterval(r.wait);
    q.setHTTPShouldHandleCookies(false);
    q.setCachePolicy(NSURLRequestCachePolicy::ReloadIgnoringLocalCacheData);
    q.setValue_forHTTPHeaderField(Some(&NSString::from_str(&r.agent)), &NSString::from_str("User-Agent"));
    let heads = heads.map(String::from_utf16_lossy).unwrap_or_default();
    for (name, value) in heads.split("\r\n").filter_map(|l| l.split_once(':')) {
        q.setValue_forHTTPHeaderField(Some(&NSString::from_str(value.trim())), &NSString::from_str(name.trim()));
    }
    if let Some(b) = body.filter(|_| len > 0) {
        q.setHTTPBody(Some(&NSData::with_bytes(std::slice::from_raw_parts(b as *const u8, len as usize))));
    }
    let hear: Retained<Hear> = {
        let this = Hear::alloc().set_ivars(r.shared.clone());
        msg_send![super(this), init]
    };
    let how = NSURLSessionConfiguration::ephemeralSessionConfiguration();
    how.setHTTPShouldSetCookies(false);
    if let port @ 1.. = PROXY.load(std::sync::atomic::Ordering::Relaxed) {
        let to = through(port).ok_or_else(|| Error::new("DNS"))?;
        // SAFETY: a property since macOS 14, the oldest version Gennium runs on.
        let _: () = msg_send![&*how, setProxyConfigurations: &*NSArray::from_slice(&[&*to])];
    }
    let session = NSURLSession::sessionWithConfiguration_delegate_delegateQueue(&how, Some(ProtocolObject::from_ref(&*hear)), None);
    let task = session.dataTaskWithRequest(&q);
    task.resume();
    r.run = Some((session, task));
    Ok(())
}

/// Wait until the headers are there.
pub unsafe fn WinHttpReceiveResponse(h: *mut c_void, _reserved: *mut c_void) -> Result<()> {
    let Some(Handle::Request(r)) = get(h) else { return Err(bad()) };
    let limit = Duration::from_secs_f64(r.wait * 4.0);
    let s = r.shared.state.lock().unwrap();
    let (s, _) = r.shared.news.wait_timeout_while(s, limit, |s| s.code.is_none() && s.done.is_none()).unwrap();
    match (&s.code, &s.done) {
        (Some(_), _) => Ok(()),
        (None, Some(Err(e))) => Err(Error::new(e.clone())),
        _ => Err(bad()),
    }
}

/// Numbers are written as `u32`, texts as UTF-16 with a closing zero. Without a buffer only the size is reported.
pub unsafe fn WinHttpQueryHeaders(h: *mut c_void, what: u32, _name: PCWSTR, to: Option<*mut c_void>, size: *mut u32, _index: *mut u32) -> Result<()> {
    let Some(Handle::Request(r)) = get(h) else { return Err(bad()) };
    let s = r.shared.state.lock().unwrap();
    if what == WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER {
        if let Some(to) = to {
            *(to as *mut u32) = s.code.unwrap_or(0);
        }
        return Ok(());
    }
    let name = match what {
        WINHTTP_QUERY_CONTENT_TYPE => "content-type",
        WINHTTP_QUERY_CONTENT_LENGTH => "content-length",
        WINHTTP_QUERY_LOCATION => "location",
        WINHTTP_QUERY_CONTENT_RANGE => "content-range",
        _ => "",
    };
    let Some((_, v)) = s.heads.iter().find(|x| x.0 == name) else {
        *size = 0;
        return Err(Error::new("header"));
    };
    let v: Vec<u16> = v.encode_utf16().chain([0]).collect();
    let need = v.len() as u32 * 2;
    match to {
        Some(to) if *size >= need => {
            std::ptr::copy_nonoverlapping(v.as_ptr(), to as *mut u16, v.len());
            *size = need - 2;
            Ok(())
        }
        _ => {
            *size = need;
            Err(Error::new("buffer"))
        }
    }
}

/// Zero bytes at the end of the body.
pub unsafe fn WinHttpReadData(h: *mut c_void, to: *mut c_void, room: u32, got: *mut u32) -> Result<()> {
    *got = 0;
    let Some(Handle::Request(r)) = get(h) else { return Err(bad()) };
    let limit = Duration::from_secs_f64(r.wait);
    let s = r.shared.state.lock().unwrap();
    let (mut s, _) = r.shared.news.wait_timeout_while(s, limit, |s| s.body.is_empty() && s.done.is_none()).unwrap();
    if s.body.is_empty() {
        return match &s.done {
            Some(Ok(())) => Ok(()),
            Some(Err(e)) => Err(Error::new(e.clone())),
            None => Err(bad()),
        };
    }
    let n = s.body.len().min(room as usize);
    let out = std::slice::from_raw_parts_mut(to as *mut u8, n);
    let (a, b) = s.body.as_slices();
    let k = a.len().min(n);
    out[..k].copy_from_slice(&a[..k]);
    out[k..].copy_from_slice(&b[..n - k]);
    s.body.drain(..n);
    *got = n as u32;
    if s.held && s.body.len() < ROOM / 4 {
        s.held = false;
        if let Some((_, t)) = &r.run {
            t.resume();
        }
    }
    Ok(())
}

pub unsafe fn WinHttpCloseHandle(h: *mut c_void) -> Result<()> {
    if h.is_null() {
        return Err(bad());
    }
    // SAFETY: made by `give`, and every caller closes its handle once.
    if let Handle::Request(r) = *Box::from_raw(h as *mut Handle) {
        if let Some((s, _)) = r.run {
            s.invalidateAndCancel(); // the session holds on to its delegate until then
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::HSTRING;
    use std::io::{Read, Write};

    #[test]
    fn stays_encrypted() {
        let u = |s: &str| NSURL::URLWithString(&NSString::from_str(s));
        let gives_up = |a: &str, b: &str| exposes(u(a).as_deref(), u(b).as_deref());
        assert!(gives_up("https://a.test/", "http://a.test/") && gives_up("HTTPS://a.test/", "ftp://a.test/"));
        assert!(!gives_up("https://a.test/", "https://b.test/") && !gives_up("http://a.test/", "http://b.test/") && !gives_up("http://a.test/", "https://a.test/"));
    }

    /// One answer from a server on this computer, read back in small pieces.
    #[test]
    fn asks_and_reads() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let mut b = [0u8; 4096];
            let n = c.read(&mut b).unwrap();
            c.write_all(b"HTTP/1.1 302 Found\r\nLocation: /baru\r\nContent-Type: text/plain\r\nContent-Length: 11\r\nConnection: close\r\n\r\nhalo dunia!").unwrap();
            String::from_utf8_lossy(&b[..n]).into_owned()
        });
        unsafe {
            let s = WinHttpOpen(&HSTRING::from("Uji"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0);
            let c = WinHttpConnect(s, &HSTRING::from("127.0.0.1"), port, 0);
            let r = WinHttpOpenRequest(c, crate::w!("GET"), &HSTRING::from("/a?b=1"), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_OPEN_REQUEST_FLAGS(0));
            WinHttpSetOption(Some(r), WINHTTP_OPTION_DISABLE_FEATURE, Some(&WINHTTP_DISABLE_REDIRECTS.to_ne_bytes())).unwrap();
            let h: Vec<u16> = "Cookie: a=b\r\nX-Uji: ya\r\n".encode_utf16().collect();
            WinHttpSendRequest(r, Some(&h), None, 0, 0, 0).unwrap();
            WinHttpReceiveResponse(r, std::ptr::null_mut()).unwrap();
            let (mut code, mut n) = (0u32, 4u32);
            WinHttpQueryHeaders(r, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut()).unwrap();
            assert_eq!(code, 302);
            let mut b = [0u16; 64];
            let mut n = 128u32;
            WinHttpQueryHeaders(r, WINHTTP_QUERY_LOCATION, PCWSTR::null(), Some(b.as_mut_ptr() as _), &mut n, std::ptr::null_mut()).unwrap();
            assert_eq!(String::from_utf16_lossy(&b[..n as usize / 2]), "/baru");
            let mut all = Vec::new();
            loop {
                let (mut p, mut got) = ([0u8; 4], 0u32);
                WinHttpReadData(r, p.as_mut_ptr() as _, 4, &mut got).unwrap();
                if got == 0 {
                    break;
                }
                all.extend_from_slice(&p[..got as usize]);
            }
            assert_eq!(all, b"halo dunia!");
            for h in [r, c, s] {
                WinHttpCloseHandle(h).unwrap();
            }
        }
        // With encrypted DNS the proxy hears the name itself, so nobody else was asked for it.
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        PROXY.store(l.local_addr().unwrap().port(), std::sync::atomic::Ordering::Relaxed);
        let proxy = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let mut b = [0u8; 256];
            let n = c.read(&mut b).unwrap();
            assert!(n >= 3 && b[0] == 5);
            c.write_all(&[5, 0]).unwrap();
            let n = c.read(&mut b).unwrap();
            c.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).unwrap();
            let name = b[..n].to_vec();
            let _ = c.read(&mut b).unwrap();
            c.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n").unwrap();
            name
        });
        unsafe {
            let s = WinHttpOpen(&HSTRING::from("Uji"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0);
            let c = WinHttpConnect(s, &HSTRING::from("logo.gennium.invalid"), 80, 0);
            let r = WinHttpOpenRequest(c, crate::w!("GET"), &HSTRING::from("/favicon.ico"), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_OPEN_REQUEST_FLAGS(0));
            WinHttpSendRequest(r, None, None, 0, 0, 0).unwrap();
            WinHttpReceiveResponse(r, std::ptr::null_mut()).unwrap();
            PROXY.store(0, std::sync::atomic::Ordering::Relaxed);
            for h in [r, c, s] {
                WinHttpCloseHandle(h).unwrap();
            }
        }
        assert_eq!(proxy.join().unwrap(), [&[5, 1, 0, 3, 20][..], b"logo.gennium.invalid", &[0, 80]].concat());
        let asked = server.join().unwrap();
        assert!(asked.starts_with("GET /a?b=1 HTTP/1.1") && asked.contains("Cookie: a=b") && asked.contains("X-Uji: ya") && asked.contains("User-Agent: Uji"), "{asked}");
    }
}
