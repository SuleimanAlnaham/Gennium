//! Encrypted DNS: the format of its questions and answers, shared by both editions. The web engine of Windows asks by
//! itself, so there only the requests of Gennium's own need this: logos, extensions, the translator, and downloads of
//! media. On macOS `mac/src/dns.rs` asks for everything.
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

pub const A: u16 = 1;
pub const AAAA: u16 = 28;

/// A question in the format of DNS itself.
pub fn question(host: &str, kind: u16) -> Option<Vec<u8>> {
    // Number zero, as RFC 8484 advises, and "recursion desired".
    let mut q = vec![0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for part in host.trim_end_matches('.').split('.') {
        if part.is_empty() || part.len() > 63 || !part.is_ascii() {
            return None;
        }
        q.push(part.len() as u8);
        q.extend(part.bytes());
    }
    q.push(0);
    q.extend(kind.to_be_bytes());
    q.extend([0, 1]);
    (q.len() < 270).then_some(q)
}

/// The place after a name, which may end in a pointer to an earlier one.
fn skip(b: &[u8], mut at: usize) -> Option<usize> {
    loop {
        match *b.get(at)? as usize {
            0 => return Some(at + 1),
            n if n & 0xc0 == 0xc0 => return Some(at + 2),
            n => at += n + 1,
        }
    }
}

/// The addresses in an answer, and for how many seconds they are good.
pub fn answer(b: &[u8]) -> Option<(Vec<IpAddr>, u32)> {
    let two = |at: usize| Some(u16::from_be_bytes([*b.get(at)?, *b.get(at + 1)?]));
    // Anything but "no error" and "no such name" is a failure of the server.
    if !matches!(two(2)? & 15, 0 | 3) {
        return None;
    }
    let mut at = 12;
    for _ in 0..two(4)? {
        at = skip(b, at)? + 4;
    }
    let (mut out, mut life) = (Vec::new(), 3600);
    for _ in 0..two(6)? {
        at = skip(b, at)?;
        let (kind, len) = (two(at)?, two(at + 8)? as usize);
        let ttl = (two(at + 4)? as u32) << 16 | two(at + 6)? as u32;
        let data = b.get(at + 10..at + 10 + len)?;
        match (kind, len) {
            (A, 4) => out.push(IpAddr::V4(Ipv4Addr::from(<[u8; 4]>::try_from(data).ok()?))),
            (AAAA, 16) => out.push(IpAddr::V6(Ipv6Addr::from(<[u8; 16]>::try_from(data).ok()?))),
            _ => {}
        }
        life = life.min(ttl);
        at += 10 + len;
    }
    Some((out, life))
}

/// Names of this computer and the local network are not for a server on the internet.
pub fn local(host: &str) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    !h.contains('.') || h.ends_with(".localhost") || h.ends_with(".local") || h.ends_with(".home.arpa")
}

#[cfg(windows)]
mod own {
    use super::*;
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    use windows::Win32::Networking::WinHttp::*;

    /// The server the user chose, and the addresses it gave. Empty: Windows looks them up.
    static SERVER: Mutex<String> = Mutex::new(String::new());
    static KNOWN: Mutex<Option<HashMap<String, (IpAddr, Instant)>>> = Mutex::new(None);

    pub fn choose(url: &str) {
        if let (Ok(mut s), Ok(mut k)) = (SERVER.lock(), KNOWN.lock()) {
            *s = url.into();
            *k = None;
        }
    }

    fn find(server: &str, host: &str) -> Option<IpAddr> {
        if let Some((ip, till)) = KNOWN.lock().ok()?.as_ref().and_then(|k| k.get(host).copied()) {
            if till > Instant::now() {
                return Some(ip);
            }
        }
        for kind in [A, AAAA] {
            let raw = crate::google::http_max("POST", server, "Content-Type: application/dns-message\r\nAccept: application/dns-message", &question(host, kind)?, 65_536).ok()?;
            let (all, life) = answer(&raw)?;
            if let Some(ip) = all.first() {
                let mut k = KNOWN.lock().ok()?;
                let k = k.get_or_insert_default();
                if k.len() > 500 {
                    k.clear();
                }
                k.insert(host.into(), (*ip, Instant::now() + Duration::from_secs(life.clamp(30, 3600) as u64)));
                return Some(*ip);
            }
        }
        None
    }

    /// Tell a request that has not been sent yet where its host is. False: nobody knows, or this Windows is too old to be
    /// told. Then it must not be sent, because Windows would ask without encryption.
    pub fn guide(request: *mut c_void, host: &str) -> bool {
        let Some(server) = SERVER.lock().ok().map(|s| s.clone()) else { return false };
        let host = host.to_ascii_lowercase();
        if server.is_empty() || local(&host) || host.parse::<IpAddr>().is_ok() || host == crate::store::host_of(&server).to_ascii_lowercase() {
            return true;
        }
        let Some(ip) = find(&server, &host) else { return false };
        // The name in the certificate is still that of the host. The documentation does not say whether the length counts
        // bytes or characters. It is given in bytes, with as many zeros behind it, so that both ways read the same text.
        let mut name: Vec<u8> = ip.to_string().encode_utf16().flat_map(u16::to_le_bytes).collect();
        let size = name.len();
        name.resize(size * 2 + 2, 0);
        // SAFETY: the request is open, and the text ends with a zero.
        unsafe { WinHttpSetOption(Some(request), WINHTTP_OPTION_RESOLUTION_HOSTNAME, Some(&name[..size])) }.is_ok()
    }
}
#[cfg(windows)]
pub use own::{choose, guide};

#[cfg(test)]
mod tests {
    use super::*;

    /// Asks the internet, so only on request: `--ignored`. A wrong address must not lead to the site after all.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn lewat_dns_terenkripsi() {
        let get = |u: &str| crate::google::http("GET", u, "", &[]).map(|b| b.len());
        choose("https://cloudflare-dns.com/dns-query");
        assert!(get("https://www.wikipedia.org/").unwrap() > 1000);
        assert!(get("https://github.com/favicon.ico").unwrap() > 100);
        assert!(get("https://tidak-ada-situs-ini.example/").is_err());
        choose("https://dns.invalid/dns-query");
        assert_eq!(get("https://www.wikipedia.org/"), Err("DNS".into()));
        choose("");
        assert!(get("https://www.wikipedia.org/").unwrap() > 1000);
    }

    #[test]
    fn tanya_jawab() {
        let q = question("contoh.id", A).unwrap();
        assert_eq!(&q[12..], b"\x06contoh\x02id\x00\x00\x01\x00\x01");
        assert!(question("a..b", A).is_none() && question(&"x".repeat(64), A).is_none());
        // An answer with an alias first; the names are pointers to the question.
        let mut b = q.clone();
        (b[2], b[3], b[7]) = (0x81, 0x80, 2);
        b.extend(b"\xc0\x0c\x00\x05\x00\x01\x00\x00\x00\x3c\x00\x02\xc0\x0c");
        b.extend(b"\xc0\x0c\x00\x01\x00\x01\x00\x00\x01\x2c\x00\x04\x01\x02\x03\x04");
        assert_eq!(answer(&b), Some((vec!["1.2.3.4".parse().unwrap()], 60)));
        for n in 0..b.len() {
            assert!(answer(&b[..n]).is_none()); // cut off anywhere: refused, never a crash
        }
        b[3] = 0x82; // the server failed
        assert!(answer(&b).is_none());
        assert!(local("printer.local") && local("localhost") && local("nas") && !local("contoh.id"));
    }
}
