//! Instruments that keep themselves sounding: the energy of the bow or of the breath goes through
//! something that is not linear (friction, a reed, a jet of air, the lips) into a string or a tube
//! that sends it back. The equations are the ones of the waveguide models of Smith, Cook and
//! Scavone (McIntyre, Schumacher and Woodhouse, 1983, before them).
//!
//! The pitch of such a system is not exactly the length of the tube, so the first time that an
//! instrument plays a note it is played apart, measured, and its length is corrected.

use crate::dsp::*;
use crate::engine::*;
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Clone, Copy)]
pub enum Kind {
    /// pole of the losses at the bridge, position of the bow, gain, force
    Bow { pole: f32, beta: f32, force: f32 },
    /// closed cylinder: only odd harmonics
    Cylinder { pole: f32, offset: f32, slope: f32 },
    /// cone, seen as a string blown at `pos`
    Cone { pole: f32, offset: f32, slope: f32, pos: f32 },
    /// jet against an edge
    Jet { pole: f32, ratio: f32, jet: f32, end: f32 },
    /// lips; `steep`: how much the wave front steepens inside the tube when it is loud
    Lip { q: f32, steep: f32, pole: f32 },
}

#[derive(Clone, Copy)]
pub struct WindP {
    pub kind: Kind,
    pub noise: f32,
    /// noise of air that is heard directly
    pub air: f32,
    pub lo: f32,
    pub hi: f32,
    pub att: f32,
    pub rel: f32,
    pub vib: Vib,
    /// vibrato of loudness
    pub throb: f32,
    pub slide: f32,
    /// corner of the low pass at soft and loud, as multiples of the pitch plus a base in Hz
    pub open: (f32, f32),
    pub swell: f32,
    /// growl, flutter or bow tremolo: (rate, depth)
    pub shake: (f32, f32),
    /// asymmetry of the valve or of the jet: where the even harmonics come from
    pub warp: f32,
}

enum State {
    Bow { neck: Line, bridge: Line, lp: Pole },
    Tube { line: Line, lp: Pole },
    Cone { a: Line, b: Line, lp: Pole },
    Jet { bore: Line, jet: Line, lp: Pole, dc: DcBlock },
    Lip { line: Line, y: [f32; 2], dc: DcBlock, lp: Pole, out: Line },
}

/// Opening that a unit of pressure gives to lips at rest.
const LIP_GAIN: f32 = 3.0;

pub struct Wind {
    p: WindP,
    st: State,
    pitch: Pitch,
    arm: Arm,
    corr: f32,
    corr_to: f32,
    d: f32,
    env: f32,
    lpf: [Biquad; 2],
    dc: DcBlock,
    airf: Biquad,
    vel: f32,
    rng: Rng,
    shake: f32,
    bow_sign: f32,
    chiff: f32,
    out_gain: f32,
    fade: f32,
    /// slow and quick wandering of the pressure
    life: (f32, f32),
}

const fn slot(prog: u8, key: u8) -> (u8, u8) {
    (prog, key)
}
static TUNED: Mutex<Option<HashMap<(u8, u8), f32>>> = Mutex::new(None);

/// Measures the instrument on one key. Returns (frequency, how periodic).
pub fn measure(p: &WindP, n: &Note, corr: f32) -> (f32, f32) {
    let f = n.hz();
    let win = (SR * (6.0 / f).max(0.06)) as usize;
    // low lips need many cycles to settle
    let len = (SR * (45.0 / f).max(0.35)) as usize + win;
    let mut p = *p;
    p.vib.cents = 0.0;
    p.noise = 0.0;
    p.air = 0.0;
    p.swell = 0.0;
    p.shake = (0.0, 0.0);
    let mut e = Wind::fixed(p, &Note { dur: 9.0, glide: None, ..*n }, corr);
    e.pitch = Pitch::new(&Note { glide: None, ..*n }, NO_VIB, 0.0);
    let mut buf = vec![0.0; len / BLK * BLK];
    for b in buf.chunks_mut(BLK) {
        e.render(b, &Ctl::default());
    }
    pitch(&buf[buf.len() - win..], f)
}

