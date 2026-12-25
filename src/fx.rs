//! What comes after the instrument: its body, the pedals, a valve amplifier, and the room.

use crate::amps::*;
use crate::dsp::*;
use crate::electric::sat;
use crate::ir::*;
use crate::valves::{found, knob, Valves};
use std::f32::consts::TAU;

pub trait Effect: Send {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]);
}

/// The wood: known modes, and a dense field of small ones that radiate differently to each side.
pub struct Body {
    l: Bank,
    r: Bank,
    dry: f32,
    shelf: [Biquad; 2],
    hp: [Biquad; 2],
}
#[derive(Clone, Copy)]
pub struct BodyP {
    /// (frequency, Q, gain)
    pub modes: &'static [(f32, f32, f32)],
    pub scale: f32,
    /// field of modes: from, to, how many, Q, gain
    pub field: (f32, f32, usize, f32, f32),
    pub dry: f32,
    /// brightness of what goes direct: corner and dB
    pub shelf: (f32, f32),
    pub hp: f32,
    pub width: f32,
}
impl Body {
    pub fn new(p: &BodyP) -> Self {
        let mut rng = Rng::new(4242);
        let (mut l, mut r) = (Bank::new(), Bank::new());
        for &(f, q, g) in p.modes {
            l.add_q(f * p.scale, q, g);
            r.add_q(f * p.scale * 1.002, q, g);
        }
        let (lo, hi, n, q, g) = p.field;
        for i in 0..n {
            let x = (i as f32 + rng.range(0.1, 0.9)) / n as f32;
            let f = lo * (hi / lo).powf(x);
            let s = rng.sign() * g * rng.range(0.4, 1.0);
            let q = q * rng.range(0.7, 1.4);
            let w = p.width * rng.uni();
            l.add_q(f, q, s * (1.0 + w * rng.bi()));
            r.add_q(f, q, s * (1.0 + w * rng.bi()) * if rng.uni() < p.width * 0.4 { -1.0 } else { 1.0 });
        }
        Body { l, r, dry: p.dry, shelf: [Biquad::shelf(p.shelf.0, p.shelf.1, true); 2], hp: [Biquad::hp(p.hp, 0.7); 2] }
    }
}
impl Effect for Body {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        for (i, (ch, bank)) in [(l, &mut self.l), (r, &mut self.r)].into_iter().enumerate() {
            let mut o = [0.0; BLK];
            let o = &mut o[..ch.len()];
            bank.drive(ch, o);
            for (x, y) in ch.iter_mut().zip(o) {
                *x = self.hp[i].tick(self.shelf[i].tick(*x) * self.dry + *y);
            }
            self.hp[i].flush();
            self.shelf[i].flush();
        }
    }
}

/// Makes a curve given in half octaves. The neighbours overlap, so the gains are corrected until
/// the sum passes through the points.
pub fn colour(c: &[i8; 17]) -> Eq {
    let f: Vec<f32> = (0..17).map(|i| 63.0 * (i as f32 * 0.5).exp2()).collect();
    let mut g: Vec<f32> = c.iter().map(|&x| x as f32).collect();
    let make = |g: &[f32]| -> Vec<Biquad> { f.iter().zip(g).map(|(&f, &g)| Biquad::peak(f, 1.9, g)).collect() };
    for _ in 0..12 {
        let b = make(&g);
        for i in 0..17 {
            let now: f32 = b.iter().map(|b| b.gain_db(f[i])).sum();
            g[i] = (g[i] + 0.5 * (c[i] as f32 - now)).clamp(-24.0, 24.0);
        }
    }
    Eq::new(make(&g))
}

/// A soundboard: a plate with a mode every 20 Hz or so, too many to tell apart. The strings and
/// the knock of the hammer go through it, and each ear is closer to a different part of the wood.
/// It is a network of short delays with that same density of modes.
pub struct Board {
    lines: [Line; 12],
    len: [f32; 12],
    lp: [f32; 12],
    g: [f32; 12],
    k: f32,
    dry: f32,
    wet: f32,
    /// what goes straight, smeared in a different way on each side
    near: [[(Line, usize); 3]; 2],
}
impl Board {
    /// `t60`: how long the wood rings in the bass; `hi`: corner of its losses.
    pub fn new(t60: f32, hi: f32, dry: f32, wet: f32, scale: f32) -> Self {
        let ms = [1.13f32, 1.47, 1.91, 2.33, 2.79, 3.31, 3.83, 4.39, 5.03, 5.71, 6.37, 7.19];
        let len = ms.map(|m| (m * scale * 0.001 * SR).round());
        Board { lines: std::array::from_fn(|_| Line::new(2048.0)), g: len.map(|n| 10f32.powf(-3.0 * n / SR / t60)), len, lp: [0.0; 12], k: 1.0 - (-TAU * hi / SR).exp(), dry, wet, near: [[31, 83, 139], [43, 67, 163]].map(|d| d.map(|n| (Line::new(512.0), n))) }
    }
}
impl Effect for Board {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        for i in 0..l.len() {
            let (a, b) = (l[i], r[i]);
            let mut v = [0.0f32; 12];
            for j in 0..12 {
                let x = self.lines[j].at(self.len[j] as usize);
                self.lp[j] += (x - self.lp[j]) * self.k;
                v[j] = self.lp[j] * self.g[j];
            }
            // Householder: everything goes to everywhere and nothing is lost
            let s = v.iter().sum::<f32>() / 6.0;
            let (mut wl, mut wr) = (0.0, 0.0);
            for j in 0..12 {
                self.lines[j].write((if j % 2 == 0 { a } else { b }) * if j % 4 < 2 { 0.3 } else { -0.3 } + v[j] - s + 1e-20);
                wl += v[j] * if j & 1 == 0 { 1.0 } else { -0.6 } * if j & 4 == 0 { 1.0 } else { -1.0 };
                wr += v[j] * if j & 2 == 0 { 0.6 } else { 1.0 } * if j % 3 == 0 { -1.0 } else { 1.0 };
            }
            let mut d = [a, b];
            for (x, ap) in d.iter_mut().zip(&mut self.near) {
                for (ln, n) in ap {
                    let z = ln.at(*n);
                    let v = *x - 0.5 * z;
                    ln.write(v);
                    *x = z + 0.5 * v;
                }
            }
            l[i] = d[0] * self.dry + wl * self.wet;
            r[i] = d[1] * self.dry + wr * self.wet;
        }
        self.lp.iter_mut().for_each(|x| *x = if x.abs() < 1e-18 { 0.0 } else { *x });
    }
}

