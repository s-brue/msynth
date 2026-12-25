//! Skins, shells, cymbals, small percussion and the sound effects of General MIDI.

use crate::dsp::*;
use crate::engine::*;
use crate::patch::Player;
use crate::strings::*;
use std::f32::consts::TAU;

/// Zeros of the Bessel functions: the modes of a circular skin, and how much a blow moves them.
const SKIN: [(f32, f32); 16] = [
    (1.0, 1.0), (1.594, 0.8), (2.136, 0.65), (2.296, 0.6), (2.653, 0.5), (2.918, 0.5), (3.156, 0.42), (3.501, 0.4), (3.6, 0.36), (3.652, 0.32), (4.06, 0.3), (4.154, 0.3), (4.601, 0.25), (4.832, 0.22),
    (5.131, 0.2), (5.55, 0.18),
];

/// Band of noise with its own envelope: wires, thousands of cymbal modes, beads, air.
#[derive(Clone, Copy)]
pub struct Hiss {
    pub hp: f32,
    pub lp: f32,
    pub amp: f32,
    pub t60: f32,
    /// time to grow: in a cymbal the energy climbs to the highs little by little
    pub rise: f32,
    pub wait: f32,
}
pub const fn hiss(hp: f32, lp: f32, amp: f32, t60: f32) -> Hiss {
    Hiss { hp, lp, amp, t60, rise: 0.0005, wait: 0.0 }
}
struct HissV {
    h: [Biquad; 2],
    l: Biquad,
    a: f32,
    k: f32,
    g: f32,
    gk: f32,
    wait: i32,
}

/// The oscillator of a drum machine: its pitch falls twice, a snap that is the click and a slower one that is
/// the blow, and it holds its level a moment before dying.
struct Tone {
    ph: f32,
    f: f32,
    snap: (f32, f32),
    fall: (f32, f32),
    level: f32,
    hold: i32,
    k: f32,
}
pub struct Drum {
    body: Option<Struck>,
    hiss: Vec<HissV>,
    /// what rings in every octave: filter, level, decay
    bands: Vec<(Biquad, f32, f32)>,
    bang: f32,
    /// falling sine: (phase, from, to, speed, level, decay)
    sweep: (f32, f32, f32, f32, f32, f32),
    tones: Vec<Tone>,
    rng: Rng,
    /// the wires follow the movement of the skin
    wires: f32,
    env: f32,
    choke: f32,
    sat: f32,
}
impl Drum {
    fn new(seed: u32) -> Self {
        Drum { body: None, hiss: vec![], bands: vec![], bang: 0.0, sweep: (0.0, 0.0, 0.0, 1.0, 0.0, 1.0), tones: vec![], rng: Rng::new(seed), wires: 0.0, env: 0.0, choke: 1.0, sat: 0.0 }
    }
    fn noise(mut self, hs: &[Hiss], v: f32) -> Self {
        for h in hs {
            self.hiss.push(HissV {
                h: [Biquad::hp(h.hp, 0.7); 2], l: Biquad::lp(h.lp, 0.7), a: h.amp * v, k: decay(h.t60), g: 0.0, gk: follow(h.rise, SR), wait: (h.wait * SR) as i32,
            });
        }
        self
    }
    /// The air of the drum, the shell, the wires, what the rest of the kit answers: noise with a level
    /// (dB) and a time to lose 30 dB (ms) for each octave from 62 Hz.
    fn ring(mut self, t: &Table, v: f32) -> Self {
        for (i, &(lev, ms)) in t.iter().enumerate() {
            let f = 62.5 * (1 << i) as f32;
            if lev > -60.0 {
                let norm = 1.0 / (0.577 * (1.57 * f / 1.2 / (SR * 0.5)).sqrt().min(1.0));
                self.bands.push((Biquad::bp(f.min(15000.0), 1.2), db(lev) * norm * v * 0.35, decay(ms * 0.002)));
            }
        }
        self
    }
    fn sweep(mut self, from: f32, to: f32, t: f32, level: f32, t60: f32) -> Self {
        self.sweep = (0.0, from, to, follow(t, SR), level, decay(t60));
        self
    }
    /// (Hz, time constant in ms) of the snap and of the fall; hold in ms, and t60
    fn tone(mut self, f: f32, snap: (f32, f32), fall: (f32, f32), level: f32, hold: f32, t60: f32) -> Self {
        let k = |ms: f32| (-1000.0 / (ms * SR)).exp();
        self.tones.push(Tone { ph: 0.0, f, snap: (snap.0, k(snap.1)), fall: (fall.0, k(fall.1)), level, hold: (hold * 0.001 * SR) as i32, k: decay(t60) });
        self
    }
    fn hot(mut self, sat: f32) -> Self {
        self.sat = sat;
        self
    }
    fn skin(mut self, f: f32, t60: f32, stick: Hammer, v: f32, tense: f32, thump: f32, ring: f32) -> Self {
        let r = &mut self.rng;
        // where it is hit changes every time, and with it the mixture of modes
        let modes: Vec<Mode> = SKIN
            .iter()
            .enumerate()
            .map(|(i, &(k, a))| Mode {
                f: f * k * r.range(0.995, 1.005), t60: t60 / (1.0 + i as f32 * (0.9 - 0.6 * ring)), hit: a * r.range(0.65, 1.2) * if i == 0 { 1.0 } else { 0.8 },
                out: 1.0 / (1.0 + i as f32 * 0.12),
            })
            .collect();
        let mut s = Struck::new(&modes, &stick, v, thump, Ear::Air, None);
        s.tense = (tense * v * v, 0.965);
        self.body = Some(s);
        self
    }
    fn plate(mut self, modes: Vec<Mode>, stick: Hammer, v: f32, thump: f32) -> Self {
        self.body = Some(Struck::new(&modes, &stick, v, thump, Ear::Air, None));
        self
    }
}
impl Engine for Drum {
    fn render(&mut self, out: &mut [f32], c: &Ctl) {
        match &mut self.body {
            Some(b) => b.render(out, c),
            None => out.fill(0.0),
        }
        for o in out.iter_mut() {
            self.env = (self.env * 0.9988).max((*o).abs());
            let nz = self.rng.bi();
            let mut y = *o;
            if self.sweep.4 > 1e-5 {
                let s = &mut self.sweep;
                s.1 += (s.2 - s.1) * s.3;
                s.0 = (s.0 + s.1 / SR).fract();
                y += (s.0 * TAU).sin() * s.4;
                s.4 *= s.5;
            }
            for t in &mut self.tones {
                t.ph = (t.ph + (t.f + t.snap.0 + t.fall.0) / SR).fract();
                t.snap.0 *= t.snap.1;
                t.fall.0 *= t.fall.1;
                y += (t.ph * TAU).sin() * t.level;
                if t.hold > 0 {
                    t.hold -= 1;
                } else {
                    t.level *= t.k;
                }
            }
            for h in &mut self.hiss {
                if h.wait > 0 {
                    h.wait -= 1;
                    continue;
                }
                h.g += (1.0 - h.g) * h.gk;
                h.a *= h.k;
                let a = h.a * h.g * (1.0 - self.wires + self.wires * (self.env * 3.0).min(1.5));
                let x = h.h[0].tick(nz);
                let x = h.h[1].tick(x);
                y += h.l.tick(x) * a;
            }
            self.bang += (1.0 - self.bang) * 0.02;
            for (f, a, k) in &mut self.bands {
                *a *= *k;
                y += f.tick(nz) * *a * self.bang;
            }
            if self.sat > 0.0 {
                y = crate::electric::sat(y * self.sat) / self.sat.sqrt();
            }
            *o = y * self.choke;
        }
    }
}

