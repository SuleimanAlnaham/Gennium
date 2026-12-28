//! HTTPS first: a website that is asked for without encryption is asked for with it, and opens without only when the user
//! says so. The engines report every page that is about to load; what becomes of it is decided here.
use crate::store::host_of;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::time::{Duration, Instant};

thread_local! {
    pub static ON: Cell<bool> = const { Cell::new(true) };
    /// Sites the user opened without encryption, until Gennium is closed.
    static PLAIN: RefCell<HashSet<String>> = RefCell::default();
}

/// The user opens the site of this address without encryption.
pub fn allow(url: &str) {
    PLAIN.with_borrow_mut(|p| p.insert(host_of(url).to_ascii_lowercase()));
}

/// Names on the internet. Devices at home and programs under development rarely have a certificate.
fn public(host: &str) -> bool {
    let last = host.rsplit('.').next().unwrap_or("");
    host.contains('.')
        && !last.bytes().all(|b| b.is_ascii_digit()) // the number of a computer
        && !["localhost", "local", "lan", "internal", "test"].contains(&last)
        && !host.ends_with(".home.arpa")
}

/// The same address with encryption. None: this one stays as it is.
pub fn lift(url: &str) -> Option<String> {
    let rest = url.get(..7).filter(|s| s.eq_ignore_ascii_case("http://")).map(|_| &url[7..])?;
    let site = rest.split(['/', '?', '#']).next()?;
    let host = site.trim_end_matches('.').to_ascii_lowercase();
    // Another port is another server, and nobody knows where the encrypted one listens.
    let stays = !ON.get() || site.contains([':', '@']) || !public(&host) || PLAIN.with_borrow(|p| p.contains(&host));
    (!stays).then(|| format!("https://{rest}"))
}

/// What to do with an address a page is about to open.
#[derive(Debug, PartialEq)]
pub enum Way {
    Stay,
    /// Open this one instead.
    Up(String),
    /// Encryption is not to be had: ask the user about this address.
    Plain(String),
}

/// How one page is getting on.
#[derive(Default)]
pub struct Climb {
    /// The address without encryption, while the one with it is being tried.
    from: RefCell<Option<String>>,
    /// The address without encryption of the site that is shown with it now.
    past: RefCell<Option<String>>,
    /// How often lately, and since when. A page may send the browser back by script, over and over.
    turns: Cell<(u32, Option<Instant>)>,
}

impl Climb {
    /// `sent`: the server of the page before sent us here.
    pub fn way(&self, url: &str, sent: bool) -> Way {
        if self.past.borrow().as_ref().is_some_and(|f| host_of(f) != host_of(url)) {
            self.past.take();
        }
        let Some(up) = lift(url) else {
            // On to somewhere else: from now on a failure is an ordinary one.
            if self.from.borrow().as_ref().is_some_and(|f| host_of(f) != host_of(url)) {
                self.from.take();
            }
            return Way::Stay;
        };
        let back = sent && self.from.borrow().as_ref().is_some_and(|f| host_of(f) == host_of(url));
        let (n, since) = match self.turns.get() {
            (n, Some(t)) if t.elapsed() < Duration::from_secs(10) => (n + 1, t),
            _ => (1, Instant::now()),
        };
        self.turns.set((n, Some(since)));
        if back || n > 6 {
            self.from.take();
            self.turns.take();
            return Way::Plain(url.into());
        }
        self.from.replace(Some(url.into()));
        Way::Up(up)
    }

    /// A page has appeared.
    pub fn arrived(&self) {
        if let Some(f) = self.from.take() {
            self.past.replace(Some(f));
        }
    }

    /// The address without encryption, when this page was asked for that way. Some sites answer with encryption, but with
    /// something else.
    pub fn without(&self) -> Option<String> {
        self.past.borrow().clone()
    }

    /// The page did not open, or takes too long. The address to ask the user about, when it was an attempt.
    pub fn failed(&self) -> Option<String> {
        self.from.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_addresses() {
        assert_eq!(lift("http://a.test.org/x?y#z").as_deref(), Some("https://a.test.org/x?y#z"));
        assert_eq!(lift("HTTP://A.example").as_deref(), Some("https://A.example"));
        let stay = [
            "https://a.example/", "http://192.168.1.1/", "http://[::1]/", "http://localhost/", "http://router/", "http://nas.local/", "http://a.lan./",
            "http://a.home.arpa/", "http://a.example:8080/", "http://user:pass@a.example/", "ftp://a.example/", "http:/", "", "é", "about:blank",
        ];
        for u in stay {
            assert_eq!(lift(u), None, "{u}");
        }
        allow("http://Lama.example/masuk");
        assert!(lift("http://lama.example/").is_none() && lift("http://baru.lama.example/").is_some());
        ON.set(false);
        assert_eq!(lift("http://a.example/"), None);
        ON.set(true);
    }

    #[test]
    fn up_and_back() {
        let c = Climb::default();
        assert_eq!(c.way("http://a.example/1", false), Way::Up("https://a.example/1".into()));
        assert_eq!(c.way("https://a.example/1", false), Way::Stay);
        // The site has no encryption, or insists on going without.
        assert_eq!(c.failed().as_deref(), Some("http://a.example/1"));
        assert_eq!(c.failed(), None);
        c.way("http://a.example/1", false);
        assert_eq!(c.way("http://a.example/2", true), Way::Plain("http://a.example/2".into()));
        // A second click is not the server's answer.
        c.way("http://a.example/1", false);
        assert_eq!(c.way("http://a.example/1", false), Way::Up("https://a.example/1".into()));
        c.arrived();
        assert_eq!((c.failed(), c.without().as_deref()), (None, Some("http://a.example/1")));
        c.way("https://a.example/2", false);
        assert!(c.without().is_some());
        c.way("https://b.example/", false);
        assert_eq!(c.without(), None);
        // From there to another site, which fails for reasons of its own.
        c.way("http://a.example/1", false);
        assert_eq!(c.way("https://b.example/", true), Way::Stay);
        assert_eq!(c.failed(), None);
    }

    #[test]
    fn a_page_that_keeps_going_back() {
        let c = Climb::default();
        let ways: Vec<bool> = (0..7).map(|_| { let w = c.way("http://a.example/", false); c.arrived(); matches!(w, Way::Plain(_)) }).collect();
        assert_eq!(ways, [false, false, false, false, false, false, true]);
    }
}