/// A filter given by what it answers to a click.
pub struct Fir {
    h: Vec<f32>,
    x: Vec<f32>,
}
impl Fir {
    /// The length has to be a multiple of 16.
    pub fn new(mut h: Vec<f32>) -> Self {
        h.reverse();
        Fir { x: vec![0.0; h.len() - 1], h }
    }
    pub fn run(&mut self, b: &mut [f32]) {
        self.x.extend_from_slice(b);
        for (i, o) in b.iter_mut().enumerate() {
            let mut s = [0.0f32; 16];
            for (a, h) in self.x[i..i + self.h.len()].chunks_exact(16).zip(self.h.chunks_exact(16)) {
                for j in 0..16 {
                    s[j] += a[j] * h[j];
                }
            }
            *o = s.iter().sum();
        }
        self.x.drain(..b.len());
    }
}

/// One tube of `amps`, at work.
struct Stage {
    t: &'static Tube,
    fir: Fir,
    /// its curve, already added up, from -TOP to TOP
    curve: Vec<f32>,
    /// it runs at the fast rate, and gives the mean of each sample, as it was fitted
    fast: crate::valves::Fast,
    past: [f32; crate::valves::OS],
    at: usize,
    e: [f32; 2],
    f: [f32; 2],
}
const TOP: f32 = 24.0;
const STEPS: usize = 6144;
impl Stage {
    fn new(t: &'static Tube) -> Self {
        let curve = (0..=STEPS + 1)
            .map(|i| {
                let u = (i as f32 / STEPS as f32 * 2.0 - 1.0) * TOP;
                (0..10).map(|j| t.a[j] * ((u * t.b[j] + t.c[j]).tanh() - t.c[j].tanh())).sum()
            })
            .collect::<Vec<f32>>();
        Stage { t, fast: Default::default(), past: [0.0; crate::valves::OS], at: 0, fir: Fir::new(t.h.to_vec()), curve, e: [0.01; 2], f: t.tau.map(|x| 1.0 - (-1.0 / (x * SR * crate::valves::OS as f32)).exp()) }
    }
    fn run(&mut self, b: &mut [f32]) {
        let t = self.t;
        self.fir.run(b);
        let mut fast = std::mem::take(&mut self.fast);
        fast.run(b, |s| {
            let x = s * t.gain;
            let e = (x * x + 1e-4).sqrt();
            let (mut rest, mut give) = (0.0, 1.0);
            for i in 0..2 {
                self.e[i] += (e - self.e[i]) * self.f[i];
                rest += t.k[i] * self.e[i];
                give += t.q[i] * self.e[i];
            }
            let u = ((x / give - rest) / TOP * 0.5 + 0.5).clamp(0.0, 1.0) * STEPS as f32;
            let i = u as usize;
            self.past[self.at] = lerp(self.curve[i], self.curve[i + 1], u - i as f32);
            self.at = (self.at + 1) % self.past.len();
            self.past.iter().sum::<f32>() / self.past.len() as f32
        });
        self.fast = fast;
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Model {
    /// clean, American: a Fender Twin with its 2x12
    Clean,
    /// at the edge: a Vox through the speaker of a small Fender
    Tweed,
    /// British: a Marshall JCM and its 4x12
    Plexi,
    /// the same family with much more gain
    Lead,
    /// of today, for tunings that go down: an Engl Savage and the 4x12 of a Mesa
    Modern,
    /// bass: the Twin through a bass speaker
    Bass,
}
pub struct AmpP {
    pub model: Model,
    /// built from its circuit, or as it was measured from outside
    pub circuit: bool,
    /// speaker, box and microphone
    pub cab: Option<Ir>,
    /// 0..10, as on the panel
    pub gain: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub master: f32,
    /// 0..1: how much of the strength of the hand is given back after the distortion
    pub feel: f32,
}
/// The part with the tubes: measured from outside, or built from its circuit.
enum Inside {
    Measured(Vec<Stage>, Fir),
    Circuit(Box<crate::valves::Valves>),
}
pub struct Amp {
    v: Inside,
    tone: [Biquad; 3],
    cab: Option<Conv>,
    /// a guitar cabinet that has to do as a bass one; or, without any, what stops the direct current as a speaker would
    low: Option<[Biquad; 2]>,
    /// how much the level follows the hand, that distortion hides; and the hand
    feel: f32,
    hand: [f32; 2],
    gain: f32,
    norm: f32,
}
impl Amp {
    pub fn new(p: AmpP) -> Self {
        let (head, name) = match p.model {
            Model::Clean | Model::Bass => (&TWIN, "twin"),
            Model::Tweed => (&VOX, "vox"),
            Model::Plexi => (&JCM, "jcm"),
            Model::Lead => (&LEAD, "lead"),
            Model::Modern => (&SAVAGE, "modern"),
        };
        let mut a = Self::raw(head, p.cab.map(|c| Conv::new(&c.0[0])));
        if a.cab.is_none() {
            a.low = Some([Biquad::hp(20.0, 0.7); 2]);
        } else if p.model == Model::Bass {
            a.low = Some([Biquad::shelf(85.0, 13.0, false), Biquad::lp(2600.0, 0.7)]);
        }
        if p.circuit {
            let mut d = found(name).unwrap();
            // the gain in its own pot, and the network of the tone knobs as it is; the bass one moves the most at its end
            (d.turn, d.treble, d.mid, d.bass) = (((p.gain - 5.0) * 0.46).exp(), knob(d.treble, p.treble), knob(d.mid, p.mid), knob(d.bass, p.bass));
            a.v = Inside::Circuit(Box::new(Valves::new(&d)));
        } else {
            // 5 is the amplifier as it was measured; the gain is logarithmic, as its pot
            a.gain = ((p.gain - 5.0) * 0.46).exp();
            a.tone = [Biquad::shelf(130.0, (p.bass - 5.0) * 2.0, false), Biquad::peak(650.0, 0.7, (p.mid - 5.0) * 1.8), Biquad::shelf(2600.0, (p.treble - 5.0) * 2.0, true)];
        }
        // how loud it is depends on every knob: it is measured with a chord, so that gain is colour
        let mut x: Vec<f32> = (0..(SR as usize / 2)).map(|i| [110.0, 164.8, 220.0, 329.6].iter().map(|f| (i as f32 * f / SR * TAU).sin()).sum::<f32>() * 0.09 * (-(i as f32) / SR * 3.0).exp()).collect();
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let before = rms(&x);
        x.chunks_mut(BLK).for_each(|b| a.mono(b));
        a.norm = before / rms(&x).max(1e-6) * ((p.master - 5.0) * 0.25).exp();
        a.feel = p.feel;
        // the tubes warm up before the music starts
        let mut z = vec![0.0; BLK * 600];
        z.chunks_mut(BLK).for_each(|b| a.mono(b));
        a
    }
    pub fn raw(h: &'static Head, cab: Option<Conv>) -> Self {
        Amp { v: Inside::Measured(h.tubes.iter().map(Stage::new).collect(), Fir::new(h.out.to_vec())), tone: [Biquad::shelf(100.0, 0.0, false); 3], cab, low: None, feel: 0.0, hand: [0.0, 1.0], gain: 1.0, norm: 1.0 }
    }
    pub fn mono(&mut self, x: &mut [f32]) {
        let was = self.hand[1];
        if self.feel > 0.0 {
            for s in x.iter() {
                let e = s * s;
                self.hand[0] += (e - self.hand[0]) * if e > self.hand[0] { 0.004 } else { 0.0002 };
            }
            // a strong chord is 0.12 at the jack; the hiss alone is pushed down, as a gate does
            self.hand[1] = (self.hand[0].sqrt() / 0.12).max(1e-4).powf(self.feel).clamp(0.12, 2.0);
        }
        x.iter_mut().for_each(|s| *s *= self.gain);
        match &mut self.v {
            Inside::Measured(v, out) => {
                v.iter_mut().for_each(|t| t.run(x));
                out.run(x);
            }
            Inside::Circuit(v) => v.run(x),
        }
        if self.feel > 0.0 {
            let n = x.len() as f32;
            x.iter_mut().enumerate().for_each(|(i, s)| *s *= lerp(was, self.hand[1], (i as f32 + 1.0) / n));
        }
        for s in x.iter_mut() {
            *s = self.tone.iter_mut().fold(*s, |y, f| f.tick(y)) * self.norm;
        }
        if let Some(c) = &mut self.cab {
            c.run(x);
        }
        if let Some([a, b]) = &mut self.low {
            for s in x.iter_mut() {
                let y = a.tick(*s);
                *s = b.tick(y);
            }
        }
    }
}
impl Effect for Amp {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        for (a, b) in l.iter_mut().zip(r.iter()) {
            *a = 0.5 * (*a + *b);
        }
        self.mono(l);
        r.copy_from_slice(l);
    }
}

/// Overdrive pedal: two diodes in the feedback, middle hump, bass left alone.
pub struct Pedal {
    hp: Biquad,
    lp: Biquad,
    g: f32,
    fuzz: bool,
    dc: DcBlock,
    fast: crate::valves::Fast,
    /// as many as the fast rate is late
    wait: [f32; 32],
    at: usize,
}
impl Pedal {
    pub fn new(gain: f32, tone: f32, fuzz: bool) -> Self {
        Pedal { hp: Biquad::hp(if fuzz { 60.0 } else { 720.0 }, 0.5), lp: Biquad::lp(900.0 + tone * 600.0, 0.6), g: 3.0 * (gain * 0.45).exp(), fuzz, dc: DcBlock::default(), fast: Default::default(), wait: [0.0; 32], at: 0 }
    }
}
impl Effect for Pedal {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        for (a, b) in l.iter_mut().zip(r.iter_mut()) {
            let x = 0.5 * (*a + *b);
            (*a, *b) = (self.hp.tick(x) * self.g, x);
        }
        let fuzz = self.fuzz;
        self.fast.run(l, |u| if fuzz { (u * 4.0 + 0.6).tanh() - 0.54 } else { (u * 2.0).asinh() * 0.5 });
        for (a, b) in l.iter_mut().zip(r.iter_mut()) {
            // the clean part waits for the other
            let x = std::mem::replace(&mut self.wait[self.at], *b);
            self.at = (self.at + 1) % self.wait.len();
            let y = self.dc.tick(self.lp.tick(*a)) * 0.35 + if self.fuzz { 0.0 } else { x * 0.7 };
            (*a, *b) = (y, y);
        }
    }
}

