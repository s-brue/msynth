//! Tonewheels, pipes, frequency modulation and analogue synthesizers.

use crate::dsp::*;
use crate::engine::*;
use std::f32::consts::TAU;

/// Hammond: nine drawbars over 91 wheels whose gears do not give exactly the equal temperament.
pub struct Tonewheel {
    ph: [f32; 9],
    f: [f32; 9],
    g: [f32; 9],
    env: f32,
    goal: f32,
    click: f32,
    clf: Biquad,
    perc: (f32, f32, f32),
    rng: Rng,
}
impl Tonewheel {
    pub fn new(n: &Note, bars: [u8; 9], perc: bool, click: f32) -> Self {
        // teeth of the driving and the driven gear for each note from C (Hammond B-3)
        const GEAR: [(f32, f32); 12] = [
            (85., 104.), (71., 82.), (67., 73.), (105., 108.), (103., 100.), (84., 77.), (74., 64.), (98., 80.), (96., 74.), (88., 64.), (67., 46.), (108., 70.),
        ];
        const OFF: [i32; 9] = [-12, 7, 0, 12, 19, 24, 28, 31, 36];
        let mut ph = [0.0; 9];
        let mut f = [0.0; 9];
        let mut g = [0.0; 9];
        for i in 0..9 {
            let mut k = n.key as i32 + OFF[i];
            // it has no wheels beyond the ends: the octave folds back
            while k > 114 {
                k -= 12;
            }
            while k < 24 {
                k += 12;
            }
            let (a, b) = GEAR[(k % 12) as usize];
            let teeth = 2f32.powi(k / 12 - 1);
            f[i] = 20.0 * a / b * teeth;
            // all the wheels turn on the same shaft, always
            ph[i] = (n.seed as f32 * 0.6180339 * (i + 1) as f32).fract();
            g[i] = if bars[i] == 0 { 0.0 } else { db(-3.0 * (8 - bars[i]) as f32) };
        }
        let mut rng = Rng::new(n.seed);
        Tonewheel { ph, f, g, env: 0.0, goal: 1.0, click: click * rng.range(0.6, 1.2), clf: Biquad::bp(2600.0, 0.6), perc: (0.0, n.hz() * 3.0, if perc { 0.9 } else { 0.0 }), rng }
    }
}
impl Engine for Tonewheel {
    fn render(&mut self, out: &mut [f32], c: &Ctl) {
        for o in out {
            self.env += (self.goal - self.env) * 0.012;
            let mut y = 0.0;
            for i in 0..9 {
                self.ph[i] = (self.ph[i] + self.f[i] * c.bend / SR).fract();
                y += (self.ph[i] * TAU).sin() * self.g[i];
            }
            self.perc.0 = (self.perc.0 + self.perc.1 * c.bend / SR).fract();
            y += (self.perc.0 * TAU).sin() * self.perc.2;
            self.perc.2 *= 0.99994;
            // the nine contacts of the key do not close at the same time
            let k = self.clf.tick(self.rng.bi()) * self.click;
            self.click *= 0.994;
            *o = y * self.env * 0.3 + k;
        }
    }
    fn release(&mut self) {
        self.goal = 0.0;
        self.click = 0.05;
    }
}

/// Flue pipes: each rank speaks with its own chiff, and the harmonics settle at their own pace.
pub struct Pipes {
    p: Vec<Pipe>,
    env: f32,
    on: bool,
    rng: Rng,
}
struct Pipe {
    ph: f32,
    f: f32,
    g: [f32; 8],
    e: [f32; 8],
    k: f32,
    air: Biquad,
    ag: f32,
    lvl: f32,
    drift: f32,
}
impl Pipes {
    pub fn new(n: &Note) -> Self {
        let mut rng = Rng::new(n.seed);
        let mut fixed = Rng::new(n.key as u32 * 37);
        // principal 8', 4', 2 2/3', 2', mixture, and a flute 16'
        const RANKS: [(f32, f32, f32); 7] = [(1.0, 1.0, 0.62), (2.0, 0.6, 0.55), (3.0, 0.26, 0.45), (4.0, 0.36, 0.5), (6.0, 0.15, 0.4), (8.0, 0.14, 0.4), (0.5, 0.42, 0.18)];
        let p = RANKS
            .iter()
            .filter(|r| n.hz() * r.0 < 7000.0)
            .map(|&(r, lvl, rich)| {
                let f = n.hz() * r * cents(fixed.bi() * 2.2);
                let mut g = [0.0; 8];
                for (i, g) in g.iter_mut().enumerate() {
                    *g = rich.powi(i as i32) * fixed.range(0.7, 1.3) * if f * (i + 1) as f32 > 16000.0 { 0.0 } else { 1.0 };
                }
                Pipe { ph: rng.uni(), f, g, e: [0.0; 8], k: (f / 14.0 / SR).min(0.004), air: Biquad::bp((f * 2.0).min(9000.0), 2.0), ag: 1.0, lvl, drift: 0.0 }
            })
            .collect();
        Pipes { p, env: 0.0, on: true, rng }
    }
}
impl Engine for Pipes {
    fn render(&mut self, out: &mut [f32], c: &Ctl) {
        out.fill(0.0);
        let goal = if self.on { 1.0 } else { 0.0 };
        for p in &mut self.p {
            p.drift += -p.drift * 0.002 + self.rng.gauss() * 0.02;
            let mut env = self.env;
            let f = p.f * c.bend * cents(p.drift);
            for o in out.iter_mut() {
                env += (goal - env) * if self.on { 0.0015 } else { 0.0007 };
                p.ph = (p.ph + f / SR).fract();
                let mut y = 0.0;
                for i in 0..8 {
                    p.e[i] += (1.0 - p.e[i]) * p.k * (1.0 + i as f32 * 0.8);
                    y += (p.ph * (i + 1) as f32 * TAU).sin() * p.g[i] * p.e[i];
                }
                y += p.air.tick(self.rng.bi()) * (0.35 * p.ag + 0.012);
                p.ag *= 0.9993;
                *o += y * p.lvl * env * 0.3;
            }
        }
        for _ in 0..out.len() {
            self.env += (goal - self.env) * if self.on { 0.0015 } else { 0.0007 };
        }
    }
    fn release(&mut self) {
        self.on = false;
    }
}