fn tuning(p: &WindP, n: &Note) -> f32 {
    let k = slot(n.prog, n.key.round().clamp(0.0, 127.0) as u8);
    if let Some(&c) = TUNED.lock().unwrap().get_or_insert_with(HashMap::new).get(&k) {
        return c;
    }
    let n = Note { key: k.1 as f32, vel: 0.65, ..*n };
    let (mut best, mut best_err) = (1.0, f32::MAX);
    // if it does not speak well with the first length, others are tried, as a player would
    for start in [1.0, 1.04, 0.96, 1.09, 0.91] {
        let mut c: f32 = start;
        for _ in 0..5 {
            let (f, q) = measure(p, &n, c);
            let err = (f / n.hz()).log2().abs() * 1200.0 + (1.0 - q) * 200.0;
            if err < best_err {
                (best, best_err) = (c, err);
            }
            if err < 3.0 {
                break;
            }
            c = (c * n.hz() / f).clamp(0.6, 1.6);
        }
        if best_err < 25.0 {
            break;
        }
    }
    TUNED.lock().unwrap().get_or_insert_with(HashMap::new).insert(k, best);
    best
}

impl Wind {
    pub fn new(p: WindP, n: &Note) -> Self {
        let c = tuning(&p, n);
        Self::fixed(p, n, c)
    }
    /// With a given correction of the length, without looking for it.
    pub fn fixed(p: WindP, n: &Note, corr: f32) -> Self {
        let max = SR / 14.0;
        let f = n.hz();
        let st = match p.kind {
            Kind::Bow { pole, .. } => State::Bow { neck: Line::new(max), bridge: Line::new(max), lp: Pole::new(pole * (1.2 - 0.4 * n.vel)) }, // a heavier bow makes a sharper corner
            Kind::Cylinder { pole, .. } => State::Tube { line: Line::new(max), lp: Pole::new(pole) },
            Kind::Cone { pole, .. } => State::Cone { a: Line::new(max), b: Line::new(max), lp: Pole::new(pole) },
            Kind::Jet { pole, .. } => State::Jet { bore: Line::new(max), jet: Line::new(max), lp: Pole::new(pole), dc: DcBlock::default() },
            Kind::Lip { pole, .. } => State::Lip { line: Line::new(max * 2.0), y: [0.0; 2], dc: DcBlock::default(), lp: Pole::new(pole), out: Line::new(400.0) },
        };
        let mut w = Wind {
            pitch: Pitch::new(n, p.vib, 2.5), arm: Arm::new(n, p.att * (1.35 - 0.6 * n.vel), p.rel, p.swell), corr, corr_to: corr, d: 0.0, env: 0.0,
            lpf: [Biquad::default(); 2], dc: DcBlock::default(), airf: Biquad::bp((f * 3.0).clamp(900.0, 6000.0), 0.6), vel: n.vel, rng: Rng::new(n.seed), shake: 0.0,
            bow_sign: 1.0, chiff: 1.0, out_gain: 0.0, fade: 1.0, life: (0.0, 0.0), st, p,
        };
        if n.glide.is_some() {
            w.chiff = 0.3;
        }
        w.d = w.length(f);
        w
    }
    /// Total delay for a pitch, taking out what the filters of the loop already add.
    fn length(&self, f: f32) -> f32 {
        let f = f * self.corr;
        let t = SR / f;
        match &self.st {
            State::Bow { lp, .. } | State::Cone { lp, .. } => t - lp.delay(f),
            State::Tube { lp, .. } => t * 0.5 - lp.delay(f),
            State::Jet { lp, .. } => t * 1.5 - lp.delay(f / 1.5),
            State::Lip { lp, .. } => t * 2.0 - lp.delay(f),
        }
        .max(2.0)
    }
}

