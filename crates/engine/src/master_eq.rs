// SPDX-License-Identifier: GPL-3.0-or-later
//! Klangregelung auf dem Lautsprecherweg: sechs Bänder zum Anpassen an Raum und Anlage (dröhnender Saal,
//! kleine Boxen). Getrennt vom EQ je Player, der zum Mischen da ist.
//!
//! Unten ein Kuhschwanz bei 60 Hz, oben einer bei 15 kHz, dazwischen Glockenfilter (Audio-EQ-Cookbook).
//! Damit Anhebungen nicht übersteuern, sinkt der Pegel vorher um die stärkste Anhebung (Pegelausgleich).
//! Änderungen gleiten über einige Millisekunden, Ein- und Ausschalten blendet weich über.
//!
//! Läuft im Audio-Thread: keine Allokation, feste Zustände.

/// Anzahl der Bänder.
pub const BANDS: usize = 6;
/// Mittenfrequenzen bzw. Eckfrequenzen der Kuhschwänze in Hz.
pub const FREQS: [f32; BANDS] = [60.0, 150.0, 400.0, 1000.0, 2400.0, 15000.0];
/// Stellbereich je Band in dB (±).
pub const MAX_DB: f32 = 12.0;
/// Güte der Glockenfilter: breit genug, dass benachbarte Bänder ineinander übergehen.
const Q: f32 = 1.0;
/// So schnell gleiten die Bänder (dB je Sekunde) und das Ein-/Ausschalten (Anteil je Sekunde).
const DB_PER_SEC: f32 = 120.0;
const MIX_PER_SEC: f32 = 40.0;

#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z: [[f32; 2]; 2],
}

#[derive(Clone, Copy)]
enum Kind {
    LowShelf,
    Peak,
    HighShelf,
}

impl Biquad {
    /// Koeffizienten setzen (Zustand bleibt, damit es beim Verstellen nicht knackt).
    fn design(&mut self, kind: Kind, f: f32, db: f32, rate: f32) {
        let a = 10f32.powf(db / 40.0);
        let w0 = 2.0 * std::f32::consts::PI * (f / rate).min(0.45);
        let (sin, cos) = w0.sin_cos();
        let (b0, b1, b2, a0, a1, a2) = match kind {
            Kind::Peak => {
                let alpha = sin / (2.0 * Q);
                (1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a)
            }
            Kind::LowShelf | Kind::HighShelf => {
                // Steilheit S = 1
                let alpha = sin / 2.0 * std::f32::consts::SQRT_2;
                let sq = 2.0 * a.sqrt() * alpha;
                if matches!(kind, Kind::LowShelf) {
                    (
                        a * ((a + 1.0) - (a - 1.0) * cos + sq),
                        2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                        a * ((a + 1.0) - (a - 1.0) * cos - sq),
                        (a + 1.0) + (a - 1.0) * cos + sq,
                        -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                        (a + 1.0) + (a - 1.0) * cos - sq,
                    )
                } else {
                    (
                        a * ((a + 1.0) + (a - 1.0) * cos + sq),
                        -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                        a * ((a + 1.0) + (a - 1.0) * cos - sq),
                        (a + 1.0) - (a - 1.0) * cos + sq,
                        2.0 * ((a - 1.0) - (a + 1.0) * cos),
                        (a + 1.0) - (a - 1.0) * cos - sq,
                    )
                }
            }
        };
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    #[inline]
    fn run(&mut self, c: usize, x: f32) -> f32 {
        let z = &mut self.z[c];
        let y = self.b0 * x + z[0];
        z[0] = self.b1 * x - self.a1 * y + z[1];
        z[1] = self.b2 * x - self.a2 * y;
        y
    }
}

fn kind(band: usize) -> Kind {
    match band {
        0 => Kind::LowShelf,
        b if b == BANDS - 1 => Kind::HighShelf,
        _ => Kind::Peak,
    }
}

pub struct MasterEq {
    rate: f32,
    on: bool,
    /// Gewünschte und gerade wirksame Pegel in dB.
    target: [f32; BANDS],
    current: [f32; BANDS],
    filters: [Biquad; BANDS],
    /// Anteil des bearbeiteten Signals (0 = aus, 1 = an), gleitet beim Umschalten.
    mix: f32,
    /// Pegelausgleich als Faktor.
    pregain: f32,
}

impl MasterEq {
    pub fn new(sample_rate: u32) -> Self {
        let mut eq = Self { rate: sample_rate.max(1) as f32, on: false, target: [0.0; BANDS], current: [0.0; BANDS], filters: [Biquad::default(); BANDS], mix: 0.0, pregain: 1.0 };
        eq.design();
        eq
    }

