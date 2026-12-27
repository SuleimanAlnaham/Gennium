//! The sky on top of the built-in pages. Every page and every part of the settings has a celestial body of its own that
//! hints at what is there. Painted with formulas, like the wallpapers, so there are no image files.
use crate::scene::{add, fbm, hash, hex, mix, noise, paint, ramp, ridge, smooth, stars, Rgb};

const INK: u32 = 0x041420;
const DEEP: u32 = 0x042631;
const TEAL: u32 = 0x4b7273;
const MIST: u32 = 0x86b9b1;
const SILVER: u32 = 0xcfd6d6;
const WHITE: Rgb = [0.96, 1.0, 0.99];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Orb {
    /// A planet with rings: Gennium itself.
    Rings,
    /// Curtains of light: how things look.
    Aurora,
    /// A planet with its moons: tabs, and what is added to Gennium.
    Moons,
    /// What falls to the ground: downloads.
    Comet,
    /// Covered, so that nobody looks in: privacy, and pages that are not safe.
    Eclipse,
    /// Stars joined by lines: DNS.
    Lines,
    /// The fastest thing in the sky: performance, and sites that do not answer.
    Pulsar,
    /// Many quick ones: shortcuts.
    Shower,
    /// The companion: account and data.
    Moon,
    /// Everything together: about Gennium.
    Galaxy,
    /// The tracks stars leave in time: history, and pages that take too long.
    Trails,
    /// The star to find the way by: bookmarks.
    Beacon,
    /// Awake, half asleep, asleep: memory.
    Phases,
    /// Nothing comes back from there: an address that does not exist.
    Hole,
}

/// A picture of the sky to paint. Lengths are in pixels.
#[derive(Clone, Copy, PartialEq)]
pub struct Sky {
    pub orb: Orb,
    pub w: i32,
    pub h: i32,
    /// Where the body stands, and how large it is. 0: only the sky.
    pub mid: (i32, i32),
    pub size: i32,
    /// Pixels in one point.
    pub scale: f32,
    /// The color of the theme.
    pub tint: u32,
    /// Hills along the bottom.
    pub ground: bool,
}

/// A round body around `(cx, cy)`, lit from the upper left. `px`: the size of one pixel.
fn ball(c: Rgb, (x, y): (f32, f32), (cx, cy): (f32, f32), r: f32, skin: Rgb, px: f32) -> Rgb {
    let (nx, ny) = ((x - cx) / r, (y - cy) / r);
    let far = nx.hypot(ny);
    if far > 1.0 + px / r {
        return c;
    }
    let nz = (1.0 - far * far).max(0.0).sqrt();
    let light = (-0.62 * nx - 0.46 * ny + 0.63 * nz).max(0.0);
    let air = (1.0 - nz).powi(3) * smooth(0.0, 0.5, light + 0.15);
    let body = add(mix([0.008, 0.035, 0.055], skin, light.powf(0.85)), hex(MIST), air * 0.7);
    mix(c, body, smooth(1.0 + px / r, 1.0 - px / r, far))
}

/// Bands of clouds on a planet of radius 1.
fn bands(x: f32, y: f32, seed: f32) -> Rgb {
    let lat = y + (fbm(x * 1.6 + seed, y * 7.0, 4) - 0.47) * 0.30;
    ramp(&[0x123f49, TEAL, 0x6fa29d, MIST, SILVER], smooth(0.22, 0.74, fbm(lat * 5.2 + seed * 4.0, 1.0, 4)))
}

/// A star that shines: a bright middle and four thin rays.
fn flare(x: f32, y: f32, r: f32) -> f32 {
    let (ax, ay) = (x.abs() / r, y.abs() / r);
    let rays = (-ax * 2.4 - ay * 34.0).exp() + (-ay * 2.4 - ax * 34.0).exp();
    (-(ax * ax + ay * ay) * 60.0).exp() + rays * 0.9 + (-ax.hypot(ay) * 5.0).exp() * 0.35
}

