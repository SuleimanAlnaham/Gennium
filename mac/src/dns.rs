//! Questions to a DNS server over HTTPS, through NSURLSession; see `src/socks.rs`.
use crate::doh::question;
pub use crate::socks::start;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2_foundation::*;
use std::sync::mpsc;

/// The connection to one server.
pub struct Line {
    url: String,
    /// One session for all questions, so that the connection stays open between them.
    session: Retained<NSURLSession>,
}
// SAFETY: NSURLSession may be used from any thread.
unsafe impl Send for Line {}
unsafe impl Sync for Line {}

impl Line {
    pub fn new(url: &str) -> Self {
        let how = NSURLSessionConfiguration::ephemeralSessionConfiguration();
        how.setTimeoutIntervalForRequest(8.0);
        Self { url: url.into(), session: NSURLSession::sessionWithConfiguration(&how) }
    }

    pub fn ask(&self, host: &str, kind: u16) -> mpsc::Receiver<Option<Vec<u8>>> {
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
}
