//! The bar for finding words on a page.
use crate::lang::tr;
use gtk4::prelude::*;
use gtk4::{self as gtk, gdk, glib};
use std::cell::RefCell;
use webkit6::prelude::*;
use webkit6::{FindOptions, WebView};
use windows::host;
use windows::Win32::Foundation::{HWND, RECT};

const W: i32 = 380;
const H: i32 = 46;

struct Bar {
    web: WebView,
    host: HWND,
    back: gtk::Box,
    field: gtk::Entry,
    news: gtk::Label,
    heard: Vec<glib::SignalHandlerId>,
}

thread_local! {
    static OPEN: RefCell<Option<Bar>> = const { RefCell::new(None) };
    /// What was looked for last; the next bar starts with it.
    static WORDS: RefCell<String> = const { RefCell::new(String::new()) };
}

fn at(page: RECT) -> RECT {
    let k = host::scale();
    let (w, h) = ((W as f64 * k) as i32, (H as f64 * k) as i32);
    let (right, top) = (page.right - (14.0 * k) as i32, page.top + (10.0 * k) as i32);
    RECT { left: right - w, top, right, bottom: top + h }
}

/// Open the bar over this page, or go back to it.
pub fn open(h: HWND, w: &WebView, page: RECT) {
    if OPEN.with_borrow(|o| o.as_ref().is_some_and(|b| b.web != *w)) {
        shut();
    }
    if OPEN.with_borrow(|o| o.is_none()) {
        make(h, w, page);
    }
    if let Some(f) = OPEN.with_borrow(|o| o.as_ref().map(|b| b.field.clone())) {
        f.grab_focus();
        f.select_region(0, -1);
    }
}

fn make(h: HWND, w: &WebView, page: RECT) {
    let back = gtk::Box::builder().spacing(4).build();
    back.add_css_class("gennium-bar");
    let field = gtk::Entry::builder().placeholder_text(tr("Cari di halaman")).hexpand(true).text(WORDS.with_borrow(|w| w.clone())).build();
    let news = gtk::Label::new(None);
    let button = |icon: &str, hint: &str, f: fn()| {
        let b = gtk::Button::builder().icon_name(icon).tooltip_text(hint).has_frame(false).build();
        b.connect_clicked(move |_| f());
        b
    };
    back.append(&field);
    back.append(&news);
    back.append(&button("go-up-symbolic", tr("Cari sebelumnya"), || _ = go(false)));
    back.append(&button("go-down-symbolic", tr("Cari berikutnya"), || _ = go(true)));
    back.append(&button("window-close-symbolic", tr("Selesai"), shut));
    field.connect_changed(|_| _ = go(true));
    let k = gtk::EventControllerKey::new();
    k.set_propagation_phase(gtk::PropagationPhase::Capture);
    k.connect_key_pressed(|_, k, _, m| {
        match k {
            gdk::Key::Escape => shut(),
            gdk::Key::Return | gdk::Key::KP_Enter => _ = go(!m.contains(gdk::ModifierType::SHIFT_MASK)),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    back.add_controller(k);
    let mut heard = vec![];
    if let Some(c) = w.find_controller() {
        let (a, b) = (news.clone(), news.clone());
        heard.push(c.connect_found_text(move |_, n| a.set_text(&if n > 0 && n < 1000 { n.to_string() } else { String::new() })));
        heard.push(c.connect_failed_to_find_text(move |_| b.set_text(tr("Tidak ditemukan"))));
    }
    host::embed(h, back.upcast_ref(), at(page));
    OPEN.set(Some(Bar { web: w.clone(), host: h, back, field, news, heard }));
}

/// Look for the next place, or the one before. False when no bar is open.
pub fn go(on: bool) -> bool {
    let Some((web, words, news)) = OPEN.with_borrow(|o| o.as_ref().map(|b| (b.web.clone(), b.field.text().to_string(), b.news.clone()))) else { return false };
    let Some(c) = web.find_controller() else { return false };
    let new = WORDS.replace(words.clone()) != words;
    if words.is_empty() {
        c.search_finish();
        news.set_text("");
        return true;
    }
    if new || c.search_text().is_none() {
        c.search(&words, (FindOptions::CASE_INSENSITIVE | FindOptions::WRAP_AROUND).bits(), 1000);
    } else if on {
        c.search_next();
    } else {
        c.search_previous();
    }
    true
}

fn put_away(b: Bar) {
    if let Some(c) = b.web.find_controller() {
        c.search_finish();
        b.heard.into_iter().for_each(|h| c.disconnect(h));
    }
    host::remove(b.host, b.back.upcast_ref());
}

/// Close the bar and give the keyboard back to the page.
pub fn shut() {
    if let Some(b) = OPEN.take() {
        b.web.grab_focus();
        put_away(b);
    }
}

/// The page moved or changed its size.
pub fn follow(w: &WebView, page: RECT) {
    OPEN.with_borrow(|o| o.iter().filter(|b| b.web == *w).for_each(|b| host::embed(b.host, b.back.upcast_ref(), at(page))));
}

/// The page is no longer in front.
pub fn close(w: &WebView) {
    if let Some(b) = OPEN.with_borrow_mut(|o| o.take_if(|b| b.web == *w)) {
        put_away(b);
    }
}