    /// Ein/aus und Pegel je Band in dB (begrenzt auf ±[`MAX_DB`]).
    pub fn set(&mut self, on: bool, gains: [f32; BANDS]) {
        self.on = on;
        self.target = gains.map(|g| if g.is_finite() { g.clamp(-MAX_DB, MAX_DB) } else { 0.0 });
    }

    fn design(&mut self) {
        for (b, f) in self.filters.iter_mut().enumerate() {
            f.design(kind(b), FREQS[b], self.current[b], self.rate);
        }
        let boost = self.current.iter().fold(0.0f32, |m, &g| m.max(g));
        self.pregain = 10f32.powf(-boost / 20.0);
    }

    /// Einmal je Block vor [`Self::process`]: Pegel und Umschalten ein Stück weiter gleiten lassen.
    pub fn begin_block(&mut self, frames: usize) {
        let secs = frames as f32 / self.rate;
        let step = DB_PER_SEC * secs;
        let mut changed = false;
        for (c, t) in self.current.iter_mut().zip(self.target) {
            if *c != t {
                *c = if (t - *c).abs() <= step { t } else { *c + step * (t - *c).signum() };
                changed = true;
            }
        }
        if changed {
            self.design();
        }
        let goal = if self.on { 1.0 } else { 0.0 };
        let m = MIX_PER_SEC * secs;
        self.mix = if (goal - self.mix).abs() <= m { goal } else { self.mix + m * (goal - self.mix).signum() };
        if self.mix == 0.0 {
            // Ganz aus: Zustände leeren, damit beim Einschalten kein alter Nachhall kommt
            for f in &mut self.filters {
                f.z = [[0.0; 2]; 2];
            }
        }
    }

    /// Ein Stereo-Frame durch die Klangregelung.
    #[inline]
    pub fn process(&mut self, x: [f32; 2]) -> [f32; 2] {
        if self.mix == 0.0 {
            return x;
        }
        let mut out = x;
        for (c, o) in out.iter_mut().enumerate() {
            let mut v = *o * self.pregain;
            for f in &mut self.filters {
                v = f.run(c, v);
            }
            *o = v;
        }
        if self.mix < 1.0 {
            for c in 0..2 {
                out[c] = x[c] + (out[c] - x[c]) * self.mix;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pegel eines Sinus nach der Klangregelung in dB.
    fn gain_db(eq: &mut MasterEq, f: f32) -> f32 {
        let rate = 48_000.0;
        let mut peak = 0.0f32;
        for block in 0..400 {
            eq.begin_block(256);
            for i in 0..256 {
                let t = (block * 256 + i) as f32 / rate;
                let s = (2.0 * std::f32::consts::PI * f * t).sin() * 0.5;
                let y = eq.process([s, s]);
                if block > 300 {
                    peak = peak.max(y[0].abs());
                }
            }
        }
        20.0 * (peak / 0.5).log10()
    }

    #[test]
    fn flat_is_neutral_and_bands_hit_their_frequency() {
        let mut eq = MasterEq::new(48_000);
        eq.set(true, [0.0; BANDS]);
        for f in [50.0, 1000.0, 10_000.0] {
            assert!(gain_db(&mut eq, f).abs() < 0.1, "{f} Hz");
        }
        // Bässe −9 dB: bei 60 Hz deutlich leiser, bei 1 kHz kaum
        let mut eq = MasterEq::new(48_000);
        eq.set(true, [-9.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert!(gain_db(&mut eq, 40.0) < -7.0);
        assert!(gain_db(&mut eq, 1000.0).abs() < 0.5);
        // 1 kHz +6 dB: Pegelausgleich hält die Spitze bei 0 dB, der Rest sinkt um 6 dB
        let mut eq = MasterEq::new(48_000);
        eq.set(true, [0.0, 0.0, 0.0, 6.0, 0.0, 0.0]);
        assert!(gain_db(&mut eq, 1000.0).abs() < 0.5);
        assert!((gain_db(&mut eq, 60.0) + 6.0).abs() < 0.7);
    }

    #[test]
    fn off_passes_through_and_nonsense_is_ignored() {
        let mut eq = MasterEq::new(44_100);
        eq.set(false, [12.0; BANDS]);
        eq.begin_block(512);
        assert_eq!(eq.process([0.3, -0.2]), [0.3, -0.2]);
        eq.set(true, [f32::NAN, f32::INFINITY, -99.0, 0.0, 0.0, 0.0]);
        for _ in 0..100 {
            eq.begin_block(512);
            let y = eq.process([0.5, 0.5]);
            assert!(y.iter().all(|v| v.is_finite()));
        }
    }
}
