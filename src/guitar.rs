//! An electric guitar, whole: six strings that go on moving between one note and the next, the pick that bends them until
//! they escape, the fingers, the palm, the frets they hit when they are played hard, and coils that see them pass.
//!
//! Each string is solved exactly between contacts: its modes in the two planes, with stiffness, losses and the tension that
//! grows with the movement. Everything that touches it is a force at a point, or a damping where the skin rests.

use crate::dsp::*;
use crate::engine::*;
use std::f32::consts::{PI, TAU};

/// steps in a sample while something touches the string
const SUB: usize = 4;
/// highest partial that is followed
const TOP: f32 = 11_000.0;
/// a movement (m/s) that nobody hears
const NIL: f32 = 2e-6;

macro_rules! phys {
    ($($(#[$m:meta])* $n:ident = $v:expr,)*) => {
        /// What is not in the books: it was adjusted until the recordings of a real guitar came out.
        #[derive(Clone, Debug)]
        pub struct Phys {
            $($(#[$m])* pub $n: f32,)*
            /// each string: dB that it loses per second at the lowest, per kHz, and at 1 kHz of what grows faster
            pub loss: [[f32; 3]; 6],
            /// how much stiffer each string is than its formula at open length, x1e-6
            pub stiff: [f32; 6],
            /// height of the pole under each string: what evens out their levels
            pub level: [f32; 6],
        }
        impl Phys {
            pub fn new() -> Self {
                Phys { $($n: $v,)* loss: LOSS, stiff: STIFF, level: LEVEL }
            }
            /// By name, for the program that adjusts them: `pick_at`, `loss31`, `stiff2`, `level5`.
            pub fn set(&mut self, name: &str, v: f32) -> bool {
                $(if name == stringify!($n) { self.$n = v; return true; })*
                let d: Vec<usize> = name.bytes().filter(u8::is_ascii_digit).map(|b| (b - b'0') as usize).collect();
                match (name.trim_end_matches(|c: char| c.is_ascii_digit()), &d[..]) {
                    ("loss", &[s, i]) if s < 6 && i < 3 => self.loss[s][i] = v,
                    ("stiff", &[s]) if s < 6 => self.stiff[s] = v,
                    ("level", &[s]) if s < 6 => self.level[s] = v,
                    _ => return false,
                }
                true
            }
        }
    };
}
phys! {
    /// millimetres from the bridge where the pick falls, and the width of its point
    pick_at = 105.0,
    pick_w = 0.523,
    /// how hard it is to bend it (N/m), and its own loss (N s/m)
    pick_k = 1695.0,
    pick_c = 0.716,
    /// millimetres of the round point over which the string slides while it escapes
    slip = 0.243,
    /// force (N) with which the string escapes from the softest and from the strongest blow
    force_lo = 0.571,
    force_hi = 3.62,
    /// how the pick quiets the string when it lands (1/s)
    land = 270.0,
    /// speed of the hand (m/s)
    hand_lo = 0.0914,
    hand_hi = 2.32,
    /// how much of the blow goes towards the body, in radians
    angle = 0.41,
    /// roughness of the pick against the string, plain and wound
    scrape = 0.29,
    scrape_w = 0.274,
    /// the plane that pushes the bridge loses more, and is a little out of tune with the other
    z_loss = 1.6,
    split = 0.000653,
    /// how steeply the highs are lost
    power = 3.5,
    /// a finger is softer than a nut
    finger_a = 0.794,
    finger_b = 0.978,
    /// the palm: what it takes from the lowest and from the highest (1/s), and the kHz where it changes: flesh gives way
    /// slowly and not in a hurry
    palm = 0.5,
    palm_top = 34.0,
    palm_at = 0.81,
    /// the finger that stops a string
    stop = 90.0,
    /// speed (m/s) and height (mm) of a finger that falls on a fret, and what it drags sideways when it leaves (mm)
    hammer = 0.122,
    height = 0.299,
    /// millimetres of flesh that hit at once
    pad = 31.9,
    pull = 0.021,
    /// height of the strings over the twelfth fret (mm), and how hard a fret is
    action = 2.53,
    fret_k = 0.126,
    /// coil: distance from the string, sideways error, radius of what it sees (mm)
    far = 3.36,
    aside = 0.291,
    see = 8.09,
    /// the circuit: resonance of coil and cable, its sharpness, and the currents in the metal around
    ring = 2553.0,
    ring_q = 0.661,
    eddy = 14837.0,
    gain = 0.176,
    /// no string is even, nor is the wood that takes its energy: how much each partial differs from the rule
    uneven = 0.241,
    /// how much of the stretching inside each cycle is followed: it carries energy from some partials to others
    growl = 0.3,
    /// how much the bridge and the neck give way
    wood = 0.25,
    /// the pick also brushes the strings beside
    brush = 0.0134,
    /// fingers that slide and press: on wound strings, on plain ones
    rub_w = 0.0324,
    rub = 0.0194,
    /// the coil is never silent: the hiss of its wire and the hum of the room
    hiss = 0.000039,
    hum = 0.000016,
}
const LOSS: [[f32; 3]; 6] = [[0.105, 36.8, 60.0], [0.175, 15.9, 34.7], [5.08, 0.104, 15.3], [4.46, 4.99, 2.45], [7.57, 0.448, 0.434], [7.19, 2.92, 0.0716]];
const STIFF: [f32; 6] = [74.0, 109.0, 86.0, 116.0, 30.0, 10.0];
const LEVEL: [f32; 6] = [1.73, 1.56, 1.21, 0.807, 0.612, 0.621];

/// tension (N) and pull of the steel (N for doubling its length) of a set of 10-46, from the low one
const SET: [(f32, f32); 6] = [(77.8, 32_800.0), (86.7, 25_900.0), (81.8, 19_900.0), (73.8, 29_300.0), (68.5, 17_100.0), (72.0, 10_100.0)];
const STANDARD: [f32; 6] = [40.0, 45.0, 50.0, 55.0, 59.0, 64.0];

/// What changes from one guitar to another.
#[derive(Clone, Copy)]
pub struct Make {
    /// metres from the bridge to the nut
    pub scale: f32,
    /// pickups that are on: millimetres from the bridge and how much they give
    pub pickups: &'static [(f32, f32)],
    /// millimetres between the two coils of a humbucker; 0, a single one
    pub coils: f32,
    /// resonance of the circuit against the measured one, and its sharpness
    pub ring: (f32, f32),
    pub out: f32,
    /// millimetres that the hand moves the pick towards the neck, and how soft it is
    pub pick: f32,
    pub soft: f32,
    /// flat wound strings lose the highs
    pub dull: f32,
    /// vibrato of the left hand in long lone notes, in cents
    pub vib: f32,
    /// 1, nobody mutes the strings that are not being played; 0, the hands lie on all of them
    pub free: f32,
    /// how strong the hand is: clean parts are not played as a riff
    pub arm: f32,
    /// a line avoids the open strings and goes up the neck
    pub lead: bool,
    /// a finger on the middle of the string: only the octave is left
    pub touch: bool,
}
pub const STRAT: Make = Make { scale: 0.648, pickups: &[(48.0, 1.0)], coils: 18.0, ring: (1.0, 1.0), out: 1.0, pick: 0.0, soft: 1.0, dull: 1.0, vib: 0.0, free: 0.6, arm: 1.0, lead: false, touch: false };

#[inline]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    let mut t = [0.0f32; 8];
    let (a, b) = (&a[..n], &b[..n]);
    let (x, y) = (a.chunks_exact(8), b.chunks_exact(8));
    let rest: f32 = x.remainder().iter().zip(y.remainder()).map(|(p, q)| p * q).sum();
    for (p, q) in x.zip(y) {
        for i in 0..8 {
            t[i] += p[i] * q[i];
        }
    }
    t.iter().sum::<f32>() + rest
}
#[inline]
fn nudge(c: &mut [f32], s: &mut [f32], om: &[f32], d: f32) {
    for ((c, s), w) in c.iter_mut().zip(s).zip(om) {
        let a = w * d;
        let k = 1.0 - 0.5 * a * a;
        (*c, *s) = (*c * k - *s * a, *s * k + *c * a);
    }
}
/// One of the two planes in which a string moves.
#[derive(Default, Clone)]
struct Plane {
    /// speed over its frequency, and displacement, of each mode (metres)
    u: Vec<f32>,
    w: Vec<f32>,
    /// what one step does to them
    c: Vec<f32>,
    s: Vec<f32>,
    /// and one of the small ones
    c4: Vec<f32>,
    s4: Vec<f32>,
}
impl Plane {
    #[inline]
    fn turn(&mut self, n: usize, small: bool) {
        let (c, s) = if small { (&self.c4[..n], &self.s4[..n]) } else { (&self.c[..n], &self.s[..n]) };
        let (u, w) = (&mut self.u[..n], &mut self.w[..n]);
        for i in 0..n {
            let (a, b) = (u[i], w[i]);
            u[i] = c[i] * a - s[i] * b;
            w[i] = c[i] * b + s[i] * a;
        }
    }
    #[inline]
    fn push(&mut self, n: usize, f: f32, shape: &[f32]) {
        self.u[..n].iter_mut().zip(&shape[..n]).for_each(|(u, g)| *u += f * g);
    }
}

/// The pick while it touches.
struct Pick {
    /// where the hand is along its path, and its speed
    at: f32,
    v: f32,
    k: f32,
    c: f32,
    /// direction in both planes
    dir: (f32, f32),
    last: f32,
    escape: f32,
    /// time since it began to slide, how long that takes, and the force at that moment
    slide: Option<(f32, f32, f32)>,
    t: f32,
    /// what it leaves of the old movement in each step while it lands
    land: f32,
    rough: f32,
    noise: f32,
    /// shape of the modes under it, and what a force does to them
    see: Vec<f32>,
    give: Vec<f32>,
    /// the string already gives way during the step: without this, a light one would throw the pick away
    yields: f32,
}

struct Str {
    /// which one of the set
    id: usize,
    open: f32,
    tension: f32,
    ea: f32,
    /// metres of string that sound, and the fret
    len: f32,
    fret: f32,
    /// modes there are and those still alive
    all: usize,
    n: usize,
    y: Plane,
    z: Plane,
    om: Vec<f32>,
    /// 1/s, of each plane, without what touches it
    loss: Vec<f32>,
    /// displacement over force x time
    give: Vec<f32>,
    /// slope squared, for the tension
    slope: Vec<f32>,
    coils: Vec<(Vec<f32>, f32, f32)>,
    /// frets that it can hit: height, shape
    frets: Vec<(f32, Vec<f32>, Vec<f32>, f32)>,
    /// how deep it was in each one
    deep: [f32; 6],
    end: Vec<f32>,
    /// what the bridge does to each mode when it moves
    lift: Vec<f32>,
    /// the skin on it: how long it goes on rubbing (s), how hard (N), and its last value
    skin: (f32, f32, f32),
    /// nobody plays it: it only answers to the others
    idle: bool,
    pick: Option<Pick>,
    palm: f32,
    /// 0 free, 1 the finger stops it
    stop: f32,
    stopping: bool,
    touch: f32,
    ratio: f32,
    fresh: bool,
    blocks: u32,
    pub key: u8,
    pub held: bool,
    pub pedal: bool,
    vib: (f32, f32, f32, f32),
    glide: (f32, f32),
    pull: f32,
}

impl Str {
    fn new(id: usize, open: f32) -> Self {
        // strings for low tunings are thicker, but not enough to pull the same
        let r = midi_hz(open) / midi_hz(STANDARD[id]);
        let (t, ea) = SET[id];
        Str {
            id, open, tension: t * r, ea: ea * r.powf(-0.4), len: 0.0, fret: -1.0, all: 0, n: 0, y: Plane::default(), z: Plane::default(), om: vec![], loss: vec![], give: vec![], slope: vec![], coils: vec![], frets: vec![], deep: [0.0; 6], end: vec![], lift: vec![], skin: (0.0, 0.0, 0.0), idle: true,
            pick: None, palm: 0.0, stop: 0.0, stopping: false, touch: 0.0, ratio: 0.0, fresh: false, blocks: 0, key: 0, held: false, pedal: false, vib: (0.0, 0.0, 0.0, 0.0), glide: (0.0, 1.0), pull: 0.0,
        }
    }
    fn quiet(&self) -> bool {
        self.n == 0 && self.pick.is_none()
    }

    /// Presses another fret. What the string was doing goes on, in the new length.
    /// `fall`: the finger comes at this speed (m/s) and is heard; `drag`: it leaves pulling sideways (m).
    fn press(&mut self, fret: f32, m: &Make, p: &Phys, fall: f32, drag: f32) {
        // whoever moves the finger to pick again has let go for a moment
        let keep = if fall > 0.0 || drag > 0.0 { 1.0 } else { 0.25 };
        if fret == self.fret {
            return;
        }
        let old = (self.len, self.n, self.om.clone(), std::mem::take(&mut self.y), std::mem::take(&mut self.z));
        self.fret = fret;
        let len = m.scale * (-fret / 12.0).exp2();
        self.len = len;
        let f0 = midi_hz(self.open) * (fret / 12.0).exp2();
        // the grams that give this note with this tension
        let mu = self.tension / (2.0 * m.scale * midi_hz(self.open)).powi(2);
        let b = p.stiff[self.id] * 1e-6 * (m.scale / len).powi(2);
        let n = (1..160).take_while(|&k| f0 * k as f32 * (1.0 + b * (k * k) as f32).sqrt() < TOP).count().max(4);
        self.all = n;
        let k_ = |k: usize| (k + 1) as f32 * PI / len;
        self.om = (0..n).map(|k| { let h = (k + 1) as f32; TAU * f0 * h * ((1.0 + b * h * h) / (1.0 + b)).sqrt() }).collect();
        let l = p.loss[self.id];
        // each place of the neck takes the energy its own way
        let mut wood = Rng::new(self.id as u32 * 131 + fret as u32 * 7 + 5);
        let spot = 1.0 + 0.25 * wood.bi();
        let (fa, fb) = if fret > 0.0 { (p.finger_a, p.finger_b) } else { (0.0, 0.0) };
        self.loss = self.om.iter().map(|w| (w, (wood.gauss() * p.uneven).exp())).map(|(w, odd)| { let f = w / TAU / 1000.0; ((l[0] + fa) * spot + (l[1] + fb) * f + l[2] * m.dull * f.powf(p.power)) / 8.686 * odd }).collect();
        self.give = self.om.iter().map(|w| 2.0 / (mu * len * w)).collect();
        self.slope = (0..n).map(|k| k_(k).powi(2)).collect();
        let shape = |x: f32, wide: f32| -> Vec<f32> { (0..n).map(|k| (k_(k) * x).sin() * (-0.5 * (k_(k) * wide).powi(2)).exp()).collect() };
        self.end = shape(0.004, 0.0);
        self.lift = self.end.iter().zip(&self.give).map(|(a, b)| a * b).collect();
        self.coils = m.pickups.iter().flat_map(|&(at, g)| if m.coils > 0.0 { vec![(at - m.coils / 2.0, g * 0.5), (at + m.coils / 2.0, g * 0.5)] } else { vec![(at, g)] }).map(|(at, g)| (shape(at * 0.001, p.see * 0.0005), g * p.level[self.id], f32::NAN)).collect();
        self.frets = [1.0, 2.0, 3.0, 5.0, 8.0, 12.0]
            .iter()
            .filter(|&&j| fret + j <= 22.0)
            .map(|j| {
                let x = len * (-j / 12.0f32).exp2();
                let v = shape(x, 0.0);
                let g: Vec<f32> = v.iter().zip(&self.give).map(|(a, b)| a * b).collect();
                // as hard as this step of time can solve
                let hard = p.fret_k * SR * SR / v.iter().zip(&self.give).zip(&self.om).take(48).map(|((a, b), w)| a * a * b * w).sum::<f32>();
                ((p.action * 0.001 * (len - x) / (m.scale * 0.5) + 0.00012), v, g, hard)
            })
            .collect();

        for pl in [&mut self.y, &mut self.z] {
            *pl = Plane { u: vec![0.0; n], w: vec![0.0; n], c: vec![1.0; n], s: vec![0.0; n], c4: vec![1.0; n], s4: vec![0.0; n] };
        }
        let (len0, n0, om0, y0, z0) = old;
        let points = 2 * n + 2;
        let moving = n0 > 0 && len0 > 0.0;
        if moving || fall > 0.0 || drag > 0.0 {
            // the shape and the speed of the string, point by point, seen again with the new modes
            let sines = |x: f32, n: usize, l: f32| -> Vec<f32> {
                let c2 = 2.0 * (PI * x / l).cos();
                let (mut a, mut b) = (0.0, (PI * x / l).sin());
                (0..n).map(|_| { let o = b; (a, b) = (b, c2 * b - a); o }).collect()
            };
            let mut prof = vec![[0.0f32; 4]; points];
            if moving {
                let sp = |pl: &Plane| -> Vec<f32> { pl.u[..n0].iter().zip(&om0).map(|(u, w)| u * w).collect() };
                let (vy, vz) = (sp(&y0), sp(&z0));
                let at = |x: f32| -> [f32; 4] {
                    if x >= len0 { return [0.0; 4]; }
                    let s = sines(x, n0, len0);
                    [dot(&y0.w[..n0], &s), dot(&vy, &s), dot(&z0.w[..n0], &s), dot(&vz, &s)]
                };
                let last = at(len);
                for (j, q) in prof.iter_mut().enumerate() {
                    let x = j as f32 / points as f32;
                    *q = at(x * len);
                    // the finger holds this end still
                    (0..4).for_each(|i| q[i] = (q[i] - last[i] * x) * keep);
                }
            }
            let c = 2.0 * m.scale * midi_hz(self.open);
            for (j, q) in prof.iter_mut().enumerate() {
                let x = j as f32 / points as f32 * len;
                if fall > 0.0 {
                    // the finger has carried down only the string that the wave had time to reach
                    let h = p.height * 0.001;
                    let front = (c * h / fall).min(len);
                    let ramp = ((x - (len - front)) / front).max(0.0);
                    q[2] += h * (x / len - ramp);
                    q[3] -= if ramp > 0.0 { fall } else { 0.0 } * (0.5 - 0.5 * (((len - x) / (p.pad * 0.001)).min(1.0) * PI).cos());
                }
                if drag > 0.0 && len0 > 0.0 && len0 < len {
                    let t = if x < len0 { x / len0 } else { (len - x) / (len - len0) };
                    q[0] += drag * t;
                    q[2] -= drag * 0.5 * t;
                }
            }
            for (j, q) in prof.iter().enumerate() {
                let s = sines(j as f32 / points as f32 * len, n, len);
                for k in 0..n {
                    let g = 2.0 / points as f32 * s[k];
                    self.y.w[k] += g * q[0];
                    self.y.u[k] += g * q[1] / self.om[k];
                    self.z.w[k] += g * q[2];
                    self.z.u[k] += g * q[3] / self.om[k];
                }
            }
            self.n = n;
        } else {
            self.n = 0;
        }
        self.pick = None;
        self.fresh = true;
    }

    fn strike(&mut self, vel: f32, up: bool, m: &Make, p: &Phys, rng: &mut Rng) {
        let hard = vel.clamp(0.02, 1.0);
        let at = ((p.pick_at + m.pick + rng.gauss() * 5.0) * 0.001).min(self.len * 0.48).max(0.012);
        let wide = p.pick_w * 0.0005 * m.soft;
        let see: Vec<f32> = (0..self.all).map(|k| { let q = (k + 1) as f32 * PI / self.len; (q * at).sin() * (-0.5 * (q * wide).powi(2)).exp() }).collect();
        let give: Vec<f32> = see.iter().zip(&self.give).map(|(a, b)| a * b / (SR * SUB as f32)).collect();
        let light: f32 = see.iter().zip(&give).zip(&self.om).map(|((a, b), w)| a * b * w).sum();
        let ang = p.angle * rng.range(0.75, 1.25);
        let dir = (ang.cos() * if up { -1.0 } else { 1.0 }, -ang.sin());
        let v = lerp(p.hand_lo, p.hand_hi, hard) * rng.range(0.9, 1.1);
        let wound = self.id < 3;
        // geometric: a blow twice as strong is always the same step for the ear
        let escape = p.force_lo * (p.force_hi / p.force_lo).powf(((hard - 0.25) / 0.65).min(1.05)) * rng.range(0.93, 1.07) * (self.tension / SET[self.id].0).sqrt();
        let now = dir.0 * dot(&self.y.w[..self.n], &see) + dir.1 * dot(&self.z.w[..self.n], &see);
        let moving = self.z.w[..self.n].iter().chain(&self.y.w[..self.n]).any(|w| w.abs() > 1e-5);
        self.n = self.all;
        self.pick = Some(Pick {
            at: now, v, k: p.pick_k / m.soft, c: p.pick_c, dir, last: now, escape, slide: None, t: if moving { -0.005 } else { 0.0 }, land: (-p.land / (SR * SUB as f32)).exp(), rough: if wound { p.scrape_w } else { p.scrape }, noise: 0.0, yields: 1.0 / (1.0 + light * (p.pick_c + p.pick_k / m.soft / (SR * SUB as f32))), see, give,
        });
        self.stop = 0.0;
        self.stopping = false;
        self.fresh = true;
    }

    /// One block. `out` receives what the coils say; `r`, the ratio of the bend.
    #[allow(clippy::too_many_arguments)]
    fn render(&mut self, out: &mut [f32], bend: f32, m: &Make, p: &Phys, rng: &mut Rng, push: &[f32], bridge: &mut [f32]) {
        if self.quiet() {
            return;
        }
        let dt = BLK as f32 / SR;
        self.blocks += 1;
        let n = self.n;
        // movement stretches the string: that is why a hard note begins sharp
        let sum = |a: &Plane, s: &[f32]| -> f32 { (0..n).map(|k| s[k] * (a.u[k] * a.u[k] + a.w[k] * a.w[k])).sum() };
        // the mean goes slowly: what is quick is followed inside the loop, and if both ran together they would feed each other
        self.pull += (((sum(&self.y, &self.slope) + sum(&self.z, &self.slope)) * 0.125 * self.ea / self.tension).min(0.12) - self.pull) * if p.growl > 0.0 { 0.03 } else { 0.35 };
        // the hand that shakes only can stretch it more
        let (depth, wait, rate, ph) = &mut self.vib;
        *wait -= dt;
        if *wait < 0.0 {
            *ph += *rate * dt;
        }
        let shake = *depth * (-*wait / 0.35).clamp(0.0, 1.0) * (0.5 - 0.5 * (*ph * TAU).cos());
        self.glide.0 *= self.glide.1;
        let ratio = bend * (1.0 + self.pull).sqrt() * cents(shake + self.glide.0 * 100.0);
        if self.stopping {
            self.stop = (self.stop + dt / 0.014).min(1.0);
        }
        if self.touch > 0.0 {
            self.touch -= dt;
            self.fresh |= self.touch <= 0.0;
        }
        let moved = ratio / self.ratio - 1.0;
        if self.fresh || self.stopping && self.stop < 1.0 || self.blocks % 64 == 0 {
            self.ratio = ratio;
            self.fresh = false;
            for k in 0..n {
                let q = (k + 1) as f32 * PI / self.len;
                let f = self.om[k] / TAU / 1000.0;
                let palm = if self.palm > 0.0 { let x = (f / p.palm_at).powi(2); self.palm * (p.palm + p.palm_top * x / (1.0 + x)) } else { 0.0 };
                let touch = if self.touch > 0.0 { 500.0 * (q * self.len * 0.5).sin().powi(2) } else { 0.0 };
                let skin = palm + touch + if self.idle { 45.0 * (1.0 - m.free) * (0.3 + f) } else { 0.0 } + self.stop * p.stop * (1.0 + f * 1.5);
                for (pl, loss, det) in [(&mut self.y, self.loss[k], 1.0), (&mut self.z, self.loss[k] * p.z_loss, 1.0 - p.split)] {
                    let (w, g) = (self.om[k] * ratio * det, loss + skin);
                    let (s, c) = (w / SR).sin_cos();
                    let e = (-g / SR).exp();
                    (pl.c[k], pl.s[k]) = (c * e, s * e);
                    if self.pick.is_some() {
                        let (s, c) = (w / SR / SUB as f32).sin_cos();
                        let e = (-g / SR / SUB as f32).exp();
                        (pl.c4[k], pl.s4[k]) = (c * e, s * e);
                    }
                }
            }
        } else if moved.abs() > 2e-6 {
            // a small change of pitch only turns what each step does a little more
            let d = (ratio - self.ratio) / SR;
            self.ratio = ratio;
            for pl in [&mut self.y, &mut self.z] {
                nudge(&mut pl.c[..n], &mut pl.s[..n], &self.om[..n], d);
                if self.pick.is_some() {
                    nudge(&mut pl.c4[..n], &mut pl.s4[..n], &self.om[..n], d / SUB as f32);
                }
            }
        }
        let size: f32 = (0..n).map(|k| self.z.u[k].powi(2) + self.z.w[k].powi(2)).sum::<f32>().sqrt();
        let near = self.frets.first().map_or(1.0, |f| f.0);
        let hits = self.pick.is_some() || size * 1.6 > near;
        let (d, aside, r2) = (p.far * 0.001, p.aside * 0.001, (0.0024f32).powi(2));
        let rest = d * d + aside * aside + r2;
        // the field weakens with distance: the signal is not a copy of the movement, and less so when it is big
        let field = |y: f32, z: f32| { let q = (d + z) * (d + z) + (y + aside) * (y + aside) + r2; 1.0 / (q * q.sqrt()) };
        let unit = rest * rest * rest.sqrt() / (3.0 * d) * SR;
        // a fret and the bridge only matter to the big movements
        let few = n.min(48);
        // the stretching of each instant, besides its mean: only the big movements make it
        let main = n.min(32) / 8 * 8;
        let bite = p.growl * 0.25 * self.ea / self.tension / SR * ratio;
        let mean = p.growl * self.pull / SR * ratio;
        let alive = p.growl > 0.0 && size > 1e-5;
        let mut close = 0u32;
        for (i, o) in out.iter_mut().enumerate() {
            if let Some(k) = &mut self.pick {
                let h = 1.0 / (SR * SUB as f32);
                let mut gone = false;
                for _ in 0..SUB {
                    if k.t < 0.0 {
                        // it has landed and rests on the string, which falls silent
                        k.t += h;
                        for pl in [&mut self.y, &mut self.z] {
                            pl.u[..n].iter_mut().chain(&mut pl.w[..n]).for_each(|x| *x *= k.land);
                            pl.turn(n, true);
                        }
                        k.at = k.dir.0 * dot(&self.y.w[..n], &k.see) + k.dir.1 * dot(&self.z.w[..n], &k.see);
                        k.last = k.at;
                        continue;
                    }
                    let now = k.dir.0 * dot(&self.y.w[..n], &k.see) + k.dir.1 * dot(&self.z.w[..n], &k.see);
                    let speed = (now - k.last) / h;
                    k.last = now;
                    k.at += k.v * h;
                    k.t += h;
                    let mut f = 0.0;
                    if !gone {
                        let push = (k.k * (k.at - now) + k.c * (k.v - speed)).max(0.0) * k.yields;
                        // a string that comes back at speed pushes the pick aside: it never bears more than what makes it slip
                        let push = push.min(k.escape * 1.02);
                        // the turns of the wire pass one by one under the point
                        k.noise += (rng.bi() - k.noise) * 0.35;
                        match &mut k.slide {
                            None => {
                                f = push * (1.0 + k.rough * 0.5 * k.noise);
                                // it slips when it is bent enough; the blow of a string that was moving only brakes it
                                if k.k * (k.at - now) > k.escape || k.t > 0.04 {
                                    k.slide = Some((0.0, (p.slip * 0.001 * m.soft / k.v).max(3.0 * h), push));
                                }
                            }
                            Some((t, long, f0)) => {
                                *t += h;
                                let x = *t / *long;
                                f = if x < 1.0 { *f0 * (0.5 + 0.5 * (x * PI).cos()) * (1.0 + k.rough * k.noise) } else { 0.0 };
                                gone = x >= 1.0;
                            }
                        }
                    }
                    if f != 0.0 {
                        self.y.push(n, f * k.dir.0, &k.give);
                        self.z.push(n, f * k.dir.1, &k.give);
                    }
                    self.y.turn(n, true);
                    self.z.turn(n, true);
                }
                if gone {
                    self.pick = None;
                }
            } else {
                self.y.turn(n, false);
                self.z.turn(n, false);
            }
            if hits {
                for (j, (h, see, give, hard)) in self.frets.iter().enumerate() {
                    // what is far from a fret does not reach it in four samples
                    if i % 4 != 0 && close >> j & 1 == 0 {
                        continue;
                    }
                    let deep = -*h - dot(&self.z.w[..few], see);
                    if i % 4 == 0 {
                        close = close & !(1 << j) | ((deep > -0.0004) as u32) << j;
                    }
                    if deep > 0.0 {
                        // metal takes more than it gives back
                        let k = if deep < self.deep[j] { 0.55 } else { 1.0 };
                        self.z.push(few, deep * k * *hard / SR, give);
                    }
                    self.deep[j] = deep;
                }
            }
            if alive {
                let mut s = 0.0;
                for pl in [&self.y, &self.z] {
                    let (w, k) = (&pl.w[..main], &self.slope[..main]);
                    let mut t = [0.0f32; 8];
                    for (w, k) in w.chunks_exact(8).zip(k.chunks_exact(8)) {
                        (0..8).for_each(|j| t[j] += k[j] * w[j] * w[j]);
                    }
                    s += t.iter().sum::<f32>();
                }
                let k = (s * bite - mean).clamp(-2e-6, 2e-6);
                for pl in [&mut self.y, &mut self.z] {
                    for ((u, w), o) in pl.u[..main].iter_mut().zip(&pl.w[..main]).zip(&self.om[..main]) {
                        *u -= k * o * w;
                    }
                }
            }
            if self.skin.0 > 0.0 {
                self.skin.0 -= 1.0 / SR;
                self.skin.2 += (rng.bi() - self.skin.2) * 0.5;
                self.z.push(few, self.skin.2 * self.skin.1 / SR, &self.lift);
            }
            if m.free > 0.0 {
                if push[i] != 0.0 {
                    self.z.push(few, push[i] * self.tension / 0.004 / SR, &self.lift);
                }
                bridge[i] = dot(&self.z.w[..few], &self.end) * self.tension / 0.004;
            }
            for (see, g, last) in &mut self.coils {
                let b = field(dot(&self.y.w[..n], see), dot(&self.z.w[..n], see));
                if last.is_nan() {
                    *last = b;
                }
                *o -= (b - *last) * unit * *g;
                *last = b;
            }
        }
        // the highest partials die first: they stop being counted
        if self.blocks % 8 == 0 && self.pick.is_none() {
            for pl in [&mut self.y, &mut self.z] {
                // numbers too small for the machine are slow
                pl.u[..n].iter_mut().chain(&mut pl.w[..n]).for_each(|x| if x.abs() < 1e-18 { *x = 0.0 });
            }
            while self.n > 0 {
                let k = self.n - 1;
                let a = |p: &Plane| (p.u[k].abs() + p.w[k].abs()) * self.om[k];
                if a(&self.y) + a(&self.z) > NIL * if k < 6 { 0.2 } else { 1.0 } {
                    break;
                }
                for pl in [&mut self.y, &mut self.z] {
                    (pl.u[k], pl.w[k]) = (0.0, 0.0);
                }
                self.n = k;
            }
        }
    }
}

/// How the wood of a solid guitar gives way: frequency, sharpness, and thousandths of a millimetre for each newton.
const WOOD: [(f32, f32, f32); 5] = [(98.0, 28.0, 30.0), (187.0, 35.0, 22.0), (342.0, 40.0, 9.0), (495.0, 45.0, 5.0), (820.0, 40.0, 2.0)];

pub struct Guitar {
    pub p: Phys,
    m: Make,
    /// the second half only serves for what six strings cannot play
    s: Vec<Str>,
    circuit: [Biquad; 2],
    rng: Rng,
    clock: f32,
    last: (f32, bool),
    push: Vec<[f32; BLK]>,
    /// the bridge, the body and the neck, as each string moves them
    wood: Vec<[Biquad; 5]>,
    /// phase of the mains, and how long since the last note
    mains: f32,
    since: f32,
}
/// Where a note is played: string and fret.
pub type Place = (usize, f32);

impl Guitar {
    /// `low`: the lowest note that it will have to play, which decides the tuning.
    pub fn new(m: Make, p: Phys, low: f32, seed: u32) -> Self {
        let open = tuning(low);
        let q = p.ring_q * m.ring.1;
        Guitar { circuit: [Biquad::lp(p.ring * m.ring.0, q), Biquad::lp(p.eddy, 0.6)], s: (0..12).map(|i| Str::new(i % 6, open[i % 6])).collect(), rng: Rng::new(seed), clock: 0.0, last: (-9.0, false), push: vec![[0.0; BLK]; 12], wood: vec![WOOD.map(|w| Biquad::bp(w.0, w.1)); 12], mains: 0.0, since: 9.0, p, m }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn on(&mut self, place: Place, key: u8, vel: f32, dur: f32, palm: bool, slur: bool, alone: bool, glide: Option<(f32, f32)>) {
        let (i, fret) = place;
        let vel = vel * self.m.arm;
        let (m, p) = (self.m, &self.p);
        let s = &mut self.s[i];
        let before = s.fret;
        let same = slur && !s.quiet() && (s.held || s.pedal);
        (s.key, s.held, s.pedal) = (key, true, false);
        s.stopping = false;
        s.stop = 0.0;
        s.palm = if palm { 1.0 } else { 0.0 };
        s.fresh = true;
        let long = ((dur - 0.3) / 0.5).clamp(0.0, 1.0);
        s.vib = (if alone { m.vib * long * self.rng.range(0.7, 1.2) } else { 0.0 }, self.rng.range(0.25, 0.45), self.rng.range(4.9, 5.9), 0.0);
        s.glide = match glide {
            Some((from, secs)) => (from - (s.open + fret), (-(BLK as f32) / SR / (secs / 3.0)).exp()),
            // no finger presses with the exact force
            None => (0.0, 1.0),
        };
        let bad = if fret > 0.0 { self.rng.gauss() * 0.012 } else { 0.0 };
        if s.glide.0 == 0.0 {
            s.glide = (bad, 1.0);
        }
        if same && fret != s.fret {
            let up = fret > s.fret;
            let (fall, drag) = if up { (p.hammer * (0.5 + vel), 0.0) } else { (0.0, p.pull * 0.001 * (0.5 + vel)) };
            s.press(fret, &m, p, fall, drag);
            return;
        }
        s.press(fret, &m, p, 0.0, 0.0);
        s.touch = if m.touch { 0.10 } else { 0.0 };
        s.idle = false;
        let shift = (fret - before).abs();
        if fret > 0.0 && before > 0.0 && shift > 0.0 && shift < 13.0 {
            // the hand arrives sliding on the string
            s.skin = (0.012 + 0.01 * shift.min(5.0) * self.rng.uni(), if i % 6 < 3 { p.rub_w } else { p.rub } * self.rng.range(0.3, 1.5), 0.0);
        }
        // all of one chord is the same stroke; what is fast goes down and up
        let gap = self.clock - self.last.0;
        if gap > 0.045 {
            self.last.1 = gap < 0.19 && !self.last.1;
        }
        self.last.0 = self.clock;
        s.strike(vel, self.last.1, &m, p, &mut self.rng);
        if m.free > 0.0 {
            for j in 0..6 {
                let q = &mut self.s[j];
                if j == i || q.held || q.pedal {
                    continue;
                }
                if q.fret < 0.0 {
                    q.press(0.0, &m, &self.p, 0.0, 0.0);
                }
                // the others are there, and answer
                if q.n < 24 {
                    q.n = q.all.min(24);
                    q.fresh = true;
                }
                if q.quiet() || q.stop >= 1.0 || q.idle {
                    (q.idle, q.stopping, q.stop, q.fresh) = (true, false, 0.0, true);
                }
                if j.abs_diff(i) == 1 {
                    q.skin = (0.004, self.p.brush * (0.3 + vel) * self.rng.range(0.2, 2.0) * 10.0, 0.0);
                }
            }
        }
    }
    pub fn off(&mut self, key: u8, pedal: bool) {
        if let Some(s) = self.s.iter_mut().find(|s| s.held && s.key == key) {
            s.held = false;
            self.since = 0.0;
            s.pedal = pedal;
            s.stopping = !pedal;
        }
    }
    pub fn pedal_up(&mut self) {
        self.s.iter_mut().filter(|s| s.pedal).for_each(|s| (s.pedal, s.stopping) = (false, true));
    }
    pub fn all_off(&mut self) {
        self.s.iter_mut().for_each(|s| (s.held, s.pedal, s.stopping) = (false, false, true));
    }
    /// Another key is down.
    pub fn busy(&self, key: u8) -> bool {
        self.s.iter().any(|s| s.held && s.key != key)
    }
    pub fn quiet(&self) -> bool {
        self.since > 1.5 && self.s.iter().all(|s| s.quiet() || s.idle)
    }
    pub fn render(&mut self, out: &mut [f32], c: &Ctl) {
        out.fill(0.0);
        self.clock += out.len() as f32 / SR;
        let mut force = [[0.0f32; BLK]; 12];
        for (i, s) in self.s.iter_mut().enumerate() {
            if c.written_vib {
                s.vib.0 = 0.0;
            }
            let bend = c.bend * if c.modw > 0.0 { cents(c.modw * c.wheel * (0.5 - 0.5 * (self.clock * 5.4 * c.vib.0 * TAU).cos())) } else { 1.0 };
            let depth = s.vib.0;
            s.vib.0 *= c.vib.1;
            s.render(out, bend, &self.m, &self.p, &mut self.rng, &self.push[i], &mut force[i]);
            s.vib.0 = depth;
        }
        if self.m.free > 0.0 {
            // the bridge gives a little, and moves the others
            let n = out.len();
            let mut each = [[0.0f32; BLK]; 12];
            let mut all = [0.0f32; BLK];
            let k = self.p.wood * self.m.free * 1e-6;
            for ((f, w), e) in force.iter().zip(&mut self.wood).zip(&mut each).take(6) {
                if f.iter().all(|x| x.abs() < 1e-7) {
                    continue;
                }
                for i in 0..n {
                    e[i] = w.iter_mut().zip(&WOOD).map(|(b, m)| b.tick(f[i]) * m.2).sum::<f32>() * k;
                    all[i] += e[i];
                }
            }
            for (p, e) in self.push.iter_mut().zip(&each) {
                (0..n).for_each(|i| p[i] = all[i] - e[i]);
            }
        }
        // hiss and hum last as long as the hand is on the guitar; then somebody turns the volume down
        self.since += out.len() as f32 / SR;
        let on = (1.5 - (self.since - 1.0)).clamp(0.0, 1.0) * if self.s.iter().any(|s| s.held || s.pedal) { self.since = 0.0; 1.0 } else { 1.0 };
        if on > 0.0 {
            let (hiss, hum) = (self.p.hiss * on * 1.7, self.p.hum * on * if self.m.coils > 0.0 { 1.0 } else { 4.0 } * self.m.pickups.len() as f32);
            for o in out.iter_mut() {
                self.mains = (self.mains + 50.0 / SR).fract();
                let a = self.mains * TAU;
                *o += (self.rng.bi() * hiss + hum * (a.sin() + 0.5 * (3.0 * a).sin() + 0.35 * (5.0 * a + 1.0).sin() + 0.25 * (7.0 * a).sin() + 0.15 * (11.0 * a + 2.0).sin())) / self.p.gain;
            }
        }
        let g = self.p.gain * self.m.out;
        for o in out.iter_mut() {
            let x = self.circuit[0].tick(*o * g);
            *o = self.circuit[1].tick(x);
        }
    }
}

/// The strings go down as the music asks: first only the low one, then all of them.
pub fn tuning(low: f32) -> [f32; 6] {
    let mut o = STANDARD;
    let under = 40.0 - low;
    if under > 0.0 {
        let all = if under < 1.5 { under } else { (under - 2.0).max(0.0) };
        o.iter_mut().for_each(|k| *k -= all);
        o[0] = low;
    }
    o
}

/// A note as the hand reads it before playing.
pub struct Sheet {
    pub on: f64,
    pub off: f64,
    pub key: f32,
    /// the note from which it is tied
    pub from: Option<f32>,
}
/// Decides the string and the fret of every note of a part: chords that a hand can reach, few jumps, strings that go on
/// ringing if they have to, and ties on a single string. It keeps the best few ways to have arrived until here.
pub fn finger(notes: &[Sheet], open: &[f32; 6], lead: bool) -> Vec<Place> {
    #[derive(Clone)]
    struct Way {
        cost: f32,
        busy: [f64; 6],
        fret: [f32; 6],
        hand: f32,
        path: Option<std::rc::Rc<Step>>,
    }
    struct Step {
        put: Vec<Place>,
        before: Option<std::rc::Rc<Step>>,
    }
    let mut ways = vec![Way { cost: 0.0, busy: [-1.0; 6], fret: [-1.0; 6], hand: if lead { 5.0 } else { 2.0 }, path: None }];
    let mut i = 0;
    while i < notes.len() {
        let mut j = i + 1;
        while j < notes.len() && notes[j].on - notes[i].on < 0.034 {
            j += 1;
        }
        let g = &notes[i..j];
        // all the ways to put these notes on different strings
        let mut puts: Vec<Vec<Place>> = vec![vec![]];
        for n in g {
            let mut next = vec![];
            for p in &puts {
                for s in 0..6 {
                    let f = n.key - open[s];
                    if f >= 0.0 && f <= 24.0 && p.iter().all(|q| q.0 != s) {
                        let mut p = p.clone();
                        p.push((s, f));
                        next.push(p);
                    }
                }
            }
            puts = next;
            puts.truncate(800);
        }
        if puts.is_empty() {
            // no hand can do it: each one on its best string, and the second ones on a borrowed guitar
            let mut p: Vec<Place> = vec![];
            for n in g {
                let s = (0..6).rev().find(|&s| n.key >= open[s] && p.iter().all(|q| q.0 != s)).or((0..6).rev().find(|&s| n.key >= open[s])).unwrap_or(0);
                let slot = if p.iter().any(|q| q.0 == s) { s + 6 } else { s };
                p.push((slot, (n.key - open[s]).max(0.0)));
            }
            puts = vec![p];
        }
        let mut next: Vec<Way> = vec![];
        for w in &ways {
            for p in &puts {
                let down: Vec<f32> = p.iter().map(|q| q.1).filter(|&f| f > 0.0).collect();
                let (lo, hi) = down.iter().fold((99.0f32, 0.0f32), |a, &f| (a.0.min(f), a.1.max(f)));
                let mut c = w.cost;
                let mut hand = w.hand;
                if !down.is_empty() {
                    c += (hi - lo - if lo > 7.0 { 4.0 } else { 3.0 }).max(0.0).powi(2) * 2.0 + hi * 0.03 + (hi - 15.0).max(0.0) * 0.3;
                    // the hand covers four frets without moving
                    hand = if lo < w.hand { lo } else if hi > w.hand + 3.0 { hi - 3.0 } else { w.hand };
                    c += (hand - w.hand).abs() * 0.4;
                }
                let (a, b) = p.iter().fold((9, 0), |a, q| (a.0.min(q.0 % 6), a.1.max(q.0 % 6)));
                c += (b - a + 1 - p.len().min(b - a + 1)) as f32 * 0.8;
                let (mut busy, mut fret) = (w.busy, w.fret);
                for (q, n) in p.iter().zip(g) {
                    let s = q.0 % 6;
                    if q.1 == 0.0 && lead && g.len() == 1 {
                        c += 2.5;
                    }
                    match n.from {
                        Some(k) => c += if w.fret[s] == k - open[s] { 0.0 } else { 8.0 },
                        // cutting a string that had to go on
                        None if w.busy[s] > n.on + 0.04 && w.fret[s] != q.1 => c += 3.0,
                        None => {}
                    }
                    (busy[s], fret[s]) = (n.off, q.1);
                }
                next.push(Way { cost: c, busy, fret, hand, path: Some(std::rc::Rc::new(Step { put: p.clone(), before: w.path.clone() })) });
            }
        }
        next.sort_by(|a, b| a.cost.total_cmp(&b.cost));
        next.truncate(24);
        let best = next[0].cost;
        next.iter_mut().for_each(|w| w.cost -= best);
        ways = next;
        i = j;
    }
    let mut o = vec![];
    let mut s = ways.swap_remove(0).path;
    while let Some(x) = s {
        o.extend(x.put.iter().rev().copied());
        s = x.before.clone();
    }
    o.reverse();
    o
}

/// A single note, for whoever needs one alone.
pub struct Alone(pub Guitar);
impl Alone {
    pub fn new(m: Make, n: &Note, palm: bool) -> Self {
        let mut g = Guitar::new(m, Phys::new(), n.key.min(40.0), n.seed);
        let open = tuning(n.key.min(40.0));
        let place = finger(&[Sheet { on: 0.0, off: n.dur as f64, key: n.key, from: None }], &open, m.lead)[0];
        g.on(place, n.key as u8, n.vel, n.dur, palm, false, true, n.glide);
        Alone(g)
    }
}
impl Engine for Alone {
    fn render(&mut self, out: &mut [f32], c: &Ctl) {
        self.0.render(out, c);
    }
    fn release(&mut self) {
        self.0.all_off();
    }
}
