//! The first-run welcome (animation, appearance, preferences, account) and the Google account card.
use super::ui::*;
use super::*;
use crate::google::{self, Account};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

pub struct Intro {
    step: u8,
    since: Instant,
    /// Profiles of other browsers, looked up when their step opens, and whether each was brought over.
    from: Vec<(String, PathBuf, bool)>,
}

/// What a step asks.
#[derive(Clone, Copy, PartialEq)]
enum Ask {
    Mood,
    Habits,
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Account,
    #[cfg_attr(windows, allow(dead_code))]
    Move,
    #[cfg_attr(windows, allow(dead_code))]
    Passwords,
}

/// The steps after the greeting.
#[cfg(windows)]
const STEPS: [Ask; 3] = [Ask::Mood, Ask::Habits, Ask::Account];
#[cfg(target_os = "macos")]
const STEPS: [Ask; 4] = [Ask::Mood, Ask::Habits, Ask::Move, Ask::Passwords];

/// Password managers from the Chrome Web Store: id, name, and what they are. Only those that run here; see
/// `mac/bench/ekstensi.py`.
const VAULTS: [(&str, &str, &str); 3] = [
    ("nngceckbapebfimnlniiiahkandclblb", "Bitwarden", "Sumber terbuka, ada paket gratis"),
    ("aeblfdkhhhdcdjpifhhbdiojplfjncoa", "1Password", "Berbayar, ada masa coba gratis"),
    ("fdjamakpfbbddfjaooikfcpapjohcfmg", "Dashlane", "Berbayar, ada masa coba gratis"),
];

/// Numbers of the buttons on these steps, next to those of `intro_go`.
const BRING: u8 = 10;
const VAULT: u8 = 30;
/// More profiles than this do not fit; the others are in the settings.
const PROFILES: usize = 4;

type LoginResult = Result<(Account, Vec<u8>, String), String>;
pub struct Login {
    rx: Receiver<LoginResult>,
    stop: Arc<AtomicBool>,
}

impl Drop for Login {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Overshoots the target slightly and comes back, for the logo's entrance.
fn bounce(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.7 * t * t * t + 1.7 * t * t
}

impl App {
    // ---- account ----

    pub(super) fn load_account(&mut self) {
        if !self.private {
            self.account = load(&self.dir, "akun.json");
            self.load_photo();
        }
    }

    fn load_photo(&mut self) {
        self.photo = self.account.as_ref().and_then(|_| Image::from_file(&self.dir.join("akun-foto"))).map(Rc::new);
    }

    pub(super) fn first_name(&self) -> Option<&str> {
        self.account.as_ref().and_then(|a| a.name.split_whitespace().next())
    }