pub struct Comp {
    thr: f32,
    ratio: f32,
    att: f32,
    rel: f32,
    make: f32,
    env: f32,
    gr: f32,
}
impl Comp {
    pub fn new(thr: f32, ratio: f32, att_ms: f32, rel_ms: f32, make: f32) -> Self {
        Comp { thr, ratio: ratio.max(1.0), att: follow(att_ms * 0.001, SR), rel: follow(rel_ms * 0.001, SR), make: db(make), env: 0.0, gr: 0.0 }
    }
}
impl Effect for Comp {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        for i in 0..l.len() {
            let p = l[i] * l[i] + r[i] * r[i];
            self.env += (p - self.env) * 0.01;
            let lv = 10.0 * (self.env + 1e-9).log10();
            let over = lv - self.thr;
            // knee of 6 dB
            let o = if over <= -3.0 { 0.0 } else if over < 3.0 { (over + 3.0).powi(2) / 12.0 } else { over };
            let want = o * (1.0 / self.ratio - 1.0);
            self.gr += (want - self.gr) * if want < self.gr { self.att } else { self.rel };
            let g = (self.gr * 0.115_129_25).exp() * self.make;
            l[i] *= g;
            r[i] *= g;
        }
    }
}

pub struct Eq(Vec<[Biquad; 2]>);
impl Eq {
    pub fn new(f: Vec<Biquad>) -> Self {
        Eq(f.into_iter().map(|b| [b; 2]).collect())
    }
}
impl Effect for Eq {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        for f in &mut self.0 {
            l.iter_mut().for_each(|x| *x = f[0].tick(*x));
            r.iter_mut().for_each(|x| *x = f[1].tick(*x));
            f[0].flush();
            f[1].flush();
        }
    }
}

