//! Encrypted DNS. WebKit has no setting for it, but it can send its traffic through a proxy, and then the proxy looks up
//! the names. This one lives inside Gennium, listens on this computer only, and asks the chosen server over HTTPS.
//! It never falls back to ordinary DNS: when the server does not answer, the page does not open.
use crate::doh::{answer, local, question, A, AAAA};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2_foundation::*;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

struct Server {
    url: String,
    /// One session for all questions, so that the connection stays open between them.
    session: Retained<NSURLSession>,
    known: Mutex<HashMap<String, (Vec<IpAddr>, Instant)>>,
}
// SAFETY: NSURLSession may be used from any thread.
unsafe impl Send for Server {}
unsafe impl Sync for Server {}

impl Server {
    fn new(url: &str) -> Self {
        let how = NSURLSessionConfiguration::ephemeralSessionConfiguration();
        how.setTimeoutIntervalForRequest(8.0);
        Self { url: url.into(), session: NSURLSession::sessionWithConfiguration(&how), known: Default::default() }
    }

    fn ask(&self, host: &str, kind: u16) -> mpsc::Receiver<Option<Vec<u8>>> {
        let (tx, rx) = mpsc::channel();
        let (Some(q), Some(url)) = (question(host, kind), NSURL::URLWithString(&NSString::from_str(&self.url))) else { return rx };
        let r = NSMutableURLRequest::requestWithURL(&url);
        r.setHTTPMethod(ns_string!("POST"));
        for name in ["Content-Type", "Accept"] {
            r.setValue_forHTTPHeaderField(Some(ns_string!("application/dns-message")), &NSString::from_str(name));
        }
        r.setHTTPBody(Some(&NSData::with_bytes(&q)));
        let done = RcBlock::new(move |d: *mut NSData, a: *mut NSURLResponse, _e: *mut NSError| {
            // SAFETY: null or alive for the length of this call.
            let (d, a) = unsafe { (d.as_ref(), a.as_ref()) };
            let ok = a.and_then(|a| a.downcast_ref::<NSHTTPURLResponse>()).is_some_and(|a| a.statusCode() == 200);
            let _ = tx.send(d.filter(|_| ok).map(|d| d.to_vec()));
        });
        // SAFETY: the block has the declared shape, and what it holds may move to another thread.
        unsafe { self.session.dataTaskWithRequest_completionHandler(&r, &done) }.resume();
        rx
    }

    /// Both kinds of addresses, IPv4 first. Empty when the name does not exist or nobody answers.
    fn find(&self, host: &str) -> Vec<IpAddr> {
        let host = host.to_ascii_lowercase();
        if let Some((l, _)) = self.known.lock().unwrap().get(&host).filter(|k| k.1 > Instant::now()) {
            return l.clone();
        }
        let asked = [self.ask(&host, A), self.ask(&host, AAAA)];
        let got: Vec<_> = asked.iter().filter_map(|r| r.recv_timeout(Duration::from_secs(8)).ok().flatten()).filter_map(|b| answer(&b)).collect();
        let life = got.iter().map(|g| g.1).min().unwrap_or(0).clamp(30, 3600);
        let all: Vec<IpAddr> = got.into_iter().flat_map(|g| g.0).collect();
        if !all.is_empty() {
            let mut known = self.known.lock().unwrap();
            if known.len() > 2000 {
                known.clear();
            }
            known.insert(host, (all.clone(), Instant::now() + Duration::from_secs(life as u64)));
        }
        all
    }
}

fn reach(s: &Server, host: &str, port: u16) -> Option<TcpStream> {
    let all: Vec<SocketAddr> = match host.parse::<IpAddr>() {
        Ok(ip) => vec![(ip, port).into()],
        _ if local(host) => (host, port).to_socket_addrs().ok()?.collect(),
        _ => s.find(host).into_iter().map(|ip| (ip, port).into()).collect(),
    };
    all.iter().take(6).find_map(|a| TcpStream::connect_timeout(a, Duration::from_secs(5)).ok())
}