    pub(super) fn login(&mut self) {
        let Some(cfg) = google::config(&self.dir) else {
            self.modals.push(Modal::Msg(
                tr("Versi ini belum mendukung login Google. Semua fitur lain tetap jalan tanpa akun.").into(),
            ));
            return;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        self.login = Some(Login { rx, stop: stop.clone() });
        let (hwnd, drive) = (self.hwnd.0 as isize, self.set.drive_sync);
        std::thread::spawn(move || {
            let r = google::login(&cfg, &stop, drive, |url| unsafe {
                windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL);
            });
            let _ = tx.send(r);
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_LOGIN, WPARAM(0), LPARAM(0)) };
        });
    }

    pub(super) fn login_done(&mut self) {
        let Some(r) = self.login.as_ref().and_then(|l| l.rx.try_recv().ok()) else { return };
        self.login = None;
        match r {
            Ok((a, photo, refresh)) => {
                self.photo = None; // GDI+ locks the old file while its image is in use
                let file = self.dir.join("akun-foto");
                let _ = if photo.is_empty() { std::fs::remove_file(&file) } else { std::fs::write(&file, photo) };
                Self::store(&self.dir, &mut self.save_warned, &mut self.modals, "akun.json", &a);
                self.account = Some(a);
                self.load_photo();
                if self.set.drive_sync {
                    self.save_refresh(&refresh);
                    self.start_sync();
                }
            }
            Err(e) => self.modals.push(Modal::Msg(format!("{}\n\n{e}", tr("Login gagal. Coba lagi.")))),
        }
    }

    pub(super) fn logout(&mut self) {
        self.account = None;
        self.photo = None;
        for f in ["akun.json", "akun-foto"] {
            let _ = std::fs::remove_file(self.dir.join(f));
        }
        self.forget_sync();
    }

    pub(super) fn avatar(&self, c: &Canvas, r: &RECT) {
        let (ga, gb) = self.grad();
        let half = (r.right - r.left) / 2;
        c.round2(r, half, ga, gb);
        match (&self.photo, self.first_name().and_then(|n| n.chars().next())) {
            (Some(p), _) => c.image_round(p, &inset(r, self.s(2)), half - self.s(2)),
            (None, Some(ch)) => c.text(&ch.to_uppercase().collect::<String>(), r, &self.fonts.title, self.on_grad(), CENTER),
            _ => c.text("\u{E77B}", r, &self.fonts.icon, self.on_grad(), CENTER),
        }
    }

    /// The account card, used in settings and in the welcome. 104 high.
    pub(super) fn account_card(&mut self, c: &Canvas, r: RECT) {
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        self.card(c, &r, 0.0);
        self.avatar(c, &rect(r.left + s(20), r.top + s(20), s(64), s(64)));
        let (title, sub, label, hit, main) = match (&self.account, &self.login) {
            (Some(a), _) => {
                let status = match self.sync_state {
                    1 => tr("menyinkronkan…"),
                    3 => tr("sinkron tertunda"),
                    _ if self.refresh.is_some() => tr("tersinkron lewat Drive"),
                    _ => "",
                };
                let sub = if status.is_empty() { a.email.clone() } else { format!("{} · {}", a.email, status) };
                (a.name.clone(), sub, "Keluar dari akun", Hit::Logout, false)
            }
            (None, Some(_)) => (
                tr("Menunggu di browser…").to_string(), tr("Selesaikan login di browser yang baru terbuka").to_string(), "Batal", Hit::Logout, false,
            ),
            _ => {
                let ready = google::config(&self.dir).is_some();
                let sub = if ready { tr("Nama dan foto profilmu tampil di Gennium") } else { tr("Versi ini belum mendukung login Google. Semua fitur lain tetap jalan tanpa akun.") };
                (tr("Belum masuk").to_string(), sub.to_string(), if ready { "Masuk dengan Google" } else { "" }, Hit::Login, ready)
            }
        };
        let bw = if label.is_empty() { 0 } else { c.text_width(tr(label), &self.fonts.semi) + s(40) };
        let b = rect(r.right - s(20) - bw, r.top + s(33), bw, s(38));
        let l = r.left + s(102);
        c.text(&title, &RECT { left: l, top: r.top + s(28), right: b.left - s(12), bottom: r.top + s(54) }, &self.fonts.title, k.text, LEFT);
        c.text(&sub, &RECT { left: l, top: r.top + s(54), right: b.left - s(12), bottom: r.top + s(76) }, &self.fonts.small, k.dim, LEFT);
        if !label.is_empty() {
            self.pill(c, b, "", label, hit, main);
        }
    }

    // ---- welcome ----

    pub(super) fn intro_start(&mut self) {
        self.intro = Some(Intro { step: 0, since: Instant::now(), from: Vec::new() });
        self.is_default = crate::shell::is_default();
        self.scroll = 0;
        let _ = unsafe { SetFocus(Some(self.hwnd)) };
    }

    /// True while something moves quickly; 30 frames per second are enough for the stars on the first screen.
    pub(super) fn intro_moving(&self) -> bool {
        self.intro.as_ref().is_some_and(|i| i.since.elapsed() < Duration::from_millis(if i.step == 0 { 2600 } else { 500 }))
    }

    /// 0 = next, 1 = back, 2 = skip everything, and the buttons of single steps.
    pub(super) fn intro_go(&mut self, how: u8) {
        let Some(i) = &mut self.intro else { return };
        match (how, i.step as usize) {
            (VAULT.., _) => {
                if let Some(v) = VAULTS.get((how - VAULT) as usize) {
                    self.fetch_ext(v.0.into());
                }
                return;
            }
            (BRING.., _) => {
                if let Some((_, from, done)) = i.from.get_mut((how - BRING) as usize).filter(|f| !f.2) {
                    *done = true;
                    let from = from.clone();
                    self.import(&from);
                }
                return;
            }
            (0, n) if n < STEPS.len() => i.step += 1,
            (1, 1..) => i.step -= 1,
            _ => {
                self.intro = None;
                self.set.welcomed = true;
                self.save_settings();
                self.focus_content();
                return;
            }
        }
        i.since = Instant::now();
        if i.step > 0 && STEPS[i.step as usize - 1] == Ask::Move && i.from.is_empty() {
            i.from = crate::shell::sources().into_iter().take(PROFILES).map(|(n, f)| (n, f, false)).collect();
        }
    }

    pub(super) fn paint_intro(&mut self, buf: &Surface) {
        let Some(i) = &self.intro else { return };
        let (step, t) = (i.step, i.since.elapsed().as_secs_f32());
        let (w, h) = (buf.w, buf.h);
        self.prepare_wall(buf.dc, w, h);
        let c = Canvas::new(buf);
        let all = rect(0, 0, w, h);
        c.fill(&all, look::DEEP);
        if let Some((_, sf)) = &self.wall {
            if sf.w == w && sf.h == h { sf.copy_to(buf.dc, 0, 0) } else { sf.stretch_to(buf.dc, 0, 0, w, h) }
        }
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let (ga, gb) = self.grad();
        let dark = if step == 0 { 235.0 - 105.0 * ease(t / 1.6) } else { 110.0 };
        c.shade(&all, (dark as u32) << 24 | look::VEIL);
        if step == 0 {
            self.paint_hello(&c, w, h, t);
        } else {
            self.paint_choices(&c, buf, w, h, step, ease(t / 0.45));
            // step dots
            let count = STEPS.len() as i32;
            for n in 0..count {
                let on = n + 1 == step as i32;
                let dw = if on { s(26) } else { s(8) };
                let x = w / 2 - s(4 + 9 * count) + n * s(18) + if n + 1 > step as i32 { s(18) } else { 0 };
                let r = rect(x, h - s(34), dw, s(8));
                if on { c.round2(&r, s(4), ga, gb) } else { c.round(&r, s(4), 0x66ffffff) }
            }
        }
        // the window buttons stay
        for (n, (g, hit)) in [("\u{E8BB}", Hit::Close), ("\u{E922}", Hit::Max), ("\u{E921}", Hit::Min)].into_iter().enumerate().take(super::ui::WINDOW_BUTTONS) {
            let r = rect(w - s(46) * (n as i32 + 1), 0, s(46), s(36));
            let v = self.glow(hit);
            if v > 0.0 {
                c.shade(&r, ((v * 160.0) as u32) << 24 | if hit == Hit::Close { 0xe0263c } else { 0x8a7a9a });
            }
            c.text(g, &r, &self.fonts.tiny, 0xffffff, CENTER);
            self.hits.push((r, hit));
        }
    }

    fn paint_hello(&mut self, c: &Canvas, w: i32, h: i32, t: f32) {
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let (ga, gb) = self.grad();
        // stars rising
        for n in 0..54u32 {
            let r = |k: u32| ((n * 7919 + k * 104_729) % 1000) as f32 / 1000.0;
            let life = (t * (0.07 + r(1) * 0.12) + r(2)).fract();
            let y = h as f32 * (1.05 - life * 1.1);
            let x = w as f32 * r(3) + (t * (0.6 + r(4)) + r(5) * 6.3).sin() * s(26) as f32;
            let d = s(2) + (r(6) * s(5) as f32) as i32;
            let a = ((life * 3.14).sin() * 210.0 * ease(t / 1.2)) as u32;
            c.round(&rect(x as i32, y as i32, d, d), d / 2, a << 24 | lerp(ga & 0xffffff, gb & 0xffffff, r(7)));
        }
        // The languages take as many lines as they need, and everything above moves up for them.
        let n = crate::lang::ORDER.map(|i| crate::lang::LANGS[i].0);
        let wide = |part: &[&str]| part.iter().map(|l| c.text_width(l, &self.fonts.semi) + s(26)).sum::<i32>() + s(8);
        let mut lines = vec![0..0];
        for i in 0..n.len() {
            let from = lines.last().unwrap().start;
            if i > from && wide(&n[from..=i]) > (w - s(60)).min(s(700)) {
                lines.push(i..i + 1);
            } else {
                *lines.last_mut().unwrap() = from..i + 1;
            }
        }
        let lines: Vec<_> = lines.into_iter().map(|l| (l.clone(), wide(&n[l]))).collect();
        let more = s(40) * (lines.len() as i32 - 1);
        let (cx, cy) = (w / 2, h / 2 - s(96) - more / 2);
        // a wave of light when the logo lands
        for (delay, reach) in [(0.55, 210.0), (0.8, 300.0)] {
            let p = ((t - delay) / 1.3).clamp(0.0, 1.0);
            if p > 0.0 && p < 1.0 {
                let r = (s(70) as f32 + s(1) as f32 * reach * ease(p)) as i32;
                let a = ((1.0 - p) * 170.0) as u32;
                c.arc(&rect(cx - r, cy - r, r * 2, r * 2), s(3), a << 24 | gb & 0xffffff, 0.0, 360.0);
            }
        }
        let grow = bounce((t - 0.15) / 0.75);
        if t > 0.15 {
            for q in 1..=5 {
                let r = (s(34 + q * 22) as f32 * grow) as i32;
                c.round(&rect(cx - r, cy - r, r * 2, r * 2), r, 0x12 << 24 | ga & 0xffffff);
            }
            let d = (s(132) as f32 * grow).max(2.0) as i32;
            c.logo(cx - d / 2, cy - d / 2, d);
        }
        let line = |text: &str, at: f32, y: i32, height: i32, f: &Font| {
            let p = ease((t - at) / 0.6);
            if p > 0.0 {
                let y = y + (s(26) as f32 * (1.0 - p)) as i32;
                c.text(text, &rect(0, y, w, height), f, lerp(look::RISE, 0xffffff, p), CENTER);
            }
        };
        line(tr("Selamat datang di Gennium"), 0.85, cy + s(96), s(60), &self.fonts.hello);
        line(tr("Ringan, lapang, dan sepenuhnya milikmu"), 1.15, cy + s(158), s(30), &self.fonts.title);
        let p = ease((t - 1.5) / 0.6);
        if p > 0.0 {
            let y = cy + s(222) + (s(40) as f32 * (1.0 - p)) as i32;
            // the language is chosen first of all
            for (at, (part, width)) in lines.into_iter().enumerate() {
                self.segments_from(c, cx + width / 2, y + s(18) + at as i32 * s(40), &n[part.clone()], crate::lang::shown(self.set.lang), LANG, part.start);
            }
            let y = y + more;
            self.pill(c, rect(cx - s(90), y + s(58), s(180), s(48)), "", "Mulai", Hit::Intro(0), true);
            let r = rect(cx - s(60), y + s(116), s(120), s(30));
            c.text(tr("Lewati"), &r, &self.fonts.ui, lerp(look::SOFT, 0xffffff, self.glow(Hit::Intro(2))), CENTER);
            self.hits.push((r, Hit::Intro(2)));
        }
    }

    fn paint_choices(&mut self, c: &Canvas, buf: &Surface, w: i32, h: i32, step: u8, e: f32) {
        let k = self.col();
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let cw = s(760).min(w - s(24));
        let ask = STEPS[(step as usize).clamp(1, STEPS.len()) - 1];
        let from = self.intro.as_ref().map(|i| i.from.clone()).unwrap_or_default();
        let ch = s(match ask {
            Ask::Mood => 548,
            // The search engines take two lines.
            Ask::Habits => 628,
            Ask::Account => 330,
            Ask::Move => 160 + 78 * (from.len().max(1) as i32 + 1),
            Ask::Passwords => 160 + 78 * VAULTS.len() as i32,
        })
        .min(h - s(84));
        let x = (w - cw) / 2 + (s(70) as f32 * (1.0 - e)) as i32;
        let y = ((h - ch) / 2 - s(8)).max(s(38));
        let card = rect(x, y, cw, ch);
        c.round(&inset(&card, -s(5)), s(29), 0x40000000);
        c.round(&card, s(24), op(k.page));
        let (title, sub) = match ask {
            Ask::Mood => (tr("Pilih suasanamu"), tr("Wallpaper di belakang langsung ikut berubah")),
            Ask::Habits => (tr("Atur sesukamu"), tr("Semua ini bisa diubah lagi di Pengaturan")),
            Ask::Account => (tr("Siapa yang memakai Gennium?"), tr("Masuk kalau mau disapa dengan namamu. Boleh dilewati.")),
            Ask::Move => (tr("Pindah dari browser lama"), tr("Boleh dilewati, dan bisa dilakukan nanti di Pengaturan")),
            Ask::Passwords => (tr("Simpan kata sandimu"), tr("Diunduh dari toko Chrome hanya kalau kamu pilih. Boleh dilewati.")),
        };
        c.logo(x + s(24), y + s(22), s(42));
        c.text(title, &rect(x + s(80), y + s(16), cw - s(100), s(34)), &self.fonts.head, k.text, LEFT);
        c.text(sub, &rect(x + s(80), y + s(50), cw - s(100), s(22)), &self.fonts.ui, k.dim, LEFT);
        let (l, iw) = (x + s(20), cw - s(40));
        let mut yy = y + s(88);
        let rh = s(68);
        let right = l + iw - s(18);
        match ask {
            Ask::Mood => {
                let tw = (iw - s(24)) / 3;
                let th = (tw * 9 / 16).min((ch - s(88 + 78 * 2 + 62 + 52)) / 2).max(s(20));
                self.make_thumbs(buf.dc, tw, th);
                for i in 0..scene::NAMES.len() as i32 {
                    let r = rect(l + (i % 3) * (tw + s(12)), yy + (i / 3) * (th + s(26)), tw, th);
                    self.wall_tile(c, buf, r, i as usize, k.page);
                }
                yy += 2 * (th + s(26)) + s(4);
                self.accent_row(c, rect(l, yy, iw, rh));
                yy += rh + s(8);
                self.mode_row(c, rect(l, yy, iw, rh));
            }
            Ask::Habits => {
                self.row_card(c, rect(l, yy, iw, rh + s(80)), "", "", right, 0.0);
                c.text(tr("Mesin pencari"), &rect(l + s(20), yy + s(13), iw - s(40), s(22)), &self.fonts.bold, k.text, LEFT);
                c.text(tr("Dipakai saat ketikan bukan alamat"), &rect(l + s(20), yy + s(34), iw - s(40), s(20)), &self.fonts.small, k.dim, LEFT);
                let names = ENGINE_ORDER.map(|e| ENGINES[e].0);
                for (n, part) in names.chunks(names.len() / 2).enumerate() {
                    let end = l + s(16) + right - self.probe(c, right, part);
                    self.segments_from(c, end, yy + s(82) + n as i32 * s(40), part, self.engine_shown(), ENGINE, n * part.len());
                }
                yy += rh + s(90);
                self.limit_row(c, rect(l, yy, iw, rh));
                for (t, u, i) in [
                    ("Blokir iklan dan pelacak", "Iklan, pelacak, dan jejak", 0),
                    ("Pulihkan tab saat Gennium dibuka", "Halaman baru dimuat ketika tabnya diklik", 2),
                    ("Bar bookmark", "Deretan bookmark di bawah kotak alamat", 1),
                ] {
                    yy += rh + s(10);
                    // A low window has no room for all of them.
                    if yy + rh > card.bottom - s(62) {
                        break;
                    }
                    self.toggle_row(c, rect(l, yy, iw, rh), t, tr(u), i);
                }
            }
            Ask::Move => {
                if from.is_empty() {
                    self.row_card(c, rect(l, yy, iw, rh), "Bookmark dan riwayat", "Tidak ada browser lain yang ditemukan di sini", right, 0.0);
                    yy += rh + s(10);
                }
                for (n, (name, _, done)) in from.iter().enumerate() {
                    let label = if *done { "Diimpor" } else { "Impor" };
                    self.choice_row(c, rect(l, yy, iw, rh), name, "Bookmark dan riwayat", label, (!done).then_some(Hit::Intro(BRING + n as u8)));
                    yy += rh + s(10);
                }
                let (sub, label) = if self.is_default { ("Tautan dari aplikasi lain dibuka di Gennium", "Terpilih") } else { ("Buka pengaturan Windows, lalu pilih Gennium", "Jadikan default") };
                self.choice_row(c, rect(l, yy, iw, rh), "Browser default", sub, label, (!self.is_default).then_some(Hit::Set(BUTTON, 8)));
            }
            Ask::Passwords => {
                for (n, (id, name, about)) in VAULTS.iter().enumerate() {
                    let busy = self.ext_busy.as_deref();
                    let (label, hit) = match () {
                        _ if self.has_ext(id) => ("Terpasang", None),
                        _ if busy == Some(id) => ("Mengunduh…", None),
                        _ => ("Pasang", busy.is_none().then_some(Hit::Intro(VAULT + n as u8))),
                    };
                    self.choice_row(c, rect(l, yy, iw, rh), name, about, label, hit);
                    yy += rh + s(10);
                }
            }
            Ask::Account => {
                self.account_card(c, rect(l, yy, iw, s(104)));
                yy += s(116);
                c.text(tr("Hanya nama, email, dan foto yang disimpan, di komputer ini saja"), &rect(l, yy, iw, s(24)), &self.fonts.small, k.dim, CENTER);
            }
        }
        let by = card.bottom - s(56);
        self.pill(c, rect(l, by, s(120), s(40)), "", "Kembali", Hit::Intro(1), false);
        let label = if step as usize == STEPS.len() { "Mulai jelajah" } else { "Lanjutkan" };
        let bw = (c.text_width(tr(label), &self.fonts.semi) + s(48)).max(s(140));
        self.pill(c, rect(l + iw - bw, by, bw, s(40)), "", label, Hit::Intro(0), true);
    }
    /// A row with a button at its end, or with a word when there is nothing left to do.
    fn choice_row(&mut self, c: &Canvas, r: RECT, title: &str, sub: &str, label: &str, hit: Option<Hit>) {
        let bw = c.text_width(tr(label), &self.fonts.semi) + self.s(40);
        let right = r.right - self.s(18);
        self.row_card(c, r, title, sub, right - bw, 0.0);
        let b = rect(right - bw, (r.top + r.bottom) / 2 - self.s(18), bw, self.s(36));
        match hit {
            Some(h) => self.pill(c, b, "", label, h, false),
            None => c.text(tr(label), &b, &self.fonts.semi, self.col().dim, CENTER),
        }
    }
}
