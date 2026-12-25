//! The small pieces every model is made of: noise, filters, delay lines and banks of resonances.

use std::f32::consts::{PI, TAU};

pub const SR: f32 = 48000.0;
/// Samples that are computed between two looks at the controllers (0.67 ms).
pub const BLK: usize = 32;

pub fn db(x: f32) -> f32 {
    10f32.powf(x / 20.0)
}
pub fn midi_hz(k: f32) -> f32 {
    440.0 * 2f32.powf((k - 69.0) / 12.0)
}
pub fn cents(c: f32) -> f32 {
    2f32.powf(c / 1200.0)
}
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// Gain per sample of something that falls 60 dB in `t` seconds.
pub fn decay(t: f32) -> f32 {
    10f32.powf(-3.0 / (t.max(1e-4) * SR))
}
/// Coefficient of a one-pole follower with time constant `t` seconds, at rate `sr`.
pub fn follow(t: f32, sr: f32) -> f32 {
    1.0 - (-1.0 / (t.max(1e-6) * sr)).exp()
}
/// Piecewise linear curve through points sorted by x.
pub fn curve(p: &[(f32, f32)], x: f32) -> f32 {
    if x <= p[0].0 {
        return p[0].1;
    }
    for w in p.windows(2) {
        if x <= w[1].0 {
            return lerp(w[0].1, w[1].1, (x - w[0].0) / (w[1].0 - w[0].0));
        }
    }
    p[p.len() - 1].1
}

#[derive(Clone)]
pub struct Rng(u32);
impl Rng {
    pub fn new(seed: u32) -> Self {
        let mut r = Rng(seed.wrapping_mul(2654435769) ^ 0x9E37_79B9 | 1);
        for _ in 0..4 {
            r.next();
        }
        r
    }
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// 0..1
    pub fn uni(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }
    /// -1..1
    pub fn bi(&mut self) -> f32 {
        self.uni() * 2.0 - 1.0
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        lerp(a, b, self.uni())
    }
    pub fn gauss(&mut self) -> f32 {
        (self.bi() + self.bi() + self.bi()) as f32
    }
    pub fn sign(&mut self) -> f32 {
        if self.next() & 64 == 0 {
            1.0
        } else {
            -1.0
        }
    }
}

