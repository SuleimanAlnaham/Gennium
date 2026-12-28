//! The GTK side: windows, the widget Gennium draws on, text boxes, and the events they hand to the application.
//! Everything here runs on the main thread; only `later` may be called from another one.
//!
//! A program does not learn where its window is on the screen under Wayland. So positions "on the screen" are counted from
//! the top left of the main window, and menus are popovers of that window, which the system keeps on the screen.
use crate::base::{HDC, HWND, POINT, RECT};
use crate::keyboard::{self, *};
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use gtk4::{gdk, gio, glib, graphene, gsk};
use gtk4::{self as gtk};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// What happened. Positions are pixels from the top left of the window's content.
pub enum Event {
    Paint(HWND, HDC),
    /// The size changed, or the window was minimized (`true`) or came back.
    Size(bool),
    /// This window has the keyboard now, or lost it.
    Active(HWND, bool),
    Dpi(u32),
    /// Dark or light mode of the system changed.
    Theme,
    /// Button 0 is the left one, 1 the middle one, 2 the right one. Last: how many clicks in a row.
    Down(HWND, i32, i32, u8, i32),
    Up(HWND, i32, i32),
    Move(HWND, i32, i32, bool),
    Leave(HWND),
    /// 120 for one notch of a mouse wheel.
    Wheel(i32),
    /// The side buttons of a mouse: back, or forward.
    Side(bool),
    /// A key, before anything else sees it: the window or box with the focus. Answer `true` to keep it.
    Before(HWND, u16),
    /// A key nobody else wanted.
    Key(HWND, u16),
    /// The text in a box was changed by the user.
    Typed(HWND),
    /// A text box got or lost the focus.
    Focus(HWND, bool),
    /// Enter, Esc, or an arrow key in a text box. Answer `true` when it is taken care of.
    EditKey(HWND, u16),
    /// A click on a text box that does not have the focus yet, and a right click on one.
    EditClick(HWND),
    EditMenu(HWND),
    /// A click outside the window that has captured the mouse.
    Outside(HWND),
    Timer(HWND, usize),
    /// Sent with `PostMessageW`.
    Posted(HWND, u32, usize, isize),
    Close(HWND),
    /// The window left full screen, for whatever reason.
    FullEnd,
    /// The main window is gone.
    Gone,
}

pub type Proc = fn(Event) -> bool;

pub(crate) enum Kind {
    Main(gtk::Window),
    Panel(gtk::Popover),
    Field(gtk::Text),
}

pub(crate) struct Win {
    pub id: isize,
    pub kind: Kind,
    /// What it is drawn on, or for a text box what it lies on.
    pub stage: Stage,
    /// Place of a panel, counted from the main window.
    pub frame: Cell<RECT>,
    /// The input method holds letters that are not finished yet.
    pub composing: Rc<Cell<bool>>,
    /// The letters of a text box that Gennium marked, and what the user had touched last by then.
    pub marked: Cell<Option<(i32, i32, Option<Instant>)>>,
}

thread_local! {
    pub(crate) static WINS: RefCell<HashMap<isize, Rc<Win>>> = RefCell::default();
    static NEXT: Cell<isize> = const { Cell::new(1) };
    static PROC: Cell<Option<Proc>> = const { Cell::new(None) };
    static TIMERS: RefCell<HashMap<(isize, usize), glib::SourceId>> = RefCell::default();
    pub(crate) static CAPTURE: Cell<isize> = const { Cell::new(0) };
    static SCALE: Cell<f64> = const { Cell::new(0.0) };
    static WHEEL: Cell<f64> = const { Cell::new(0.0) };
    static HELD: Cell<gdk::ModifierType> = const { Cell::new(gdk::ModifierType::empty()) };
    /// Where the mouse was last seen.
    pub(crate) static MOUSE: Cell<POINT> = const { Cell::new(POINT { x: 0, y: 0 }) };
    /// The window follows the mouse as soon as it moves.
    static PULL: Cell<bool> = const { Cell::new(false) };
    /// The last press of a button: for moving the window, and for counting clicks.
    static PRESS: RefCell<Option<(gdk::Event, u32, i32, POINT)>> = const { RefCell::new(None) };
    /// Smallest size of the main window in points.
    static LEAST: Cell<(i32, i32)> = const { Cell::new((480, 360)) };
    static LOOK: RefCell<(u32, u32, Option<gtk::CssProvider>)> = const { RefCell::new((0, 0, None)) };
    /// The text of a box is being changed by the program.
    pub(crate) static QUIET: Cell<bool> = const { Cell::new(false) };
    /// When the user last touched the mouse or the keyboard.
    pub(crate) static TOUCHED: Cell<Option<Instant>> = const { Cell::new(None) };
    static ASLEEP: Cell<bool> = const { Cell::new(false) };
    static FULL: Cell<bool> = const { Cell::new(false) };
}