/// Modes of a cymbal: a thin plate has them evenly spread, by hundreds.
fn cymbal(rng: &mut Rng, lo: f32, hi: f32, n: usize, t60: f32, bell: f32) -> Vec<Mode> {
    (0..n)
        .map(|i| {
            let x = (i as f32 + rng.uni()) / n as f32;
            let f = lo * (hi / lo).powf(x.powf(0.8));
            Mode { f, t60: t60 * rng.range(0.5, 1.3) / (1.0 + (f / 5500.0).powi(2)), hit: rng.range(0.4, 1.0) * 0.4, out: rng.sign() * rng.range(0.3, 1.0) * (1.0 + bell * (-(f - 900.0).abs() / 700.0).exp()) }
        })
        .collect()
}
fn stick(contact_ms: f32) -> Hammer {
    Hammer { mass: 0.5, contact: contact_ms * 0.001, p: 2.0 }
}
fn mode(f: f32, t60: f32, g: f32) -> Mode {
    Mode { f, t60, hit: g, out: 1.0 }
}

type Table = [(f32, f32); 9];
const KICK: Table = [(-60.0, 1.0), (-14.0, 240.0), (-12.0, 260.0), (-15.0, 110.0), (-20.0, 110.0), (-22.0, 80.0), (-26.0, 70.0), (-36.0, 40.0), (-50.0, 30.0)];
const SNARE: Table = [(-60.0, 1.0), (-20.0, 120.0), (-10.0, 90.0), (-7.0, 90.0), (-10.0, 135.0), (-9.0, 170.0), (-9.0, 185.0), (-13.0, 190.0), (-20.0, 130.0)];
const TOM: Table = [(-60.0, 1.0), (-14.0, 420.0), (-14.0, 300.0), (-16.0, 180.0), (-20.0, 200.0), (-23.0, 150.0), (-28.0, 105.0), (-33.0, 100.0), (-40.0, 45.0)];
const HAT: Table = [(-44.0, 150.0), (-22.0, 138.0), (-10.0, 115.0), (-14.0, 110.0), (-11.0, 98.0), (-10.0, 95.0), (-4.0, 110.0), (0.0, 105.0), (-3.0, 70.0)];
const OPEN: Table = [(-50.0, 150.0), (-33.0, 298.0), (-22.0, 526.0), (-10.0, 680.0), (-7.0, 720.0), (-9.0, 1300.0), (-3.0, 863.0), (-1.0, 480.0), (-1.0, 300.0)];
const CRASH: Table = [(-45.0, 900.0), (-27.0, 1500.0), (-13.0, 700.0), (-5.0, 900.0), (-6.0, 1400.0), (-7.0, 2600.0), (-2.0, 2000.0), (-9.0, 1400.0), (-16.0, 900.0)];
const RIDE: Table = [(-45.0, 300.0), (-28.0, 300.0), (-20.0, 700.0), (-16.0, 1280.0), (-15.0, 1300.0), (-9.0, 1500.0), (-2.0, 600.0), (0.0, 260.0), (-2.0, 225.0)];
const BELL: Table = [(-45.0, 200.0), (-30.0, 200.0), (-12.0, 300.0), (-14.0, 475.0), (-9.0, 1138.0), (-3.0, 1615.0), (0.0, 1242.0), (0.0, 488.0), (-4.0, 271.0)];
/// A plate has hundreds of modes; the bright ones die first. `t` stretches the times.
fn metal(rng: &mut Rng, tab: &Table, lo: f32, n: usize, t: f32) -> Vec<Mode> {
    (0..n)
        .map(|i| {
            let x = (i as f32 + rng.uni()) / n as f32;
            let f = lo * (15000.0 / lo).powf(x);
            let o = (f / 62.5).log2().clamp(0.0, 7.99);
            let (a, b) = (tab[o as usize], tab[o as usize + 1]);
            let (lev, ms) = (lerp(a.0, b.0, o.fract()), lerp(a.1, b.1, o.fract()));
            Mode { f, t60: ms * 0.002 * t * rng.range(0.7, 1.5), hit: 0.02, out: rng.sign() * db(lev) * rng.range(0.4, 1.4) * 10.0 }
        })
        .collect()
}