/// Distance to the line from `a` to `b`, and how far along it, from 0 to 1.
fn line((x, y): (f32, f32), a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    ((x - a.0 - dx * t).hypot(y - a.1 - dy * t), t)
}

/// The body over the sky `c`. `p` counts from its middle, with its size as 1; `px` is the size of one pixel there.
fn draw(orb: Orb, c: Rgb, p: (f32, f32), px: f32) -> Rgb {
    let (x, y) = p;
    let far = x.hypot(y);
    let thin = |d: f32, w: f32| smooth(w + px, (w - px).max(0.0), d);
    match orb {
        Orb::Rings => {
            let mut c = add(c, hex(MIST), (-(far - 0.72).max(0.0) * 2.6).exp() * 0.22);
            let (rx, ry) = (x * 0.94 + y * 0.34, y * 0.94 - x * 0.34);
            let ring = rx.hypot(ry / 0.24) / 0.72;
            let gap = 1.0 - 0.85 * (-((ring - 1.86) / 0.05).powi(2)).exp();
            let rings = smooth(1.32, 1.40, ring) * smooth(2.32, 2.16, ring) * (0.55 + 0.45 * noise(ring * 24.0, 3.0)) * gap;
            let color = mix(hex(TEAL), hex(0xe4ebe9), smooth(1.35, 1.75, ring) * smooth(2.4, 1.8, ring));
            if ry < 0.0 {
                c = mix(c, color, rings * 0.8);
            }
            c = ball(c, p, (0.0, 0.0), 0.72, bands(rx / 0.72, ry / 0.72, 5.0), px);
            if ry >= 0.0 { mix(c, color, rings * 0.88) } else { c }
        }
        Orb::Aurora => {
            let mut c = c;
            for (at, seed, low, high) in [(0.75, 2.0, 0x3fd6b0, TEAL), (0.25, 9.0, MIST, 0x3a7fa6), (1.15, 17.0, 0x9fe8d2, 0x2b6f86)] {
                let h = at + (fbm(x * 0.42 + seed, seed, 3) - 0.45) * 1.5 - y; // up is positive
                let rays = 0.35 + 0.65 * noise(x * 6.5 + h * 0.4 + seed, seed);
                let side = (-(x / 2.6).powi(2)).exp();
                c = add(c, mix(hex(low), hex(high), smooth(0.0, 1.3, h)), smooth(-0.08, 0.10, h) * (-h.max(0.0) * 1.5).exp() * rays * side * 0.62);
            }
            c
        }
        Orb::Moons => {
            let mut c = add(c, hex(MIST), (-(far - 0.52).max(0.0) * 3.0).exp() * 0.18);
            let (rx, ry) = (x * 0.95 + y * 0.31, y * 0.95 - x * 0.31);
            const PATHS: [(f32, f32, f32); 3] = [(1.0, 0.15, 25.0), (1.62, 0.20, 205.0), (2.3, 0.12, -38.0)];
            for near in [false, true] {
                for (r, size, turn) in PATHS {
                    // Close to the line, this is the distance to it.
                    let e = rx.hypot(ry / 0.30);
                    let slope = (rx / e).hypot(ry / e / 0.09).max(1.0);
                    if (ry >= 0.0) == near {
                        c = mix(c, hex(MIST), thin((e - r).abs() / slope, 0.014) * 0.62);
                    }
                    let (s, k) = (turn.to_radians().sin(), turn.to_radians().cos());
                    if (s >= 0.0) == near {
                        let (mx, my) = (r * k, r * 0.30 * s);
                        c = ball(c, p, (mx * 0.95 - my * 0.31, my * 0.95 + mx * 0.31), size, hex(SILVER), px);
                    }
                }
                if !near {
                    c = ball(c, p, (0.0, 0.0), 0.52, bands(rx / 0.52, ry / 0.52, 8.0), px);
                }
            }
            c
        }
        Orb::Comet => {
            // The head is at the lower left; the tail runs up to the right and spreads.
            let (hx, hy) = (x + 1.35, y - 0.42);
            let (t, d) = (hx * 0.955 - hy * 0.296, hx * 0.296 + hy * 0.955);
            let mut c = c;
            if t > 0.0 {
                for (bend, wide, k, color) in [(0.0, 0.10, 0.62, SILVER), (0.05, 0.26, 0.42, MIST), (-0.045, 0.16, 0.30, 0x5fa9c0)] {
                    let w = 0.10 + wide * t;
                    let threads = 0.70 + 0.30 * noise(d / w * 5.0 + 9.0, t * 0.8);
                    c = add(c, hex(color), (-((d - bend * t * t) / w).powi(2)).exp() * (-t * 0.62).exp() * smooth(0.0, 0.12, t) * k * threads);
                }
            }
            let r = hx.hypot(hy);
            c = add(c, hex(MIST), (-r * 3.4).exp() * 0.75);
            mix(c, WHITE, thin(r, 0.12) * 0.9 + (-(r / 0.16).powi(2)).exp() * 0.1)
        }
        Orb::Eclipse => {
            const R: f32 = 0.80;
            let out = (far - R).max(0.0);
            let streams = 0.45 + 0.75 * noise(x / far.max(0.01) * 2.6 + 7.0, y / far.max(0.01) * 2.6 + 3.0);
            let mut c = add(c, hex(0xc4e2dc), (-out * 7.0).exp() * 0.85 + (-out * 2.0).exp() * 0.42 * streams);
            c = mix(c, hex(0x02090f), thin(far, R));
            // the last light at the edge
            let g = flare(x + R * 0.70, y + R * 0.70, 1.0);
            add(c, WHITE, g * 1.1)
        }
        Orb::Lines => {
            const S: [(f32, f32, f32); 9] = [(-2.5, 0.35, 0.05), (-1.75, -0.45, 0.07), (-0.95, 0.15, 0.06), (-0.25, -0.55, 0.10), (0.35, 0.40, 0.07), (1.05, -0.20, 0.06), (1.75, 0.45, 0.08), (2.35, -0.40, 0.05), (0.15, 0.95, 0.04)];
            const L: [(usize, usize); 10] = [(0, 1), (1, 2), (2, 3), (3, 4), (2, 4), (4, 5), (3, 5), (5, 6), (5, 7), (4, 8)];
            let mut c = c;
            for (a, b) in L {
                let (d, _) = line(p, (S[a].0, S[a].1), (S[b].0, S[b].1));
                c = mix(c, hex(MIST), thin(d, 0.012) * 0.60);
            }
            for (sx, sy, r) in S {
                let d = (x - sx).hypot(y - sy);
                c = add(c, hex(MIST), (-d / r * 0.9).exp() * 0.55);
                c = mix(c, WHITE, thin(d, r));
            }
            c
        }
        Orb::Pulsar => {
            let (u, v) = (x * 0.42 + y * 0.91, x * 0.91 - y * 0.42); // along the beams, and across them
            let beam = (-(v / (0.05 + 0.20 * u.abs())).powi(2)).exp() * (-u.abs() * 0.75).exp();
            let mut c = add(c, hex(0xb9e0da), beam * 0.72);
            // the field it drags along
            for r in [0.62, 1.05, 1.55] {
                let side = v.abs() - r / 2.0;
                let e = (side / (r / 2.0)).hypot(u / (r * 0.44));
                let slope = (side / e.max(0.01) / (r / 2.0).powi(2)).hypot(u / e.max(0.01) / (r * 0.44).powi(2)).max(0.3);
                c = mix(c, hex(MIST), thin((e - 1.0).abs() / slope, 0.012) * 0.50);
            }
            c = add(c, hex(SILVER), (-far * 4.2).exp() * 0.8);
            mix(c, WHITE, thin(far, 0.17))
        }
        Orb::Shower => {
            const F: [(f32, f32, f32); 8] = [(-2.2, -0.35, 1.0), (-1.45, 0.55, 1.35), (-0.75, -0.65, 0.8), (-0.35, 0.10, 1.5), (0.55, 0.75, 1.0), (0.85, -0.45, 1.3), (1.75, 0.20, 1.1), (2.3, -0.75, 0.8)];
            let mut c = c;
            for (hx, hy, long) in F {
                let (d, t) = line(p, (hx, hy), (hx + long * 0.86, hy - long * 0.50));
                let light = (1.0 - t).powi(2);
                c = add(c, WHITE, thin(d, 0.026 * (1.0 - t) + 0.004) * light * 0.9 + (-d * 16.0).exp() * light * 0.22);
            }
            c
        }
        Orb::Moon => {
            let mut c = add(c, hex(MIST), (-(far - 0.88).max(0.0) * 3.2).exp() * 0.30);
            let seas = smooth(0.42, 0.60, fbm(x * 1.7 + 4.0, y * 1.7 + 9.0, 4));
            let mut skin = mix(hex(0xe4ebe9), hex(0x86a3a3), seas);
            for (cx, cy, r) in [(0.28, 0.42, 0.17), (-0.36, -0.30, 0.13), (0.42, -0.28, 0.10), (-0.12, 0.60, 0.09), (-0.50, 0.24, 0.08)] {
                let d = (x - cx).hypot(y - cy) / r;
                let lean = ((x - cx) * 0.8 + (y - cy) * 0.6) / r; // the far wall catches the light
                skin = add(skin, WHITE, (-((d - 1.0) / 0.22).powi(2)).exp() * lean * 0.28);
            }
            c = ball(c, p, (0.0, 0.0), 0.88, skin, px);
            c
        }
        Orb::Galaxy => {
            let (u, v) = (x * 0.93 + y * 0.37, (y * 0.93 - x * 0.37) / 0.40);
            let r = u.hypot(v);
            let turn = v.atan2(u) * 2.0 - (r + 0.10).ln() * 5.2;
            let arms = (0.5 + 0.5 * turn.cos()).powf(1.6);
            let dust = fbm(u * 3.0 + 5.0, v * 3.0 + 2.0, 4);
            let disk = (-r * 1.15).exp() * (0.16 + 1.15 * arms * (0.55 + dust)) * smooth(2.7, 1.6, r);
            let c = add(c, mix(hex(SILVER), hex(0x6fb0b4), smooth(0.2, 1.4, r)), disk * 0.95);
            let c = add(c, WHITE, stars(u * 0.30 + 3.0, v * 0.30 + 1.0, 0.30 * arms * smooth(2.4, 0.6, r)) * 0.55);
            add(c, [1.0, 0.99, 0.94], (-r * 5.0).exp() * 0.95)
        }
        Orb::Trails => {
            let turn = y.atan2(x) / std::f32::consts::TAU + 0.5;
            let step = 0.125;
            let ring = (far / step).floor();
            let mut light = 0.0f32;
            for k in 0..3 {
                let h = |n: i32| hash(ring as i32 * 7 + n, k * 13 + n);
                let from = h(1);
                let along = (turn - from).rem_euclid(1.0) / (0.13 + 0.10 * h(2));
                let d = (far - (ring + 0.2 + 0.6 * h(3)) * step).abs();
                if along < 1.0 && h(4) < 0.62 {
                    light = light.max(thin(d, 0.012) * (0.25 + 0.75 * h(5)) * smooth(0.0, 0.08, along) * smooth(1.0, 0.85, along));
                }
            }
            let c = add(c, mix(hex(MIST), WHITE, 0.5), light * smooth(3.6, 1.2, far));
            mix(c, WHITE, thin(far, 0.05))
        }
        Orb::Beacon => {
            let c = add(c, hex(MIST), (-far * 1.5).exp() * 0.42);
            let c = mix(c, hex(MIST), thin((far - 1.05).abs(), 0.010) * 0.35);
            let small = [(-1.7, 0.45, 0.45), (1.65, -0.42, 0.55), (-0.95, -0.72, 0.30), (0.95, 0.72, 0.28)];
            let c = small.iter().fold(c, |c, s| add(c, WHITE, flare(x - s.0, y - s.1, s.2) * 0.8));
            add(c, WHITE, flare(x, y, 1.9))
        }
        Orb::Phases => {
            const M: [(f32, f32, f32); 5] = [(-2.55, 0.34, -0.72), (-1.42, 0.44, -0.05), (0.0, 0.62, 1.0), (1.42, 0.44, 0.05), (2.55, 0.34, 0.72)];
            let mut c = add(c, hex(MIST), (-(far - 0.62).max(0.0) * 3.4).exp() * 0.22);
            for (cx, r, phase) in M {
                let (nx, ny) = ((x - cx) / r, y / r);
                let d = nx.hypot(ny);
                if d > 1.0 + px / r {
                    continue;
                }
                let edge = (1.0 - ny * ny).max(0.0).sqrt();
                // The shadow comes in from the right on one side of the full moon, and leaves to the left on the other.
                let lit = match phase {
                    1.0 => 1.0,
                    q if q <= 0.0 => smooth(-px / r, px / r, q * edge - nx),
                    q => smooth(-px / r, px / r, nx - q * edge),
                };
                let skin = mix(hex(0xe4ebe9), hex(0x8fabab), smooth(0.40, 0.62, fbm(nx * 1.9 + cx + 6.0, ny * 1.9 + 3.0, 4)));
                let body = mix(hex(0x0c2c37), skin, lit * (0.72 + 0.28 * (1.0 - d * d).max(0.0).sqrt()));
                c = mix(c, body, smooth(1.0 + px / r, 1.0 - px / r, d));
            }
            c
        }
        Orb::Hole => {
            let (rx, ry) = (x * 0.97 + y * 0.24, y * 0.97 - x * 0.24);
            let disk = rx.hypot(ry / 0.20);
            let glow = smooth(0.72, 0.95, disk) * smooth(2.45, 1.05, disk) * (0.55 + 0.45 * noise(disk * 13.0, 2.0)) * (1.0 - 0.38 * (rx / 2.4));
            let hot = |k: f32| mix(hex(MIST), WHITE, smooth(2.0, 0.9, disk) * k);
            let mut c = add(c, hex(TEAL), (-(far - 0.6).max(0.0) * 1.9).exp() * 0.30);
            if ry < 0.0 {
                c = add(c, hot(0.8), glow * 0.9);
            }
            // light from behind, bent around it
            let halo = (-((far - 0.70) / 0.085).powi(2)).exp() * (0.55 + 0.45 * smooth(0.5, -0.7, ry));
            c = add(c, hex(0xcfe6e1), halo * 0.95);
            c = mix(c, hex(0x010509), thin(far, 0.60));
            c = add(c, WHITE, (-((far - 0.612) / 0.018).powi(2)).exp() * 0.55);
            if ry >= 0.0 {
                c = mix(c, hot(1.0), (glow * 1.05).min(1.0));
            }
            c
        }
    }
}

