//! WinHTTP on top of libsoup: a request is sent, its headers are read, and then its body piece by piece, all on the
//! calling thread, which waits. Proxies and certificates follow the settings of the system.
use crate::base::{Error, Result, Text, PCWSTR};
use gtk4::gio;
use gtk4::glib;
use soup::prelude::*;
use std::ffi::c_void;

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

/// The address of the proxy at `port`. It looks up the names itself.
pub fn through(port: u16) -> String {
    format!("socks5://127.0.0.1:{port}")
}

/// Going from `from` to `to` would give up the encryption.
fn exposes(from: &str, to: &str) -> bool {
    let safe = |u: &str| u.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("https://"));
    safe(from) && !safe(to)
}

struct Request {
    method: String,
    url: String,
    agent: String,
    wait: f64,
    stay: bool,
    run: Option<(soup::Session, soup::Message, gio::InputStream)>,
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
    give(Handle::Request(Box::new(Request { method: method.text(), url, agent: agent.clone(), wait: *wait, stay: false, run: None })))
}

pub unsafe fn WinHttpSetOption(h: Option<*const c_void>, option: u32, value: Option<&[u8]>) -> Result<()> {
    let (Some(Handle::Request(r)), WINHTTP_OPTION_DISABLE_FEATURE, Some(v)) = (h.and_then(|h| get(h as _)), option, value) else { return Err(bad()) };
    r.stay = v.first().copied().unwrap_or(0) as u32 & WINHTTP_DISABLE_REDIRECTS != 0;
    Ok(())
}

fn code(m: &soup::Message) -> u32 {
    m.property::<u32>("status-code")
}

/// Sends the request and waits until its headers are there.
pub unsafe fn WinHttpSendRequest(h: *mut c_void, heads: Option<&[u16]>, body: Option<*const c_void>, len: u32, _total: u32, _context: usize) -> Result<()> {
    let Some(Handle::Request(r)) = get(h) else { return Err(bad()) };
    let session = soup::Session::new();
    session.set_user_agent(&r.agent);
    session.set_timeout(r.wait.ceil() as u32);
    if let port @ 1.. = PROXY.load(std::sync::atomic::Ordering::Relaxed) {
        session.set_proxy_resolver(Some(&gio::SimpleProxyResolver::new(Some(&through(port)), [] as [&str; 0])));
    }
    let heads = heads.map(String::from_utf16_lossy).unwrap_or_default();
    let heads: Vec<(&str, &str)> = heads.split("\r\n").filter_map(|l| l.split_once(':')).map(|(n, v)| (n.trim(), v.trim())).collect();
    let mut body = body.filter(|_| len > 0).map(|b| glib::Bytes::from(std::slice::from_raw_parts(b as *const u8, len as usize)));
    let mut url = r.url.clone();
    // Redirects are followed here, so that none of them gives up the encryption.
    for _ in 0..10 {
        let m = soup::Message::new(&r.method, &url).map_err(|_| Error::new("alamat"))?;
        m.set_flags(soup::MessageFlags::NO_REDIRECT);
        let to = m.request_headers().ok_or_else(bad)?;
        for (n, v) in &heads {
            to.replace(n, v);
        }
        if let Some(b) = &body {
            let kind = heads.iter().find(|h| h.0.eq_ignore_ascii_case("content-type")).map(|h| h.1);
            m.set_request_body_from_bytes(kind, Some(b));
        }
        let read = session.send(&m, gio::Cancellable::NONE).map_err(|e| Error::new(e.message()))?;
        let next = m.response_headers().and_then(|h| h.one("Location")).filter(|_| !r.stay && matches!(code(&m), 301 | 302 | 303 | 307 | 308));
        let next = next.and_then(|l| m.uri()?.parse_relative(&l, glib::UriFlags::ENCODED).ok()).map(|u| u.to_str().to_string());
        match next.filter(|n| !exposes(&url, n)) {
            Some(n) => {
                if !matches!(code(&m), 307 | 308) {
                    body = None;
                }
                url = n;
            }
            None => {
                r.run = Some((session, m, read));
                return Ok(());
            }
        }
    }
    Err(bad())
}

pub unsafe fn WinHttpReceiveResponse(h: *mut c_void, _reserved: *mut c_void) -> Result<()> {
    match get(h) {
        Some(Handle::Request(r)) if r.run.is_some() => Ok(()),
        _ => Err(bad()),
    }
}

/// Numbers are written as `u32`, texts as UTF-16 with a closing zero. Without a buffer only the size is reported.
pub unsafe fn WinHttpQueryHeaders(h: *mut c_void, what: u32, _name: PCWSTR, to: Option<*mut c_void>, size: *mut u32, _index: *mut u32) -> Result<()> {
    let Some(Handle::Request(r)) = get(h) else { return Err(bad()) };
    let (_, m, _) = r.run.as_ref().ok_or_else(bad)?;
    if what == WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER {
        if let Some(to) = to {
            *(to as *mut u32) = code(m);
        }
        return Ok(());
    }
    let name = match what {
        WINHTTP_QUERY_CONTENT_TYPE => "Content-Type",
        WINHTTP_QUERY_CONTENT_LENGTH => "Content-Length",
        WINHTTP_QUERY_LOCATION => "Location",
        WINHTTP_QUERY_CONTENT_RANGE => "Content-Range",
        _ => "",
    };
    let Some(v) = m.response_headers().and_then(|h| h.one(name)) else {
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
    let (_, _, read) = r.run.as_ref().ok_or_else(bad)?;
    let out = std::slice::from_raw_parts_mut(to as *mut u8, room as usize);
    *got = read.read(out, gio::Cancellable::NONE).map_err(|e| Error::new(e.message()))? as u32;
    Ok(())
}

pub unsafe fn WinHttpCloseHandle(h: *mut c_void) -> Result<()> {
    if h.is_null() {
        return Err(bad());
    }
    // SAFETY: made by `give`, and every caller closes its handle once.
    if let Handle::Request(r) = *Box::from_raw(h as *mut Handle) {
        if let Some((s, _, _)) = r.run {
            s.abort();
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
        let gives_up = exposes;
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