/// A drum as it was measured: its modes ring exactly, and the rest is noise that follows, third by
/// third of octave, the levels of the real one.
pub struct Real {
    bank: Bank,
    wait: usize,
    rise: f32,
    rustle: Rustle,
}
fn third(i: usize) -> f32 {
    50.0 * (i as f32 / 3.0).exp2()
}
/// Gain that leaves white noise at 0 dB after the filter of each band.
fn norms() -> &'static [f32] {
    static N: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    N.get_or_init(|| {
        (0..26)
            .map(|i| {
                let mut f = [Biquad::bp(third(i).min(17500.0), 3.0); 2];
                // energy of the answer to an impulse, by the power of the noise (uniform, 1/3)
                let e: f32 = (0..48000).map(|n| { let y = f[0].tick(if n == 0 { 1.0 } else { 0.0 }); f[1].tick(y).powi(2) }).sum();
                (3.0 / e).sqrt()
            })
            .collect()
    })
}
/// Noise that follows, third by third of octave, a table of measured levels.
pub struct Rustle {
    bands: Vec<([Biquad; 2], [f32; 14], f32)>,
    t: f32,
    rng: Rng,
    k: f32,
}
impl Rustle {
    /// Levels in dB; the ones below -150 are where the measure ended.
    pub fn new(table: [[f32; 14]; 26], ratio: f32, long: f32, seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let mut bands = vec![];
        for (i, mut l) in table.into_iter().enumerate() {
            let off = rng.gauss() * 0.6;
            for j in 0..14 {
                // the recordings end; the thing goes on falling at the same pace
                l[j] = if l[j] > -150.0 { l[j] + off } else if j < 3 { -100.0 } else { l[j - 1] + (l[j - 1] - l[j - 2]).min(-6.0) * 2.0 };
            }
            if l.iter().fold(-200.0f32, |a, &b| a.max(b)) > -85.0 {
                let mut f = [Biquad::bp((third(i) * ratio).min(17500.0), 3.0); 2];
                // the noise is already there when the stick arrives
                for _ in 0..(SR * 1.5 / third(i)) as usize {
                    let x = f[0].tick(rng.bi());
                    f[1].tick(x);
                }
                bands.push((f, l, norms()[i] / ratio.sqrt()));
            }
        }
        Rustle { bands, t: 0.0, rng, k: 1.0 / long }
    }
    pub fn add(&mut self, out: &mut [f32]) {
        if self.bands.is_empty() {
            return;
        }
        const Q: usize = 8;
        for o in out.chunks_mut(Q) {
            let nz: [f32; Q] = std::array::from_fn(|_| self.rng.bi());
            let at = |t: f32| if t < 1.0 { t } else { (1.0 + t.log2()).min(12.99) };
            let ms = |t: f32, k: f32| t / SR * 1000.0 * if t > SR * 0.03 { k } else { 1.0 };
            let (a, b) = (at(ms(self.t, self.k)), at(ms(self.t + Q as f32, self.k)));
            self.t += Q as f32;
            for (f, l, n) in &mut self.bands {
                let g = |x: f32| { let i = x as usize; lerp(l[i], l[i + 1], x - i as f32) };
                let (g0, g1) = (g(a), g(b));
                if g0 < -95.0 {
                    continue;
                }
                let (g0, g1) = (db(g0) * *n, db(g1) * *n);
                for (i, o) in o.iter_mut().enumerate() {
                    let x = f[0].tick(nz[i]);
                    *o += f[1].tick(x) * lerp(g0, g1, i as f32 / Q as f32);
                }
            }
        }
        let t = 1.0 + (self.t / SR * 1000.0 * self.k).log2().max(0.0);
        let i = (t as usize).min(12);
        self.bands.retain(|b| b.1[i..].iter().any(|&l| l > -92.0) && t < 13.5);
    }
}
impl Real {
    /// `ratio` moves all the frequencies, `long` stretches the times.
    pub fn new(name: &str, vel: f32, ratio: f32, long: f32, seed: u32) -> Self {
        let get = |n: &str| crate::kit::RECS.iter().find(|r| r.name == n);
        let (hard, soft) = match get(name) {
            Some(r) => (r, None),
            None => (get(&format!("{name}_hard")).expect("measured drum"), get(&format!("{name}_soft"))),
        };
        // the modes belong to the drum and to where it is hit; the noise changes in every blow
        let mut rng = Rng::new(seed);
        let w = ((vel - 0.25) / 0.65).clamp(0.0, 1.0);
        let g = -20.0 - hard.rms;
        let mut bank = Bank::new();
        for &(f, t, a, ph) in hard.modes {
            let f = f * ratio;
            // a soft blow lasts longer on the skin and does not wake the high modes
            let dull = (1.0 - w) * 3.5 * (f / 250.0).log2().max(0.0);
            // neighbours cancel each other: they only move a little
            let a = db(a + g - dull) * rng.range(0.985, 1.015);
            bank.add(f, t * long, 0.0, 1.0, -a * ph.sin(), a * ph.cos());
        }
        let mut bands = [[0.0f32; 14]; 26];
        for (i, l) in bands.iter_mut().enumerate() {
            for (j, l) in l.iter_mut().enumerate() {
                let h = hard.grid[i][j] as f32 + g;
                *l = match soft {
                    _ if hard.grid[i][j] <= -99 => -200.0,
                    Some(s) => lerp(s.grid[i][j] as f32 - 20.0 - s.rms, h, w),
                    None => h - (1.0 - w) * 2.5 * (third(i) / 400.0).log2().max(0.0),
                };
            }
        }
        let rustle = Rustle::new(bands, ratio, long, rng.next());
        Real { bank, wait: (hard.t0 * 0.001 * SR) as usize, rise: 0.0, rustle }
    }
}
impl Engine for Real {
    fn render(&mut self, out: &mut [f32], c: &Ctl) {
        out.fill(0.0);
        if self.wait < out.len() {
            self.bank.retune(c.bend);
            self.bank.ring(&mut out[self.wait..]);
            // the stick takes 2 ms to wake the modes
            for o in &mut out[self.wait..] {
                if self.rise >= 1.0 {
                    break;
                }
                *o *= self.rise;
                self.rise += 1.0 / 96.0;
            }
        }
        self.wait = self.wait.saturating_sub(out.len());
        self.rustle.add(out);
    }
}

