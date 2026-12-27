//! The shapes of Gennium's marks as outlines: the letter G with its moon, the planet, and the comet. GDI+ fills them on
//! Windows. macOS draws the same shapes with curves of its own, and a test there compares the two.
pub type Point = (f32, f32);

/// Points along an oval around `c`, moved outward by `out`; angles in degrees, 0 = right, clockwise.
fn along(c: Point, r: Point, out: f32, from: f32, to: f32) -> Vec<Point> {
    let n = ((to - from).abs() / 5.0).ceil().max(2.0);
    let at = |i: usize| {
        let (sin, cos) = (from + (to - from) * i as f32 / n).to_radians().sin_cos();
        // Straight away from the line, which on a flat oval is not away from its middle.
        let away = (r.1 * cos).hypot(r.0 * sin);
        (c.0 + r.0 * cos + out * r.1 * cos / away, c.1 + r.1 * sin + out * r.0 * sin / away)
    };
    (0..=n as usize).map(at).collect()
}

/// A line `t` thick along that oval.
fn band(c: Point, r: Point, t: f32, from: f32, to: f32) -> Vec<Point> {
    let mut p = along(c, r, t / 2.0, from, to);
    p.extend(along(c, r, -t / 2.0, to, from));
    p
}

pub fn disc(c: Point, r: f32) -> Vec<Point> {
    along(c, (r, r), 0.0, 0.0, 360.0)
}

/// A straight line `t` thick with round ends.
fn stick(a: Point, b: Point, t: f32) -> Vec<Point> {
    let turn = (b.1 - a.1).atan2(b.0 - a.0).to_degrees();
    let mut p = along(b, (t / 2.0, t / 2.0), 0.0, turn - 90.0, turn + 90.0);
    p.extend(along(a, (t / 2.0, t / 2.0), 0.0, turn + 90.0, turn + 270.0));
    p
}

/// The letter, which runs like an orbit, in parts that overlap; on a grid of 100 x 100.
pub fn letter() -> [Vec<Point>; 3] {
    let (c, r, open) = ((50.0, 50.0), 36.0, -73.0f32);
    let start = (c.0 + r * open.to_radians().cos(), c.1 + r * open.to_radians().sin());
    [band(c, (r, r), 14.0, open, -360.0), disc(start, 7.0), stick((59.0, 50.0), (86.0, 50.0), 14.0)]
}

/// The moon on the same orbit, where the letter opens.
pub fn moon() -> Vec<Point> {
    let turn = (-38.0f32).to_radians();
    disc((50.0 + 36.0 * turn.cos(), 50.0 + 36.0 * turn.sin()), 8.6)
}

/// A planet with rings, and stars; on a grid of 260 x 84. In the order they are painted: the stars, the rings behind
/// the globe, the globe, and the rings in front of it.
pub struct Planet {
    pub stars: Vec<Vec<Point>>,
    pub behind: Vec<Vec<Point>>,
    pub globe: Vec<Point>,
    pub front: Vec<Vec<Point>>,
}

pub fn planet() -> Planet {
    const STARS: [(f32, f32, f32); 7] = [(18., 58., 1.3), (46., 24., 2.0), (78., 66., 1.0), (92., 12., 1.2), (118., 40., 1.6), (226., 14., 2.1), (246., 52., 1.2)];
    let (sin, cos) = (-0.30f32).sin_cos();
    let lean = |p: Vec<Point>| -> Vec<Point> { p.into_iter().map(|(x, y)| (172.0 + x * cos - y * sin, 43.0 + x * sin + y * cos)).collect() };
    let rings = |from: f32| [((56.0, 14.0), 3.4), ((47.0, 11.5), 1.6)].map(|(r, t)| lean(band((0.0, 0.0), r, t, from, from + 180.0))).to_vec();
    Planet { stars: STARS.iter().map(|s| disc((s.0, s.1), s.2)).collect(), behind: rings(180.0), globe: disc((172.0, 43.0), 29.0), front: rings(0.0) }
}

/// A comet in a square of 1 x 1: the tab that burns out by itself, and the memory in use.
pub fn comet() -> [Vec<Point>; 4] {
    const T: f32 = 0.092;
    let tail = |a, b| stick(a, b, T);
    [tail((0.52, 0.50), (0.96, 0.06)), tail((0.33, 0.40), (0.62, 0.11)), tail((0.62, 0.69), (0.91, 0.40)), band((0.29, 0.72), (0.20, 0.20), T, 0.0, 360.0)]
}

/// A leaf, on a grid of 1 x 1: both edges and the vein, as lines.
pub fn leaf() -> Vec<Vec<Point>> {
    const T: f32 = 0.088;
    const STEPS: usize = 9;
    let (foot, tip) = ((0.25, 0.75), (0.91, 0.09));
    let mut p = vec![stick((0.08, 0.92), (0.60, 0.40), T)];
    for bend in [(0.02, 0.10), (0.90, 0.98)] {
        let at = |i: usize| {
            let t = i as f32 / STEPS as f32;
            let mix = |a: f32, b: f32, c: f32| a * (1.0 - t) * (1.0 - t) + 2.0 * b * t * (1.0 - t) + c * t * t;
            (mix(foot.0, bend.0, tip.0), mix(foot.1, bend.1, tip.1))
        };
        p.extend((0..STEPS).map(|i| stick(at(i), at(i + 1), T)));
    }
    p
}