/// Pairs of sine operators, as in the DX7.
#[derive(Clone, Copy)]
pub struct FmP {
    /// (carrier, modulator, index, decay of the index, gain, decay of the sound)
    pub ops: &'static [(f32, f32, f32, f32, f32, f32)],
    pub rel: f32,
}
pub struct Fm {
    p: FmP,
    ph: Vec<(f32, f32)>,
    t: f32,
    n: Note,
    rel: f32,
    kill: f32,
}
impl Fm {
    pub fn new(p: FmP, n: &Note) -> Self {
        Fm { ph: vec![(0.0, 0.0); p.ops.len()], t: 0.0, n: *n, rel: 1.0, kill: 1.0, p }
    }
}
impl Engine for Fm {
    fn render(&mut self, out: &mut [f32], c: &Ctl) {
        let f = self.n.hz() * c.bend;
        let v = self.n.vel;
        let ks = 2f32.powf((60.0 - self.n.key) / 24.0);
        out.fill(0.0);
        for (ph, o) in self.ph.iter_mut().zip(self.p.ops) {
            let ie = (-self.t / (o.3 * ks)).exp() * o.2 * v.powf(1.3) * ks.min(1.4);
            let ae = (-self.t / (o.5 * ks)).exp() * o.4 * v.powf(1.3) * self.rel;
            let k = (-(BLK as f32) / SR / (o.5 * ks)).exp() * self.kill;
            for (i, s) in out.iter_mut().enumerate() {
                ph.0 = (ph.0 + f * o.0 / SR).fract();
                ph.1 = (ph.1 + f * o.1 / SR).fract();
                let a = ae * lerp(1.0, k, i as f32 / BLK as f32) * if self.t == 0.0 { i as f32 / BLK as f32 } else { 1.0 };
                *s += ((ph.0 + ie * (ph.1 * TAU).sin() / TAU) * TAU).sin() * a;
            }
        }
        self.t += BLK as f32 / SR;
        self.rel *= self.kill;
    }
    fn release(&mut self) {
        self.kill = (-(BLK as f32) / SR / self.p.rel).exp();
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Wave {
    Saw,
    Pulse(f32),
    Tri,
    Sine,
    Noise,
}
#[derive(Clone, Copy)]
pub struct AnaP {
    pub wave: Wave,
    /// oscillators, spread in cents
    pub n: usize,
    pub det: f32,
    pub sub: f32,
    pub fifth: f32,
    pub noise: f32,
    /// cutoff at middle C, keyboard tracking, resonance 0..4, envelope in octaves
    pub cut: f32,
    pub track: f32,
    pub res: f32,
    pub env: f32,
    /// filter: attack, decay, sustain
    pub fe: (f32, f32, f32),
    /// amplifier: attack, decay, sustain, release
    pub ae: (f32, f32, f32, f32),
    /// slow movement of the filter: rate, octaves
    pub lfo: (f32, f32),
    pub vib: Vib,
    pub slide: f32,
}
pub const ANA: AnaP = AnaP {
    wave: Wave::Saw, n: 2, det: 8.0, sub: 0.0, fifth: 0.0, noise: 0.0, cut: 3000.0, track: 0.6, res: 0.5, env: 1.0, fe: (0.01, 0.4, 0.4), ae: (0.005, 0.3, 0.8, 0.15), lfo: (0.0, 0.0),
    vib: Vib { rate: 5.4, cents: 9.0, delay: 0.4 }, slide: 0.05,
};
pub struct Ana {
    p: AnaP,
    ph: [f32; 10],
    det: [f32; 10],
    pitch: Pitch,
    /// the four poles of the transistor ladder
    lad: [f32; 5],
    t: f32,
    off: Option<(f32, f32)>,
    amp: f32,
    lfo: f32,
    n: Note,
    rng: Rng,
}
impl Ana {
    pub fn new(p: AnaP, n: &Note) -> Self {
        let mut rng = Rng::new(n.seed);
        let mut det = [1.0; 10];
        let mut ph = [0.0; 10];
        for i in 0..p.n.min(8) {
            let x = if p.n > 1 { i as f32 / (p.n - 1) as f32 * 2.0 - 1.0 } else { 0.0 };
            det[i] = cents(x * p.det + rng.bi() * 1.2);
            ph[i] = rng.uni();
        }
        Ana { ph, det, pitch: Pitch::new(n, p.vib, 1.0), lad: [0.0; 5], t: 0.0, off: None, amp: 0.0, lfo: rng.uni(), n: *n, rng, p }
    }
    fn adsr(t: f32, a: f32, d: f32, s: f32) -> f32 {
        if t < a {
            t / a
        } else {
            s + (1.0 - s) * (-(t - a) / (d / 3.0)).exp()
        }
    }
}
/// Corrects the corner of a step so that it does not fold back as noise.
#[inline]
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}
#[inline]
fn osc(w: Wave, ph: f32, dt: f32, rng: &mut Rng) -> f32 {
    match w {
        Wave::Saw => 2.0 * ph - 1.0 - blep(ph, dt),
        Wave::Pulse(d) => {
            let q = (ph + 1.0 - d).fract();
            (if ph < d { 1.0 } else { -1.0 }) + blep(ph, dt) - blep(q, dt) - (2.0 * d - 1.0)
        }
        Wave::Tri => 4.0 * (ph - 0.5).abs() - 1.0,
        Wave::Sine => (ph * TAU).sin(),
        Wave::Noise => rng.bi(),
    }
}
impl Engine for Ana {
    fn render(&mut self, out: &mut [f32], c: &Ctl) {
        let f = self.pitch.step(c);
        let p = self.p;
        self.t += BLK as f32 / SR;
        self.lfo = (self.lfo + p.lfo.0 * BLK as f32 / SR).fract();
        let fe = Self::adsr(self.t, p.fe.0, p.fe.1, p.fe.2);
        let ae = match &mut self.off {
            None => Self::adsr(self.t, p.ae.0, p.ae.1, p.ae.2),
            Some((v, k)) => {
                *v *= *k;
                *v
            }
        } * (0.25 + 0.75 * self.n.vel.powf(1.4));
        let oct = (self.n.key - 60.0) / 12.0 * p.track + p.env * fe * (0.4 + 0.6 * self.n.vel) + p.lfo.1 * (self.lfo * TAU).sin() + c.press + c.modw * 0.4;
        let fc = (p.cut * oct.exp2()).clamp(30.0, 17000.0);
        // two steps per sample: the ladder is not linear and needs room
        let g = 1.0 - (-TAU * fc / (SR * 2.0)).exp();
        let k = p.res * (1.0 + 0.3 * (1.0 - fc / 17000.0));
        let (a0, n) = (self.amp, p.n.min(8));
        self.amp = ae;
        let norm = 0.5 / (n as f32).sqrt();
        for (i, o) in out.iter_mut().enumerate() {
            let mut x = 0.0;
            for j in 0..n {
                let dt = f * self.det[j] / SR;
                self.ph[j] = (self.ph[j] + dt).fract();
                x += osc(p.wave, self.ph[j], dt, &mut self.rng);
            }
            x *= norm;
            if p.sub > 0.0 {
                let dt = f * 0.5 / SR;
                self.ph[8] = (self.ph[8] + dt).fract();
                x += osc(Wave::Pulse(0.5), self.ph[8], dt, &mut self.rng) * p.sub * 0.5;
            }
            if p.fifth > 0.0 {
                let dt = f * 1.4983 / SR;
                self.ph[9] = (self.ph[9] + dt).fract();
                x += osc(p.wave, self.ph[9], dt, &mut self.rng) * p.fifth * 0.5;
            }
            x += self.rng.bi() * p.noise;
            for _ in 0..2 {
                let l = &mut self.lad;
                let mut u = sat(x * (1.0 + 0.4 * k) - k * l[4]);
                for v in l[..4].iter_mut() {
                    *v += g * (u - *v) + 1e-20;
                    u = *v;
                }
                l[4] = 0.5 * (l[4] + l[3]);
            }
            *o = self.lad[3] * lerp(a0, ae, i as f32 / BLK as f32);
        }
    }
    fn release(&mut self) {
        if self.off.is_none() {
            let v = Self::adsr(self.t, self.p.ae.0, self.p.ae.1, self.p.ae.2);
            self.off = Some((v, (-3.0 * BLK as f32 / SR / self.p.ae.3).exp()));
        }
    }
    fn slur(&mut self, n: &Note) -> bool {
        if self.off.is_some() {
            return false;
        }
        self.pitch.to(n, self.p.slide);
        self.n = *n;
        true
    }
}
/// Smooth saturation, close to tanh and much faster.
#[inline]
pub fn sat(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}
