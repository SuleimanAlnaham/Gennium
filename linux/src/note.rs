//! Notifications from websites and from Gennium, shown by the desktop. The same functions as `src/note.rs`.
use crate::app::{post, Ev};
use gtk4::prelude::*;
use gtk4::{gio, glib};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::HWND;

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
/// Older ones stay on the screen, but clicking them no longer opens their tab.
const KEEP: usize = 60;

struct Note {
    n: usize,
    /// The number the desktop gave it.
    id: u32,
    tag: String,
    from: From,
}

thread_local! {
    static NOTES: RefCell<Vec<Note>> = const { RefCell::new(Vec::new()) };
    static NEXT: Cell<usize> = const { Cell::new(0) };
    static BUS: RefCell<Option<gio::DBusConnection>> = const { RefCell::new(None) };
}

/// Who made a notification, and so who hears what became of it.
pub enum From {
    /// A page in this tab, with the number it gave the notification.
    Page(u64, crate::engine::Page, String),
    /// Gennium itself, about a downloaded file or anything else.
    Own(Option<PathBuf>),
}

impl From {
    fn tell(&self, what: &str) {
        if let From::Page(_, p, k) = self {
            p.note(k, what);
        }
    }
}

/// Where a click leads.
pub enum Goal {
    Tab(u64),
    File(PathBuf),
    Gennium,
}

/// What is to be shown.
pub struct Message {
    pub from: From,
    pub origin: String,
    pub title: String,
    pub body: String,
    pub tag: String,
    pub silent: bool,
}

/// The connection to the desktop, which also reports clicks. None: there is nobody who shows notifications.
fn bus() -> Option<gio::DBusConnection> {
    if let Some(b) = BUS.with_borrow(|b| b.clone()) {
        return Some(b);
    }
    let b = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
    let hear = |signal: &str, clicked: bool| {
        #[allow(deprecated)] // the newer way ends with the value it returns; this lasts as long as Gennium
        b.signal_subscribe(Some(NAME), Some(NAME), Some(signal), Some(PATH), None, gio::DBusSignalFlags::NONE, move |_, _, _, _, _, v| {
            let Some(id) = v.child_value(0).get::<u32>() else { return };
            if let Some(n) = NOTES.with_borrow(|l| l.iter().find(|n| n.id == id).map(|n| n.n)) {
                post(Ev::NoteAnswer(n, clicked));
            }
        });
    };
    hear("ActionInvoked", true);
    hear("NotificationClosed", false);
    BUS.set(Some(b.clone()));
    Some(b)
}

/// The desktop has no notifications.
pub fn off(_dir: &Path) -> bool {
    let Some(b) = bus() else { return true };
    b.call_sync(Some(NAME), PATH, NAME, "GetCapabilities", None, None, gio::DBusCallFlags::NONE, 1000, gio::Cancellable::NONE).is_err()
}

fn plain(s: &str, max: usize) -> String {
    s.chars().filter(|c| !c.is_control() || *c == '\n').take(max).collect()
}

/// `icon`: the site's saved logo, if there is one.
pub fn show(_hwnd: HWND, _dir: &Path, m: Message, host: &str, icon: Option<&Path>) -> windows::core::Result<()> {
    let e = |t: String| windows::core::Error::new(t);
    let b = bus().ok_or_else(|| e(NAME.into()))?;
    let n = NEXT.get() + 1;
    NEXT.set(n);
    // A message with the same tag from the same site replaces the previous one.
    let tag = if m.tag.is_empty() { String::new() } else { format!("{} {}", m.origin, m.tag) };
    let old = NOTES.with_borrow_mut(|l| l.iter().position(|o| !tag.is_empty() && o.tag == tag).map(|i| l.remove(i)));
    old.iter().for_each(|o| o.from.tell("close"));
    let hints = glib::VariantDict::new(None);
    hints.insert("desktop-entry", crate::shell::ID);
    hints.insert("suppress-sound", m.silent);
    if let Some(i) = icon.filter(|i| i.exists()) {
        hints.insert("image-path", i.to_string_lossy().as_ref());
    }
    // The text may contain marks for bold and links, so what a site writes is taken literally.
    let body = [plain(host, 100), plain(&m.body, 600)].iter().filter(|t| !t.is_empty()).map(|t| glib::markup_escape_text(t).to_string()).collect::<Vec<_>>().join("\n");
    let what = (crate::look::NAME, old.map_or(0, |o| o.id), crate::shell::ID, plain(&m.title, 200), body, vec!["default", ""], hints, -1i32).to_variant();
    let r = b.call_sync(Some(NAME), PATH, NAME, "Notify", Some(&what), None, gio::DBusCallFlags::NONE, 2000, gio::Cancellable::NONE).map_err(|x| e(x.message().into()))?;
    let id = r.child_value(0).get::<u32>().unwrap_or(0);
    m.from.tell("show");
    NOTES.with_borrow_mut(|l| {
        if l.len() >= KEEP {
            l.remove(0);
        }
        l.push(Note { n, id, tag, from: m.from });
    });
    Ok(())
}

/// Take the matching notifications off the screen.
fn close(which: impl Fn(&Note) -> bool) {
    let gone: Vec<Note> = NOTES.with_borrow_mut(|l| {
        let (gone, stay) = std::mem::take(l).into_iter().partition(|n| which(n));
        *l = stay;
        gone
    });
    let bus = BUS.with_borrow(|b| b.clone());
    for g in &gone {
        if let Some(b) = &bus {
            b.call(Some(NAME), PATH, NAME, "CloseNotification", Some(&(g.id,).to_variant()), None, gio::DBusCallFlags::NONE, 1000, gio::Cancellable::NONE, |_| ());
        }
        g.from.tell("close");
    }
}

/// The page itself withdrew this one.
pub fn withdraw(tab: u64, key: &str) {
    close(|n| matches!(&n.from, From::Page(t, _, k) if *t == tab && k == key));
}

/// The answer from the desktop, and what to open when the notification was clicked.
pub fn answer(n: usize, clicked: bool) -> Option<Goal> {
    let o = NOTES.with_borrow_mut(|l| l.iter().position(|o| o.n == n).map(|i| l.remove(i)))?;
    o.from.tell(if clicked { "click" } else { "close" });
    clicked.then_some(match o.from {
        From::Page(t, ..) => Goal::Tab(t),
        From::Own(Some(f)) => Goal::File(f),
        From::Own(None) => Goal::Gennium,
    })
}

/// Without Gennium a click would do nothing, so nothing stays behind.
pub fn clear() {
    close(|_| true);
}

/// `https://example.com` from a full address.
pub fn origin(url: &str) -> Option<&str> {
    let start = url.find("://")? + 3;
    let end = url[start..].find(['/', '?', '#']).map_or(url.len(), |i| start + i);
    (end > start && url.starts_with("http")).then_some(&url[..end])
}