/// The main window is always the first one made.
pub const MAIN: isize = 1;

pub fn hwnd(id: isize) -> HWND {
    HWND(id as *mut c_void)
}

pub(crate) fn win(h: HWND) -> Option<Rc<Win>> {
    WINS.with_borrow(|w| w.get(&(h.0 as isize)).cloned())
}

pub fn main_widget() -> Option<gtk::Window> {
    match &win(hwnd(MAIN))?.kind {
        Kind::Main(w) => Some(w.clone()),
        _ => None,
    }
}

pub fn tell(e: Event) -> bool {
    PROC.get().is_some_and(|p| p(e))
}

pub fn listen(p: Proc) {
    PROC.set(Some(p));
}

pub(crate) fn held() -> gdk::ModifierType {
    HELD.get()
}

/// How long the user has not touched the mouse or keyboard over this window, in milliseconds.
pub fn idle_ms() -> u32 {
    TOUCHED.get().map_or(u32::MAX, |t| t.elapsed().as_millis().min(u32::MAX as u128) as u32)
}

/// Pixels per point on the screen of the main window.
pub fn scale() -> f64 {
    match SCALE.get() {
        k if k > 0.0 => k,
        _ => gdk::Display::default().and_then(|d| d.monitors().item(0)).and_downcast::<gdk::Monitor>().map_or(1.0, |m| m.scale()),
    }
}

pub fn dpi() -> u32 {
    (96.0 * scale()).round() as u32
}

fn px(v: f64) -> i32 {
    v.round() as i32
}

pub(crate) fn size_of(w: &Win) -> (i32, i32) {
    let k = scale();
    (px(w.stage.width() as f64 * k), px(w.stage.height() as f64 * k))
}

/// Width and height of the screen the main window is on, in pixels.
pub(crate) fn screen() -> (i32, i32) {
    let k = scale();
    let on = main_widget().and_then(|w| w.surface()).and_then(|s| s.display().monitor_at_surface(&s));
    let on = on.or_else(|| gdk::Display::default()?.monitors().item(0).and_downcast::<gdk::Monitor>());
    on.map_or((1920, 1080), |m| (px(m.geometry().width() as f64 * k), px(m.geometry().height() as f64 * k)))
}

