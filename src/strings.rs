//! Strings and everything that is struck.
//!
//! `Pluck`: a digital waveguide per polarisation of the string (Karplus-Strong as extended by
//! Jaffe and Smith), excited with the force that a released string makes on the bridge.
//!
//! `Struck`: modal synthesis whose starting state comes out of simulating the contact with the
//! hammer: a mass with a felt that gets stiffer as it is squeezed (F = K x^p, Chaigne and
//! Askenfelt). A harder blow is shorter, and that is what makes it brighter.

use crate::dsp::*;
use crate::drums::Rustle;
use crate::engine::*;
use std::f32::consts::PI;

#[derive(Clone, Copy)]
pub struct PluckP {
    /// decay in seconds at middle C, and factor per octave up
    pub t60: f32,
    pub oct: f32,
    /// losses of the high harmonics, 0..1
    pub dull: f32,
    /// where it is plucked, 0..0.5
    pub pos: f32,
    /// width of the finger or the pick, in ms
    pub width: f32,
    pub noise: f32,
    /// stiffness: 0 nylon .. 0.6 thick steel
    pub stiff: f32,
    /// position and resonance of the magnetic pickup
    pub pickup: Option<(f32, f32, f32)>,
    /// strings of the same course: (ratio, gain)
    pub course: &'static [(f32, f32)],
    /// how much the string beats against the bridge (sitar) or the frets (slap)
    pub buzz: f32,
    /// it starts sharp, in cents at full strength
    pub sharp: f32,
    pub damp: f32,
    pub vib: Vib,
    /// seconds to go from fret to fret
    pub slide: f32,
}
pub const PLUCK: PluckP = PluckP {
    t60: 4.0, oct: 0.65, dull: 0.2, pos: 0.18, width: 0.35, noise: 0.05, stiff: 0.0, pickup: None,
    course: &[(1.0, 1.0)], buzz: 0.0, sharp: 6.0, damp: 0.09, vib: NO_VIB, slide: 0.012,
};

struct Loop {
    line: Line,
    lp: Pole,
    ap: [(f32, f32); 3],
    g: f32,
    ratio: f32,
    gain: f32,
    d: f32,
}

pub struct Pluck {
    p: PluckP,
    loops: Vec<Loop>,
    pitch: Pitch,
    exc: Vec<f32>,
    pos: usize,
    apc: f32,
    f: f32,
    t60: f32,
    sharp: f32,
    pick: Line,
    lpf: Biquad,
    tilt: Pole,
    last: f32,
    vel: f32,
    rng: Rng,
    released: bool,
    squeak: f32,
}

