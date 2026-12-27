//! Find in page. Chromium brings its own bar for this; WebKit only the search, so the bar is here.
use crate::engine::Web;
use crate::lang::tr;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject, Sel};
use objc2::{define_class, msg_send, sel, MainThreadOnly, Message};
use objc2_app_kit::*;
use objc2_foundation::*;
use objc2_web_kit::{WKFindConfiguration, WKFindResult};
use std::cell::RefCell;
use windows::host::mtm;

struct Bar {
    web: Retained<Web>,
    back: Retained<NSView>,
    field: Retained<NSSearchField>,
    news: Retained<NSTextField>,
    _hand: Retained<Hand>,
}

thread_local! {
    static OPEN: RefCell<Option<Bar>> = const { RefCell::new(None) };
    /// The last words, for the next page.
    static WORDS: RefCell<String> = const { RefCell::new(String::new()) };
}

const W: f64 = 372.0;
const H: f64 = 44.0;

define_class!(
    // SAFETY: a plain object on the main thread that the buttons and the text field call.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "GenniumFind"]
    #[ivars = ()]
    struct Hand;

    unsafe impl NSObjectProtocol for Hand {}

    unsafe impl NSControlTextEditingDelegate for Hand {
        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn command(&self, _c: &NSControl, _t: &NSTextView, what: Sel) -> bool {
            let (esc, enter) = (what == sel!(cancelOperation:), what == sel!(insertNewline:));
            if esc {
                shut();
            } else if enter {
                let back = NSEvent::modifierFlags_class().contains(NSEventModifierFlags::Shift);
                go(!back);
            }
            esc || enter
        }
    }
    unsafe impl NSTextFieldDelegate for Hand {}
    unsafe impl NSSearchFieldDelegate for Hand {}

    impl Hand {
        #[unsafe(method(controlTextDidChange:))]
        fn typed(&self, _n: &NSNotification) {
            go(true);
        }
        #[unsafe(method(genniumFind:))]
        fn press(&self, b: &NSSegmentedControl) {
            go(b.selectedSegment() == 1);
        }
        #[unsafe(method(genniumFindDone:))]
        fn done(&self, _b: Option<&NSObject>) {
            shut();
        }
    }
);

fn at(w: &Web) -> NSRect {
    let f = w.frame();
    // The content of the window counts downward.
    NSRect::new(NSPoint::new(f.origin.x + f.size.width - W - 14.0, f.origin.y + 10.0), NSSize::new(W, H))
}

/// Open the bar over this page, or go back to it.
pub fn open(w: &Web) {
    if OPEN.with_borrow(|o| o.as_ref().is_some_and(|b| !same(&b.web, w))) {
        shut();
    }
    if OPEN.with_borrow(|o| o.is_none()) {
        make(w);
    }
    let field = OPEN.with_borrow(|o| o.as_ref().map(|b| b.field.clone()));
    if let Some(f) = field {
        if let Some(win) = f.window() {
            win.makeFirstResponder(Some(&f));
        }
        // SAFETY: no sender is needed.
        unsafe { f.selectText(None) };
    }
}

