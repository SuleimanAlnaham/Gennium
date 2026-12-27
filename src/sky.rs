//! Two wallpapers in the colors of a storm at night. The tools come from `src/scene.rs`.
use super::*;

const INK: u32 = 0x041420;
const DEEP: u32 = 0x042631;
const TEAL: u32 = 0x4b7273;
const MIST: u32 = 0x86b9b1;
const SILVER: u32 = 0xcfd6d6;

/// From the zenith to the horizon: morning, noon, evening, and night.
const SKY: [[u32; 5]; 4] = [
    [0x0a3440, 0x24535a, 0x4b7273, 0x86b9b1, 0xdfe5e0],
    [0x17525d, 0x397178, 0x6a9c98, 0xa5cdc6, 0xe6ecea],
    [0x041a26, 0x0b323d, 0x2c5559, 0x5f8f8b, 0xb3cfc9],
    [0x020a12, INK, DEEP, 0x0f3d48, 0x356266],
];

/// The universe over dark hills: the Milky Way, and a planet with rings beside the search box.
/// `heat` (0 to 1) makes the planet and the band of stars glow, `phase` is the time of day. In a narrow window the planet
/// is smaller and moves to the right, so that its rings leave `room` for the time and date in the middle.
pub fn semesta(x: f32, y: f32, ar: f32, heat: f32, phase: usize, room: f32) -> Rgb {
    let power = 0.45 + heat * 1.1; // 1 at medium heat
    let night = [0.30, 0.10, 0.62, 1.0][phase.min(3)];
    let mut c = ramp(&SKY[phase.min(3)], (y / 0.88).powf(1.45));

    // the Milky Way, from the lower left to the upper right
    let along = x * 0.80 - y * 0.60;
    let across = x * 0.60 + y * 0.80 - (0.44 + ar * 0.18) + (fbm(along * 2.0 + 3.0, 6.0, 3) - 0.47) * 0.16;
    let cloud = fbm(x * 3.4 + 2.0, y * 3.4 + 5.0, 6);
    let lane = smooth(0.40, 0.62, fbm(along * 5.0 + 9.0, across * 9.0 + 2.0, 5));
    let band = (-(across / 0.17).powi(2)).exp();
    let mist = band * smooth(0.28, 0.72, cloud) * (1.0 - 0.62 * lane * (-(across / 0.07).powi(2)).exp());
    c = add(c, mix(hex(TEAL), hex(SILVER), smooth(0.45, 0.8, cloud) * band), mist * night * 0.62 * (0.6 + 0.4 * power));

    // stars, closer together inside the band
    let dim = smooth(0.90, 0.35, y) * night;
    c = add(c, [0.92, 1.0, 0.98], stars(x, y, 0.15) * dim);
    c = add(c, [0.85, 0.97, 0.95], stars(x * 1.9 + 4.0, y * 1.9 + 1.0, 0.10 + 0.34 * band) * dim * 0.7);
    c = add(c, [0.95, 1.0, 1.0], stars(x * 3.1 + 1.0, y * 3.1 + 7.0, 0.30 * band) * dim * 0.5);

    // three falling stars, the last one beside the date
    let beside = if room > 0.0 { (ar * 0.36).min(ar / 2.0 - room - 0.09) } else { ar * 0.36 };
    for (sx, sy, len) in [(ar * 0.20, 0.13, 0.17), (ar * 0.47, 0.055, 0.10), (beside, 0.30, 0.07)] {
        let (px, py) = (x - sx, y - sy);
        let t = (px * 0.86 + py * 0.51) / len; // 0 at the tail, 1 at the head
        let d = (py * 0.86 - px * 0.51).abs();
        if (0.0..=1.0).contains(&t) {
            c = add(c, hex(0xe9f2f0), smooth(0.0022 * t + 0.0004, 0.0, d) * t * t * (0.25 + 0.75 * night));
        }
    }

    // the planet: its glow, the far half of the rings, the globe, and the near half
    let r = if room > 0.0 { 0.155 * smooth(0.7, 1.8, ar).max(0.55) } else { 0.155 };
    let at = if room > 0.0 { (ar * 0.785).max(ar / 2.0 + room + r * 2.2) } else { ar * 0.785 };
    let (dx, dy) = (x - at, y - 0.385);
    let far = dx.hypot(dy);
    c = add(c, hex(MIST), (-(far - r).max(0.0) * 9.0 / power).exp() * 0.30 * power);
    let (rx, ry) = (dx * 0.94 + dy * 0.34, dy * 0.94 - dx * 0.34); // tilted
    let ring = rx.hypot(ry / 0.24) / r;
    let grooves = 0.55 + 0.45 * noise(ring * 34.0, 3.0);
    let gap = 1.0 - 0.85 * (-((ring - 1.86) / 0.035).powi(2)).exp();
    let rings = smooth(1.32, 1.40, ring) * smooth(2.32, 2.16, ring) * grooves * gap;
    let ring_color = mix(hex(TEAL), hex(0xe4ebe9), smooth(1.35, 1.75, ring) * smooth(2.4, 1.8, ring));
    if ry < 0.0 {
        c = mix(c, ring_color, rings * 0.80);
    }
    if far < r + 0.004 {
        let (nx, ny) = (dx / r, dy / r);
        let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
        let light = (-0.62 * nx - 0.46 * ny + 0.63 * nz).max(0.0);
        // bands of clouds that follow the tilt
        let lat = ry / r;
        let wave = (fbm(rx / r * 1.6 + 5.0, lat * 7.0, 4) - 0.47) * 0.30;
        let strip = fbm((lat + wave) * 5.2 + 20.0, 1.0, 4);
        let skin = ramp(&[0x123f49, TEAL, 0x6fa29d, MIST, SILVER], smooth(0.22, 0.74, strip));
        let mut g = mix([0.008, 0.035, 0.055], skin, light.powf(0.85) * (0.80 + 0.20 * power.min(1.2)));
        // the shadow of the rings on the globe, and the thin air at its lit edge
        let shade = (-((lat - 0.20 + nz * 0.05) / 0.045).powi(2)).exp();
        g = mix(g, hex(INK), shade * 0.55 * smooth(0.05, 0.4, light));
        g = add(g, hex(MIST), (1.0 - nz).powi(3) * smooth(0.0, 0.5, light + 0.15) * 0.75);
        c = mix(c, g, smooth(r + 0.0015, r - 0.0015, far));
    }
    if ry >= 0.0 {
        c = mix(c, ring_color, rings * 0.88);
    }

    // a small moon
    let (mx, my) = (x - at + if room > 0.0 { r * 1.84 } else { ar * 0.16 }, y - 0.165);
    let m = mx.hypot(my);
    if m < 0.024 {
        let nz = (1.0 - (m / 0.024).powi(2)).max(0.0).sqrt();
        let light = (-0.62 * mx / 0.024 - 0.46 * my / 0.024 + 0.63 * nz).max(0.0);
        c = mix(c, mix(hex(DEEP), hex(SILVER), light), smooth(0.024, 0.0225, m));
    }

    // haze over the horizon and two rows of hills
    let hills = ridge(x, 11.0, 0.93, 0.19, 1.9);
    if y > hills {
        let fog = smooth(hills + 0.16, hills, y);
        c = mix(hex([0x1d454c, 0x2b5a60, 0x0f303a, 0x072531][phase.min(3)]), hex([0x47706f, 0x5f8b88, 0x234e53, 0x113c46][phase.min(3)]), fog * 0.8);
    }
    let near = ridge(x, 37.0, 1.02, 0.18, 3.0) - 0.010 * noise(x * 110.0, 2.0);
    if y > near {
        c = mix(hex(0x041722), hex(0x010709), smooth(near, 1.0, y));
    }
    c
}