impl WindP {
    /// how much the loudness wanders: a flute and a bow three times more than a reed
    fn life(&self) -> f32 {
        match self.kind {
            Kind::Jet { .. } => 0.30,
            Kind::Bow { .. } => 0.28,
            Kind::Lip { .. } => 0.07,
            _ => 0.06,
        }
    }
}
impl Engine for Wind {
    fn render(&mut self, out: &mut [f32], c: &Ctl) {
        let f = self.pitch.step(c);
        self.corr += (self.corr_to - self.corr) * 0.2;
        let n = out.len() as f32;
        let e0 = self.env;
        let mut e1 = self.arm.step() * (1.0 + self.p.throb * self.pitch.wave);
        // the pressure of the finger after the attack is more air
        e1 *= 1.0 + 0.25 * c.press;
        self.life.0 += self.rng.gauss() * 0.045 - self.life.0 * 0.012;
        self.life.1 += self.rng.gauss() * 0.10 - self.life.1 * 0.08;
        let life = self.life.0 + self.life.1 * 0.7;
        self.shake = (self.shake + self.p.shake.0 * n / SR * self.rng.range(0.9, 1.1)).fract();
        self.env = e1;
        let goal = self.length(f);
        let (mut d, step) = (self.d, (goal - self.d) / n);
        self.d = goal;
        let vel = self.vel;
        let drive = lerp(self.p.lo, self.p.hi, vel);
        let cut = (self.p.open.1 + f * lerp(self.p.open.0 * 0.35, self.p.open.0, vel * e1.min(1.1))).clamp(300.0, 19000.0);
        self.lpf[0].set(Biquad::lp(cut, 0.6));
        self.lpf[1].set(Biquad::lp(cut * 1.4, 0.6));
        let shake = self.p.shake;
        let warp = self.p.warp * (0.5 + 0.8 * vel);
        let tau = std::f32::consts::TAU;
        for (i, o) in out.iter_mut().enumerate() {
            d += step;
            let e = lerp(e0, e1, i as f32 / n);
            let nz = self.rng.bi();
            let mut breath = drive * e;
            if shake.1 > 0.0 {
                let ph = (self.shake + i as f32 / SR * shake.0) * tau;
                breath *= 1.0 - shake.1 * (0.5 + 0.5 * ph.sin());
            }
            let x = match (&mut self.st, self.p.kind) {
                (State::Bow { neck, bridge, lp }, Kind::Bow { beta, force, .. }) => {
                    let vb = self.bow_sign * breath * (1.0 + self.p.noise * nz);
                    let br = -0.985 * lp.tick(bridge.read((d * beta).max(1.0)));
                    let nr = -0.996 * neck.read((d * (1.0 - beta)).max(1.0));
                    let dv = vb - (br + nr);
                    // the hair sticks to the string while they move together, and slips after
                    let t = (dv * (force * (1.25 - 0.5 * vel))).abs() + 0.75;
                    let t2 = t * t;
                    let k = (1.0 / (t2 * t2)).clamp(0.01, 0.98) * (e * 6.0).min(1.0);
                    let v = dv * k;
                    neck.write(br + v);
                    bridge.write(nr + v);
                    br + v * 0.15
                }
                (State::Tube { line, lp }, Kind::Cylinder { offset, slope, .. }) => {
                    let b = breath * (1.0 + self.p.noise * nz);
                    let dp = -0.95 * lp.tick(line.read(d)) - b;
                    let reed = (offset + slope * dp).clamp(-1.0, 1.0);
                    let v = b + dp * reed;
                    line.write(v);
                    v
                }
                (State::Cone { a, b, lp }, Kind::Cone { offset, slope, pos, .. }) => {
                    let p = breath * (1.0 + self.p.noise * nz);
                    let t = -0.95 * lp.tick(a.read((d * (1.0 - pos)).max(1.0)));
                    let v = t - b.read((d * pos).max(1.0));
                    let dp = p - v;
                    b.write(t);
                    a.write(p - dp * (offset + slope * dp).clamp(-1.0, 1.0) - t);
                    v
                }
                (State::Jet { bore, jet, lp, dc }, Kind::Jet { ratio, jet: jr, end, .. }) => {
                    let b = breath * (1.0 + self.p.noise * nz);
                    let t = -lp.tick(bore.read(d));
                    jet.write(b - jr * t);
                    let s = jet.read((d * ratio).max(1.0));
                    let v = dc.tick((s * (s * s - 1.0)).clamp(-1.0, 1.0)) + end * t;
                    bore.write(v);
                    v
                }
                (State::Lip { line, y, dc, lp, out }, Kind::Lip { q, steep, .. }) => {
                    let pm = 0.3 * breath * (1.0 + self.p.noise * nz);
                    let pb = 0.85 * lp.tick(line.read(d));
                    // the lips: a mass and a spring pushed by the difference of pressures
                    let w = tau * f * self.corr / SR;
                    // same Q and same stiffness at any pitch: a trombone player has other lips
                    let r = 1.0 - w / (2.0 * q);
                    let v = LIP_GAIN * w * w * (pm - pb) + 2.0 * r * w.cos() * y[0] - r * r * y[1];
                    y[1] = y[0];
                    y[0] = v;
                    let area = (v * v).min(1.0);
                    let u = dc.tick(area * pm + (1.0 - area) * pb);
                    line.write(u);
                    // sound goes faster where the pressure is high: the front of the wave gets
                    // steeper along the tube, and that is the blare of loud brass
                    out.write(u);
                    out.read((40.0 - (steep * vel * e * u * 60.0).clamp(-36.0, 300.0)).max(1.0))
                }
                _ => 0.0,
            };
            let mut y = self.dc.tick(x + warp * x * x);
            y = self.lpf[0].tick(y);
            y = self.lpf[1].tick(y);
            if self.p.air > 0.0 {
                y += self.airf.tick(nz) * self.p.air * e * (1.0 + 3.0 * self.chiff);
            }
            self.chiff *= 0.9994;
            // the loudness follows the arm as well as the model does by itself
            *o = y * self.out_gain;
        }
        // the bow has left: what the string still keeps goes away with the hand
        self.fade = if self.arm.done() { self.fade * 0.98 } else { 1.0 };
        let g = self.fade * vel.powf(1.3) * (0.35 + 0.65 * e1.min(1.2)) * (life * self.p.life()).exp();
        self.out_gain += (g - self.out_gain) * if self.out_gain == 0.0 { 1.0 } else { 0.05 };
    }
    fn release(&mut self) {
        self.arm.off();
    }
    fn slur(&mut self, n: &Note) -> bool {
        self.corr_to = tuning(&self.p, n);
        self.pitch.to(n, self.p.slide);
        self.vel = lerp(self.vel, n.vel, 0.7);
        self.arm.slur(n);
        // in a long phrase the bow changes direction now and then
        if matches!(self.p.kind, Kind::Bow { .. }) && self.rng.uni() < 0.35 {
            self.bow_sign = -self.bow_sign;
        }
        true
    }
}