/// (what was measured, frequencies, times, level in dB, place, group)
fn real(kit: u8, key: u8) -> Option<(&'static str, f32, f32, f32, f32, u8)> {
    let jazz = kit == 32 || kit == 40;
    let (p, l) = match kit {
        8 => (0.97, 1.35),
        16 => (0.88, 1.25),
        _ => (1.0, 1.0),
    };
    Some(match key {
        31 | 37 => ("xstick", 1.0, 1.0, -7.0, 0.05, 0),
        35 | 36 if jazz => ("jkick", if key == 35 { 0.92 } else { 1.0 }, 1.0, 0.0, 0.0, 0),
        35 | 36 => ("kick", p * if key == 35 { 0.92 } else { 1.0 }, l, 1.0, 0.0, 0),
        38 if jazz => ("jsnare", 1.0, 1.0, 0.0, 0.05, 0),
        38 => ("snare", p, l, 0.0, 0.05, 0),
        40 => ("snare", p * 1.1, l * 0.9, 0.0, 0.05, 0),
        39 => ("clap", 1.0, 1.0, -4.0, 0.0, 0),
        41 | 43 if jazz => ("jtom3", if key == 41 { 0.8 } else { 0.92 }, 1.0, -2.0, 0.4, 0),
        45..=50 if jazz && key != 46 && key != 49 => ("jtom1", [0.8, 0.0, 0.9, 1.0, 0.0, 1.12][key as usize - 45], 1.0, -2.0, -0.1, 0),
        41 => ("tom3", 0.88 * p, l, -1.0, 0.45, 0),
        43 => ("tom3", p, l, -1.0, 0.35, 0),
        45 => ("tom2", 0.92 * p, l, -1.0, 0.12, 0),
        47 => ("tom2", 1.05 * p, l, -1.0, 0.0, 0),
        48 => ("tom1", 0.96 * p, l, -1.0, -0.15, 0),
        50 => ("tom1", 1.12 * p, l, -1.0, -0.28, 0),
        42 if jazz => ("jhat", 1.0, 1.0, -10.0, -0.3, 1),
        42 => ("hat", 1.0, 1.0, -9.0, -0.3, 1),
        44 => ("pedal", 1.0, 1.0, -14.0, -0.3, 1),
        46 => ("openhat", 1.0, 1.0, -9.0, -0.3, 1),
        49 if jazz || kit == 48 => ("clash", 1.0, 1.0, -6.0, -0.4, 0),
        49 => ("crash", 1.0, l, -6.0, -0.4, 0),
        57 => ("crash2", 1.0, l, -7.0, 0.4, 0),
        52 => ("crash2", 0.8, 0.6, -7.0, 0.3, 0),
        55 => ("splash", 1.45, 0.35, -8.0, 0.2, 0),
        51 if jazz => ("jride", 1.0, 1.0, -9.0, 0.35, 0),
        51 => ("ride", 1.0, 1.0, -9.0, 0.35, 0),
        59 => ("ride_orch", 1.0, 1.0, -10.0, 0.35, 0),
        53 => ("bell", 1.0, 1.0, -9.0, 0.35, 0),
        54 => ("tamb", 1.0, 1.0, -9.0, 0.2, 0),
        56 => ("cowbell", 1.15, 0.9, -8.0, 0.15, 0),
        58 => ("vibraslap", 1.0, 1.0, -9.0, -0.2, 0),
        60 => ("bongo_h", 1.0, 1.0, -5.0, -0.3, 0),
        61 => ("bongo_l", 1.0, 1.0, -5.0, -0.3, 0),
        62 => ("conga_open", 1.25, 0.35, -5.0, 0.3, 0),
        63 => ("conga_open", 1.15, 1.0, -4.0, 0.3, 0),
        64 => ("tumba", 1.0, 1.0, -4.0, 0.3, 0),
        65 => ("timbale", 1.35, 1.0, -5.0, 0.15, 0),
        66 => ("timbale", 1.0, 1.0, -5.0, 0.1, 0),
        67 => ("agogo_hi", 1.0, 1.0, -9.0, -0.2, 0),
        68 => ("agogo_hi", 0.75, 1.0, -9.0, -0.2, 0),
        69 => ("cabasa", 1.0, 1.0, -11.0, -0.25, 0),
        70 => ("shaker_s", 1.1, 0.8, -12.0, -0.25, 0),
        82 => ("shaker", 1.0, 1.0, -11.0, -0.25, 0),
        73 => ("guiro_s", 1.0, 1.0, -9.0, 0.25, 3),
        74 => ("guiro_l", 1.0, 1.0, -9.0, 0.25, 3),
        75 => ("claves", 1.0, 1.0, -8.0, 0.1, 0),
        76 => ("wood_hi", 1.0, 1.0, -8.0, 0.1, 0),
        77 => ("woodb2", 0.75, 1.0, -8.0, 0.1, 0),
        80 => ("tri_mute", 1.0, 0.5, -11.0, 0.3, 2),
        81 => ("tri_open", 1.0, 1.0, -11.0, 0.3, 2),
        83 => ("sleigh", 1.0, 1.0, -9.0, 0.0, 0),
        84 => ("belltree", 1.0, 1.0, -9.0, 0.0, 0),
        86 => ("bdrum", 1.2, 0.3, -2.0, 0.0, 4),
        87 => ("bdrum", 1.0, 1.0, -2.0, 0.0, 4),
        _ => return None,
    })
}
/// The kits of the dance floor. 26 is a drummer in a sampler: the measured kit, tuned up and cut short, with a machine
/// under each blow. 30 is the hard one of the raves; 31 has the
/// snare and the toms of the eighties, bigger than the drummer; 24 and 25 keep their hats and their small percussion.
fn floor(kit: u8, key: u8, vel: f32, seed: u32) -> Option<Vec<Player>> {
    let a = vel.powf(1.5);
    let one = |e: Drum, pan: f32, gain: f32| Player { e: Box::new(e), pan, gain, late: 0.0 };
    let d = |s: u32| Drum::new(seed ^ s);
    let both = |name: &str, ratio: f32, long: f32, level: f32, pan: f32, wide: f32| -> Vec<Player> {
        let side = |s: u32, w: f32| Player { e: Box::new(Real::new(name, vel, ratio, long, seed ^ s)), pan: (pan + w).clamp(-1.0, 1.0), gain: db(level) * vel.powf(1.7) * 1.18, late: 0.0 };
        vec![side(0, -wide), side(0x5A5A, wide)]
    };
    let clap = |s: u32, pan: f32, tail: f32| {
        let mut r = Rng::new(seed ^ s);
        let mut at = 0.0;
        let hs: Vec<Hiss> = (0..4).map(|i| { let h = Hiss { wait: at, ..hiss(r.range(850.0, 1150.0), 9000.0, if i == 3 { 0.9 } else { 1.1 }, if i == 3 { tail } else { 0.018 }) }; at += r.range(0.008, 0.012); h }).collect();
        one(d(s).noise(&hs, a).hot(1.8), pan, 0.62)
    };
    Some(match (kit, key) {
        (26, 35 | 36) => {
            let mut p = both("kick", if key == 35 { 1.0 } else { 1.12 }, 0.7, 0.0, 0.0, 0.2);
            p.push(one(d(1).tone(if key == 35 { 52.0 } else { 58.0 }, (1500.0, 1.6), (125.0, 17.0), a, 35.0, 0.26).noise(&[hiss(2200.0, 9000.0, 0.5, 0.012)], a).hot(2.4), 0.0, 0.95));
            p
        }
        (26, 38 | 40) => {
            let t = if key == 38 { 1.0 } else { 1.19 };
            let mut p = both("snare", 1.16 * t, 1.15, 1.0, 0.0, 0.45);
            // the ghost notes are only the drummer; the machine enters with the strong ones
            let b = a * ((vel - 0.35) / 0.4).clamp(0.0, 1.0);
            p.push(one(d(1).tone(196.0 * t, (900.0, 1.5), (130.0, 11.0), b * 0.8, 14.0, 0.2).noise(&[hiss(2600.0, 14000.0, 1.5, 0.24), hiss(900.0, 5000.0, 0.6, 0.06)], b).hot(2.2), 0.0, 0.75));
            p
        }
        (26, 42) => both("hat", 1.1, 0.8, -12.5, -0.2, 0.35),
        (26, 46) => both("openhat", 1.1, 0.45, -12.5, -0.2, 0.45),
        (26, 39) => vec![clap(3, -0.55, 0.13), clap(4, 0.55, 0.15)],
        (31, 35 | 36) => {
            let mut p = both("kick", if key == 35 { 0.92 } else { 1.0 }, 0.8, -3.0, 0.0, 0.2);
            p.push(one(d(1).tone(if key == 35 { 45.0 } else { 51.0 }, (2400.0, 1.5), (170.0, 20.0), a, 65.0, 0.30).noise(&[hiss(2800.0, 12000.0, 0.8, 0.010)], a).hot(3.0), 0.0, 1.3));
            p
        }
        (31, 38 | 40) => {
            let t = if key == 38 { 1.0 } else { 1.15 };
            let b = a * ((vel - 0.3) / 0.4).clamp(0.0, 1.0);
            let mut p = both("snare", 0.96 * t, 1.3, 1.0, 0.0, 0.5);
            p.push(one(d(1).tone(176.0 * t, (900.0, 1.6), (150.0, 14.0), b, 25.0, 0.24).noise(&[hiss(900.0, 6000.0, 0.7, 0.07)], b).hot(2.6), 0.0, 0.95));
            p.extend([(2, -0.7), (3, 0.7)].map(|(s, pan)| one(d(s).noise(&[hiss(1700.0, 13000.0, 1.0, 0.27)], b).hot(1.8), pan, 0.6)));
            p
        }
        (31, 39) => vec![clap(3, -0.6, 0.20), clap(4, 0.6, 0.23)],
        // hexagonal: a note that falls more than an octave, and a breath of noise
        (31, 41 | 43 | 45 | 47 | 48 | 50) => {
            let i = [41, 43, 45, 47, 48, 50].iter().position(|&k| k == key).unwrap();
            let f = [66.0, 80.0, 98.0, 120.0, 147.0, 180.0][i];
            vec![one(d(1).tone(f, (1000.0, 1.5), (f * 1.7, 70.0), a, 60.0, 0.55).noise(&[hiss(900.0, 6000.0, 0.45, 0.05), hiss(500.0, 3000.0, 0.12, 0.25)], a).hot(2.2), 0.7 - i as f32 * 0.28, 1.1)]
        }
        (30, 35 | 36) => vec![one(d(1).tone(if key == 35 { 43.7 } else { 49.0 }, (2600.0, 1.3), (210.0, 24.0), a * 1.05, 95.0, 0.38).noise(&[hiss(3000.0, 14000.0, 0.7, 0.008)], a).hot(3.4), 0.0, 1.5)],
        (24, 35 | 36) => vec![one(d(1).tone(if key == 35 { 47.0 } else { 53.0 }, (1500.0, 1.4), (150.0, 18.0), a, 45.0, 0.32).noise(&[hiss(2500.0, 10000.0, 0.5, 0.01)], a).hot(2.0), 0.0, 1.25)],
        // the 808: almost no fall, a click, and a tail as long as a bass note
        (25, 35 | 36) => vec![one(d(1).tone(if key == 35 { 44.0 } else { 48.0 }, (700.0, 1.2), (62.0, 15.0), a, 70.0, 1.15).noise(&[hiss(1500.0, 7000.0, 0.45, 0.007)], a).hot(1.9), 0.0, 1.25)],
        (24 | 30, 38 | 40) => {
            let (f, t) = if key == 38 { (188.0, 0.30) } else { (225.0, 0.20) };
            let shell = d(1).tone(f, (1100.0, 1.4), (170.0, 10.0), a * 0.9, 10.0, 0.17).tone(f * 1.76, (0.0, 1.0), (90.0, 8.0), a * 0.5, 5.0, 0.11).noise(&[hiss(1100.0, 6000.0, 0.55, 0.05)], a).hot(2.6);
            let wires = |s, pan| one(d(s).noise(&[hiss(2300.0, 14000.0, 0.95, t), hiss(5000.0, 16000.0, 0.8, 0.018)], a).hot(1.7), pan, 0.72);
            vec![one(shell, 0.0, 0.95), wires(2, -0.6), wires(3, 0.6)]
        }
        (24 | 25 | 30, 39) => vec![clap(3, -0.6, 0.20), clap(4, 0.6, 0.23)],
        (30, 41 | 43 | 45 | 47 | 48 | 50) => {
            let i = [41, 43, 45, 47, 48, 50].iter().position(|&k| k == key).unwrap();
            let f = [72.0, 86.0, 102.0, 122.0, 145.0, 172.0][i];
            vec![one(d(1).tone(f, (900.0, 1.5), (f * 1.3, 32.0), a, 40.0, 0.42).noise(&[hiss(1500.0, 7000.0, 0.35, 0.012)], a).hot(2.2), 0.55 - i as f32 * 0.22, 1.0)]
        }
        _ => return None,
    })
}
/// The players of a blow: the measured drum heard from both sides, or a model for the machines.
pub fn hit(kit: u8, key: u8, vel: f32, seed: u32) -> Option<(Vec<Player>, u8)> {
    if let Some(p) = floor(kit, key, vel, seed) {
        return Some((p, if matches!(key, 42 | 44 | 46) { 1 } else { 0 }));
    }
    let machine = matches!(kit, 24 | 25 | 30 | 31) || kit == 40 && matches!(key, 38 | 40);
    let orch = kit == 48;
    let r = if machine && key < 60 && !matches!(key, 49 | 51..=53 | 55 | 57 | 59) { None } else if orch && matches!(key, 35 | 36) { Some(("bdrum", 1.0, 1.0, 0.0, 0.0, 0)) } else if orch && matches!(key, 38 | 40) { Some(("snare_orch", 1.0, 1.0, 0.0, 0.0, 0)) } else { real(kit, key) };
    if let Some((name, ratio, long, level, pan, group)) = r {
        // 40 dB between the softest and the loudest, like a hand
        let g = db(level) * vel.powf(1.7) * 1.9;
        // the low drums fill the middle, the cymbals the whole width
        let wide = if matches!(key, 35 | 36) { 0.25 } else { 0.75 };
        let side = |s: u32, w: f32| Player { e: Box::new(Real::new(name, vel, ratio, long, seed ^ s)), pan: (pan * 1.4 + w).clamp(-1.0, 1.0), gain: g * 0.62, late: 0.0 };
        return Some((vec![side(0, -wide), side(0x5A5A, wide)], group));
    }
    let h = drum(kit, key, vel, seed)?;
    Some((vec![Player { e: Box::new(h.e), pan: h.pan, gain: h.gain, late: 0.0 }], h.group))
}