/// An old sampler: few bits and a slow clock, with the images that they leave above.
pub struct Crush {
    lp: [[Biquad; 2]; 2],
    held: [f32; 2],
    ph: f32,
    step: f32,
    steps: f32,
    mix: f32,
}
impl Crush {
    pub fn new(bits: f32, rate: f32, mix: f32) -> Self {
        let rate = rate.clamp(500.0, SR);
        // its filter was never closed enough: that is half of the sound
        Crush { lp: [[Biquad::lp(rate * 0.46, 0.6); 2]; 2], held: [0.0; 2], ph: 1.0, step: rate / SR, steps: bits.clamp(2.0, 24.0).exp2() * 0.5, mix }
    }
}
impl Effect for Crush {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        for i in 0..l.len() {
            let x = [l[i], r[i]];
            let f = [0, 1].map(|c| { let a = self.lp[c][0].tick(x[c]); self.lp[c][1].tick(a) });
            self.ph += self.step;
            if self.ph >= 1.0 {
                self.ph -= 1.0;
                self.held = f.map(|v| (v * self.steps).round() / self.steps);
            }
            l[i] = lerp(x[0], self.held[0], self.mix);
            r[i] = lerp(x[1], self.held[1], self.mix);
        }
    }
}

/// A desk pushed too far, in stereo: the lows pass clean under the dirt, so that the kick stays whole.
pub struct Dirt {
    lo: [[Biquad; 2]; 2],
    top: [Biquad; 2],
    last: [f64; 2],
    dc: [DcBlock; 2],
    g: f32,
    mix: f32,
}
impl Dirt {
    pub fn new(drive: f32, low: f32, tone: f32, mix: f32) -> Self {
        Dirt { lo: [[Biquad::lp(low, 0.5); 2]; 2], top: [Biquad::lp(tone, 0.6); 2], last: [0.15; 2], dc: Default::default(), g: db(drive), mix }
    }
}
impl Effect for Dirt {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        // tanh through its integral: the new harmonics do not fold back
        // at rest it is not at zero: without this, the start of the song would be a blow
        let rest = 0.15f64.tanh();
        let area = |x: f64| x.abs() + (-2.0 * x.abs()).exp().ln_1p();
        for (c, b) in [l, r].into_iter().enumerate() {
            for s in b.iter_mut() {
                let lo = self.lo[c][0].tick(*s);
                let hi = *s - lo;
                let x = (hi * self.g + 0.15) as f64;
                let d = x - self.last[c];
                let y = if d.abs() > 1e-4 { (area(x) - area(self.last[c])) / d } else { (0.5 * (x + self.last[c])).tanh() };
                self.last[c] = x;
                // what it gains in density it does not gain in level
                let y = self.top[c].tick(self.dc[c].tick((y - rest) as f32)) / self.g.powf(0.62);
                *s = lo + lerp(hi, y, self.mix);
            }
        }
    }
}

/// The snare of the eighties: a room that does not decay, cut with a door. The answer of the room is a burst of single
/// echoes, all as strong, and different at each side. The lows do not enter, and the cymbals hardly do.
pub struct Gate {
    hp: Biquad,
    lp: Biquad,
    top: [Biquad; 2],
    mem: Vec<f32>,
    at: usize,
    taps: [Vec<(usize, f32)>; 2],
    mix: f32,
}
impl Gate {
    const LEN: usize = 1 << 15;
    pub fn new(ms: f32, low: f32, tone: f32, mix: f32) -> Self {
        let len = (ms * 0.001 * SR).min(Self::LEN as f32 - 64.0);
        let mut r = Rng::new(83);
        // 1800 echoes in a second: a cloud, no longer separate blows
        let step = SR / 1800.0;
        let n = (len / step) as usize;
        let mut side = || -> Vec<(usize, f32)> {
            (0..n)
                .map(|i| {
                    let x = i as f32 / n as f32;
                    // it enters in a moment, falls hardly 4 dB, and in the last tenth the door closes
                    let g = (x * 25.0).min(1.0) * db(-4.0 * x) * ((1.0 - x) * 10.0).min(1.0);
                    (((i as f32 + r.uni()) * step) as usize + 48, g * r.sign() / (n as f32).sqrt())
                })
                .collect()
        };
        Gate { taps: [side(), side()], hp: Biquad::hp(low, 0.7), lp: Biquad::lp(5000.0, 0.6), top: [Biquad::lp(tone, 0.6); 2], mem: vec![0.0; Self::LEN], at: 0, mix }
    }
}
impl Effect for Gate {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        // each echo is copied by whole blocks, which is much faster than looking for all of them at each sample; no echo
        // comes back before a block has passed
        const M: usize = Gate::LEN - 1;
        for (l, r) in l.chunks_mut(BLK).zip(r.chunks_mut(BLK)) {
            let n = l.len();
            for i in 0..n {
                self.mem[(self.at + i) & M] = self.lp.tick(self.hp.tick(0.5 * (l[i] + r[i])));
            }
            for (c, b) in [l, r].into_iter().enumerate() {
                let mut y = [0.0f32; BLK];
                for &(d, g) in &self.taps[c] {
                    let from = (self.at + Self::LEN - d) & M;
                    let k = n.min(Self::LEN - from);
                    y[..k].iter_mut().zip(&self.mem[from..from + k]).for_each(|(y, x)| *y += x * g);
                    y[k..n].iter_mut().zip(&self.mem).for_each(|(y, x)| *y += x * g);
                }
                for i in 0..n {
                    b[i] += self.top[c].tick(y[i]) * self.mix;
                }
            }
            self.at = (self.at + n) & M;
        }
    }
}

/// New York compression: the blow as it was, and under it a copy crushed flat that brings up the room and the ghost notes.
pub struct Smash {
    c: Comp,
    hp: [Biquad; 2],
    mix: f32,
}
impl Effect for Smash {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        let (mut a, mut b) = ([0.0; BLK], [0.0; BLK]);
        for (l, r) in l.chunks_mut(BLK).zip(r.chunks_mut(BLK)) {
            let n = l.len();
            for i in 0..n {
                a[i] = self.hp[0].tick(l[i]);
                b[i] = self.hp[1].tick(r[i]);
            }
            self.c.run(&mut a[..n], &mut b[..n]);
            for i in 0..n {
                l[i] += a[i] * self.mix;
                r[i] += b[i] * self.mix;
            }
        }
    }
}