fn make(w: &Web) {
    // SAFETY: on the main thread; `Hand` has the methods named here and lives as long as the bar.
    unsafe {
        let Some(over) = w.superview() else { return };
        let hand: Retained<Hand> = msg_send![super(Hand::alloc(mtm()).set_ivars(())), init];
        let back = NSView::initWithFrame(NSView::alloc(mtm()), at(w));
        back.setWantsLayer(true);
        if let Some(l) = back.layer() {
            // The colors of Gennium's own dialogs.
            let c = |rgb: u32| {
                let f = |s: u32| (rgb >> s & 255) as f64 / 255.0;
                NSColor::colorWithSRGBRed_green_blue_alpha(f(16), f(8), f(0), 1.0).CGColor()
            };
            let r = crate::app::EDIT_COLORS.get().1 .0; // red and blue the other way round
            let field = (r & 0xff) << 16 | r & 0xff00 | r >> 16 & 0xff;
            let line = if crate::engine::LOOK.get().0 { 0x4a4852 } else { 0xb4b2ba };
            let _: () = msg_send![&*l, setBackgroundColor: &*c(field)];
            let _: () = msg_send![&*l, setBorderColor: &*c(line)];
            let _: () = msg_send![&*l, setBorderWidth: 1.0f64];
            let _: () = msg_send![&*l, setCornerRadius: 12.0f64];
        }
        back.setAppearance(w.appearance().as_deref());
        let r = |x: f64, y: f64, w: f64, h: f64| NSRect::new(NSPoint::new(x, y), NSSize::new(w, h));
        let field = NSSearchField::initWithFrame(NSSearchField::alloc(mtm()), r(10.0, 9.0, 180.0, 26.0));
        field.setPlaceholderString(Some(&NSString::from_str(tr("Cari di halaman"))));
        field.setStringValue(&NSString::from_str(&WORDS.with_borrow(|w| w.clone())));
        field.setDelegate(Some(ProtocolObject::from_ref(&*hand)));
        let news = NSTextField::labelWithString(ns_string!(""), mtm());
        news.setFont(Some(&NSFont::systemFontOfSize(11.0)));
        news.setTextColor(Some(&NSColor::secondaryLabelColor()));
        news.setFrame(r(194.0, 14.0, 62.0, 16.0));
        let arrows: Vec<_> = [("chevron.up", tr("Cari sebelumnya")), ("chevron.down", tr("Cari berikutnya"))]
            .iter()
            .filter_map(|(n, t)| NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(n), Some(&NSString::from_str(t))))
            .collect();
        let step = NSSegmentedControl::segmentedControlWithImages_trackingMode_target_action(
            &NSArray::from_retained_slice(&arrows), NSSegmentSwitchTracking::Momentary, Some(&hand), Some(sel!(genniumFind:)), mtm(),
        );
        step.setFrame(r(256.0, 9.0, 60.0, 26.0));
        let done = NSButton::buttonWithTitle_target_action(&NSString::from_str(tr("Selesai")), Some(&hand), Some(sel!(genniumFindDone:)), mtm());
        done.setControlSize(NSControlSize::Small);
        done.sizeToFit();
        done.setFrame(r(318.0, 9.0, W - 322.0, 26.0));
        for v in [&**field as &NSView, &news, &step, &done] {
            back.addSubview(v);
        }
        over.addSubview(&back);
        OPEN.set(Some(Bar { web: w.retain(), back, field, news, _hand: hand }));
    }
}

/// Look for the next place, or the one before.
pub fn go(on: bool) {
    let Some((web, words, news)) = OPEN.with_borrow(|o| o.as_ref().map(|b| (b.web.clone(), b.field.stringValue(), b.news.clone()))) else { return };
    WORDS.set(words.to_string());
    if words.is_empty() {
        return news.setStringValue(ns_string!(""));
    }
    // SAFETY: on the main thread with live objects.
    unsafe {
        let how = WKFindConfiguration::new(mtm());
        how.setBackwards(!on);
        how.setWraps(true);
        let done = RcBlock::new(move |r: std::ptr::NonNull<WKFindResult>| {
            news.setStringValue(&NSString::from_str(if r.as_ref().matchFound() { "" } else { tr("Tidak ditemukan") }));
        });
        web.findString_withConfiguration_completionHandler(&words, Some(&how), &done);
    }
}

/// Close the bar and give the keyboard back to the page.
pub fn shut() {
    if let Some(b) = OPEN.take() {
        b.back.removeFromSuperview();
        if let Some(w) = b.web.window() {
            w.makeFirstResponder(Some(&b.web));
        }
    }
}

/// The page moved or changed its size.
pub fn follow(w: &Web) {
    OPEN.with_borrow(|o| o.iter().filter(|b| same(&b.web, w)).for_each(|b| b.back.setFrame(at(w))));
}

/// The page is no longer in front.
pub fn close(w: &Web) {
    if let Some(b) = OPEN.with_borrow_mut(|o| o.take_if(|b| same(&b.web, w))) {
        b.back.removeFromSuperview();
    }
}

fn same(a: &Web, b: &Web) -> bool {
    std::ptr::eq(a, b)
}
