//! Questions to a DNS server over HTTPS, through libsoup; see `src/socks.rs`.
use crate::doh::question;
pub use crate::socks::start;
use gtk4::glib;
use gtk4::prelude::*;
use soup::prelude::*;
use std::sync::mpsc;

/// The connection to one server. It has a thread of its own, so that it stays open between the questions.
pub struct Line {
    url: String,
    at: glib::MainContext,
}

impl Line {
    pub fn new(url: &str) -> Self {
        let at = glib::MainContext::new();
        let own = at.clone();
        std::thread::spawn(move || _ = own.with_thread_default(|| glib::MainLoop::new(Some(&own), false).run()));
        Self { url: url.into(), at }
    }

    pub fn ask(&self, host: &str, kind: u16) -> mpsc::Receiver<Option<Vec<u8>>> {
        thread_local!(static SESSION: soup::Session = {
            let s = soup::Session::new();
            s.set_timeout(8);
            s
        });
        let (tx, rx) = mpsc::channel();
        let Some(q) = question(host, kind) else { return rx };
        let url = self.url.clone();
        self.at.spawn_from_within(move || async move {
            let Ok(m) = soup::Message::new("POST", &url) else { return };
            let _ = m.request_headers().map(|h| h.append("Accept", "application/dns-message"));
            m.set_request_body_from_bytes(Some("application/dns-message"), Some(&glib::Bytes::from(&q)));
            let r = SESSION.with(|s| s.send_and_read_future(&m, glib::Priority::DEFAULT)).await;
            let _ = tx.send(r.ok().filter(|_| m.property::<u32>("status-code") == 200).map(|b| b.to_vec()));
        });
        rx
    }
}
