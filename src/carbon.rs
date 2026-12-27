//! The carbon footprint of browsing, after version 4 of the Sustainable Web Design Model
//! (https://sustainablewebdesign.org/estimating-digital-emissions/): every gigabyte takes electricity in data centers,
//! networks, and devices, and so does making them. The bytes are counted by the engine, not guessed from the pages.
//! Only totals per day are kept, on this computer; no addresses.
use serde::{Deserialize, Serialize};

/// Kilowatt-hours per gigabyte for data centers, networks, and devices: to run them, and to make them.
const RUN: f64 = 0.055 + 0.059 + 0.080;
const MAKE: f64 = 0.012 + 0.013 + 0.081;
/// Grams of CO2e per kilowatt-hour: the average of the world, as in the model.
const GRID: f64 = 494.0;
/// Grams of CO2e per gigabyte of a billion bytes.
pub const PER_GB: f64 = (RUN + MAKE) * GRID;
pub const METHOD: &str = "https://sustainablewebdesign.org/estimating-digital-emissions/";
/// Days kept, today included.
const KEPT: i32 = 30;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Day {
    /// Days since 1 January 1970, in local time.
    pub day: i32,
    pub bytes: u64,
    /// Electricity used by the processor, where the system measures it.
    pub joules: f64,
}

#[derive(Default)]
pub struct Log {
    pub days: Vec<Day>,
    today: i32,
    /// What the engine had counted the last time.
    seen: (u64, f64),
    /// There is something new to save.
    pub dirty: bool,
}

pub fn grams(bytes: u64) -> f64 {
    bytes as f64 / 1e9 * PER_GB
}

/// A weight, short enough for the toolbar.
pub fn weight(g: f64) -> String {
    match g {
        g if g < 0.005 => "0 g".into(),
        g if g < 0.995 => format!("{g:.2} g"),
        g if g < 9.95 => format!("{g:.1} g"),
        g if g < 999.5 => format!("{g:.0} g"),
        g => format!("{:.1} kg", g / 1000.0),
    }
}

/// Electricity in a unit that leaves something to read.
pub fn power(joules: f64) -> String {
    match joules / 3.6 {
        m if m < 9.95 => format!("{m:.1} mWh"),
        m if m < 999.5 => format!("{m:.0} mWh"),
        m => format!("{:.1} Wh", m / 1000.0),
    }
}

/// The number of a day in the calendar, counted from 1 January 1970.
pub fn day_number(y: i32, m: i32, d: i32) -> i32 {
    // Years start in March here, so that a leap day comes last.
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    y * 365 + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (153 * m + 2) / 5 + d - 719_469
}

impl Log {
    pub fn new(days: Vec<Day>) -> Self {
        Self { days, ..Default::default() }
    }

    /// `now`: bytes and joules since Gennium started. `true` when the toolbar has to show another number.
    pub fn add(&mut self, day: i32, now: (u64, f64)) -> bool {
        let before = weight(self.today().0);
        let (bytes, joules) = (now.0.saturating_sub(self.seen.0), (now.1 - self.seen.1).max(0.0));
        (self.seen, self.today) = (now, day);
        if bytes > 0 || joules > 0.0 {
            let i = self.days.iter().position(|d| d.day == day).unwrap_or_else(|| {
                self.days.retain(|d| d.day > day - KEPT);
                self.days.push(Day { day, ..Default::default() });
                self.days.len() - 1
            });
            self.days[i].bytes += bytes;
            self.days[i].joules += joules;
            self.dirty = true;
        }
        before != weight(self.today().0)
    }

    /// Grams, bytes, and joules of today.
    pub fn today(&self) -> (f64, u64, f64) {
        self.days.iter().find(|d| d.day == self.today).map_or((0.0, 0, 0.0), |d| (grams(d.bytes), d.bytes, d.joules))
    }

    /// Grams of the last 30 days.
    pub fn month(&self) -> f64 {
        grams(self.days.iter().filter(|d| d.day > self.today - KEPT && d.day <= self.today).map(|d| d.bytes).sum())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angka_model() {
        // 0.300 kWh for each gigabyte, at 494 grams for each kilowatt-hour.
        assert!((PER_GB - 148.2).abs() < 1e-9 && (grams(2_000_000_000) - 296.4).abs() < 1e-9 && grams(0) == 0.0);
        for (g, t) in [(0.0, "0 g"), (0.004, "0 g"), (0.31, "0.31 g"), (0.996, "1.0 g"), (4.26, "4.3 g"), (9.96, "10 g"), (148.2, "148 g"), (999.6, "1.0 kg"), (2340.0, "2.3 kg")] {
            assert_eq!(weight(g), t);
        }
        assert_eq!([11.0, 360.0, 7200.0].map(power), ["3.1 mWh", "100 mWh", "2.0 Wh"]);
    }

    #[test]
    fn hari_berganti() {
        assert_eq!((day_number(1970, 1, 1), day_number(2000, 3, 1), day_number(2024, 2, 29), day_number(2026, 12, 27)), (0, 11017, 19782, 20814));
        assert_eq!(day_number(2027, 1, 1) - day_number(2026, 12, 31), 1);
        let mut l = Log::new(vec![Day { day: 70, bytes: 7, joules: 0.0 }, Day { day: 90, bytes: 1_000_000_000, joules: 1.0 }]);
        assert!(l.add(100, (100_000_000, 2.0)) && l.dirty);
        assert!(!l.add(100, (100_000_000, 2.0)), "nothing new");
        l.add(100, (150_000_000, 5.0));
        assert_eq!((l.today().1, l.today().2), (150_000_000, 5.0));
        assert!((l.month() - grams(1_150_000_000)).abs() < 1e-9 && l.days.len() == 2, "day 70 is too old");
        // At midnight the toolbar starts again from nothing, and only what is new counts for the new day.
        assert!(l.add(101, (150_000_000, 5.0)) && l.today().1 == 0);
        l.add(101, (150_000_500, 5.0));
        assert_eq!((l.today().1, l.days.len()), (500, 3));
    }
}