impl Pluck {
    pub fn new(p: PluckP, n: &Note) -> Self {
        let mut rng = Rng::new(n.seed);
        let f = n.hz();
        let oct = (n.key - 60.0) / 12.0;
        let t60 = p.t60 * p.oct.powf(oct.max(-3.0));
        // a string is stiffer the shorter it is, but the filter must not eat the high notes
        let apc = -p.stiff * (1.0 - (n.key - 40.0).max(0.0) / 70.0).clamp(0.1, 1.0);
        let mut loops = vec![];
        for &(ratio, gain) in p.course {
            // two polarisations: the one across the top dies sooner than the one along it
            for (det, tk, g) in [(1.0, 0.55, 0.62), (cents(rng.range(0.4, 1.3)), 1.5, 0.38)] {
                let r = ratio * det * cents(rng.bi() * 0.6);
                let fr = f * r;
                let dull = (p.dull * (1.0 + 0.10 * oct) * if tk < 1.0 { 1.0 } else { 0.8 }).clamp(0.01, 0.75);
                let lp = Pole::new(dull);
                let g60 = 10f32.powf(-3.0 / (t60 * tk * fr));
                loops.push(Loop {
                    line: Line::new(SR / (fr * 0.35).max(8.0)), lp, ap: [(0.0, 0.0); 3],
                    g: (g60 / lp.gain(fr)).min(0.99995), ratio: r, gain: gain * g, d: 0.0,
                });
            }
        }
        let mut s = Pluck {
            pitch: Pitch::new(n, p.vib, 0.6), exc: vec![], pos: 0, apc, f, t60, sharp: p.sharp * n.vel * n.vel,
            pick: Line::new(SR / 20.0), lpf: p.pickup.map_or(Biquad::default(), |(_, f, q)| Biquad::lp(f, q)),
            tilt: Pole::hz(300.0 + f * 1.5), last: 0.0, vel: n.vel, rng, released: false, squeak: 0.0, loops, p,
        };
        s.attack(n.vel, 1.0);
        for l in &mut s.loops {
            l.d = Self::length(&l.lp, s.apc, f * l.ratio);
        }
        s
    }
    /// Length of the delay so that with the filters the loop gives exactly f.
    fn length(lp: &Pole, c: f32, f: f32) -> f32 {
        let w = std::f32::consts::TAU * f / SR;
        // phase delay of (c + z^-1)/(1 + c z^-1)
        let ph = 2.0 * (c * w.sin()).atan2(1.0 + c * w.cos()) - w;
        let ap = if c == 0.0 { 0.0 } else { -ph / w };
        (SR / f - lp.delay(f) - 3.0 * ap).max(1.0)
    }
    /// The force on the bridge of a string pulled at `pos` and let go: a pulse that lasts that
    /// fraction of the period, with the edges rounded by the width of what plucks.
    fn attack(&mut self, vel: f32, amount: f32) {
        let n = SR / self.f;
        let beta = (self.p.pos * self.rng.range(0.88, 1.12)).clamp(0.03, 0.5);
        let width = (self.p.width * 0.001 * SR * (1.5 - 0.9 * vel)).max(1.2);
        let len = (n + width).ceil() as usize + 1;
        let edge = |x: f32| (0.5 - 0.5 * ((x / width).clamp(0.0, 1.0) * PI).cos()) as f32;
        let mut e: Vec<f32> = (0..len).map(|i| edge(i as f32) - edge(i as f32 - (beta * n).max(1.0))).collect();
        let mean = beta.max(1.0 / n) * n / len as f32;
        let mut lp = Pole::hz(1500.0 + 7000.0 * vel);
        for (i, v) in e.iter_mut().enumerate() {
            // what is taken out so that nothing constant stays in the loop enters and leaves at zero
            let w = 1.0 - (2.0 * PI * (i as f32 + 0.5) / len as f32).cos();
            let soft = (i as f32 / width).min(1.0);
            *v = (*v - mean * w + lp.tick(self.rng.bi()) * self.p.noise * 1.5 * soft) * amount * vel.powf(1.25);
        }
        self.exc = e;
        self.pos = 0;
    }
}

impl Engine for Pluck {
    fn render(&mut self, out: &mut [f32], c: &Ctl) {
        let f = self.pitch.step(c) * cents(self.sharp);
        self.sharp *= 0.993;
        self.f = f;
        let n = out.len() as f32;
        out.fill(0.0);
        let buzz = self.p.buzz;
        let ex = &self.exc[self.pos.min(self.exc.len())..];
        for l in &mut self.loops {
            let goal = Self::length(&l.lp, self.apc, f * l.ratio);
            let step = (goal - l.d) / n;
            for (i, o) in out.iter_mut().enumerate() {
                l.d += step;
                let mut d = l.d;
                if buzz > 0.0 {
                    // the string wraps on the bridge or the fret: it gets shorter as it swings
                    d -= buzz * (l.line.read(d).max(0.0) * 6.0).min(1.2) * (d * 0.01).min(1.0);
                }
                let mut v = l.lp.tick(l.line.read(d));
                if self.apc != 0.0 {
                    for z in &mut l.ap {
                        let y = self.apc * v + z.0 - self.apc * z.1;
                        *z = (v, y);
                        v = y;
                    }
                }
                let v = v * l.g + ex.get(i).unwrap_or(&0.0) + 1e-20;
                l.line.write(v);
                *o += v * l.gain;
            }
        }
        self.pos += out.len();
        if let Some((pos, _, _)) = self.p.pickup {
            // the pickup hears the speed of the string at one point
            let d = (SR / f * pos).max(1.0);
            for o in out.iter_mut() {
                self.pick.write(*o);
                let x = *o - 0.85 * self.pick.read(d + 1.0);
                let v = x - self.last;
                self.last = x;
                *o = self.lpf.tick(self.tilt.tick(v) * 5.0 + v * 0.6);
            }
        }
        if self.squeak > 1e-3 {
            for o in out.iter_mut() {
                *o += self.rng.bi() * self.squeak * 0.02;
                self.squeak *= 0.9985;
            }
        }
    }
    fn release(&mut self) {
        if !self.released {
            self.released = true;
            self.squeak = 0.12 * self.vel * self.p.noise.min(0.1) * 10.0;
            for l in &mut self.loops {
                l.g *= 10f32.powf(-3.0 / (self.p.damp * self.f * l.ratio).max(0.05));
            }
        }
    }
    fn slur(&mut self, n: &Note) -> bool {
        self.pitch.to(n, self.p.slide);
        self.f = n.hz();
        self.vel = n.vel;
        if self.released {
            self.released = false;
        }
        for l in &mut self.loops {
            let fr = self.f * l.ratio;
            l.g = (10f32.powf(-3.0 / (self.t60 * fr)) / l.lp.gain(fr)).min(0.99995);
        }
        self.attack(n.vel, 0.42);
        true
    }
}