/// One bolt: how bright it is here. It starts at `(bx, top)` and leans by `lean`.
fn bolt(x: f32, y: f32, bx: f32, top: f32, end: f32, lean: f32, seed: f32) -> (f32, f32) {
    if y < top || y > end {
        return (0.0, 0.0);
    }
    let t = y - top;
    let path = |t: f32| bx + lean * t + (fbm(t * 7.0, seed, 3) - 0.45) * 0.20 * smooth(0.0, 0.06, t) + (noise(t * 46.0, seed + 5.0) - 0.5) * 0.016;
    let d = (x - path(t)).abs();
    // It comes out of the clouds, so neither the light nor the bolt starts at an edge.
    let mut core = smooth(0.0030, 0.0004, d) * smooth(0.0, 0.07, t);
    let glow = (-d * 42.0).exp() * smooth(-0.01, 0.16, t);
    // thin branches that leave the bolt and fade
    for k in 0..3 {
        let from = (end - top) * (0.18 + 0.24 * k as f32 + 0.05 * hash(seed as i32, k));
        let s = t - from;
        let long = 0.16 + 0.08 * hash(k, seed as i32);
        if (0.0..long).contains(&s) {
            let side = if (k + seed as i32) % 2 == 0 { 1.0 } else { -1.0 };
            let b = path(from) + side * s * 0.62 + (noise(s * 60.0, seed + k as f32 * 9.0) - 0.5) * 0.020;
            core = core.max(smooth(0.0018, 0.0002, (x - b).abs()) * (1.0 - s / long) * 0.55);
        }
    }
    (core, glow)
}