/// Second order filter (transposed direct form II, cookbook coefficients).
#[derive(Clone, Copy, Default)]
pub struct Biquad {
    pub b: [f32; 3],
    pub a: [f32; 2],
    z: [f32; 2],
}
impl Biquad {
    fn norm(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Self {
        Biquad { b: [b0 / a0, b1 / a0, b2 / a0], a: [a1 / a0, a2 / a0], z: [0.0; 2] }
    }
    fn w(f: f32, q: f32, sr: f32) -> (f32, f32) {
        let w = TAU * (f / sr).clamp(1e-5, 0.49);
        (w.cos(), w.sin() / (2.0 * q))
    }
    pub fn lp_at(f: f32, q: f32, sr: f32) -> Self {
        let (c, al) = Self::w(f, q, sr);
        Self::norm((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn lp(f: f32, q: f32) -> Self {
        Self::lp_at(f, q, SR)
    }
    pub fn hp(f: f32, q: f32) -> Self {
        let (c, al) = Self::w(f, q, SR);
        Self::norm((1.0 + c) / 2.0, -1.0 - c, (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn bp(f: f32, q: f32) -> Self {
        let (c, al) = Self::w(f, q, SR);
        Self::norm(al, 0.0, -al, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn gain_db(&self, f: f32) -> f32 {
        let (s1, c1) = (TAU * f / SR).sin_cos();
        let (s2, c2) = (2.0 * TAU * f / SR).sin_cos();
        let mag = |a: f32, b: f32, c: f32| (a + b * c1 + c * c2).powi(2) + (b * s1 + c * s2).powi(2);
        10.0 * (mag(self.b[0], self.b[1], self.b[2]) / mag(1.0, self.a[0], self.a[1])).max(1e-12).log10()
    }
    pub fn ap(f: f32, q: f32) -> Self {
        let (c, al) = Self::w(f, q, SR);
        Self::norm(1.0 - al, -2.0 * c, 1.0 + al, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn peak(f: f32, q: f32, gain: f32) -> Self {
        let (c, al) = Self::w(f, q, SR);
        let a = 10f32.powf(gain / 40.0);
        Self::norm(1.0 + al * a, -2.0 * c, 1.0 - al * a, 1.0 + al / a, -2.0 * c, 1.0 - al / a)
    }
    pub fn shelf(f: f32, gain: f32, high: bool) -> Self {
        let (c, al) = Self::w(f, 0.707, SR);
        let a = 10f32.powf(gain / 40.0);
        let s = 2.0 * a.sqrt() * al;
        let k = if high { -1.0 } else { 1.0 };
        Self::norm(
            a * ((a + 1.0) - k * (a - 1.0) * c + s),
            k * 2.0 * a * ((a - 1.0) - k * (a + 1.0) * c),
            a * ((a + 1.0) - k * (a - 1.0) * c - s),
            (a + 1.0) + k * (a - 1.0) * c + s,
            k * -2.0 * ((a - 1.0) + k * (a + 1.0) * c),
            (a + 1.0) + k * (a - 1.0) * c - s,
        )
    }
    /// Takes the coefficients of another filter and keeps the state, so it can move while it sounds.
    pub fn set(&mut self, o: Biquad) {
        self.b = o.b;
        self.a = o.a;
    }
    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
    pub fn flush(&mut self) {
        for z in &mut self.z {
            if z.abs() < 1e-15 {
                *z = 0.0;
            }
        }
    }
}

/// One-pole low pass with unit gain at DC.
#[derive(Clone, Copy, Default)]
pub struct Pole {
    pub a: f32,
    y: f32,
}
impl Pole {
    pub fn new(a: f32) -> Self {
        Pole { a, y: 0.0 }
    }
    pub fn hz(f: f32) -> Self {
        Self::new((-TAU * f / SR).exp())
    }
    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        self.y = x + self.a * (self.y - x) + 1e-20;
        self.y
    }
    /// Delay in samples that it adds at frequency f.
    pub fn delay(&self, f: f32) -> f32 {
        let w = TAU * f / SR;
        (self.a * w.sin()).atan2(1.0 - self.a * w.cos()) / w
    }
    pub fn gain(&self, f: f32) -> f32 {
        let w = TAU * f / SR;
        (1.0 - self.a) / (1.0 + self.a * self.a - 2.0 * self.a * w.cos()).sqrt()
    }
}

#[derive(Clone, Copy, Default)]
pub struct DcBlock {
    x: f32,
    y: f32,
}
impl DcBlock {
    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        self.y = x - self.x + 0.9985 * self.y + 1e-20;
        self.x = x;
        self.y
    }
}

/// Delay line read at fractional positions with cubic interpolation.
pub struct Line {
    buf: Vec<f32>,
    mask: usize,
    w: usize,
}
impl Line {
    pub fn new(max: f32) -> Self {
        let n = (max as usize + 8).next_power_of_two();
        Line { buf: vec![0.0; n], mask: n - 1, w: 0 }
    }
    #[inline]
    pub fn write(&mut self, x: f32) {
        self.buf[self.w] = x;
        self.w = (self.w + 1) & self.mask;
    }
    #[inline]
    pub fn at(&self, i: usize) -> f32 {
        self.buf[self.w.wrapping_sub(i) & self.mask]
    }
    /// Straight interpolation: enough for a tail that is already dark, and three times faster.
    #[inline]
    pub fn lin(&self, d: f32) -> f32 {
        let i = d as usize;
        let t = d - i as f32;
        self.at(i) * (1.0 - t) + self.at(i + 1) * t
    }
    /// The sample written `d` samples ago (d = 1 is the last one).
    #[inline]
    pub fn read(&self, d: f32) -> f32 {
        let d = d.clamp(1.0, (self.mask - 3) as f32);
        let i = d as usize;
        let t = d - i as f32;
        if i < 2 {
            return self.at(i) * (1.0 - t) + self.at(i + 1) * t;
        }
        let (a, b, c, e) = (self.at(i - 1), self.at(i), self.at(i + 1), self.at(i + 2));
        let (t1, t2, t3) = (t + 1.0, t - 1.0, t - 2.0);
        -a * t * t2 * t3 / 6.0 + b * t1 * t2 * t3 / 2.0 - c * t1 * t * t3 / 2.0 + e * t1 * t * t2 / 6.0
    }
}

const L: usize = 8;
#[derive(Clone)]
struct Modes8 {
    x: [f32; L],
    y: [f32; L],
    c: [f32; L],
    s: [f32; L],
    inp: [f32; L],
    out: [f32; L],
    f: [f32; L],
    r: [f32; L],
}

/// A bank of damped resonances. Each one is a rotating vector: exact in pitch at any frequency,
/// and eight at a time so the compiler can use the vector registers.
#[derive(Clone, Default)]
pub struct Bank {
    g: Vec<Modes8>,
    n: usize,
    ratio: f32,
}
impl Bank {
    pub fn new() -> Self {
        Bank { g: vec![], n: 0, ratio: 1.0 }
    }
    pub fn is_empty(&self) -> bool {
        self.g.is_empty()
    }
    /// `inp`: how much the input excites it. `out`: how much it is heard. x, y: initial state.
    pub fn add(&mut self, f: f32, t60: f32, inp: f32, out: f32, x: f32, y: f32) {
        if f >= SR * 0.45 || f <= 0.0 {
            return;
        }
        if self.n % L == 0 {
            let z = [0.0; L];
            self.g.push(Modes8 { x: z, y: z, c: z, s: z, inp: z, out: z, f: z, r: z });
        }
        let (m, i) = (self.g.last_mut().unwrap(), self.n % L);
        self.n += 1;
        let r = decay(t60);
        let w = TAU * f / SR;
        (m.x[i], m.y[i], m.inp[i], m.out[i], m.f[i], m.r[i]) = (x, y, inp, out, f, r);
        (m.c[i], m.s[i]) = (r * w.cos(), r * w.sin());
    }
    /// A driven resonance with a given Q whose peak has gain `g`.
    pub fn add_q(&mut self, f: f32, q: f32, g: f32) {
        let t60 = 6.91 * q / (PI * f);
        let r = decay(t60);
        self.add(f, t60, 2.0 * (1.0 - r), g, 0.0, 0.0);
    }
    /// Moves all the pitches together (a bend, or a skin that tightens).
    pub fn retune(&mut self, ratio: f32) {
        if (ratio - self.ratio).abs() < 1e-5 {
            return;
        }
        self.ratio = ratio;
        for m in &mut self.g {
            for i in 0..L {
                let w = TAU * (m.f[i] * ratio).min(SR * 0.45) / SR;
                m.c[i] = m.r[i] * w.cos();
                m.s[i] = m.r[i] * w.sin();
            }
        }
    }
    /// Adds a damper that by itself would stop the sound in `t60` seconds.
    pub fn damp(&mut self, t60: f32) {
        let k = decay(t60);
        for m in &mut self.g {
            for i in 0..L {
                m.r[i] *= k;
                m.c[i] *= k;
                m.s[i] *= k;
            }
        }
    }
    /// Lets it ring and adds the result to `out`. The groups that are already silent are dropped.
    pub fn ring(&mut self, out: &mut [f32]) {
        for m in &mut self.g {
            for o in out.iter_mut() {
                let mut sum = [0.0f32; L];
                for i in 0..L {
                    let x = m.c[i] * m.x[i] - m.s[i] * m.y[i];
                    let y = m.s[i] * m.x[i] + m.c[i] * m.y[i];
                    m.x[i] = x;
                    m.y[i] = y;
                    sum[i] = y * m.out[i];
                }
                *o += sum.iter().sum::<f32>();
            }
            m.flush();
        }
        self.g.retain(|m| (0..L).any(|i| (m.x[i].abs() + m.y[i].abs()) * m.out[i].abs() > 1e-7));
        if self.g.is_empty() {
            self.n = 0;
        }
    }
    pub fn hush(&mut self) {
        for m in &mut self.g {
            m.x = [0.0; L];
            m.y = [0.0; L];
        }
    }
    /// Resonates with an input and adds the result to `out`.
    pub fn drive(&mut self, inp: &[f32], out: &mut [f32]) {
        for m in &mut self.g {
            for (o, &v) in out.iter_mut().zip(inp) {
                let mut sum = [0.0f32; L];
                for i in 0..L {
                    let x = m.c[i] * m.x[i] - m.s[i] * m.y[i] + v * m.inp[i];
                    let y = m.s[i] * m.x[i] + m.c[i] * m.y[i];
                    m.x[i] = x;
                    m.y[i] = y;
                    sum[i] = y * m.out[i];
                }
                *o += sum.iter().sum::<f32>();
            }
            m.flush();
        }
    }
}
impl Modes8 {
    /// Numbers below the smallest normal float are very slow to compute with.
    fn flush(&mut self) {
        for i in 0..L {
            if self.x[i].abs() + self.y[i].abs() < 1e-12 {
                self.x[i] = 0.0;
                self.y[i] = 0.0;
            }
        }
    }
}

/// Frequency of a periodic signal near `guess`, and how periodic it is (1 = perfectly).
pub fn pitch(x: &[f32], guess: f32) -> (f32, f32) {
    let nsdf = |lag: usize| {
        let n = x.len() - lag;
        let (mut ac, mut e) = (0.0f64, 1e-12f64);
        for i in 0..n {
            ac += (x[i] * x[i + lag]) as f64;
            e += (x[i] * x[i] + x[i + lag] * x[i + lag]) as f64;
        }
        (2.0 * ac / e) as f32
    };
    let peak = |lo: usize, hi: usize| {
        let v: Vec<f32> = (lo - 1..=hi + 1).map(nsdf).collect();
        let (mut b, mut bi) = (-2.0, 1);
        for i in 1..v.len() - 1 {
            if v[i] > b {
                (b, bi) = (v[i], i);
            }
        }
        let (l, r) = (v[bi - 1], v[bi + 1]);
        let den = l - 2.0 * b + r;
        let off = if den.abs() > 1e-9 { (0.5 * (l - r) / den).clamp(-0.5, 0.5) } else { 0.0 };
        ((lo - 1 + bi) as f32 + off, b)
    };
    let t0 = SR / guess;
    let (mut t, clar) = peak(((t0 * 0.75) as usize).max(2), (t0 * 1.32) as usize + 1);
    // the same peak several periods later is measured with more precision
    let mut k = 1.0;
    while t * k * 2.0 < x.len() as f32 * 0.5 && k < 16.0 {
        k *= 2.0;
        let c = t * k;
        let (p, q) = peak((c - 2.0 - t * 0.1).max(2.0) as usize, (c + 2.0 + t * 0.1) as usize);
        if q < 0.4 {
            break;
        }
        t = p / k;
    }
    (SR / t, clar)
}