/// What the hammer finds: its modes, with frequency, decay, and how much each one moves there.
/// Strings over a fretboard, harmonic by harmonic. The losses are the ones measured in the six
/// strings of a real guitar: in the wound ones the high harmonics last ten times less than in the
/// plain ones, and that, more than anything else, is what a guitar sounds like.
#[derive(Clone, Copy)]
pub struct FretP {
    /// where it is plucked, and where the pickup is, as fractions of the string
    pub pos: f32,
    pub pickup: Option<f32>,
    /// how round the pick or the finger is: dB lost per harmonic, soft and hard
    pub round: (f32, f32),
    /// factors of the losses: of all, and of the high harmonics (new strings 0.5, old ones 1)
    pub loss: f32,
    pub dull: f32,
    pub stiff: f32,
    pub noise: f32,
    pub sharp: f32,
    pub damp: f32,
    pub vib: Vib,
    pub slide: f32,
    /// semitones that the strings are lower than those of a guitar
    pub low: f32,
}
pub struct Fret {
    p: FretP,
    pitch: Pitch,
    /// the string, and the frequency at which it was made
    banks: Vec<(Bank, f32)>,
    sharp: f32,
    rng: Rng,
    scratch: f32,
    lp: Pole,
    released: bool,
}
impl Fret {
    pub fn new(p: FretP, n: &Note) -> Self {
        let mut s = Fret { pitch: Pitch::new(n, p.vib, 0.5), banks: vec![], sharp: p.sharp * n.vel * n.vel, rng: Rng::new(n.seed), scratch: 0.0, lp: Pole::hz(3800.0), released: false, p };
        s.pluck(n, 1.0);
        s
    }
    fn pluck(&mut self, n: &Note, amount: f32) {
        let p = &self.p;
        let f = n.hz();
        let k = n.key + p.low;
        let base = curve(&[(28.0, 6.0), (40.0, 9.0), (64.0, 10.0), (76.0, 13.0), (88.0, 22.0)], k) * p.loss;
        let more = curve(&[(28.0, 150.0), (40.0, 105.0), (47.0, 75.0), (54.0, 42.0), (60.0, 17.0), (67.0, 9.0), (88.0, 6.0)], k) * p.dull * (p.low / 24.0).exp2();
        let b = curve(&[(28.0, 1.5e-4), (40.0, 9e-5), (57.0, 5e-5), (76.0, 6e-5), (88.0, 1.5e-4)], k) * p.stiff;
        let pos = (p.pos * self.rng.range(0.85, 1.18)).clamp(0.02, 0.5);
        let round = lerp(p.round.0, p.round.1, n.vel);
        let mut v: Vec<(f32, f32, f32)> = vec![];
        for i in 1..=48 {
            let x = i as f32;
            let fr = f * x * (1.0 + b * x * x).sqrt();
            if fr > 12000.0 {
                break;
            }
            let ear = p.pickup.map_or(0.35, |u| (x * PI * u).sin());
            // past the tenth or so what is left is the noise of the edge of the pick
            let r = round * if x < 12.0 { x } else { 12.0 + (x - 12.0) * 0.7 };
            let a = (x * PI * pos).sin() / x * ear * db(-r) * self.rng.range(0.85, 1.15);
            v.push((fr, a, base + more * fr / 1000.0));
        }
        let e = v.iter().map(|m| m.1 * m.1 * 0.5).sum::<f32>().sqrt().max(1e-6);
        let g = 0.16 * n.vel.powf(1.1) * amount / e;
        let mut bank = Bank::new();
        // across the top of the guitar the string moves the bridge and dies; along it, it lasts
        let beat = cents(self.rng.range(0.4, 1.1));
        for (fr, a, fall) in v {
            let long = self.rng.range(0.15, 0.4);
            bank.add(fr, 60.0 / fall, 0.0, 1.0, a * g * (1.0 - long), 0.0);
            bank.add(fr * beat, 60.0 / (fall * 0.5), 0.0, 1.0, a * g * long, 0.0);
        }
        if self.banks.len() > 3 {
            self.banks.remove(0);
        }
        self.banks.push((bank, f));
        self.scratch = p.noise * n.vel * amount;
    }
}
impl Engine for Fret {
    fn render(&mut self, out: &mut [f32], c: &Ctl) {
        let f = self.pitch.step(c) * cents(self.sharp);
        self.sharp *= 0.996;
        out.fill(0.0);
        for (b, at) in &mut self.banks {
            b.retune(f / *at);
            b.ring(out);
        }
        if self.scratch > 1e-5 {
            for o in out.iter_mut() {
                *o += self.lp.tick(self.rng.bi()) * self.scratch;
                self.scratch *= 0.992;
            }
        }
    }
    fn release(&mut self) {
        if !self.released {
            self.released = true;
            for (b, _) in &mut self.banks {
                b.damp(self.p.damp);
            }
            self.scratch += 0.004;
        }
    }
    fn slur(&mut self, n: &Note) -> bool {
        self.pitch.to(n, self.p.slide);
        if self.released {
            return false;
        }
        // the finger that lands stops part of what sounded and gives a little of its own
        for (b, _) in &mut self.banks {
            b.damp(0.5);
        }
        self.pluck(n, 0.5);
        true
    }
}