pub struct Hit {
    pub e: Drum,
    pub pan: f32,
    pub gain: f32,
    /// those of the same group silence each other
    pub group: u8,
}

pub fn drum(kit: u8, key: u8, vel: f32, seed: u32) -> Option<Hit> {
    let d = Drum::new(seed);
    let mut r = Rng::new(seed ^ 0xD1);
    // the instrument is the same all night: what is fixed uses the same seed
    let mut fx = Rng::new(key as u32 * 17 + 1);
    let v = 0.15 + 1.5 * vel.powf(1.5);
    let a = vel.powf(1.5);
    let machine = matches!(kit, 25 | 30 | 31);
    let electro = kit == 24;
    let power = kit == 16;
    let brush = kit == 40;
    let jazz = kit == 32 || brush;
    let orch = kit == 48;
    let (mut pan, mut gain, mut group) = (0.0, 1.0, 0);
    let tom = |f: f32, d: Drum| {
        let f = if power { f * 0.88 } else { f };
        if machine {
            d.sweep(f * 1.6, f, 0.03, a * 0.9, 0.5)
        } else {
            d.skin(f, if jazz { 1.1 } else { 0.8 }, stick(if brush { 3.0 } else { 1.6 }), v, 0.045, 0.02, 0.35).ring(&TOM, a * if jazz { 1.2 } else { 1.0 })
        }
    };
    let e = match key {
        27 => d.sweep(2500.0, 400.0, 0.03, a * 0.4, 0.15),
        28 => d.noise(&[hiss(800.0, 5000.0, 0.7, 0.06), Hiss { wait: 0.02, ..hiss(900.0, 6000.0, 0.5, 0.05) }], a),
        29 | 30 => {
            let up = key == 29;
            d.noise(&[Hiss { rise: 0.03, ..hiss(if up { 1500.0 } else { 900.0 }, 5000.0, 0.5, 0.18) }], a)
        }
        31 | 37 if !machine => {
            // the stick across the snare: it knocks on the rim and the shell answers
            let m = vec![mode(395.0, 0.05, 0.5), mode(820.0, 0.05, 0.8), mode(1720.0, 0.045, 1.0), mode(2650.0, 0.03, 0.6), mode(4300.0, 0.02, 0.35)];
            d.plate(m, stick(0.35), v, 0.03).noise(&[hiss(2000.0, 9000.0, 0.12, 0.04)], a)
        }
        31 | 37 => d.plate(vec![mode(1667.0, 0.06, 1.0), mode(455.0, 0.05, 0.6)], stick(0.2), v, 0.0),
        32 | 33 => d.plate(vec![mode(2300.0, 0.03, 0.9), mode(3700.0, 0.02, 0.6)], stick(0.2), v, 0.02),
        34 => d.plate(vec![mode(3200.0, 1.2, 0.8), mode(5300.0, 0.8, 0.6), mode(8100.0, 0.4, 0.4)], stick(0.2), v, 0.0),
        35 | 36 => {
            if machine {
                let mut k = d.sweep(130.0, if key == 35 { 46.0 } else { 50.0 }, 0.012, 1.1 * a, 1.1).noise(&[hiss(1200.0, 4000.0, 0.25, 0.01)], a);
                k.sat = 1.3;
                k
            } else if orch {
                d.skin(48.0, 2.2, Hammer { mass: 1.0, contact: 0.009, p: 2.0 }, v, 0.02, 0.0, 0.2)
            } else {
                let f = if power { 48.0 } else if jazz { 66.0 } else if key == 35 { 52.0 } else { 56.0 };
                // a felt beater, and the click that the front microphone looks for
                let click = if jazz { 0.12 } else if power || electro { 0.6 } else { 0.38 };
                let mut k = d
                    .skin(f, if jazz { 0.55 } else { 0.34 }, Hammer { mass: 1.6, contact: 0.0042, p: 2.2 }, v, 0.11, 0.0, 0.0)
                    .sweep(f * 2.6, f, 0.011, a * 0.55, 0.26)
                    .noise(&[hiss(1800.0, 5500.0, click, 0.018), hiss(60.0, 400.0, 0.1, 0.09)], a).ring(&KICK, a);
                k.sat = 1.2;
                k
            }
        }
        38 | 40 => {
            let f = match () {
                _ if power => 168.0,
                _ if jazz => 205.0,
                _ if key == 40 => 212.0,
                _ => 186.0,
            };
            if machine {
                d.sweep(280.0, 180.0, 0.01, a * 0.5, 0.18).noise(&[hiss(1100.0, 9000.0, 0.55, 0.22)], a)
            } else if brush && key == 38 {
                d.skin(f, 0.2, stick(3.5), v * 0.35, 0.0, 0.0, 0.0).noise(&[Hiss { rise: 0.012, ..hiss(1100.0, 8000.0, 0.45, 0.22) }], a)
            } else if brush {
                d.noise(&[Hiss { rise: 0.05, ..hiss(1400.0, 7000.0, 0.32, 0.40) }], a)
            } else {
                // both skins, the air between them, the shell, and the wires that jump on the lower one
                let mut s = d
                    .skin(f, if power { 0.36 } else { 0.24 }, stick(1.1), v, 0.05, 0.03, 0.2)
                    .sweep(f * 2.2, f * 1.78, 0.02, a * 0.28, 0.13)
                    .noise(&[hiss(1200.0, 9000.0, 0.35, 0.012)], a).ring(&SNARE, a * 1.6);
                s.sat = 1.25;
                s
            }
        }
        39 => {
            let w = [0.0, r.range(0.009, 0.012), r.range(0.019, 0.024), r.range(0.029, 0.034)];
            let hs: Vec<Hiss> = w.iter().enumerate().map(|(i, &w)| Hiss { wait: w, ..hiss(r.range(700.0, 950.0), 6500.0, 0.8, if i == 3 { 0.16 } else { 0.016 }) }).collect();
            d.noise(&hs, a)
        }
        41 | 43 | 45 | 47 | 48 | 50 => {
            let i = [41, 43, 45, 47, 48, 50].iter().position(|&k| k == key).unwrap();
            pan = [0.45, 0.32, 0.16, -0.02, -0.18, -0.32][i];
            tom([74.0, 88.0, 104.0, 124.0, 146.0, 172.0][i], d)
        }
        42 | 44 | 46 => {
            pan = -0.28;
            group = 1;
            let open = key == 46;
            let t = if open { 1.15 } else if key == 44 { 0.10 } else { 0.075 + 0.05 * vel };
            let hs = if key == 44 {
                vec![Hiss { rise: 0.004, ..hiss(5000.0, 15000.0, 0.45, 0.09) }]
            } else {
                vec![hiss(6200.0, 16000.0, 0.42, t), hiss(3000.0, 9000.0, 0.16, t * 0.6), hiss(7000.0, 17000.0, 0.35, 0.012)]
            };
            if machine {
                let f = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];
                let m = (0..36).map(|i| Mode { f: f[i % 6] * (2 * (i / 6) + 13) as f32, t60: t, hit: 0.3, out: r.sign() }).collect();
                d.plate(m, stick(0.1), v, 0.0).noise(&[hiss(7500.0, 16000.0, 0.3, t)], a)
            } else {
                let tab = if open { &OPEN } else { &HAT };
                let k = if key == 44 { 0.7 } else { 1.0 };
                let m = metal(&mut fx, tab, 330.0, 160, k * if open { 1.0 } else { 0.65 });
                d.plate(m, stick(0.06), v * k * 0.32, 0.0).ring(tab, a * 0.2 * k).noise(&hs[..if key == 44 { 1 } else { 0 }], a)
            }
        }
        49 | 57 | 55 | 52 => {
            let (lo, t, g) = match key {
                49 => (290.0, 2.6, 1.0),
                57 => (350.0, 2.2, 1.0),
                55 => (650.0, 0.9, 0.8),
                _ => (260.0, 1.4, 1.0),
            };
            pan = if key == 49 { -0.45 } else if key == 57 { 0.45 } else { 0.25 };
            let china = key == 52;
            let m = metal(&mut fx, &CRASH, lo, 240, t / 2.6);
            d.plate(m, stick(0.10), v * 0.6 * g, 0.0).ring(&CRASH, a * 0.2 * g).noise(
                &[
                    Hiss { rise: 0.012, ..hiss(3200.0, 15500.0, 0.12 * g, t * 0.5) },
                    Hiss { rise: 0.004, ..hiss(if china { 900.0 } else { 1400.0 }, 5500.0, if china { 0.4 } else { 0.06 } * g, t * 0.45) },
                    hiss(5000.0, 16000.0, 0.12 * g, 0.03),
                ],
                a,
            )
        }
        51 | 59 | 53 => {
            pan = 0.38;
            let bell = key == 53;
            let tab = if bell { &BELL } else { &RIDE };
            let m = metal(&mut fx, tab, 330.0, 200, 1.0);
            d.plate(m, stick(0.06), v * 0.42, 0.0).ring(tab, a * 0.15)
        }
        54 => {
            pan = 0.2;
            let m = cymbal(&mut fx, 4200.0, 14000.0, 32, 0.28, 0.0);
            d.plate(m, stick(0.1), v * 0.6, 0.0).noise(&[hiss(5500.0, 16000.0, 0.45, 0.12), Hiss { wait: 0.018, ..hiss(6000.0, 16000.0, 0.25, 0.09) }], a)
        }
        56 => {
            pan = 0.15;
            let (f, g) = if machine { (540.0, 800.0) } else { (562.0, 845.0) };
            d.plate(vec![mode(f, 0.28, 1.0), mode(g, 0.35, 1.0), mode(1490.0, 0.18, 0.4), mode(2210.0, 0.14, 0.35), mode(3170.0, 0.1, 0.25), mode(4400.0, 0.06, 0.2)], stick(0.3), v, 0.02)
        }
        58 => {
            // the teeth of the vibraslap rattle, each time further apart
            let hs: Vec<Hiss> = (0..22).map(|i| Hiss { wait: i as f32 * 0.021 + (i * i) as f32 * 0.0004, ..hiss(1900.0, 6500.0, 0.6 * 0.88f32.powi(i), 0.03) }).collect();
            d.plate(vec![mode(2100.0, 0.25, 0.5), mode(3300.0, 0.2, 0.4)], stick(0.2), v * 0.5, 0.0).noise(&hs, a)
        }
        60..=66 => {
            let (f, t, c, slap) = match key {
                60 => (395.0, 0.22, 0.7, 0.3),
                61 => (290.0, 0.28, 0.9, 0.2),
                62 => (330.0, 0.09, 0.6, 0.5),
                63 => (242.0, 0.42, 1.2, 0.15),
                64 => (172.0, 0.55, 1.5, 0.12),
                65 => (320.0, 0.5, 0.5, 0.25),
                _ => (225.0, 0.6, 0.6, 0.25),
            };
            pan = if key < 62 { -0.3 } else if key < 65 { 0.3 } else { 0.1 };
            d.skin(f, t, Hammer { mass: 0.5, contact: c * 0.001, p: 2.2 }, v, 0.03, 0.02, if key > 64 { 0.9 } else { 0.35 }).noise(&[hiss(1500.0, 7500.0, slap, 0.025)], a)
        }
        67 | 68 => {
            pan = -0.2;
            let f = if key == 67 { 905.0 } else { 662.0 };
            d.plate(vec![mode(f, 0.42, 1.0), mode(f * 2.71, 0.25, 0.5), mode(f * 4.2, 0.16, 0.3), mode(f * 5.7, 0.1, 0.2)], stick(0.2), v, 0.0)
        }
        69 | 70 | 82 => {
            pan = -0.25;
            // hundreds of seeds that arrive against the wall with the turn of the wrist
            let (hp, t) = if key == 69 { (3800.0, 0.09) } else { (4800.0, 0.055) };
            d.noise(&[Hiss { rise: 0.012, ..hiss(hp, 14000.0, 0.75, t) }], a)
        }
        71 | 72 => {
            // the ball turns inside the whistle and shakes the pitch
            let t = if key == 71 { 0.12 } else { 0.45 };
            let hs: Vec<Hiss> = (0..(t * 45.0) as i32).map(|i| Hiss { wait: i as f32 / 45.0, rise: 0.004, ..hiss(2300.0, 2900.0, 1.8, 0.05) }).collect();
            d.sweep(2150.0, 2350.0, 0.01, a * 0.3, t * 2.0).noise(&hs, a)
        }
        73 | 74 => {
            let (n, gap) = if key == 73 { (7, 0.010) } else { (24, 0.0125) };
            let hs: Vec<Hiss> = (0..n).map(|i| Hiss { wait: i as f32 * gap * r.range(0.93, 1.07), ..hiss(1900.0 + i as f32 * 40.0, 7000.0, 0.55, 0.012) }).collect();
            d.noise(&hs, a)
        }
        75 => d.plate(vec![mode(2480.0, 0.09, 1.0), mode(6100.0, 0.03, 0.2)], stick(0.2), v, 0.0),
        76 | 77 => {
            let f = if key == 76 { 1060.0 } else { 760.0 };
            d.plate(vec![mode(f, 0.09, 1.0), mode(f * 2.42, 0.05, 0.4), mode(f * 4.3, 0.03, 0.2)], stick(0.3), v, 0.03)
        }
        78 | 79 => {
            let t = if key == 78 { 0.14 } else { 0.4 };
            let mut k = d.sweep(if key == 78 { 560.0 } else { 330.0 }, if key == 78 { 700.0 } else { 520.0 }, t * 0.4, a * 0.5, t).noise(&[hiss(600.0, 2500.0, 0.1, t)], a);
            k.sat = 2.0;
            k
        }
        80 | 81 => {
            group = 2;
            pan = 0.3;
            let t = if key == 80 { 0.10 } else { 3.2 };
            let m = [(1.0, 0.5), (2.02, 0.7), (2.87, 0.8), (3.61, 0.9), (4.9, 0.7), (6.3, 0.6), (8.1, 0.4)].iter().map(|&(k, g)| mode(1390.0 * k, t / (1.0 + k * 0.12), g * 0.7)).collect();
            d.plate(m, stick(0.08), v * 0.6, 0.0)
        }
        83 | 84 => {
            let m = (0..40).map(|i| Mode { f: 2300.0 * (1.0 + i as f32 * 0.075) * fx.range(0.98, 1.02), t60: 1.6, hit: 0.2, out: 1.0 }).collect();
            d.plate(m, stick(0.1), v * 0.5, 0.0)
        }
        85 => d.plate(vec![mode(1900.0, 0.05, 1.0), mode(3100.0, 0.04, 0.6)], stick(0.2), v, 0.0),
        86 | 87 => d.skin(if key == 86 { 95.0 } else { 78.0 }, if key == 86 { 0.15 } else { 1.0 }, stick(3.5), v, 0.04, 0.0, 0.3),
        _ => return None,
    };
    // the metal of the machines sits well under the kick
    if (electro || machine) && matches!(key, 42 | 44 | 46) {
        gain = 0.34;
    }
    Some(Hit { e, pan, gain, group })
}