/// Lightning over hills and a lake.
pub fn badai(x: f32, y: f32, ar: f32) -> Rgb {
    const SHORE: f32 = 0.665;
    let water = y > SHORE;
    let ripple = if water { (noise(x * 9.0, (y - SHORE) * 210.0) - 0.5) * 0.05 * smooth(SHORE, 1.0, y).max(0.15) } else { 0.0 };
    let (sx, sy) = if water { (x + ripple, SHORE - (y - SHORE) * 1.55) } else { (x, y) };

    // clouds, lit from inside on the right
    let lit = (-((sx / ar - 0.74) * 1.9).powi(2) - ((sy - 0.24) * 1.7).powi(2)).exp();
    let cloud = fbm(sx * 1.9 + 4.0, sy * 3.1 + 2.0, 6);
    let mut c = ramp(&[INK, DEEP, 0x1f4b51, TEAL, 0x7aaea7, 0xa9cdc6], lit * 0.74 + (cloud - 0.47) * 0.85 + 0.05);
    let heavy = smooth(0.46, 0.68, fbm(sx * 1.5 + 11.0, sy * 4.2 + 8.0, 5)) * smooth(0.36, 0.02, sy);
    c = mix(c, hex(0x05202c), heavy * 0.86);
    // folds of the clouds near the light
    let fold = fbm(sx * 5.5 + cloud * 2.4, sy * 9.0 + 3.0, 5);
    c = mix(c, hex(0x2a5a5e), smooth(0.44, 0.70, fold) * smooth(0.55, 0.05, sy) * 0.50);

    let mut white = 0.0f32;
    for (bx, top, lean, seed) in [(0.615, 0.05, 0.06, 3.0), (0.705, 0.20, -0.03, 8.0), (0.795, 0.13, 0.16, 14.0), (0.935, 0.09, 0.14, 22.0)] {
        let (core, glow) = bolt(sx, sy, bx * ar, top, SHORE, lean, seed);
        c = add(c, hex(0xa9d6ce), glow * 0.24);
        white = white.max(core);
    }
    c = mix(c, [0.97, 1.0, 1.0], white * if water { 0.0 } else { 1.0 });

    let hills = ridge(sx, 52.0, 0.70, 0.26, 1.7);
    if sy > hills {
        c = mix(hex(0x03141d), hex(0x01080d), smooth(hills, SHORE, sy));
    }
    if water {
        let deep = smooth(SHORE, 1.0, y);
        c = mix(c, hex(0x03161f), 0.52 + 0.22 * deep);
        // the bolts as broken columns of light on the water
        for bx in [0.63, 0.70, 0.84, 0.97] {
            let d = (x - bx * ar).abs();
            let broken = smooth(0.52, 0.80, noise(x * 26.0, y * 190.0));
            c = add(c, hex(0xb5dbd4), smooth(0.055, 0.0, d) * broken * 0.42 * (1.0 - 0.5 * deep));
        }
    }
    // rain far away
    let rain = noise(sx * 150.0 + sy * 22.0, sy * 6.0);
    add(c, hex(MIST), smooth(0.78, 1.0, rain) * lit * 0.10 * if water { 0.0 } else { 1.0 })
}