/// Free reeds (accordion, harmonica, harmonium): the reed goes through its slot and cuts the air.
/// It imposes its own pitch, so the flow is computed directly from its position.
#[derive(Clone, Copy)]
pub struct FreeP {
    /// (ratio, cents, gain)
    pub reeds: &'static [(f32, f32, f32)],
    pub gap: f32,
    pub bright: f32,
    pub att: f32,
    pub vib: Vib,
    pub throb: f32,
    pub air: f32,
    pub slide: f32,
}
pub struct Free {
    p: FreeP,
    ph: Vec<f32>,
    pitch: Pitch,
    arm: Arm,
    lp: [Biquad; 2],
    dc: DcBlock,
    vel: f32,
    rng: Rng,
    env: f32,
    airf: Biquad,
    grow: f32,
}
impl Free {
    pub fn new(p: FreeP, n: &Note) -> Self {
        let mut rng = Rng::new(n.seed);
        Free {
            ph: p.reeds.iter().map(|_| rng.uni()).collect(), pitch: Pitch::new(n, p.vib, 0.8), arm: Arm::new(n, p.att, 0.06, 0.05), lp: Default::default(), dc: DcBlock::default(),
            vel: n.vel, env: 0.0, airf: Biquad::bp(2500.0, 0.7), grow: 0.0, rng, p,
        }
    }
}
impl Engine for Free {
    fn render(&mut self, out: &mut [f32], c: &Ctl) {
        let f = self.pitch.step(c);
        let n = out.len() as f32;
        let e0 = self.env;
        self.env = self.arm.step() * (1.0 + self.p.throb * self.pitch.wave);
        // the reed needs a few cycles to reach its swing: the low ones take longer
        self.grow += (self.env - self.grow) * (f * BLK as f32 / SR / 5.0).min(0.6);
        let cut = (self.p.bright * (0.5 + 0.8 * self.vel * self.env) + f * 3.0).min(18000.0);
        self.lp[0].set(Biquad::lp(cut, 0.7));
        self.lp[1].set(Biquad::lp(cut * 1.7, 0.7));
        let swing = self.grow.max(0.02);
        let press = 0.4 + 0.6 * self.vel;
        for (i, o) in out.iter_mut().enumerate() {
            let e = lerp(e0, self.env, i as f32 / n);
            let mut y = 0.0;
            for (ph, r) in self.ph.iter_mut().zip(self.p.reeds) {
                let fr = f * r.0 * (1.0 + r.1 * 0.000578);
                *ph = (*ph + fr / SR).fract();
                let x = (*ph * std::f32::consts::TAU).sin() * swing;
                // open on both sides of the plate, a bit more on the side where the air enters
                let a = ((x - 0.12).abs() - self.p.gap).max(0.0) * if x > 0.0 { 1.0 } else { 0.45 };
                y += (a / (0.25 + a)) * r.2;
            }
            let nz = self.airf.tick(self.rng.bi());
            let y = self.dc.tick(y * e * press + nz * self.p.air * e);
            let y = self.lp[0].tick(y);
            *o = self.lp[1].tick(y);
        }
    }
    fn release(&mut self) {
        self.arm.off();
    }
    fn slur(&mut self, n: &Note) -> bool {
        self.pitch.to(n, self.p.slide);
        self.arm.slur(n);
        self.vel = n.vel;
        true
    }
}