// ---- the widget everything lies on ----

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Stage {
        pub id: Cell<isize>,
        /// Text boxes and web pages, with their places in pixels.
        pub parts: RefCell<Vec<(gtk::Widget, RECT)>>,
        /// The size a panel asks for, in points.
        pub want: Cell<(i32, i32)>,
        pub seen: Cell<(i32, i32)>,
        pub busy: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Stage {
        const NAME: &'static str = "GenniumStage";
        type Type = super::Stage;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Stage {
        fn dispose(&self) {
            for (w, _) in self.parts.take() {
                w.unparent();
            }
            while let Some(c) = self.obj().first_child() {
                c.unparent();
            }
        }
    }

    impl WidgetImpl for Stage {
        fn measure(&self, o: gtk::Orientation, _for: i32) -> (i32, i32, i32, i32) {
            let (w, h) = if self.id.get() == MAIN { LEAST.get() } else { self.want.get() };
            let n = if o == gtk::Orientation::Horizontal { w } else { h };
            (n, n, -1, -1)
        }

        fn size_allocate(&self, w: i32, h: i32, _line: i32) {
            if self.id.get() == MAIN && self.seen.replace((w, h)) != (w, h) {
                self.busy.set(true);
                tell(Event::Size(false));
                self.busy.set(false);
            }
            let k = 1.0 / scale();
            for (c, r) in self.parts.borrow().iter().filter(|p| p.0.is_visible()) {
                let (x, mut y) = (r.left as f64 * k, r.top as f64 * k);
                let (mut w, mut h) = (((r.right - r.left) as f64 * k).round() as i32, ((r.bottom - r.top) as f64 * k).round() as i32);
                // A text box may need more height than it is given; it stays on the same middle line.
                let need = c.measure(gtk::Orientation::Vertical, -1).0;
                if need > h {
                    y -= (need - h) as f64 / 2.0;
                    h = need;
                }
                w = w.max(c.measure(gtk::Orientation::Horizontal, -1).0);
                c.allocate(w, h.max(0), -1, Some(gsk::Transform::new().translate(&graphene::Point::new(x as f32, y as f32))));
            }
            // Popovers follow their window.
            let mut c = self.obj().first_child();
            while let Some(w) = c {
                if let Some(p) = w.downcast_ref::<gtk::Popover>() {
                    p.present();
                }
                c = w.next_sibling();
            }
        }

        fn snapshot(&self, s: &gtk::Snapshot) {
            let o = self.obj();
            let (w, h) = (o.width() as f32, o.height() as f32);
            if w < 1.0 || h < 1.0 {
                return;
            }
            let c = s.append_cairo(&graphene::Rect::new(0.0, 0.0, w, h));
            let k = 1.0 / scale();
            c.scale(k, k);
            tell(Event::Paint(hwnd(self.id.get()), HDC(c.to_raw_none() as *mut c_void)));
            drop(c);
            for (c, _) in self.parts.borrow().iter() {
                o.snapshot_child(c, s);
            }
        }
    }
}

glib::wrapper! {
    pub struct Stage(ObjectSubclass<imp::Stage>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Stage {
    fn new(id: isize) -> Self {
        let s: Self = glib::Object::new();
        s.imp().id.set(id);
        s.set_focusable(true);
        s.set_overflow(gtk::Overflow::Hidden);
        s.listen();
        s
    }

    fn hwnd(&self) -> HWND {
        hwnd(self.imp().id.get())
    }

    /// Give a widget its place, which may be the first time it gets one.
    pub fn put(&self, w: &gtk::Widget, r: RECT) {
        let mut p = self.imp().parts.borrow_mut();
        match p.iter_mut().find(|p| p.0 == *w) {
            Some(p) if p.1 == r => return,
            Some(p) => p.1 = r,
            None => {
                w.set_parent(self);
                p.push((w.clone(), r));
            }
        }
        drop(p);
        if !self.imp().busy.get() {
            self.queue_allocate();
        }
    }

    pub fn take(&self, w: &gtk::Widget) {
        let mut p = self.imp().parts.borrow_mut();
        if let Some(i) = p.iter().position(|p| p.0 == *w) {
            p.remove(i);
            drop(p);
            w.unparent();
        }
    }

    /// The part at this point, in points.
    fn part_at(&self, x: f64, y: f64) -> Option<gtk::Widget> {
        let hit = self.pick(x, y, gtk::PickFlags::DEFAULT)?;
        self.imp().parts.borrow().iter().map(|p| &p.0).find(|p| hit == **p || hit.is_ancestor(*p)).cloned()
    }

    /// The place of an event on this widget, in points.
    fn at(&self, e: &gdk::Event) -> Option<(f64, f64)> {
        let (x, y) = e.position()?;
        let n = self.native()?;
        if n.surface() != e.surface() {
            return None;
        }
        let (dx, dy) = n.surface_transform();
        let p = n.compute_point(self, &graphene::Point::new((x - dx) as f32, (y - dy) as f32))?;
        Some((p.x() as f64, p.y() as f64))
    }

    fn listen(&self) {
        let c = gtk::EventControllerLegacy::new();
        c.connect_event(glib::clone!(#[weak(rename_to = me)] self, #[upgrade_or] glib::Propagation::Proceed, move |_, e| me.mouse(e)));
        self.add_controller(c);
        let c = gtk::EventControllerMotion::new();
        c.connect_leave(glib::clone!(#[weak(rename_to = me)] self, move |_| {
            tell(Event::Leave(me.hwnd()));
        }));
        self.add_controller(c);
        let c = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        c.connect_scroll(glib::clone!(#[weak(rename_to = me)] self, #[upgrade_or] glib::Propagation::Proceed, move |c, _dx, dy| {
            if c.current_event().and_then(|e| me.at(&e)).is_some_and(|(x, y)| me.part_at(x, y).is_some()) {
                return glib::Propagation::Proceed;
            }
            // One notch scrolls 90 points; a trackpad moves the page exactly as far as the fingers.
            let d = if c.unit() == gdk::ScrollUnit::Surface { -dy * 120.0 / 90.0 } else { -dy * 120.0 };
            let all = WHEEL.get() + d;
            WHEEL.set(all.fract());
            if all.trunc() != 0.0 {
                tell(Event::Wheel(all.trunc() as i32));
            }
            glib::Propagation::Stop
        }));
        self.add_controller(c);
        let c = gtk::EventControllerKey::new();
        c.connect_key_pressed(glib::clone!(#[weak(rename_to = me)] self, #[upgrade_or] glib::Propagation::Proceed, move |_, k, code, _| {
            if !me.is_focus() {
                return glib::Propagation::Proceed;
            }
            tell(Event::Key(me.hwnd(), virtual_key(&me, k, code)));
            glib::Propagation::Stop
        }));
        self.add_controller(c);
    }

    fn mouse(&self, e: &gdk::Event) -> glib::Propagation {
        const ON: glib::Propagation = glib::Propagation::Proceed;
        let Some((x, y)) = self.at(e) else { return ON };
        let k = scale();
        let p = POINT { x: (x * k).floor() as i32, y: (y * k).floor() as i32 };
        let h = self.hwnd();
        match e.event_type() {
            gdk::EventType::MotionNotify => {
                let left = e.modifier_state().contains(gdk::ModifierType::BUTTON1_MASK);
                if left && pulled(e, p) {
                    return ON;
                }
                if !left && self.part_at(x, y).is_some() {
                    tell(Event::Leave(h));
                } else {
                    tell(Event::Move(h, p.x, p.y, left));
                }
                ON
            }
            gdk::EventType::ButtonPress => {
                if self.part_at(x, y).is_some() {
                    return ON;
                }
                let b = e.downcast_ref::<gdk::ButtonEvent>().map_or(1, |b| b.button());
                let which = match b {
                    1 => 0,
                    2 => 1,
                    3 => 2,
                    _ => return ON,
                };
                PULL.set(false);
                let old = PRESS.take();
                let near = |q: POINT| (p.x - q.x).abs().max((p.y - q.y).abs()) as f64 <= 6.0 * k;
                let n = match old {
                    Some((o, t, n, q)) if e.time().wrapping_sub(t) < 400 && near(q) && o.downcast_ref::<gdk::ButtonEvent>().is_some_and(|o| o.button() == b) => n + 1,
                    _ => 1,
                };
                PRESS.set(Some((e.clone(), e.time(), n, p)));
                // As under Windows, a click on a menu does not take the keyboard away from a text box.
                if self.imp().id.get() == MAIN && focus() != h {
                    self.grab_focus();
                }
                tell(Event::Down(h, p.x, p.y, which, n));
                glib::Propagation::Stop
            }
            gdk::EventType::ButtonRelease => {
                PULL.set(false);
                if self.part_at(x, y).is_some() && PRESS.with_borrow(|p| p.is_none()) {
                    return ON;
                }
                if e.downcast_ref::<gdk::ButtonEvent>().is_some_and(|b| b.button() <= 3) {
                    tell(Event::Up(h, p.x, p.y));
                }
                ON
            }
            _ => ON,
        }
    }
}

/// The mouse above a menu. Whenever the main window arranges its parts, GTK moves the mouse there in thought, also when it
/// is above a menu, and the next click would go to what lies below. So the window looks first at where an event really is.
fn above(e: &gdk::Event) -> glib::Propagation {
    use gdk::EventType::*;
    if !matches!(e.event_type(), MotionNotify | ButtonPress | ButtonRelease) {
        return glib::Propagation::Proceed;
    }
    let all: Vec<_> = WINS.with_borrow(|w| w.values().filter(|w| matches!(w.kind, Kind::Panel(_))).cloned().collect());
    let Some(w) = all.iter().find(|w| matches!(&w.kind, Kind::Panel(p) if p.is_visible() && p.surface() == e.surface())) else { return glib::Propagation::Proceed };
    if let Some(part) = w.stage.at(e).and_then(|(x, y)| w.stage.part_at(x, y)) {
        if e.event_type() == ButtonPress && !part.has_focus() {
            part.grab_focus();
        }
        return glib::Propagation::Proceed;
    }
    _ = w.stage.mouse(e);
    glib::Propagation::Stop
}

fn virtual_key(w: &impl IsA<gtk::Widget>, k: gdk::Key, code: u32) -> u16 {
    let all = w.display().map_keycode(code).unwrap_or_default();
    let plain: Vec<gdk::Key> = all.iter().filter(|a| a.0.level() == 0).map(|a| a.1).collect();
    keyboard::from_key(k, &plain).0
}

// ---- windows ----

fn enlist(id: isize, kind: Kind, stage: Stage, frame: RECT) -> HWND {
    WINS.with_borrow_mut(|w| w.insert(id, Rc::new(Win { id, kind, stage, frame: Cell::new(frame), composing: Default::default(), marked: Cell::new(None) })));
    hwnd(id)
}

fn next() -> isize {
    NEXT.replace(NEXT.get() + 1)
}

/// The main window. Gennium draws its title bar and its buttons itself.
pub fn main_window(w: i32, h: i32, icon: &str) -> HWND {
    let id = next();
    let stage = Stage::new(id);
    let win = gtk::Window::builder().default_width(w).default_height(h).child(&stage).icon_name(icon).build();
    win.add_css_class("gennium");
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    bar.set_visible(false);
    win.set_titlebar(Some(&bar));
    win.connect_close_request(|_| {
        tell(Event::Close(hwnd(MAIN)));
        glib::Propagation::Stop
    });
    win.connect_is_active_notify(|w| {
        tell(Event::Active(hwnd(MAIN), w.is_active()));
        if !w.is_active() && CAPTURE.get() != 0 {
            tell(Event::Active(hwnd(CAPTURE.get()), false));
        }
    });
    win.connect_maximized_notify(|_| _ = tell(Event::Size(false)));
    win.connect_fullscreened_notify(|w| {
        if FULL.replace(w.is_fullscreen()) && !w.is_fullscreen() {
            tell(Event::FullEnd);
        }
    });
    win.connect_realize(|w| {
        let Some(s) = w.surface() else { return };
        let new = |s: &gdk::Surface| {
            if SCALE.replace(s.scale()) != s.scale() {
                tell(Event::Dpi(dpi()));
            }
        };
        new(&s);
        s.connect_scale_notify(new);
        if let Some(t) = s.downcast_ref::<gdk::Toplevel>() {
            t.connect_state_notify(|t| {
                let hidden = t.state().intersects(gdk::ToplevelState::MINIMIZED | gdk::ToplevelState::SUSPENDED);
                if ASLEEP.replace(hidden) != hidden {
                    tell(Event::Size(hidden));
                }
            });
        }
    });
    keep_watch(&win);
    let c = gtk::EventControllerLegacy::builder().propagation_phase(gtk::PropagationPhase::Capture).build();
    c.connect_event(|_, e| above(e));
    win.add_controller(c);
    enlist(id, Kind::Main(win), stage, RECT::default())
}

/// A window without a frame above the main one.
pub(crate) fn panel(frame: &RECT) -> HWND {
    let id = next();
    let stage = Stage::new(id);
    let p = gtk::Popover::builder().child(&stage).autohide(false).has_arrow(false).position(gtk::PositionType::Bottom).build();
    p.add_css_class("gennium");
    if let Some(m) = win(hwnd(MAIN)) {
        p.set_parent(&m.stage);
    }
    enlist(id, Kind::Panel(p), stage, *frame)
}

pub(crate) fn place(w: &Win, r: RECT) {
    let Kind::Panel(p) = &w.kind else { return };
    w.frame.set(r);
    let k = 1.0 / scale();
    let (x, y) = ((r.left as f64 * k).round() as i32, (r.top as f64 * k).round() as i32);
    let (wide, tall) = (((r.right - r.left) as f64 * k).round() as i32, ((r.bottom - r.top) as f64 * k).round() as i32);
    if w.stage.imp().want.replace((wide, tall)) != (wide, tall) {
        w.stage.queue_resize();
    }
    p.set_pointing_to(Some(&gdk::Rectangle::new(x, y - 1, wide.max(1), 1)));
    if p.is_visible() {
        p.present();
    }
}

pub(crate) fn show(w: &Win, on: bool) {
    match &w.kind {
        Kind::Field(f) => {
            if !on && focus() == hwnd(w.id) {
                w.stage.grab_focus();
            }
            f.set_visible(on);
        }
        Kind::Panel(p) if on => p.popup(),
        Kind::Panel(p) => {
            // The keyboard goes back to the window, not to whatever GTK finds first.
            let had = main_widget().and_then(|m| GtkWindowExt::focus(&m)).is_some_and(|f| f == *p || f.is_ancestor(p));
            p.popdown();
            if had {
                win(hwnd(MAIN)).map(|m| m.stage.grab_focus());
            }
        }
        Kind::Main(m) if on => m.present(),
        Kind::Main(m) => m.set_visible(false),
    }
}

pub(crate) fn destroy(h: HWND) {
    let Some(w) = WINS.with_borrow_mut(|w| w.remove(&(h.0 as isize))) else { return };
    TIMERS.with_borrow_mut(|t| t.extract_if(|k, _| k.0 == w.id).for_each(|(_, t)| t.remove()));
    if CAPTURE.get() == w.id {
        CAPTURE.set(0);
    }
    match &w.kind {
        Kind::Field(f) => w.stage.take(f.upcast_ref()),
        Kind::Panel(p) => p.unparent(),
        Kind::Main(m) => {
            m.destroy();
            tell(Event::Gone);
        }
    }
}

pub fn set_least(w: f64, h: f64) {
    let new = (w.round() as i32, h.round() as i32);
    if LEAST.replace(new) != new {
        _ = win(hwnd(MAIN)).map(|m| m.stage.queue_resize());
    }
}

fn dress() {
    let (ink, back) = LOOK.with_borrow(|l| (l.0, l.1));
    // Without a compositor GTK draws a plain frame around the window instead of a shadow.
    let css = format!(
        "window.gennium{{background:#{back:06x};}}window.gennium.solid-csd{{padding:3px;border:none;box-shadow:none;}}\
         window.gennium .titlebar{{min-height:0;padding:0;border:none;background:none;box-shadow:none;}}\
         popover.gennium>contents{{padding:0;border:none;background:#{back:06x};border-radius:10px;min-width:0;min-height:0;}}\
         text.gennium{{color:#{ink:06x};caret-color:#{ink:06x};background:none;padding:0;margin:0;min-height:0;border:none;outline:none;box-shadow:none;}}\
         text.gennium>selection{{background:mix(#{back:06x},#{ink:06x},.2);color:#{ink:06x};}}\
         box.gennium-bar{{background:#{back:06x};color:#{ink:06x};padding:6px;border-radius:10px;border:1px solid alpha(#{ink:06x},.18);}}\
         box.gennium-bar entry{{background:alpha(#{ink:06x},.07);color:#{ink:06x};caret-color:#{ink:06x};min-height:28px;border-radius:14px;border:none;outline:none;box-shadow:none;}}\
         box.gennium-bar button{{color:#{ink:06x};min-height:28px;min-width:28px;padding:0;}}"
    );
    let Some(d) = gdk::Display::default() else { return };
    LOOK.with_borrow_mut(|l| {
        let p = l.2.get_or_insert_with(|| {
            let p = gtk::CssProvider::new();
            gtk::style_context_add_provider_for_display(&d, &p, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
            p
        });
        p.load_from_string(&css);
    });
}

/// Dark or light dialogs and web pages, and the color behind everything.
pub fn frame_look(dark: bool, back: u32) {
    if let Some(s) = gtk::Settings::default() {
        s.set_gtk_application_prefer_dark_theme(dark);
    }
    LOOK.with_borrow_mut(|l| l.1 = back);
    dress();
}

/// Text color of all boxes, now and later.
pub fn set_ink(rgb: u32) {
    LOOK.with_borrow_mut(|l| l.0 = rgb);
    dress();
}

/// The setting every desktop offers through its portal. Without one: what the theme of GTK looks like.
pub fn dark_mode() -> bool {
    thread_local!(static NOW: Cell<Option<bool>> = const { Cell::new(None) });
    if let Some(d) = NOW.get() {
        return d;
    }
    let ask = || -> Option<bool> {
        let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
        let read = |v: &glib::Variant| -> Option<u32> {
            let mut v = v.clone();
            while let Some(i) = v.as_variant() {
                v = i;
            }
            v.get::<u32>()
        };
        #[allow(deprecated)] // the newer way ends with the value it returns; this lasts as long as Gennium
        bus.signal_subscribe(
            Some("org.freedesktop.portal.Desktop"), Some("org.freedesktop.portal.Settings"), Some("SettingChanged"), Some("/org/freedesktop/portal/desktop"), Some("org.freedesktop.appearance"),
            gio::DBusSignalFlags::NONE,
            move |_, _, _, _, _, v| {
                if v.child_value(1).get::<String>().as_deref() == Some("color-scheme") {
                    NOW.set(read(&v.child_value(2)).map(|n| n == 1));
                    tell(Event::Theme);
                }
            },
        );
        let r = bus.call_sync(
            Some("org.freedesktop.portal.Desktop"), "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Settings", "Read",
            Some(&("org.freedesktop.appearance", "color-scheme").to_variant()), None, gio::DBusCallFlags::NONE, 700, gio::Cancellable::NONE,
        );
        read(&r.ok()?.child_value(0)).map(|n| n == 1)
    };
    let theme = || gtk::Settings::default().is_some_and(|s| s.gtk_theme_name().is_some_and(|n| n.to_lowercase().contains("dark")));
    let d = ask().unwrap_or_else(theme);
    NOW.set(Some(d));
    d
}

/// Let the user move the window with the mouse button that is down now: once the mouse has moved a little, because from
/// then on the desktop has the mouse, and the second half of a double click would not get here.
pub fn drag() {
    PULL.set(true);
}

/// Whether the window is on its way with this movement of the mouse.
fn pulled(e: &gdk::Event, p: POINT) -> bool {
    let far = |q: POINT| (p.x - q.x).abs().max((p.y - q.y).abs()) as f64 > 4.0 * scale();
    if !PULL.get() || !PRESS.with_borrow(|o| o.as_ref().is_some_and(|o| far(o.3))) {
        return false;
    }
    PULL.set(false);
    PRESS.set(None);
    if let (Some(s), Some(d), Some((x, y))) = (e.surface(), e.device(), e.position()) {
        if let Some(t) = s.downcast_ref::<gdk::Toplevel>() {
            t.begin_move(&d, 1, x, y, e.time());
        }
    }
    true
}

/// A double click on the title bar.
pub fn title_double() {
    if let Some(w) = main_widget() {
        if w.is_maximized() { w.unmaximize() } else { w.maximize() }
    }
}

pub fn is_full() -> bool {
    main_widget().is_some_and(|w| w.is_fullscreen())
}

pub fn set_full(on: bool) {
    if let Some(w) = main_widget() {
        if on { w.fullscreen() } else { w.unfullscreen() }
    }
}

/// Show a widget in a window at this place, in pixels.
pub fn embed(h: HWND, w: &gtk::Widget, r: RECT) {
    if let Some(p) = win(h) {
        p.stage.put(w, r);
    }
}

pub fn remove(h: HWND, w: &gtk::Widget) {
    if let Some(p) = win(h) {
        p.stage.take(w);
    }
}

// ---- text boxes ----

pub(crate) fn edit(parent: HWND, frame: &RECT, visible: bool) -> Option<HWND> {
    let p = win(parent)?;
    let f = gtk::Text::new();
    f.add_css_class("gennium");
    f.set_visible(visible);
    f.set_enable_emoji_completion(false);
    let id = next();
    let h = hwnd(id);
    p.stage.put(f.upcast_ref(), *frame);
    let h = {
        enlist(id, Kind::Field(f.clone()), p.stage.clone(), *frame);
        h
    };
    let composing = win(h)?.composing.clone();
    f.connect_preedit_changed(move |_, t| composing.set(!t.is_empty()));
    // Afterwards, and once: a letter that replaces selected text changes it twice, and GTK moves the cursor at the very end.
    let news = Rc::new(Cell::new(false));
    f.connect_changed(move |_| {
        if !QUIET.get() && !news.replace(true) {
            let news = news.clone();
            glib::idle_add_local_full(glib::Priority::HIGH, move || {
                news.set(false);
                tell(Event::Typed(h));
                glib::ControlFlow::Break
            });
        }
    });
    // Marked letters are also what a click with the middle button inserts. Under X11 the news that the letters before them no
    // longer are arrives late, and GTK then takes back the new mark. It is made again, unless the user did something since.
    f.connect_cursor_position_notify(move |_| {
        glib::idle_add_local_full(glib::Priority::HIGH, move || {
            if let Some(w) = win(h).filter(|w| w.marked.get().is_some_and(|m| m.2 == TOUCHED.get())) {
                if let (Kind::Field(f), Some((a, b, _))) = (&w.kind, w.marked.get()) {
                    if f.selection_bounds().is_none() {
                        w.marked.set(None);
                        f.select_region(a, b);
                    }
                }
            }
            glib::ControlFlow::Break
        });
    });
    let c = gtk::EventControllerFocus::new();
    c.connect_enter(move |_| _ = tell(Event::Focus(h, true)));
    c.connect_leave(move |_| _ = tell(Event::Focus(h, false)));
    f.add_controller(c);
    let c = gtk::EventControllerKey::new();
    c.set_propagation_phase(gtk::PropagationPhase::Capture);
    c.connect_key_pressed(move |_, k, _, _| {
        let vk = match keyboard::from_key(k, &[]) {
            vk @ (VK_RETURN | VK_ESCAPE | VK_DOWN | VK_UP) => vk,
            _ => return glib::Propagation::Proceed,
        };
        let busy = win(h).is_some_and(|w| w.composing.get());
        if !busy && tell(Event::EditKey(h, vk.0)) { glib::Propagation::Stop } else { glib::Propagation::Proceed }
    });
    f.add_controller(c);
    Some(h)
}

/// Which side a box starts on.
pub fn edit_side(h: HWND, right: bool) {
    if let Some(Kind::Field(f)) = win(h).as_ref().map(|w| &w.kind) {
        EditableExt::set_alignment(f, if right { 1.0 } else { 0.0 });
    }
}

/// The window or box of ours that has the keyboard; null for a web page.
pub(crate) fn focus() -> HWND {
    let Some(f) = main_widget().and_then(|w| GtkWindowExt::focus(&w)) else { return HWND::default() };
    WINS.with_borrow(|w| {
        w.values().find(|w| match &w.kind {
            Kind::Field(t) => f == *t,
            _ => f == w.stage,
        }).map_or(HWND::default(), |w| hwnd(w.id))
    })
}

// ---- keyboard and mouse before anyone else, and time ----

fn keep_watch(w: &gtk::Window) {
    let c = gtk::EventControllerKey::new();
    c.set_propagation_phase(gtk::PropagationPhase::Capture);
    c.connect_key_pressed(|c, k, code, state| {
        HELD.set(state);
        TOUCHED.set(Some(Instant::now()));
        let Some(w) = c.widget() else { return glib::Propagation::Proceed };
        if tell(Event::Before(focus(), virtual_key(&w, k, code))) { glib::Propagation::Stop } else { glib::Propagation::Proceed }
    });
    c.connect_modifiers(|_, m| {
        HELD.set(m);
        glib::Propagation::Proceed
    });
    w.add_controller(c);
    let c = gtk::EventControllerLegacy::new();
    c.set_propagation_phase(gtk::PropagationPhase::Capture);
    c.connect_event(|_, e| if before(e) { glib::Propagation::Stop } else { glib::Propagation::Proceed });
    w.add_controller(c);
}

/// True when the event has been dealt with.
fn before(e: &gdk::Event) -> bool {
    let kind = e.event_type();
    if !matches!(kind, gdk::EventType::ButtonPress | gdk::EventType::ButtonRelease | gdk::EventType::MotionNotify) {
        return false;
    }
    HELD.set(e.modifier_state());
    TOUCHED.set(Some(Instant::now()));
    let from = |w: &Win| w.stage.at(e);
    let Some((w, (x, y))) = WINS.with_borrow(|l| l.values().filter(|w| !matches!(w.kind, Kind::Field(_))).find_map(|w| Some((w.clone(), from(w)?)))) else { return false };
    let k = scale();
    let f = w.frame.get();
    MOUSE.set(POINT { x: f.left + px(x * k), y: f.top + px(y * k) });
    if kind != gdk::EventType::ButtonPress {
        return false;
    }
    let button = e.downcast_ref::<gdk::ButtonEvent>().map_or(1, |b| b.button());
    if let 8 | 9 = button {
        return tell(Event::Side(button == 8));
    }
    let held = CAPTURE.get();
    if held != 0 && held != w.id {
        tell(Event::Outside(hwnd(held)));
        return true;
    }
    let Some(part) = w.stage.part_at(x, y) else { return false };
    PRESS.set(None);
    let Some(h) = WINS.with_borrow(|l| l.values().find(|w| matches!(&w.kind, Kind::Field(f) if part == *f)).map(|w| hwnd(w.id))) else { return false };
    match button {
        3 => tell(Event::EditMenu(h)),
        1 if focus() != h => tell(Event::EditClick(h)),
        _ => false,
    }
}

pub(crate) fn timer(id: isize, n: usize, ms: Option<u32>) {
    if let Some(t) = TIMERS.with_borrow_mut(|t| t.remove(&(id, n))) {
        t.remove();
    }
    let Some(ms) = ms else { return };
    let t = glib::timeout_add_local(Duration::from_millis(ms.into()), move || {
        tell(Event::Timer(hwnd(id), n));
        glib::ControlFlow::Continue
    });
    TIMERS.with_borrow_mut(|l| l.insert((id, n), t));
}

/// Run `f` on the main thread, after what is running there now. May be called from any thread.
pub fn later(f: impl FnOnce() + Send + 'static) {
    let mut f = Some(f);
    glib::idle_add_full(glib::Priority::DEFAULT, move || {
        if let Some(f) = f.take() {
            f();
        }
        glib::ControlFlow::Break
    });
}

/// The same for something that stays on the main thread.
pub fn soon(f: impl FnOnce() + 'static) {
    let mut f = Some(f);
    glib::idle_add_local_full(glib::Priority::DEFAULT, move || {
        if let Some(f) = f.take() {
            f();
        }
        glib::ControlFlow::Break
    });
}

/// Let the program go on until `start` calls what it is given: for dialogs that the caller waits for.
pub fn wait<T: 'static>(start: impl FnOnce(Box<dyn FnOnce(T)>)) -> Option<T> {
    let (all, got) = (glib::MainLoop::new(None, false), Rc::new(RefCell::new(None)));
    let (l, g) = (all.clone(), got.clone());
    start(Box::new(move |v| {
        g.replace(Some(v));
        l.quit();
    }));
    if got.borrow().is_none() {
        all.run();
    }
    got.take()
}
