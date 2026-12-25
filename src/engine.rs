//! What every instrument model has in common: the controllers it sees and how its pitch moves.

use crate::dsp::*;

/// The state of the channel during a block, as the player feels it.
#[derive(Clone, Copy)]
pub struct Ctl {
    /// frequency ratio of the bend, already smoothed
    pub bend: f32,
    /// modulation wheel 0..1
    pub modw: f32,
    /// pressure after the attack 0..1
    pub press: f32,
    pub pedal: bool,
    /// the file brings its own vibrato: the automatic one steps back
    pub written_vib: bool,
    /// speed, depth and delay of the vibrato of the player, against what the instrument would do
    pub vib: (f32, f32, f32),
    /// cents that the wheel at its top moves the pitch
    pub wheel: f32,
}
impl Default for Ctl {
    fn default() -> Self {
        Ctl { bend: 1.0, modw: 0.0, press: 0.0, pedal: false, written_vib: false, vib: (1.0, 1.0, 1.0), wheel: 45.0 }
    }
}

pub trait Engine: Send {
    /// Writes one block.
    fn render(&mut self, out: &mut [f32], c: &Ctl);
    fn release(&mut self) {}
    /// Moves to another note without a new attack. False if this instrument cannot.
    fn slur(&mut self, _n: &Note) -> bool {
        false
    }
}

#[derive(Clone, Copy)]
pub struct Note {
    pub prog: u8,
    pub key: f32,
    pub vel: f32,
    /// how long it will last: a player knows it before starting
    pub dur: f32,
    pub seed: u32,
    /// seconds to slide from the previous pitch, and that pitch
    pub glide: Option<(f32, f32)>,
}
impl Note {
    pub fn hz(&self) -> f32 {
        midi_hz(self.key)
    }
}

#[derive(Clone, Copy)]
pub struct Vib {
    pub rate: f32,
    pub cents: f32,
    pub delay: f32,
}
pub const NO_VIB: Vib = Vib { rate: 5.0, cents: 0.0, delay: 0.0 };

/// The pitch of a note in time: glide, vibrato that arrives late, and the small drift of a hand.
pub struct Pitch {
    cur: f32,
    target: f32,
    k: f32,
    vib: Vib,
    ph: f32,
    t: f32,
    long: f32,
    drift: f32,
    drift_amt: f32,
    rng: Rng,
    /// last value of the vibrato, -1..1 by its depth, for those who also move the loudness
    pub wave: f32,
}
impl Pitch {
    pub fn new(n: &Note, vib: Vib, drift_amt: f32) -> Self {
        let mut rng = Rng::new(n.seed ^ 0x51ED);
        let target = n.hz().log2();
        let (cur, k) = match n.glide {
            Some((from, s)) => (midi_hz(from).log2(), follow(s / 3.0, SR / BLK as f32)),
            None => (target, 1.0),
        };
        let vib = Vib { rate: vib.rate * rng.range(0.93, 1.07), cents: vib.cents * rng.range(0.8, 1.2), delay: vib.delay * rng.range(0.7, 1.3) };
        Pitch { cur, target, k, vib, ph: rng.uni(), t: 0.0, long: Self::long(n.dur), drift: 0.0, drift_amt, rng, wave: 0.0 }
    }
    /// Nobody vibrates a short note.
    fn long(d: f32) -> f32 {
        ((d - 0.18) / 0.5).clamp(0.0, 1.0)
    }
    pub fn to(&mut self, n: &Note, secs: f32) {
        self.target = n.hz().log2();
        self.k = follow(secs / 3.0, SR / BLK as f32);
        self.long = Self::long(n.dur);
        self.t = self.t.min(self.vib.delay * 0.6);
    }
    /// Frequency at the end of the next block.
    pub fn step(&mut self, c: &Ctl) -> f32 {
        let dt = BLK as f32 / SR;
        self.t += dt;
        self.cur += (self.target - self.cur) * self.k;
        self.ph += dt * self.vib.rate * c.vib.0 * (1.0 + 0.06 * self.drift);
        self.ph -= self.ph.floor();
        self.drift += (-self.drift * 2.0 + self.rng.gauss() * 45.0) * dt;
        let arrive = ((self.t - self.vib.delay * c.vib.2) / 0.45).clamp(0.0, 1.0);
        let auto = if c.written_vib { 0.15 } else { 1.0 };
        let depth = self.vib.cents * arrive * self.long * auto * c.vib.1 + (c.modw * c.wheel + c.press * 25.0) * (self.t / 0.1).min(1.0);
        let s = (self.ph * std::f32::consts::TAU).sin();
        self.wave = s * depth / 30.0;
        (self.cur + (s * depth + self.drift * self.drift_amt) / 1200.0).exp2() * c.bend
    }
}

/// Pressure of the breath or of the bow arm.
pub struct Arm {
    pub v: f32,
    level: f32,
    att: f32,
    rel: f32,
    on: bool,
    t: f32,
    dur: f32,
    wander: f32,
    rng: Rng,
    /// how much it swells in the middle of a long note
    swell: f32,
}
impl Arm {
    pub fn new(n: &Note, att: f32, rel: f32, swell: f32) -> Self {
        let att = att.min(n.dur * 0.5 + 0.008);
        Arm { v: 0.0, level: 1.0, att, rel, on: true, t: 0.0, dur: n.dur, wander: 0.0, rng: Rng::new(n.seed ^ 77), swell }
    }
    pub fn off(&mut self) {
        self.on = false;
    }
    pub fn slur(&mut self, n: &Note) {
        self.on = true;
        self.dur = n.dur;
        self.t = 0.0;
        self.level = 0.8; // the breath gives a little while the fingers move
    }
    pub fn done(&self) -> bool {
        !self.on && self.v < 1e-4
    }
    pub fn step(&mut self) -> f32 {
        let dt = BLK as f32 / SR;
        self.t += dt;
        self.level += (1.0 - self.level) * dt / 0.05;
        self.wander += (-self.wander * 3.0 + self.rng.gauss() * 8.0) * dt;
        if self.on {
            let x = (self.t / self.dur.max(0.1)).min(1.0);
            let arch = if self.dur > 0.6 { self.swell * ((x * std::f32::consts::PI).sin() - 0.5) } else { 0.0 };
            // the accent of the tongue or of the bow: a bit more at the start
            let accent = 0.10 * (-self.t / 0.09).exp();
            let goal = self.level * (1.0 + arch + accent + 0.02 * self.wander);
            self.v += (goal - self.v) * (1.0 - (-dt / (self.att / 2.5)).exp());
        } else {
            self.v *= (-dt / (self.rel / 3.0)).exp();
        }
        self.v
    }
}