/// One singer: glottal pulses (KLGLOTT88) through the five formants of the vocal tract.
pub struct Voice {
    ph: f32,
    pitch: Pitch,
    arm: Arm,
    env: f32,
    f: [Biquad; 5],
    g: [f32; 5],
    tilt: Pole,
    rng: Rng,
    vel: f32,
    breath: f32,
    base: ([f32; 5], [f32; 5]),
    morph: f32,
    oq: f32,
}
type Tract = ([f32; 5], [f32; 5], [f32; 5]);
/// frequencies, dB and bandwidths: the table of the Csound manual
const TRACTS: [[Tract; 3]; 4] = [
    [
        ([800., 1150., 2900., 3900., 4950.], [0., -6., -32., -20., -50.], [80., 90., 120., 130., 140.]),
        ([450., 800., 2830., 3800., 4950.], [0., -11., -22., -22., -50.], [70., 80., 100., 130., 135.]),
        ([325., 700., 2700., 3800., 4950.], [0., -16., -35., -40., -60.], [50., 60., 170., 180., 200.]),
    ],
    [
        ([800., 1150., 2800., 3500., 4950.], [0., -4., -20., -36., -60.], [80., 90., 120., 130., 140.]),
        ([450., 800., 2830., 3500., 4950.], [0., -9., -16., -28., -55.], [70., 80., 100., 130., 135.]),
        ([325., 700., 2530., 3500., 4950.], [0., -12., -30., -40., -64.], [50., 60., 170., 180., 200.]),
    ],
    [
        ([650., 1080., 2650., 2900., 3250.], [0., -6., -7., -8., -22.], [80., 90., 120., 130., 140.]),
        ([400., 800., 2600., 2800., 3000.], [0., -10., -12., -12., -26.], [40., 80., 100., 120., 120.]),
        ([350., 600., 2700., 2900., 3300.], [0., -20., -17., -14., -26.], [40., 60., 100., 120., 120.]),
    ],
    [
        ([600., 1040., 2250., 2450., 2750.], [0., -7., -9., -9., -20.], [60., 70., 110., 120., 130.]),
        ([400., 750., 2400., 2600., 2900.], [0., -11., -21., -20., -40.], [40., 80., 100., 120., 120.]),
        ([350., 600., 2400., 2675., 2950.], [0., -20., -32., -28., -36.], [40., 80., 100., 120., 120.]),
    ],
];
impl Voice {
    /// vowel: 0 = a, 1 = o, 2 = u
    pub fn new(n: &Note, vowel: usize, breath: f32) -> Self {
        let mut rng = Rng::new(n.seed);
        let who = match n.key as i32 {
            ..=50 => 3,
            51..=60 => 2,
            61..=68 => 1,
            _ => 0,
        };
        let t = &TRACTS[who][vowel];
        let size = rng.range(0.95, 1.06); // no two throats are the same
        let mut f = [Biquad::default(); 5];
        let mut g = [0.0; 5];
        let mut fr = [0.0; 5];
        for i in 0..5 {
            // a singer opens the mouth so that the first formant is never under the note
            fr[i] = t.0[i] * size;
            if i == 0 {
                fr[0] = fr[0].max(n.hz() * 1.02);
            }
            f[i] = Biquad::bp(fr[i], fr[i] / (t.2[i] * 1.2));
            g[i] = db(t.1[i]);
        }
        Voice {
            ph: rng.uni(), pitch: Pitch::new(n, Vib { rate: rng.range(5.0, 6.1), cents: 38.0, delay: 0.35 }, 7.0), arm: Arm::new(n, 0.13, 0.22, 0.12), env: 0.0, f, g,
            tilt: Pole::hz(700.0 + 3500.0 * n.vel), vel: n.vel, breath, base: (fr, t.2), morph: 1.0, oq: rng.range(0.55, 0.7), rng,
        }
    }
}
impl Engine for Voice {
    fn render(&mut self, out: &mut [f32], c: &Ctl) {
        let f = self.pitch.step(c);
        let e0 = self.env;
        self.env = self.arm.step() * (1.0 + 0.12 * self.pitch.wave);
        let n = out.len() as f32;
        // the mouth opens as the note begins
        self.morph *= 0.985;
        let k = 1.0 - 0.18 * self.morph;
        for i in 0..2 {
            let fr = (self.base.0[i] * k).max(if i == 0 { f } else { 0.0 });
            self.f[i].set(Biquad::bp(fr, fr / (self.base.1[i] * 1.2)));
        }
        let oq = self.oq;
        for (i, o) in out.iter_mut().enumerate() {
            let e = lerp(e0, self.env, i as f32 / n);
            self.ph += f / SR;
            if self.ph >= 1.0 {
                self.ph -= 1.0;
            }
            let t = self.ph / oq;
            let open = t < 1.0;
            let gl = if open { 2.0 * t - 3.0 * t * t } else { 0.0 };
            let nz = self.rng.bi() * self.breath * if open { 1.0 } else { 0.35 };
            let s = self.tilt.tick(gl + nz) * e * self.vel.powf(1.2);
            let mut y = 0.0;
            for (f, g) in self.f.iter_mut().zip(self.g) {
                y += f.tick(s) * g;
            }
            *o = y;
        }
    }
    fn release(&mut self) {
        self.arm.off();
    }
    fn slur(&mut self, n: &Note) -> bool {
        self.pitch.to(n, 0.09);
        self.arm.slur(n);
        self.base.0[0] = self.base.0[0].max(n.hz() * 1.02);
        true
    }
}