/// Drums that belong to melodic programs.
pub fn melodic_drum(prog: u8, n: &Note) -> Drum {
    let d = Drum::new(n.seed);
    let v = 0.15 + 1.5 * n.vel.powf(1.5);
    let a = n.vel.powf(1.5);
    let f = n.hz();
    match prog {
        // a thick skin hit with a log, over a barrel
        116 => d.skin(f * 0.5, 1.5, Hammer { mass: 1.2, contact: 0.0045, p: 2.0 }, v, 0.07, 0.0, 0.25).noise(&[hiss(500.0, 3000.0, 0.35, 0.05)], a),
        117 => d.skin(f, 0.9, stick(1.8), v, 0.06, 0.02, 0.35).noise(&[hiss(1500.0, 7000.0, 0.1, 0.03)], a),
        118 => d.sweep(f * 2.2, f, 0.05, a, 0.6).noise(&[hiss(800.0, 5000.0, 0.15, 0.04)], a),
        _ => {
            let r = &mut Rng::new(9);
            d.plate(cymbal(r, 300.0, 12000.0, 40, 1.0, 0.0), stick(0.2), v, 0.0)
        }
    }
}

/// The last eight programs, and the reverse cymbal.
pub struct Fx {
    prog: u8,
    n: Note,
    t: f32,
    rng: Rng,
    f: [Biquad; 3],
    env: f32,
    on: bool,
    ph: f32,
    a: f32,
    next: f32,
    grains: Vec<(f32, f32, f32)>,
}
impl Fx {
    pub fn new(prog: u8, n: &Note) -> Self {
        Fx { prog, n: *n, t: 0.0, rng: Rng::new(n.seed), f: Default::default(), env: 0.0, on: true, ph: 0.0, a: 0.0, next: 0.0, grains: vec![] }
    }
}
impl Engine for Fx {
    fn render(&mut self, out: &mut [f32], c: &Ctl) {
        let dt = BLK as f32 / SR;
        self.t += dt;
        let t = self.t;
        let f = self.n.hz() * c.bend;
        let shift = (f / 261.6).clamp(0.2, 5.0);
        let v = self.n.vel.powf(1.4);
        let (att, rel) = match self.prog {
            122 | 125 => (0.25, 0.8),
            126 => (0.3, 1.0),
            121 => (0.05, 0.1),
            _ => (0.004, 0.15),
        };
        let goal = if self.on { 1.0 } else { 0.0 };
        let r = &mut self.rng;
        for o in out.iter_mut() {
            self.env += (goal - self.env) * if self.on { 1.0 / (att * SR) } else { 3.0 / (rel * SR) };
            let nz = r.bi();
            self.ph += 1.0 / SR;
            let ph = self.ph;
            *o = v * match self.prog {
                // the finger along a wound string: noise in teeth whose speed goes up and down
                120 => {
                    let sp = 900.0 * shift.sqrt() * (0.6 + 1.6 * (ph * 5.0).min(1.0) - 1.1 * (ph * 3.0).min(1.0));
                    self.a = (self.a + sp / SR).fract();
                    let w = (-(ph - 0.10).powi(2) * 160.0).exp();
                    (nz * 0.5 * (self.a * TAU).sin().max(0.0) + (self.a * TAU).sin() * 0.12) * w * 1.6
                }
                121 => nz * (-(ph - 0.12).powi(2) * 90.0).exp(),
                122 => {
                    let w = 0.45 + 0.4 * (ph * TAU / 7.5 - 1.0).sin() + 0.15 * (ph * TAU / 3.1).sin();
                    nz * w * w * 1.6
                }
                // each chirp is a quick sweep, in groups
                123 => {
                    let g = (ph * 1.6).fract();
                    let k = (ph * 1.6 * 6.0).fract();
                    let on = if g < 0.55 { (k * std::f32::consts::PI).sin().powi(2) } else { 0.0 };
                    self.a = (self.a + (3100.0 + 1500.0 * (k * 6.0).sin() - 900.0 * k) * shift.sqrt() / SR).fract();
                    (self.a * TAU).sin() * on * 0.6
                }
                // two electric bells and a clapper that goes 20 times a second
                124 => {
                    let ring = (ph % 3.0) < 1.6;
                    let hit = (ph * 20.0).fract();
                    let e = if ring { 1.0 } else { (-(ph % 3.0 - 1.6) * 6.0).exp() };
                    let f = 1050.0 * shift;
                    ((ph * f * TAU).sin() + 0.7 * (ph * f * 1.27 * TAU).sin() + 0.3 * (ph * f * 2.76 * TAU).sin()) * e * (0.35 + 0.65 * (-hit * 3.0).exp()) * 0.4
                }
                // the blade meets the wake of the one before
                125 => {
                    let k = (ph * 11.0 * shift.sqrt()).fract();
                    let slap = (-(k * 9.0)).exp();
                    self.a = (self.a + 78.0 * shift / SR).fract();
                    nz * (0.25 + slap) * 0.8 + (self.a * 2.0 - 1.0) * 0.12 + (k * TAU).sin() * slap * 0.8
                }
                // a public: claps that arrive by chance, each pair of hands with its tone
                126 => {
                    self.next -= 1.0 / SR;
                    if self.next <= 0.0 {
                        self.next = -r.uni().max(1e-4).ln() / 260.0;
                        self.grains.push((r.range(0.2, 1.0), decay(r.range(0.012, 0.035)), 0.0));
                    }
                    let mut s = 0.0;
                    for g in &mut self.grains {
                        s += g.0;
                        g.0 *= g.1;
                    }
                    nz * s * 0.35
                }
                // blast wave, and the answer of the place
                127 => {
                    let p = ph * 260.0;
                    (1.0 - p) * (-p).exp() * 2.5 + nz * ((-ph * 45.0).exp() * 1.3 + 0.16 * (-ph * 3.2).exp())
                }
                _ => {
                    let k = (ph / self.n.dur.clamp(0.3, 4.0)).min(1.0);
                    nz * k * k * k
                }
            } * self.env;
        }
        self.grains.retain(|g| g.0 > 1e-3);
        let (a, b) = match self.prog {
            121 => (Biquad::bp(1500.0 * shift.sqrt(), 0.5), Biquad::hp(500.0, 0.7)),
            122 => (Biquad::lp(700.0 + 2600.0 * (0.5 + 0.5 * (t * TAU / 7.5 - 1.0).sin()), 0.5), Biquad::hp(90.0, 0.7)),
            125 => (Biquad::lp(900.0, 0.7), Biquad::hp(40.0, 0.7)),
            126 => (Biquad::bp(1500.0, 0.45), Biquad::hp(500.0, 0.7)),
            127 => (Biquad::lp((9000.0 * (-t * 5.0).exp()).max(500.0), 0.6), Biquad::hp(45.0, 0.7)),
            119 => (Biquad::hp(2500.0, 0.6), Biquad::lp(14000.0, 0.7)),
            _ => (Biquad::lp(15000.0, 0.7), Biquad::hp(200.0, 0.7)),
        };
        self.f[0].set(a);
        self.f[1].set(b);
        for o in out.iter_mut() {
            let x = self.f[0].tick(*o);
            *o = self.f[1].tick(x);
        }
    }
    fn release(&mut self) {
        // a shot or a slide of the finger does not depend on the key
        if !matches!(self.prog, 120 | 121 | 127) {
            self.on = false;
        }
    }
}