/// The electric bass as it was measured: each note takes the fret where a player would look for it, and
/// its harmonics are the ones that fret had.
#[derive(Clone, Copy)]
pub struct AxeP {
    pub damp: f32,
    pub vib: Vib,
    pub slide: f32,
}
pub struct Axe {
    p: AxeP,
    pitch: Pitch,
    banks: Vec<(Bank, f32)>,
    rest: Option<Rustle>,
    sharp: (f32, f32),
    rise: f32,
    released: bool,
}
impl Axe {
    pub fn new(p: AxeP, n: &Note) -> Self {
        let mut s = Axe { pitch: Pitch::new(n, p.vib, 0.5), banks: vec![], rest: None, sharp: (0.0, 0.0), rise: 0.0, released: false, p };
        s.pluck(n, false);
        s
    }
    fn pluck(&mut self, n: &Note, tied: bool) {
        let mut rng = Rng::new(n.seed ^ 0xA8E);
        let fret = n.key - 28.0;
        let near = |how: u8| crate::axe::RECS.iter().filter(|r| r.how == how).min_by_key(|r| ((r.fret as f32 - fret).abs() * 8.0) as i32).unwrap();
        let (hard, soft) = (near(tied as u8), near(1));
        let w = ((n.vel - 0.3) / 0.6).clamp(0.0, 1.0);
        // below the softest that was measured, and the difference of the ones that have only one strength
        let g = 20.0 * (n.vel / 0.3).min(1.0).log10() - if tied { (1.0 - w) * 8.0 } else { 0.0 };
        let f = n.hz();
        let mut bank = Bank::new();
        let from = if w > 0.5 { hard } else { soft };
        for (i, &(r, a1, d1, a2, d2, ph)) in from.h.iter().enumerate() {
            // between the soft and the strong, each harmonic by its own way
            let k = r.round();
            let tot = |h: &(f32, f32, f32, f32, f32, f32)| 10.0 * (db(h.1).powi(2) + db(h.3).powi(2)).log10();
            let find = |x: &crate::axe::Rec| x.h.iter().find(|h| h.0.round() == k).map_or(-100.0, tot);
            let to = lerp(find(soft), find(hard), w) - tot(&from.h[i]);
            let tone = -10.0 * (1.0 + (f * r / 20000.0).powi(3)).log10();
            let dull = if tied { (1.0 - w) * 0.5 * k.min(12.0) } else { 0.0 };
            let q = db(g + to + tone - dull) * rng.range(0.94, 1.06);
            let ph = ph + rng.gauss() * 0.05;
            for (a, d) in [(a1, d1), (a2, d2)] {
                if a > -110.0 {
                    let a = db(a) * q;
                    bank.add(f * r, 60.0 / d.max(1.0), 0.0, 1.0, a * ph.cos(), a * ph.sin());
                }
            }
        }
        if self.banks.len() > 3 {
            self.banks.remove(0);
        }
        self.banks.push((bank, f));
        self.sharp = (hard.sharp.0 * w, (-(BLK as f32) / SR / hard.sharp.1).exp());
        self.rise = if self.banks.len() > 1 { 1.0 } else { 0.0 };
        let grid = &crate::axe::REST;
        self.rest = Some(Rustle::new(std::array::from_fn(|i| std::array::from_fn(|j| {
            let h = grid[tied as usize][i][j] as f32;
            if h <= -99.0 { -200.0 } else { lerp(grid[1][i][j] as f32, h, w) + g }
        })), 1.0, 1.0, n.seed ^ 77));
    }
}
impl Engine for Axe {
    fn render(&mut self, out: &mut [f32], c: &Ctl) {
        let f = self.pitch.step(c) * cents(self.sharp.0);
        self.sharp.0 *= self.sharp.1;
        out.fill(0.0);
        for (b, at) in &mut self.banks {
            b.retune(f / *at);
            b.ring(out);
        }
        for o in out.iter_mut() {
            if self.rise >= 1.0 {
                break;
            }
            *o *= self.rise;
            self.rise += 1.0 / 96.0;
        }
        if let Some(r) = &mut self.rest {
            r.add(out);
        }
    }
    fn release(&mut self) {
        if !self.released {
            self.released = true;
            self.banks.iter_mut().for_each(|(b, _)| b.damp(self.p.damp));
            self.rest = None;
        }
    }
    fn slur(&mut self, n: &Note) -> bool {
        self.pitch.to(n, self.p.slide);
        if self.released {
            return false;
        }
        // the finger that lands stops the string that sounded and hammers its own note
        self.banks.iter_mut().for_each(|(b, _)| b.damp(0.06));
        self.pluck(n, true);
        true
    }
}