/// One connection of the web engine, by the rules of SOCKS 5.
fn serve(mut c: TcpStream, s: &Server) -> Option<()> {
    let _ = c.set_read_timeout(Some(Duration::from_secs(20)));
    let mut b = [0u8; 256];
    c.read_exact(&mut b[..2]).ok()?;
    let n = b[1] as usize;
    if b[0] != 5 {
        return None;
    }
    c.read_exact(&mut b[..n]).ok()?;
    c.write_all(&[5, 0]).ok()?; // no password
    c.read_exact(&mut b[..4]).ok()?;
    if b[1] != 1 {
        let _ = c.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]); // only outgoing connections
        return None;
    }
    let host = match b[3] {
        1 => {
            c.read_exact(&mut b[..4]).ok()?;
            Ipv4Addr::new(b[0], b[1], b[2], b[3]).to_string()
        }
        4 => {
            c.read_exact(&mut b[..16]).ok()?;
            Ipv6Addr::from(<[u8; 16]>::try_from(&b[..16]).ok()?).to_string()
        }
        _ => {
            c.read_exact(&mut b[..1]).ok()?;
            let n = b[0] as usize;
            c.read_exact(&mut b[..n]).ok()?;
            String::from_utf8(b[..n].to_vec()).ok()?
        }
    };
    c.read_exact(&mut b[..2]).ok()?;
    let Some(to) = reach(s, &host, u16::from_be_bytes([b[0], b[1]])) else {
        let _ = c.write_all(&[5, 4, 0, 1, 0, 0, 0, 0, 0, 0]); // host unreachable
        return None;
    };
    c.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).ok()?;
    let _ = (c.set_read_timeout(None), c.set_nodelay(true), to.set_nodelay(true));
    let (mut c2, mut to2) = (c.try_clone().ok()?, to.try_clone().ok()?);
    let back = small(move || {
        let _ = std::io::copy(&mut to2, &mut c2);
        let _ = c2.shutdown(Shutdown::Write);
    })?;
    let (mut c, mut to) = (c, to);
    let _ = std::io::copy(&mut c, &mut to);
    let _ = to.shutdown(Shutdown::Write);
    let _ = back.join();
    Some(())
}

/// A thread that only copies bytes needs little memory.
fn small(f: impl FnOnce() + Send + 'static) -> Option<std::thread::JoinHandle<()>> {
    std::thread::Builder::new().stack_size(128 * 1024).spawn(f).ok()
}

/// Start a proxy that asks `url`, and return its port. The same server is only started once.
pub fn start(url: &str) -> Option<u16> {
    static RUNNING: Mutex<Vec<(String, u16)>> = Mutex::new(Vec::new());
    let mut all = RUNNING.lock().ok()?;
    if let Some(r) = all.iter().find(|r| r.0 == url) {
        return Some(r.1);
    }
    let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok()?;
    let port = l.local_addr().ok()?.port();
    let s = Arc::new(Server::new(url));
    std::thread::spawn(move || {
        for c in l.incoming().flatten() {
            let s = s.clone();
            small(move || _ = serve(c, &s));
        }
    });
    all.push((url.into(), port));
    Some(port)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Through the proxy to a server on this computer, without the internet.
    #[test]
    fn lewat_proxy() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let to = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let mut b = [0; 4];
            c.read_exact(&mut b).unwrap();
            c.write_all(&b.map(|x| x + 1)).unwrap();
        });
        let mut c = TcpStream::connect(("127.0.0.1", start("https://uji.invalid/dns").unwrap())).unwrap();
        c.write_all(&[5, 1, 0]).unwrap();
        let mut b = [0; 2];
        c.read_exact(&mut b).unwrap();
        assert_eq!(b, [5, 0]);
        c.write_all(&[&[5, 1, 0, 3, 9][..], b"localhost", &to.to_be_bytes()].concat()).unwrap();
        let mut b = [0; 10];
        c.read_exact(&mut b).unwrap();
        assert_eq!(b[1], 0);
        c.write_all(&[1, 2, 3, 4]).unwrap();
        let mut b = Vec::new();
        c.read_to_end(&mut b).unwrap();
        assert_eq!(b, [2, 3, 4, 5]);
    }
}