/// The converter driven into the red: it shaves the peaks, and all the rest goes up.
pub struct Clip {
    g: f32,
    top: f32,
    out: f32,
    last: [f32; 2],
}
impl Effect for Clip {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        for (c, b) in [l, r].into_iter().enumerate() {
            for s in b.iter_mut() {
                let x = *s * self.g / self.top;
                let mut y = 0.0;
                for t in [0.25, 0.5, 0.75, 1.0] {
                    // straight up to 2/3 and a knee up to 4/3
                    let u = lerp(self.last[c], x, t).clamp(-4.0 / 3.0, 4.0 / 3.0);
                    let a = u.abs();
                    y += 0.25 * if a < 2.0 / 3.0 { u } else { u.signum() * (a - 0.75 * (a - 2.0 / 3.0).powi(2)) };
                }
                self.last[c] = x;
                *s = y * self.top * self.out;
            }
        }
    }
}

/// Transients: dB more (or less) while the sound grows, and dB while it falls.
pub struct Punch {
    pub attack: f32,
    pub sustain: f32,
    fast: f32,
    slow: f32,
    g: f32,
}
impl Effect for Punch {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        for i in 0..l.len() {
            let p = l[i].abs().max(r[i].abs());
            self.fast += (p - self.fast) * if p > self.fast { 0.04 } else { 0.0012 };
            self.slow += (p - self.slow) * if p > self.slow { 0.0011 } else { 0.0003 };
            let d = ((self.fast + 1e-5) / (self.slow + 1e-5)).log2().clamp(-1.5, 1.5) / 1.5;
            let want = db(if d > 0.0 { d * self.attack } else { -d * self.sustain });
            self.g += (want - self.g) * 0.03;
            l[i] *= self.g;
            r[i] *= self.g;
        }
    }
}

/// Chorus and flanger: the same delay that moves, long or short.
pub struct Chorus {
    a: Line,
    b: Line,
    ph: f32,
    rate: f32,
    base: f32,
    depth: f32,
    mix: f32,
    fb: f32,
    last: (f32, f32),
}
impl Chorus {
    pub fn new(rate: f32, depth_ms: f32, base_ms: f32, mix: f32, fb: f32) -> Self {
        Chorus { a: Line::new(4096.0), b: Line::new(4096.0), ph: 0.0, rate, base: base_ms * SR / 1000.0, depth: depth_ms * SR / 1000.0, mix, fb: fb.clamp(-0.95, 0.95), last: (0.0, 0.0) }
    }
}
impl Effect for Chorus {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        for i in 0..l.len() {
            self.ph = (self.ph + self.rate / SR).fract();
            let (s, c) = (self.ph * TAU).sin_cos();
            self.a.write(l[i] + self.last.0 * self.fb);
            self.b.write(r[i] + self.last.1 * self.fb);
            let x = self.a.read(self.base + self.depth * (1.0 + s));
            let y = self.b.read(self.base + self.depth * (1.0 + c));
            self.last = (x, y);
            l[i] = l[i] * (1.0 - self.mix * 0.5) + x * self.mix;
            r[i] = r[i] * (1.0 - self.mix * 0.5) + y * self.mix;
        }
    }
}

pub struct Phaser {
    ap: [[Biquad; 3]; 2],
    ph: f32,
    rate: f32,
    mix: f32,
    fb: f32,
    last: [f32; 2],
}
impl Phaser {
    pub fn new(rate: f32, mix: f32, fb: f32) -> Self {
        Phaser { ap: Default::default(), ph: 0.0, rate, mix, fb: fb.clamp(0.0, 0.9), last: [0.0; 2] }
    }
}
impl Effect for Phaser {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        self.ph = (self.ph + self.rate * l.len() as f32 / SR).fract();
        for (k, ch) in [l, r].into_iter().enumerate() {
            let s = ((self.ph + k as f32 * 0.12) * TAU).sin();
            let f = 750.0 * (s * 1.5).exp2();
            for (i, a) in self.ap[k].iter_mut().enumerate() {
                a.set(Biquad::ap(f * (1.0 + i as f32 * 1.3), 0.5));
            }
            for x in ch.iter_mut() {
                let mut y = *x + self.last[k] * self.fb;
                for a in &mut self.ap[k] {
                    y = a.tick(y);
                }
                self.last[k] = y;
                *x = *x * (1.0 - 0.5 * self.mix) + y * 0.5 * self.mix;
            }
        }
    }
}

/// The tape: the tips of the waves bend before they reach the top, and that is why a recorded
/// snare is not a needle.
pub struct Tape {
    top: f32,
    last: [f32; 2],
}
impl Effect for Tape {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        let k = 1.0 / self.top;
        for (b, z) in [l, r].into_iter().zip(&mut self.last) {
            for x in b.iter_mut() {
                // also what happens between two samples, so that no false tones appear
                let f = |x: f32| { let y = x * k; y / (1.0 + y.abs().powi(3)).cbrt() * self.top };
                let y = f(*x) * 0.7 + f((*x + *z) * 0.5) * 0.3;
                *z = *x;
                *x = y;
            }
        }
    }
}

pub struct Tremolo {
    ph: f32,
    rate: f32,
    depth: f32,
    pan: bool,
}
impl Tremolo {
    pub fn new(rate: f32, depth: f32, pan: bool) -> Self {
        Tremolo { ph: 0.0, rate, depth, pan }
    }
}
impl Effect for Tremolo {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        for i in 0..l.len() {
            self.ph = (self.ph + self.rate / SR).fract();
            let s = 0.5 + 0.5 * (self.ph * TAU).sin();
            l[i] *= 1.0 - self.depth * s;
            r[i] *= 1.0 - self.depth * if self.pan { 1.0 - s } else { s };
        }
    }
}