/// Paint it, as 0x00RRGGBB pixels.
pub fn render(s: Sky) -> Vec<u32> {
    // Everything but the body has the same size as on the start page, so this looks cut out of it.
    let unit = 1.0 / (700.0 * s.scale);
    let (mx, my) = (s.mid.0 as f32, s.mid.1 as f32);
    let (floor, tint) = (s.h as f32 * unit, mix(hex(DEEP), hex(s.tint), 0.55));
    paint(s.w.max(0) as usize, s.h.max(0) as usize, move |px, py| {
        let (x, y) = (px * unit, py * unit);
        // Brighter around the body, and dark below the title.
        let near = (-((px - mx) * unit / 0.34).powi(2)).exp();
        let mut c = ramp(&[INK, 0x052230, DEEP], y / floor);
        let cloud = fbm(x * 3.4 + 2.0, y * 3.4 + 5.0, 5);
        let mist = smooth(0.26, 0.72, cloud) * near;
        c = mix(c, tint, 0.62 * near * (0.55 + 0.45 * y / floor));
        c = add(c, mix(tint, hex(SILVER), 0.25), mist * 0.30);
        let dim = 0.35 + 0.65 * near;
        c = add(c, WHITE, stars(x, y, 0.17) * dim);
        c = add(c, [0.85, 0.97, 0.95], stars(x * 1.9 + 4.0, y * 1.9 + 1.0, 0.10 + 0.22 * near) * dim * 0.7);
        if s.size > 0 {
            let k = 1.0 / s.size as f32;
            c = draw(s.orb, c, ((px - mx) * k, (py - my) * k), k * 0.75);
        }
        if s.ground {
            let far = ridge(x, 11.0, floor - 0.004, 0.13, 2.2);
            if y > far {
                c = mix(hex(0x0f303a), hex(0x072531), smooth(far, floor, y));
            }
            let front = ridge(x, 37.0, floor + 0.035, 0.13, 3.4) - 0.006 * noise(x * 110.0, 2.0);
            if y > front {
                c = mix(hex(0x041722), hex(0x010709), smooth(front, floor, y));
            }
        }
        c
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Orb::*;

    const ALL: [Orb; 14] = [Rings, Aurora, Moons, Comet, Eclipse, Lines, Pulsar, Shower, Moon, Galaxy, Trails, Beacon, Phases, Hole];

    fn light(c: u32) -> f64 {
        let f = |s: u32| {
            let v = (c >> s & 255) as f64 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0)
    }

    fn strip(orb: Orb, tint: u32) -> Sky {
        Sky { orb, w: 860, h: 88, mid: (760, 44), size: 32, scale: 1.0, tint, ground: false }
    }

    /// Every body shows, and no two look the same.
    #[test]
    fn benda_langit_berbeda() {
        let bare = render(Sky { size: 0, ..strip(Rings, 0x4b7273) });
        let all = ALL.map(|o| render(strip(o, 0x4b7273)));
        for (i, a) in all.iter().enumerate() {
            let changed = a.iter().zip(&bare).filter(|(x, y)| x != y).count();
            assert!(changed > 600, "{:?} hampir tidak terlihat: {changed}", ALL[i]);
            assert!(all[..i].iter().all(|b| a != b), "{:?}", ALL[i]);
        }
        assert!(render(Sky { w: 0, ..strip(Moon, 0) }).is_empty());
    }

    /// The title and the line below it can be read on every theme: white on the left half of the strip (WCAG AA).
    #[test]
    fn judul_terbaca() {
        for tint in [0x4b7273, 0x7b3cff, 0x2468ff, 0x12996a, 0xb4631a, 0xff2f74, 0x1c8fd6, 0xff2bd6, 0xf0562a, 0x5a8f3c, 0x7a4a2c, 0x5a6472] {
            let px = render(strip(Beacon, tint));
            let part: Vec<f64> = (0..88).flat_map(|y| (20..430).map(move |x| y * 860 + x)).map(|i| light(px[i])).collect();
            let mean = part.iter().sum::<f64>() / part.len() as f64;
            assert!(1.05 / (mean + 0.05) >= 10.0, "{tint:06x} {mean}");
        }
    }

    /// Run with GENNIUM_PRATINJAU=folder to save one BMP with every body, on a strip and on an empty page.
    #[test]
    fn pratinjau_benda_langit() {
        let Some(dir) = std::env::var_os("GENNIUM_PRATINJAU") else { return };
        let (w, h) = (1720usize, 176usize);
        for (name, tall) in [("benda", false), ("benda-besar", true)] {
            let h = if tall { 640 } else { h };
            let mut px = Vec::new();
            for orb in ALL {
                let (mid, size) = if tall { ((860, 330), 104) } else { ((1520, 88), 64) };
                let t = std::time::Instant::now();
                px.extend(render(Sky { orb, w: w as i32, h: h as i32, mid, size, scale: 2.0, tint: 0x4b7273, ground: tall }));
                println!("{orb:?} {tall} {:?}", t.elapsed());
            }
            std::fs::write(std::path::Path::new(&dir).join(format!("{name}.bmp")), crate::scene::bmp(&px, w, h * ALL.len())).unwrap();
        }
    }
}