pub struct Mode {
    pub f: f32,
    pub t60: f32,
    /// shape of the mode at the point of the blow
    pub hit: f32,
    /// shape at the point where it is heard
    pub out: f32,
}
pub struct Hammer {
    /// mass of the hammer / modal mass of the object
    pub mass: f32,
    /// duration of the contact at medium strength, in seconds
    pub contact: f32,
    pub p: f32,
}

pub struct Blow {
    /// speed and displacement·ω of every mode when the hammer leaves
    pub st: Vec<[f32; 2]>,
    pub force: Vec<f32>,
    /// what is heard while the hammer is still touching
    pub wave: Vec<f32>,
}

/// Simulates the blow.
pub fn strike(modes: &[Mode], h: &Hammer, v0: f32) -> Blow {
    const SUB: usize = 4;
    let dt = 1.0 / (SR * SUB as f32);
    let k = h.mass * (3.2 / h.contact).powf(h.p + 1.0);
    let rot: Vec<(f32, f32, f32)> = modes
        .iter()
        .map(|m| {
            let w = 2.0 * PI * m.f;
            ((w * dt).cos(), (w * dt).sin(), 1.0 / w)
        })
        .collect();
    let mut st = vec![[0.0f32; 2]; modes.len()];
    let (mut force, mut wave) = (vec![], vec![]);
    let (mut u, mut v) = (0.0f32, v0);
    let (mut acc, mut px) = (0.0, 0.0f32);
    let max = (SR * (h.contact * 4.0).min(0.03)) as usize * SUB;
    for i in 0..max {
        let y: f32 = modes.iter().zip(&st).zip(&rot).map(|((m, s), r)| m.hit * s[1] * r.2).sum();
        let x = u - y;
        // the felt is harder while it is being squeezed than while it recovers (Stulov)
        let hys = (1.0 + 0.45 * (x - px) / dt / v0.max(0.05)).clamp(0.25, 2.0);
        px = x;
        let f = if x > 0.0 { (k * hys * x.powf(h.p)).min(h.mass * v0 / dt * 0.2) } else { 0.0 };
        // it leaves on a whole sample, so that what follows continues the wave
        if x <= 0.0 && v < 0.0 && i > 8 && i % SUB == 0 {
            break;
        }
        v -= f / h.mass * dt;
        u += v * dt;
        for ((m, s), r) in modes.iter().zip(&mut st).zip(&rot) {
            let a = s[0] + f * dt * m.hit;
            (s[0], s[1]) = (r.0 * a - r.1 * s[1], r.1 * a + r.0 * s[1]);
        }
        acc += f * dt;
        if i % SUB == SUB - 1 {
            force.push(acc);
            wave.push(modes.iter().zip(&st).map(|(m, s)| m.out * s[1]).sum());
            acc = 0.0;
        }
    }
    force.push(acc);
    Blow { st, force, wave }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Ear {
    Air,
    /// magnetic pickup beside a tine: (offset, depth of the field used)
    Tine(f32, f32),
    /// electrostatic pickup around a reed
    Plate(f32),
}

pub struct Struck {
    bank: Bank,
    wave: Vec<f32>,
    thump: Vec<f32>,
    at: usize,
    ear: Ear,
    last: f32,
    damp: Option<f32>,
    down: bool,
    trem: (f32, f32, f32),
    base: f32,
    /// a skin that tightens when it is hit: extra pitch and how fast it goes
    pub tense: (f32, f32),
    pitch: Option<Pitch>,
}
impl Struck {
    /// `thump`: how much of the blow itself is heard.
    pub fn new(modes: &[Mode], h: &Hammer, v0: f32, thump: f32, ear: Ear, damp: Option<f32>) -> Self {
        let Blow { st, force, wave } = strike(modes, h, v0);
        let mut bank = Bank::new();
        for (m, s) in modes.iter().zip(&st) {
            bank.add(m.f, m.t60, 0.0, m.out, s[0], s[1]);
        }
        Struck {
            bank, wave, thump: force.iter().map(|f| f * thump * 30.0).collect(), at: 0, ear, last: if let Ear::Tine(off, _) = ear { 1.0 / (1.0 + off * off) } else { 0.0 }, damp, down: true,
            trem: (0.0, 0.0, 0.0), base: 1.0, tense: (0.0, 0.0), pitch: None,
        }
    }
    pub fn tremolo(mut self, rate: f32, depth: f32) -> Self {
        self.trem = (rate, depth, 0.0);
        self
    }
    pub fn bendable(mut self, n: &Note) -> Self {
        self.base = n.hz();
        self.pitch = Some(Pitch::new(n, NO_VIB, 0.0));
        self
    }
}
impl Engine for Struck {
    fn render(&mut self, out: &mut [f32], c: &Ctl) {
        let mut r = match &mut self.pitch {
            Some(p) => p.step(c) / self.base,
            None => c.bend,
        };
        r *= 1.0 + self.tense.0;
        self.tense.0 *= self.tense.1;
        if self.tense.0 < 2e-5 {
            self.tense.0 = 0.0;
        }
        self.bank.retune(r);
        out.fill(0.0);
        // first the contact, and from where it ends the free vibration
        let n = self.wave.len().saturating_sub(self.at).min(out.len());
        if n > 0 {
            out[..n].copy_from_slice(&self.wave[self.at..][..n]);
        }
        if n < out.len() {
            self.bank.ring(&mut out[n..]);
        }
        let at = self.at;
        self.at += out.len();
        for (i, o) in out.iter_mut().enumerate() {
            match self.ear {
                Ear::Air => {}
                Ear::Tine(off, d) => {
                    // the flux through the coil against the position of the tine; it hears its change
                    let u = *o * d + off;
                    let flux = 1.0 / (1.0 + u * u);
                    *o = (flux - self.last) * 9.0;
                    self.last = flux;
                }
                Ear::Plate(d) => {
                    let u = (*o * d).clamp(-4.0, 0.93);
                    *o = 1.0 / (1.0 - u) - 1.0;
                }
            }
            if let Some(t) = self.thump.get(at + i) {
                *o += t;
            }
            if self.trem.1 > 0.0 {
                self.trem.2 = (self.trem.2 + self.trem.0 / SR).fract();
                *o *= 1.0 - self.trem.1 * (0.5 + 0.5 * (self.trem.2 * 2.0 * PI).sin());
            }
        }
    }
    fn release(&mut self) {
        if let (Some(d), true) = (self.damp, self.down) {
            self.bank.damp(d);
        }
        self.down = false;
    }
}

#[derive(Clone, Copy)]
pub struct PianoP {
    /// harder felt = shorter contact
    pub hard: f32,
    /// cents between the strings of a note
    pub detune: f32,
    pub sustain: f32,
    pub thump: f32,
    pub inharm: f32,
    pub strike_at: f32,
}

pub fn piano(p: PianoP, n: &Note) -> Struck {
    // the detuning belongs to the instrument, not to the blow: always the same for each key
    let mut fixed = Rng::new(n.key as u32 * 7919 + 3);
    let k = n.key;
    // the ear wants wider octaves at both ends (Railsback)
    let stretch = curve(&[(21.0, -14.0), (36.0, -4.0), (60.0, 0.0), (80.0, 3.0), (96.0, 11.0), (108.0, 24.0)], k);
    let f0 = midi_hz(k) * cents(stretch);
    // inharmonicity: overwound bass, minimum near A2, and stiff short strings in the treble
    let b = curve(&[(21.0, -8.1), (44.0, -8.9), (60.0, -7.8), (72.0, -6.6), (84.0, -5.4), (96.0, -4.5), (108.0, -4.0)], k).exp() * p.inharm;
    // hammer / half of the mass of the string, contact time at 1 m/s and exponent of the felt
    let h = Hammer {
        mass: curve(&[(21.0, 0.16), (36.0, 0.28), (60.0, 1.5), (84.0, 5.0), (96.0, 9.4), (108.0, 12.0)], k),
        contact: curve(&[(21.0, 0.0026), (36.0, 0.0022), (48.0, 0.0021), (60.0, 0.0021), (72.0, 0.0018), (84.0, 0.0013), (96.0, 0.0009), (108.0, 0.0006)], k) / p.hard,
        p: curve(&[(21.0, 2.2), (60.0, 2.5), (96.0, 3.0)], k),
    };
    // decibels per second that the partials lose, measured in a Steinway B: at the start, when the
    // strings push the bridge together, and how much more per kHz
    let fall = curve(&[(21.0, 3.0), (36.0, 5.0), (48.0, 9.0), (60.0, 25.0), (72.0, 36.0), (84.0, 42.0), (96.0, 70.0), (108.0, 130.0)], k) / p.sustain;
    let more = curve(&[(21.0, 15.0), (36.0, 16.0), (48.0, 14.0), (60.0, 9.0), (84.0, 5.0)], k);
    let mut modes = vec![];
    let mut i = 1;
    loop {
        let nf = i as f32;
        let f = f0 * nf * (1.0 + b * nf * nf).sqrt() / (1.0 + b).sqrt();
        if f > 11000.0 || i > 96 {
            break;
        }
        let t60 = 60.0 / (fall + more * f / 1000.0);
        let hit = (nf * PI * p.strike_at).sin();
        let out = if i % 2 == 0 { -1.0 } else { 1.0 };
        // a board is a bad loudspeaker for what is longer than itself
        let board = 1.0 / (1.0 + (115.0 / f).powi(3)) / (1.0 + (f / 9000.0).powi(2)).sqrt();
        // each partial falls in the soundboard at its own pace
        modes.push(Mode { f, t60: t60 * fixed.range(0.7, 1.4), hit, out: out * board * fixed.range(0.8, 1.2) });
        i += 1;
    }
    let v0 = 0.15 + 4.6 * n.vel.powf(2.2);
    let Blow { st, force, wave } = strike(&modes, &h, v0);
    // two or three strings: together they push the bridge and fall fast; what is left in
    // opposition does not move it and stays. That is the double decay of the piano
    let two = k > 32.0;
    let mut bank = Bank::new();
    let det = [fixed.range(0.15, 0.6), -fixed.range(0.15, 0.6)];
    for (m, s) in modes.iter().zip(&st) {
        // the slow part does not depend on the bridge, only on the string and the air
        let slow = 60.0 / (curve(&[(21.0, 2.5), (48.0, 5.0), (60.0, 5.5), (72.0, 9.0), (84.0, 13.0), (108.0, 60.0)], k) / p.sustain + 4.0 * m.f / 1000.0);
        let left = if two { fixed.range(0.08, 0.28) } else { 0.3 };
        let parts = [(0.0, m.t60, 1.0 - left), (det[0], slow, left * 0.6), (det[1], slow * 0.8, left * 0.4)];
        for (c, t, g) in parts {
            bank.add(m.f * cents(c * p.detune), t.max(0.02), 0.0, m.out * g, s[0], s[1]);
        }
    }
    let mut s = Struck::new(&[], &h, 0.0, 0.0, Ear::Air, if k > 89.0 { None } else { Some(curve(&[(21.0, 0.35), (60.0, 0.16), (89.0, 0.10)], k)) });
    s.bank = bank;
    s.wave = wave;
    let th = p.thump * h.mass.min(3.0).recip() * 8.0;
    s.thump = force.iter().map(|x| x * th).collect();
    s
}

#[derive(Clone, Copy)]
pub struct BarP {
    /// frequency ratio, relative decay, shape at the blow, how much it is heard
    pub modes: &'static [(f32, f32, f32, f32)],
    pub t60: f32,
    /// decay factor per octave
    pub oct: f32,
    pub mass: f32,
    /// contact in ms at medium strength
    pub contact: f32,
    pub thump: f32,
    pub trem: f32,
    pub damp: Option<f32>,
    pub ear: Ear,
    pub speed: f32,
}

pub fn bar(p: &BarP, n: &Note) -> Struck {
    let mut rng = Rng::new(n.seed);
    let mut fixed = Rng::new(n.key as u32 * 911 + 5);
    let f0 = n.hz();
    let oct = (n.key - 60.0) / 12.0;
    let modes: Vec<Mode> = p
        .modes
        .iter()
        .map(|&(r, t, hit, out)| Mode {
            f: f0 * r * if r == 1.0 { 1.0 } else { fixed.range(0.994, 1.006) },
            t60: p.t60 * t * p.oct.powf(oct.max(-2.0)),
            hit: hit * rng.range(0.85, 1.15),
            out,
        })
        .collect();
    let h = Hammer { mass: p.mass, contact: p.contact * 0.001 * 0.86f32.powf(oct), p: 2.4 };
    let v0 = (0.15 + 1.6 * n.vel.powf(1.6)) * p.speed;
    let mut s = Struck::new(&modes, &h, v0, p.thump, p.ear, p.damp);
    if p.trem > 0.0 {
        s = s.tremolo(5.2, p.trem);
    }
    s
}