/// Leslie: a horn and a drum that turn, each with two microphones. Valve amplifier included.
pub struct Leslie {
    drive: f32,
    horn: Line,
    drum: Line,
    xo: [Biquad; 4],
    ph: (f32, f32),
    sp: (f32, f32),
    pub fast: f32,
    tone: [Biquad; 2],
}
impl Leslie {
    pub fn new(drive: f32, fast: bool) -> Self {
        let l = Biquad::lp(800.0, 0.707);
        let h = Biquad::hp(800.0, 0.707);
        let hz = if fast { (6.7, 5.9) } else { (0.8, 0.67) };
        Leslie { drive, horn: Line::new(512.0), drum: Line::new(512.0), xo: [l, l, h, h], ph: (0.0, 0.3), sp: hz, fast: if fast { 1.0 } else { 0.0 }, tone: [Biquad::lp(6500.0, 0.7), Biquad::peak(2200.0, 0.8, 4.0)] }
    }
}
impl Effect for Leslie {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        // the horn is light and changes speed at once; the drum takes seconds
        let goal = (lerp(0.8, 6.7, self.fast), lerp(0.67, 5.9, self.fast));
        self.sp.0 += (goal.0 - self.sp.0) * 0.0007;
        self.sp.1 += (goal.1 - self.sp.1) * 0.00017;
        for i in 0..l.len() {
            let x = 0.5 * (l[i] + r[i]);
            let x = if self.drive > 0.0 { let g = 1.0 + self.drive * 5.0; (sat(x * g + 0.12) - 0.1195) / g.powf(0.75) } else { x };
            let low = self.xo[0].tick(x);
            let low = self.xo[1].tick(low);
            let high = self.xo[2].tick(x);
            let high = self.xo[3].tick(high);
            let high = self.tone[0].tick(high);
            let high = self.tone[1].tick(high);
            self.horn.write(high);
            self.drum.write(low);
            self.ph.0 = (self.ph.0 + self.sp.0 / SR).fract();
            self.ph.1 = (self.ph.1 + self.sp.1 / SR).fract();
            let mut o = [0.0; 2];
            for (k, o) in o.iter_mut().enumerate() {
                let a = (self.ph.0 + k as f32 * 0.27) * TAU;
                let b = (self.ph.1 + k as f32 * 0.27) * TAU;
                // it comes and goes (Doppler) and looks at the microphone or away from it
                *o = self.horn.read(40.0 + 26.0 * a.sin()) * (0.72 + 0.38 * a.cos()) + self.drum.read(40.0 + 14.0 * b.sin()) * (0.85 + 0.22 * b.cos());
            }
            l[i] = o[0];
            r[i] = o[1];
        }
    }
}

/// Echo with the losses of a tape: each repetition is darker and a bit saturated.
pub struct Delay {
    a: Line,
    b: Line,
    t: (f32, f32),
    fb: f32,
    pub mix: f32,
    lp: [Pole; 2],
    hp: [Biquad; 2],
    ph: f32,
}
impl Delay {
    pub fn new(ms: f32, fb: f32, mix: f32, pingpong: bool) -> Self {
        let t = (ms * SR / 1000.0).clamp(8.0, SR * 4.0);
        Delay { a: Line::new(t * 2.1), b: Line::new(t * 2.1), t: (t, if pingpong { t * 2.0 } else { t * 1.012 }), fb: fb.clamp(0.0, 0.95), mix, lp: [Pole::hz(3800.0); 2], hp: [Biquad::hp(160.0, 0.7); 2], ph: 0.0 }
    }
    pub fn wet(&mut self, x: f32, y: f32) -> (f32, f32) {
        self.ph = (self.ph + 0.7 / SR).fract();
        let w = 6.0 * (self.ph * TAU).sin();
        let l = self.a.read(self.t.0 + 8.0 + w);
        let r = self.b.read(self.t.1 + 8.0 - w);
        let fl = self.hp[0].tick(self.lp[0].tick(sat(l * self.fb * 1.02)));
        let fr = self.hp[1].tick(self.lp[1].tick(sat(r * self.fb * 1.02)));
        self.a.write(x + fl);
        self.b.write(y + fr);
        (l, r)
    }
}
impl Effect for Delay {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        for i in 0..l.len() {
            let (a, b) = self.wet(l[i], r[i]);
            l[i] += a * self.mix;
            r[i] += b * self.mix;
        }
    }
}

/// Envelope follower into a band pass: the pedal that speaks when you play harder.
pub struct Wah {
    env: f32,
    f: Biquad,
    sens: f32,
}
impl Wah {
    pub fn new(sens: f32) -> Self {
        Wah { env: 0.0, f: Biquad::bp(500.0, 3.0), sens }
    }
}
impl Effect for Wah {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        for x in l.iter().zip(r.iter()) {
            let v = (x.0 + x.1).abs();
            self.env += (v - self.env) * if v > self.env { 0.01 } else { 0.0003 };
        }
        self.f.set(Biquad::bp(380.0 * (1.0 + 5.0 * (self.env * self.sens * 4.0).min(1.0)), 3.5));
        for i in 0..l.len() {
            let x = 0.5 * (l[i] + r[i]);
            let y = self.f.tick(x) * 2.2 + x * 0.12;
            l[i] = y;
            r[i] = y;
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RoomP {
    pub t60: f32,
    pub size: f32,
    pub pre_ms: f32,
    pub damp: f32,
    pub early: f32,
}
/// The room: first reflections one by one, and then sixteen delays that feed each other.
pub struct Reverb {
    d: Vec<Line>,
    len: [f32; 16],
    g: [f32; 16],
    lp: [Pole; 16],
    pre: [Line; 2],
    dif: [[(Line, f32); 3]; 2],
    p: RoomP,
    ph: f32,
    hp: [Biquad; 2],
    sway: [f32; 16],
    taps: [Vec<(f32, f32)>; 2],
}
impl Reverb {
    pub fn new(p: RoomP) -> Self {
        const MS: [f32; 16] = [29.7, 31.3, 34.1, 36.7, 39.1, 41.9, 44.9, 47.3, 50.9, 53.9, 57.1, 61.3, 64.7, 68.9, 73.1, 78.7];
        let mut len = [0.0; 16];
        let mut g = [0.0; 16];
        for i in 0..16 {
            len[i] = MS[i] * p.size * SR / 1000.0;
            g[i] = 10f32.powf(-3.0 * len[i] / (p.t60 * SR));
        }
        let mut r = Rng::new(31);
        let mut tap = || (0..9).map(|i| ((5.0 + i as f32 * 5.6 * p.size + r.range(0.0, 5.0)) * SR / 1000.0, r.sign() * 0.8f32.powi(i))).collect::<Vec<_>>();
        let taps = [tap(), tap()];
        let dif = |k: f32| [4.77, 3.59, 12.73].map(|ms| (Line::new(2048.0), ms * k * SR / 1000.0));
        Reverb {
            d: len.iter().map(|l| Line::new(l + 40.0)).collect(), len, g, lp: [Pole::hz(p.damp); 16], pre: [Line::new(SR * 0.4), Line::new(SR * 0.4)], dif: [dif(1.0), dif(1.07)], p, ph: 0.0,
            hp: [Biquad::hp(140.0, 0.6); 2], sway: [0.0; 16], taps,
        }
    }
    /// Replaces the input with only the sound of the room.
    pub fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        let pre = self.p.pre_ms * SR / 1000.0 + 1.0;
        for i in 0..l.len() {
            // the walls move slowly: looking at them every 16 samples is enough
            if i % 16 == 0 {
                self.ph = (self.ph + 0.45 * 16.0 / SR).fract();
                for k in 0..16 {
                    self.sway[k] = 5.0 * ((self.ph + k as f32 / 16.0) * TAU).sin();
                }
            }
            self.pre[0].write(self.hp[0].tick(l[i]));
            self.pre[1].write(self.hp[1].tick(r[i]));
            let mut early = [0.0; 2];
            let mut inp = [0.0; 2];
            for k in 0..2 {
                for (j, t) in self.taps[k].iter().enumerate() {
                    early[k] += self.pre[(k + j) & 1].lin(pre * 0.5 + t.0) * t.1;
                }
                let mut x = self.pre[k].lin(pre);
                for (ln, t) in &mut self.dif[k] {
                    let z = ln.lin(*t);
                    let v = x - 0.62 * z;
                    ln.write(v);
                    x = z + 0.62 * v;
                }
                inp[k] = x;
            }
            let mut v = [0.0f32; 16];
            for k in 0..16 {
                // no two metal sounding modes stay in place
                let m = self.sway[k];
                v[k] = self.lp[k].tick(self.d[k].lin(self.len[k] + m)) * self.g[k];
            }
            let mut o = [0.0; 2];
            for k in 0..16 {
                o[k & 1] += v[k] * if k & 2 == 0 { 1.0 } else { -1.0 };
            }
            // Hadamard: everything goes to everywhere, without gaining or losing energy
            let mut h = 8;
            while h > 0 {
                for a in 0..16 {
                    if a & h == 0 {
                        let (x, y) = (v[a], v[a | h]);
                        v[a] = x + y;
                        v[a | h] = x - y;
                    }
                }
                h >>= 1;
            }
            for k in 0..16 {
                self.d[k].write(v[k] * 0.25 + inp[k & 1] * 0.35);
            }
            l[i] = o[0] * 0.5 + early[0] * self.p.early * 0.4;
            r[i] = o[1] * 0.5 + early[1] * self.p.early * 0.4;
        }
    }
}

/// Lowers the peaks before they arrive, looking 3 ms ahead.
pub fn limit(l: &mut [f32], r: &mut [f32], ceil: f32) {
    let look = (SR * 0.003) as usize;
    let n = l.len();
    let need: Vec<f32> = (0..n).map(|i| (ceil / l[i].abs().max(r[i].abs()).max(1e-9)).min(1.0)).collect();
    // minimum of the window that comes, then smoothed over the same length
    let mut mins = vec![1.0f32; n];
    let mut q: std::collections::VecDeque<usize> = Default::default();
    for i in 0..n + look {
        if i < n {
            while q.back().map_or(false, |&j| need[j] >= need[i]) {
                q.pop_back();
            }
            q.push_back(i);
        }
        if i >= look {
            let c = i - look;
            while q.front().map_or(false, |&j| j < c) {
                q.pop_front();
            }
            mins[c] = q.front().map_or(1.0, |&j| need[j]);
        }
    }
    let rel = follow(0.08, SR);
    let mut g = 1.0f32;
    let mut held = vec![1.0f32; n];
    for i in 0..n {
        g = if mins[i] < g { mins[i] } else { g + (mins[i] - g) * rel };
        held[i] = g;
    }
    let mut sum: f64 = look as f64 * held.first().copied().unwrap_or(1.0) as f64;
    for i in 0..n {
        sum += (held[i] - if i >= look { held[i - look] } else { held[0] }) as f64;
        let g = (sum / look as f64) as f32;
        l[i] = (l[i] * g).clamp(-ceil, ceil);
        r[i] = (r[i] * g).clamp(-ceil, ceil);
    }
}

/// Parses "amp:model=plexi,gain=7": one effect with its knobs.
pub fn parse(s: &str) -> Result<Box<dyn Effect>, String> {
    let (name, rest) = s.split_once(':').unwrap_or((s, ""));
    let mut kv: Vec<(String, String)> = vec![];
    for p in rest.split(',').filter(|p| !p.is_empty()) {
        let (k, v) = p.split_once('=').ok_or(format!("{p}: it has to be knob=value"))?;
        kv.push((k.trim().into(), v.trim().into()));
    }
    let mut used = vec![];
    let mut get = |k: &'static str, d: f32| -> Result<f32, String> {
        used.push(k);
        match kv.iter().find(|x| x.0 == k) {
            Some((_, v)) => v.parse::<f32>().ok().filter(|v| v.is_finite()).ok_or(format!("{k}={v}: it is not a number")),
            None => Ok(d),
        }
    };
    let e: Box<dyn Effect> = match name.trim() {
        "amp" => {
            let model = match kv.iter().find(|x| x.0 == "model").map_or("plexi", |x| &x.1) {
                "clean" => Model::Clean,
                "tweed" => Model::Tweed,
                "plexi" => Model::Plexi,
                "lead" => Model::Lead,
                "bass" => Model::Bass,
                "modern" => Model::Modern,
                m => return Err(format!("amp model {m}: there are clean, tweed, plexi, lead, modern and bass")),
            };
            let circuit = match kv.iter().find(|x| x.0 == "head").map(|x| x.1.as_str()) {
                // each one with what came closest to the real one
                None => matches!(model, Model::Clean | Model::Bass | Model::Plexi),
                Some("circuit") => true,
                Some("measured") => false,
                Some(h) => return Err(format!("head {h}: there are circuit and measured")),
            };
            let own = match model {
                Model::Clean => "14",
                Model::Tweed => "8",
                Model::Plexi => "g12f",
                Model::Lead => "v30",
                Model::Modern => "mix",
                Model::Bass => "dv77",
            };
            let cab = match kv.iter().find(|x| x.0 == "cab").map_or(own, |x| &x.1) {
                "none" => None,
                f if f.to_lowercase().ends_with(".wav") => Some(Ir::file(f)?.cut(500.0)),
                n => Some(Ir::own(n)?),
            };
            let a = AmpP { model, circuit, cab, gain: get("gain", 6.0)?, bass: get("bass", 5.0)?, mid: get("mid", 5.0)?, treble: get("treble", 5.0)?, master: get("master", 5.0)?, feel: get("feel", 0.0)?.clamp(0.0, 1.0) };
            used.extend(["model", "head", "cab"]);
            Box::new(Amp::new(a))
        }
        "ir" => {
            let find = |k: &str| kv.iter().find(|x| x.0 == k).map(|x| x.1.as_str());
            let ir = match find("file") {
                Some(f) => Ir::file(f)?,
                None => Ir::own(find("name").unwrap_or("spring"))?,
            };
            let ir = ir.cut(get("ms", 12_000.0)?.clamp(1.0, 12_000.0)).level();
            let mix = get("mix", 1.0)?.clamp(0.0, 1.0);
            used.extend(["name", "file"]);
            Box::new(Echo::new(&ir, 1.0 - mix, mix))
        }
        "drive" => Box::new(Pedal::new(get("gain", 5.0)?, get("tone", 5.0)?, false)),
        "fuzz" => Box::new(Pedal::new(get("gain", 7.0)?, get("tone", 5.0)?, true)),
        "comp" => Box::new(Comp::new(get("threshold", -20.0)?, get("ratio", 4.0)?, get("attack", 8.0)?.max(0.05), get("release", 120.0)?.max(1.0), get("gain", 4.0)?)),
        "eq" => {
            let (b, m, t) = (get("bass", 0.0)?, get("mid", 0.0)?, get("treble", 0.0)?);
            Box::new(Eq::new(vec![Biquad::hp(get("lowcut", 20.0)?, 0.7), Biquad::shelf(150.0, b, false), Biquad::peak(get("freq", 900.0)?, 0.8, m), Biquad::shelf(4000.0, t, true)]))
        }
        "gate" => Box::new(Gate::new(get("ms", 260.0)?.clamp(20.0, 650.0), get("low", 220.0)?.clamp(20.0, 5000.0), get("tone", 7000.0)?.max(200.0), get("mix", 0.8)?.clamp(0.0, 4.0))),
        "crush" => Box::new(Crush::new(get("bits", 12.0)?, get("rate", 26000.0)?, get("mix", 1.0)?.clamp(0.0, 1.0))),
        "dirt" => Box::new(Dirt::new(get("drive", 12.0)?.clamp(0.0, 60.0), get("low", 90.0)?.max(10.0), get("tone", 12000.0)?.max(200.0), get("mix", 1.0)?.clamp(0.0, 1.0))),
        "smash" => Box::new(Smash { c: Comp::new(get("threshold", -34.0)?, get("ratio", 10.0)?, 0.8, get("release", 80.0)?.max(1.0), get("gain", 12.0)?), hp: [Biquad::hp(get("low", 110.0)?.max(10.0), 0.6); 2], mix: get("mix", 0.4)?.clamp(0.0, 2.0) }),
        "clip" => Box::new(Clip { g: db(get("gain", 6.0)?.clamp(-24.0, 48.0)), top: db(get("top", -3.0)?.clamp(-40.0, 12.0)), out: db(get("out", 0.0)?.clamp(-40.0, 12.0)), last: [0.0; 2] }),
        "punch" => Box::new(Punch { attack: get("attack", 4.0)?.clamp(-24.0, 24.0), sustain: get("sustain", 0.0)?.clamp(-24.0, 24.0), fast: 0.0, slow: 0.0, g: 1.0 }),
        "chorus" => Box::new(Chorus::new(get("rate", 0.7)?, get("depth", 2.5)?.clamp(0.0, 20.0), 9.0, get("mix", 0.5)?, 0.0)),
        "flanger" => Box::new(Chorus::new(get("rate", 0.25)?, get("depth", 1.6)?.clamp(0.0, 20.0), 0.6, get("mix", 0.7)?, get("feedback", 0.6)?)),
        "phaser" => Box::new(Phaser::new(get("rate", 0.5)?, get("mix", 1.0)?, get("feedback", 0.4)?)),
        "tape" => Box::new(Tape { top: db(get("top", -10.0)?.clamp(-40.0, 0.0)), last: [0.0; 2] }),
        "tremolo" => Box::new(Tremolo::new(get("rate", 5.5)?, get("depth", 0.5)?.clamp(0.0, 1.0), false)),
        "leslie" => Box::new(Leslie::new(get("drive", 0.3)?, get("fast", 1.0)? > 0.5)),
        "delay" => Box::new(Delay::new(get("ms", 380.0)?, get("feedback", 0.35)?, get("mix", 0.3)?, get("pingpong", 0.0)? > 0.5)),
        "board" => Box::new(Board::new(get("t60", 0.45)?.clamp(0.02, 3.0), get("hi", 3000.0)?, get("dry", 0.5)?, get("wet", 0.8)?, get("size", 1.0)?.clamp(0.1, 5.0))),
        "wah" => Box::new(Wah::new(get("sens", 1.0)?)),
        n => return Err(format!("{n}: there are amp, ir, drive, fuzz, dirt, crush, comp, smash, punch, clip, gate, eq, chorus, flanger, phaser, tape, tremolo, leslie, delay, board and wah")),
    };
    if let Some((k, _)) = kv.iter().find(|x| !used.contains(&x.0.as_str())) {
        return Err(format!("{name} has no knob {k}; it has {}", used.join(", ")));
    }
    Ok(e)
}
