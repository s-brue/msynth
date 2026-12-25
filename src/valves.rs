//! Valve amplifiers from their circuit diagrams: each triode with its load line, its cathode and the capacitor that feeds it,
//! the network of the tone knobs, and two power tubes that take turns, with a supply that gives way and a loudspeaker that is
//! not a resistor. It runs eight times faster than the sound, so that what distortion makes above 24 kHz can be thrown away
//! instead of coming back as noise.

use std::f32::consts::PI;

pub const OS: usize = 8;
const RATE: f32 = crate::dsp::SR * OS as f32;

/// Current of a 12AX7 (A), from the voltages of grid and plate against the cathode (Koren).
fn triode(vg: f32, vp: f32) -> f32 {
    let vp = vp.max(0.0);
    let x = 600.0 * (1.0 / 100.0 + vg / (300.0 + vp * vp).sqrt());
    let e = vp / 600.0 * if x > 30.0 { x } else { x.exp().ln_1p() };
    2.0 * e.powf(1.4) / 1060.0
}
/// Current of a power pentode, with its screen at `vs`.
fn pentode(vg: f32, vp: f32, vs: f32) -> f32 {
    let x = 60.0 * (1.0 / 11.0 + vg / vs);
    let e = vs / 60.0 * if x > 30.0 { x } else { x.exp().ln_1p() };
    2.0 * e.powf(1.35) / 650.0 * (vp.max(0.0) / 24.0).atan()
}
/// Finds where `f`, that goes down, crosses zero.
fn cross(mut a: f32, mut b: f32, f: impl Fn(f32) -> f32) -> f32 {
    for _ in 0..40 {
        let m = 0.5 * (a + b);
        if f(m) > 0.0 { a = m } else { b = m }
    }
    0.5 * (a + b)
}

/// A curve kept as a table.
struct Table {
    lo: f32,
    k: f32,
    v: Vec<f32>,
}
impl Table {
    fn new(lo: f32, hi: f32, f: impl Fn(f32) -> f32) -> Self {
        const N: usize = 2048;
        Table { lo, k: N as f32 / (hi - lo), v: (0..=N + 1).map(|i| f(lo + (hi - lo) * i as f32 / N as f32)).collect() }
    }
    #[inline]
    fn at(&self, x: f32) -> f32 {
        let u = ((x - self.lo) * self.k).clamp(0.0, (self.v.len() - 2) as f32);
        let i = u as usize;
        self.v[i] + (self.v[i + 1] - self.v[i]) * (u - i as f32)
    }
}
/// One pole that lets the lows through.
#[derive(Clone, Copy)]
struct Pole(f32, f32);
impl Pole {
    fn new(hz: f32) -> Self {
        Pole(1.0 - (-2.0 * PI * hz / RATE).exp(), 0.0)
    }
    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        self.1 += (x - self.1) * self.0;
        self.1
    }
}

/// A triode as it is drawn: what feeds it, and what is around it. Ohms, farads and volts.
#[derive(Clone, Copy, Debug)]
pub struct Tri {
    /// capacitor from the stage before, and the two resistors after it: in series, and to ground
    pub cap: f32,
    pub over: f32,
    pub under: f32,
    /// capacitor over the one in series, that lets the highs jump (0, none)
    pub jump: f32,
    pub plate: f32,
    pub cathode: f32,
    /// capacitor of the cathode (0, none: it corrects itself)
    pub bypass: f32,
    pub supply: f32,
}
struct Stage {
    p: Tri,
    /// plate voltage, and current, by the voltage of the grid
    out: Table,
    amp: Table,
    vk: f32,
    rest: f32,
    vc: f32,
    k: f32,
    rs: f32,
    jump: Pole,
    miller: Pole,
    dc: f32,
}
impl Stage {
    /// `load`: ohms of what comes after.
    fn new(p: Tri, load: f32) -> Self {
        // at rest nothing goes into the load, because of its capacitor
        let ip = |vg: f32, vk: f32, th: f32, r: f32| {
            let v = cross(0.0, th, |v| (th - v) / r - triode(vg - vk, v - vk));
            ((th - v) / r, v)
        };
        let vk = cross(0.0, 60.0, |vk| ip(0.0, vk, p.supply, p.plate).0 - vk / p.cathode);
        let rest = ip(0.0, vk, p.supply, p.plate).1;
        // and when it moves, the load is there
        let r = p.plate * load / (p.plate + load);
        let th = (p.supply * load + rest * p.plate) / (p.plate + load);
        let solve = |x: f32| {
            if p.bypass > 0.0 {
                ip(x, 0.0, th - vk, r)
            } else {
                // without a capacitor the cathode follows the grid
                let k = cross(0.0, 90.0, |k| ip(x, k, th, r).0 - k / p.cathode);
                ip(x, k, th, r)
            }
        };
        let shift = if p.bypass > 0.0 { vk } else { 0.0 };
        let (lo, hi) = if p.bypass > 0.0 { (-9.0, 4.0) } else { (-30.0, 60.0) };
        let k = p.under / (p.over + p.under);
        let rs = (p.over * k).max(1000.0);
        Stage {
            out: Table::new(lo, hi, |x| solve(x).1 + shift - rest), amp: Table::new(lo, hi, |x| solve(x).0), vk, rest: vk, vc: 0.0, k, rs,
            jump: Pole::new(1.0 / (2.0 * PI * rs * p.jump.max(1e-13))), miller: Pole::new((1.0 / (2.0 * PI * rs * 110e-12)).min(60_000.0)), dc: 1.0 / RATE, p,
        }
    }
    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let s = x - self.vc;
        let low = self.jump.tick(s);
        let open = self.miller.tick(s * self.k + if self.p.jump > 0.0 { (s - low) * (1.0 - self.k) } else { 0.0 });
        let on = self.p.bypass > 0.0;
        // a grid that goes over its cathode takes current, and that current charges the capacitor: after a blow the stage
        // stays half shut for a while
        let limit = if on { self.vk } else { self.rest + 0.93 * open.max(0.0) };
        let over = open - limit + 0.15;
        let ig = 0.5 * (over + (over * over + 0.02).sqrt()) / (self.rs + 2700.0);
        let g = open - ig * self.rs;
        self.vc += (s / (self.p.over + self.p.under) + ig) / self.p.cap * self.dc;
        let u = if on { g - self.vk } else { g };
        if on {
            self.vk += (self.amp.at(u) - self.vk / self.p.cathode) / self.p.bypass * self.dc;
        }
        self.out.at(u)
    }
}

/// The three knobs that share one network (Yeh and Smith wrote its equation): treble, bass and middle resistors, the slope
/// one, and the three capacitors.
#[derive(Clone, Copy, Debug)]
pub struct Stack {
    pub r: [f32; 4],
    pub c: [f32; 3],
}
struct Tone {
    b: [f64; 4],
    a: [f64; 4],
    z: [f64; 3],
}
impl Tone {
    /// Knobs from 0 to 1.
    fn new(s: &Stack, treble: f32, mid: f32, bass: f32) -> Self {
        let [r1, r2, r3, r4] = s.r.map(f64::from);
        let [c1, c2, c3] = s.c.map(f64::from);
        let (t, m, l) = (treble as f64, mid as f64, (3.4 * (bass as f64 - 1.0)).exp());
        let b1 = t * c1 * r1 + m * c3 * r3 + l * (c1 * r2 + c2 * r2) + (c1 * r3 + c2 * r3);
        let b2 = t * (c1 * c2 * r1 * r4 + c1 * c3 * r1 * r4) - m * m * (c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3) + m * (c1 * c3 * r1 * r3 + c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
            + l * (c1 * c2 * r1 * r2 + c1 * c2 * r2 * r4 + c1 * c3 * r2 * r4) + l * m * (c1 * c3 * r2 * r3 + c2 * c3 * r2 * r3) + (c1 * c2 * r1 * r3 + c1 * c2 * r3 * r4 + c1 * c3 * r3 * r4);
        let q = c1 * c2 * c3;
        let b3 = l * m * q * (r1 * r2 * r3 + r2 * r3 * r4) - m * m * q * (r1 * r3 * r3 + r3 * r3 * r4) + m * q * (r1 * r3 * r3 + r3 * r3 * r4) + t * q * r1 * r3 * r4 - t * m * q * r1 * r3 * r4 + t * l * q * r1 * r2 * r4;
        let a1 = (c1 * r1 + c1 * r3 + c2 * r3 + c2 * r4 + c3 * r4) + m * c3 * r3 + l * (c1 * r2 + c2 * r2);
        let a2 = m * (c1 * c3 * r1 * r3 - c2 * c3 * r3 * r4 + c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3) + l * m * (c1 * c3 * r2 * r3 + c2 * c3 * r2 * r3) - m * m * (c1 * c3 * r3 * r3 + c2 * c3 * r3 * r3)
            + l * (c1 * c2 * r2 * r4 + c1 * c2 * r1 * r2 + c1 * c3 * r2 * r4 + c2 * c3 * r2 * r4) + (c1 * c2 * r1 * r4 + c1 * c3 * r1 * r4 + c1 * c2 * r3 * r4 + c1 * c2 * r1 * r3 + c1 * c3 * r3 * r4 + c2 * c3 * r3 * r4);
        let a3 = l * m * q * (r1 * r2 * r3 + r2 * r3 * r4) - m * m * q * (r1 * r3 * r3 + r3 * r3 * r4) + m * q * (r3 * r3 * r4 + r1 * r3 * r3 - r1 * r3 * r4) + l * q * r1 * r2 * r4 + q * r1 * r3 * r4;
        // bilinear: s = k (1 - z) / (1 + z)
        let k = 2.0 * RATE as f64;
        let turn = |p: [f64; 4]| {
            let [p0, p1, p2, p3] = [p[0], p[1] * k, p[2] * k * k, p[3] * k * k * k];
            [p0 + p1 + p2 + p3, 3.0 * p0 + p1 - p2 - 3.0 * p3, 3.0 * p0 - p1 - p2 + 3.0 * p3, p0 - p1 + p2 - p3]
        };
        let (b, a) = (turn([0.0, b1, b2, b3]), turn([1.0, a1, a2, a3]));
        Tone { b: b.map(|x| x / a[0]), a: a.map(|x| x / a[0]), z: [0.0; 3] }
    }
    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let x = x as f64;
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[1] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[2] * y + self.z[2];
        self.z[2] = self.b[3] * x - self.a[3] * y;
        y as f32
    }
}

/// The two tubes that push the loudspeaker.
#[derive(Clone, Copy, Debug)]
pub struct Power {
    pub supply: f32,
    pub bias: f32,
    /// ohms that each tube sees
    pub load: f32,
    /// volts that the supply loses with the tubes wide open, and seconds that it takes
    pub sag: f32,
    pub slow: f32,
    /// volts in the grids for each one before the splitter
    pub split: f32,
    /// dB that the loudspeaker takes where it resonates and in the highs, for not being a resistor
    pub bump: f32,
    pub rise: f32,
}
struct Push {
    p: Power,
    out: Table,
    draw: Table,
    vc: [f32; 2],
    down: f32,
    idle: f32,
    k: f32,
}
impl Push {
    fn new(p: Power) -> Self {
        let solve = |g: f32| cross(0.0, p.supply, |v| (p.supply - v) / p.load - pentode(g, v, p.supply * 0.97));
        let draw = Table::new(-110.0, 20.0, |g| (p.supply - solve(g)) / p.load);
        let idle = 2.0 * draw.at(p.bias);
        Push { out: Table::new(-110.0, 20.0, |g| p.supply - solve(g)), draw, vc: [0.0; 2], down: 0.0, idle, k: 1.0 / (p.slow * RATE), p }
    }
    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let mut v = [0.0; 2];
        let mut i = 0.0;
        for (j, s) in [x, -x].into_iter().enumerate() {
            // the splitter is another triode, and it also has an end
            let s = s * self.p.split;
            let s = s / (1.0 + (s / 95.0).powi(2)).sqrt();
            let open = s - self.vc[j];
            let over = open + self.p.bias;
            let ig = 0.5 * (over + (over * over + 1.0).sqrt()) / 90_000.0;
            self.vc[j] += (open / 220_000.0 + ig) / 47e-9 / RATE;
            // less voltage in the screen is as more bias
            let g = self.p.bias + open - ig * 82_000.0 - self.down * 0.11;
            v[j] = self.out.at(g);
            i += self.draw.at(g);
        }
        let full = (self.p.supply / self.p.load).max(1e-3);
        self.down += ((i - self.idle).max(0.0) / full * self.p.sag - self.down) * self.k;
        (v[0] - v[1]) * (1.0 - self.down / self.p.supply)
    }
}

/// A whole head.
#[derive(Clone, Debug)]
pub struct Diagram {
    /// volts that a full scale signal has at the jack
    pub volts: f32,
    pub tubes: Vec<Tri>,
    /// after which tube are the gain knob and the tone knobs
    pub gain_after: usize,
    pub tone_after: usize,
    pub stack: Stack,
    /// a cathode follower before the tone knobs
    pub follower: bool,
    pub power: Power,
    /// how much the gain knob has been moved from where it was found: 1, nothing
    pub turn: f32,
    /// where the knobs were left, from 0 to 1
    pub gain: f32,
    pub treble: f32,
    pub mid: f32,
    pub bass: f32,
    pub master: f32,
}
const MARSHALL: Stack = Stack { r: [220e3, 1e6, 25e3, 33e3], c: [470e-12, 22e-9, 22e-9] };
const FENDER: Stack = Stack { r: [250e3, 250e3, 10e3, 100e3], c: [250e-12, 100e-9, 47e-9] };
const T: Tri = Tri { cap: 22e-9, over: 1000.0, under: 1e6, jump: 0.0, plate: 100e3, cathode: 1500.0, bypass: 22e-6, supply: 300.0 };

/// An audio pot: half way it lets a tenth through.
fn log_pot(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    (81f32.powf(x) - 1.0) / 80.0
}

/// Goes up to the fast rate, lets somebody work there, and comes back without what does not fit under 21 kHz.
pub struct Fast {
    up: Vec<[f32; TAPS]>,
    down: Vec<f32>,
    x: Vec<f32>,
    y: Vec<f32>,
}
const TAPS: usize = 32;
#[inline]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut s = [0.0f32; 8];
    for (a, b) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
        (0..8).for_each(|j| s[j] += a[j] * b[j]);
    }
    s.iter().sum()
}
impl Default for Fast {
    fn default() -> Self {
        let n = TAPS * OS;
        let mut h: Vec<f32> = (0..n)
            .map(|i| {
                let t = i as f32 - (n as f32 - 1.0) / 2.0;
                let w = 0.42 - 0.5 * (2.0 * PI * (i as f32 + 0.5) / n as f32).cos() + 0.08 * (4.0 * PI * (i as f32 + 0.5) / n as f32).cos();
                (2.0 * PI * 21_500.0 / RATE * t).sin() / t * w
            })
            .collect();
        let s: f32 = h.iter().sum();
        h.iter_mut().for_each(|x| *x /= s);
        let up = (0..OS).map(|p| std::array::from_fn(|k| h[(TAPS - 1 - k) * OS + p] * OS as f32)).collect();
        Fast { up, down: h, x: vec![0.0; TAPS - 1], y: vec![0.0; n - 1] }
    }
}
impl Fast {
    pub fn run(&mut self, b: &mut [f32], mut f: impl FnMut(f32) -> f32) {
        let n = b.len();
        self.x.extend_from_slice(b);
        for i in 0..n {
            for h in &self.up {
                self.y.push(f(dot(&self.x[i..i + TAPS], h)));
            }
        }
        self.x.drain(..n);
        for (i, o) in b.iter_mut().enumerate() {
            *o = dot(&self.y[i * OS..i * OS + self.down.len()], &self.down);
        }
        self.y.drain(..n * OS);
    }
}

pub struct Valves {
    d: Diagram,
    v: Vec<Stage>,
    tone: Tone,
    push: Push,
    gain: f32,
    bright: Pole,
    master: f32,
    /// what the loudspeaker does to the tubes
    cone: [crate::dsp::Biquad; 2],
    dc: Pole,
    fast: Fast,
}
impl Valves {
    pub fn new(d: &Diagram) -> Self {
        let v: Vec<Stage> = d.tubes.iter().enumerate().map(|(i, t)| Stage::new(*t, d.tubes.get(i + 1).map_or(470e3, |n| n.over + n.under))).collect();
        let cone = [crate::dsp::Biquad::peak(105.0, 0.9, d.power.bump), crate::dsp::Biquad::shelf(2300.0, d.power.rise, true)];
        let mut a = Valves {
            v, tone: Tone::new(&d.stack, d.treble, d.mid, d.bass), push: Push::new(d.power), gain: log_pot(d.gain), bright: Pole::new(1400.0), master: log_pot(d.master), cone, dc: Pole::new(12.0),
            fast: Fast::default(), d: d.clone(),
        };
        // the heaters
        let mut z = vec![0.0; 480];
        for _ in 0..60 {
            z.fill(0.0);
            a.run(&mut z);
        }
        a
    }
    #[inline]
    fn step(&mut self, x: f32) -> f32 {
        let mut s = x * self.d.volts;
        for i in 0..self.v.len() {
            s = self.v[i].tick(s);
            if i == self.d.gain_after {
                // the small capacitor of the gain knob: with it low, the highs still pass
                let low = self.bright.tick(s);
                s = (low * self.gain + (s - low) * (self.gain + (1.0 - self.gain) * 0.25)) * self.d.turn;
            }
            if i == self.d.tone_after {
                if self.d.follower {
                    // it copies its grid, but gives in when it goes up
                    s = if s > 0.0 { s / (1.0 + s / 160.0) } else { s };
                }
                s = self.tone.tick(s);
            }
        }
        let s = s - self.dc.tick(s);
        self.push.tick(s * self.master)
    }
    pub fn run(&mut self, b: &mut [f32]) {
        let mut fast = std::mem::take(&mut self.fast);
        fast.run(b, |x| self.step(x));
        self.fast = fast;
        for o in b {
            let y = self.cone[0].tick(*o / self.push.p.supply);
            *o = self.cone[1].tick(y);
        }
    }
}

/// The amplifiers, by name.
pub fn diagram(name: &str) -> Option<Diagram> {
    let fixed = Power { supply: 440.0, bias: -48.0, load: 1050.0, sag: 40.0, slow: 0.05, split: 26.0, bump: 3.0, rise: 3.0 };
    Some(match name {
        // Fender Twin Reverb (AB763)
        "twin" => Diagram {
            volts: 1.0, turn: 1.0, tubes: vec![Tri { cap: 1e-6, over: 34e3, supply: 270.0, ..T }, Tri { cap: 47e-9, over: 1e3, cathode: 820.0, supply: 270.0, ..T }, Tri { cap: 22e-9, over: 220e3, under: 220e3, cathode: 820.0, bypass: 0.0, supply: 400.0, ..T }],
            gain_after: 0, tone_after: 0, stack: FENDER, follower: false, power: Power { supply: 460.0, bias: -52.0, sag: 22.0, split: 24.0, ..fixed }, gain: 0.45, treble: 0.6, mid: 0.5, bass: 0.4, master: 0.5,
        },
        // Vox AC30 with top boost: no negative feedback and a supply that sags
        "vox" => Diagram {
            volts: 1.0, turn: 1.0, tubes: vec![Tri { cap: 1e-6, over: 34e3, supply: 280.0, ..T }, Tri { cap: 47e-9, over: 1e3, supply: 280.0, ..T }],
            gain_after: 0, tone_after: 1, stack: Stack { r: [1e6, 1e6, 10e3, 100e3], c: [50e-12, 22e-9, 22e-9] }, follower: true, power: Power { supply: 320.0, bias: -11.0, load: 1900.0, sag: 45.0, slow: 0.03, split: 22.0, bump: 5.0, rise: 5.0 }, gain: 0.6, treble: 0.5, mid: 0.6, bass: 0.4, master: 0.5,
        },
        // Marshall JCM800 2203
        "jcm" => Diagram {
            volts: 1.0, turn: 1.0, tubes: vec![Tri { cap: 1e-6, over: 68e3, cathode: 2700.0, bypass: 0.68e-6, ..T }, Tri { cap: 22e-9, over: 470e3, under: 1e6, jump: 470e-12, cathode: 10e3, bypass: 0.0, ..T }, Tri { cap: 22e-9, over: 470e3, under: 470e3, jump: 470e-12, cathode: 820.0, bypass: 0.0, ..T }],
            gain_after: 0, tone_after: 2, stack: MARSHALL, follower: true, power: Power { bias: -40.0, ..fixed }, gain: 0.6, treble: 0.6, mid: 0.6, bass: 0.5, master: 0.35,
        },
        // four stages in a row, one of them almost shut: the family of the Soldano and the Rectifier
        "lead" => Diagram {
            volts: 1.0, turn: 1.0,
            tubes: vec![Tri { cap: 1e-6, over: 68e3, cathode: 1800.0, bypass: 1e-6, plate: 220e3, ..T }, Tri { cap: 22e-9, over: 470e3, jump: 1e-9, cathode: 1800.0, bypass: 1e-6, ..T }, Tri { cap: 22e-9, over: 470e3, under: 470e3, cathode: 39e3, bypass: 0.0, ..T }, Tri { cap: 22e-9, over: 220e3, under: 330e3, cathode: 1500.0, bypass: 0.0, ..T }],
            gain_after: 0, tone_after: 3, stack: Stack { r: [250e3, 1e6, 25e3, 47e3], c: [470e-12, 22e-9, 22e-9] }, follower: true, power: Power { sag: 60.0, bump: 4.0, rise: 4.0, ..fixed }, gain: 0.65, treble: 0.6, mid: 0.4, bass: 0.5, master: 0.3,
        },
        // as the one before, with smaller capacitors: the lows arrive clean at the distortion
        "modern" => Diagram {
            volts: 1.0, turn: 1.0,
            tubes: vec![Tri { cap: 1e-6, over: 68e3, cathode: 1800.0, bypass: 0.68e-6, plate: 220e3, ..T }, Tri { cap: 2.2e-9, over: 470e3, jump: 1e-9, cathode: 1800.0, bypass: 0.68e-6, ..T }, Tri { cap: 10e-9, over: 330e3, under: 470e3, cathode: 22e3, bypass: 0.0, ..T }, Tri { cap: 22e-9, over: 220e3, under: 470e3, cathode: 1500.0, bypass: 1e-6, ..T }],
            gain_after: 0, tone_after: 3, stack: Stack { r: [250e3, 1e6, 25e3, 39e3], c: [560e-12, 22e-9, 22e-9] }, follower: true, power: Power { sag: 20.0, slow: 0.02, bump: 4.0, rise: 4.0, ..fixed }, gain: 0.7, treble: 0.6, mid: 0.45, bass: 0.5, master: 0.3,
        },
        _ => return None,
    })
}
/// Where the knobs, and the parts that change from one unit to another, were in the machines that were recorded: they are what made
/// each circuit sound closest to its recording (`examples/head.rs` moves them one by one).
const FOUND: [(&str, &[(&str, f32)]); 5] = [
    ("twin", &[("volts", 0.187), ("gain", 0.386), ("treble", 0.161), ("mid", 0.31), ("bass", 0.877), ("master", 0.0964), ("bias", 46.7), ("sag", 3.83), ("split", 5.95), ("bump", 0.838), ("rise", 7.04), ("cap1", 85.6), ("cap2", 127.0), ("bypass0", 194.0), ("bypass1", 16.0)]),
    ("vox", &[("volts", 3.14), ("gain", 0.459), ("treble", 0.402), ("mid", 0.487), ("bass", 0.0608), ("master", 0.958), ("bias", 25.5), ("sag", 120.0), ("split", 12.2), ("bump", 7.27), ("rise", 1.54), ("cap1", 3.92), ("bypass0", 14.0), ("bypass1", 3.5)]),
    ("jcm", &[("volts", 0.437), ("gain", 0.88), ("treble", 0.2), ("mid", 0.87), ("bass", 0.162), ("master", 0.798), ("bias", 14.3), ("sag", 17.2), ("split", 14.4), ("bump", 0.511), ("rise", 2.09), ("cap1", 37.0), ("cap2", 13.0), ("bypass0", 1.01), ("cathode1", 72.0), ("over1", 894.0)]),
    ("lead", &[("volts", 3.68), ("gain", 0.135), ("treble", 0.0324), ("mid", 0.431), ("bass", 0.0242), ("master", 0.983), ("bias", 6.04), ("sag", 48.8), ("split", 46.0), ("bump", 3.32), ("rise", 2.62), ("cap1", 98.8), ("cap2", 18.4), ("bypass0", 3.76), ("bypass1", 2.95), ("cathode2", 272.0), ("over2", 992.0), ("jump1", 87.5)]),
    ("modern", &[("volts", 3.78), ("gain", 0.798), ("treble", 0.793), ("mid", 0.307), ("bass", 0.476), ("master", 0.424), ("bias", 23.6), ("sag", 33.7), ("split", 5.19), ("bump", 3.41), ("rise", 5.07), ("cap1", 11.4), ("cap2", 1.48), ("bypass0", 0.282), ("bypass1", 0.317), ("cathode2", 26.4), ("over2", 70.0), ("jump1", 1.21e+03)]),
];
/// The amplifier as it was found.
pub fn found(name: &str) -> Option<Diagram> {
    let mut d = diagram(name)?;
    FOUND.iter().filter(|x| x.0 == name).flat_map(|x| x.1).for_each(|(k, v)| assert!(d.set(k, *v)));
    Some(d)
}
/// A knob from 0 to 10 that has at 5 the place where it was.
pub fn knob(was: f32, k: f32) -> f32 {
    let k = k.clamp(0.0, 10.0) / 5.0;
    if k < 1.0 { was * k } else { was + (1.0 - was) * (k - 1.0) }
}
impl Diagram {
    /// Moves one thing by its name, for the program that compares them with the real ones.
    pub fn set(&mut self, name: &str, v: f32) -> bool {
        match name {
            "volts" => self.volts = v,
            "gain" => self.gain = v,
            "treble" => self.treble = v,
            "mid" => self.mid = v,
            "bass" => self.bass = v,
            "master" => self.master = v,
            "bias" => self.power.bias = -v,
            "sag" => self.power.sag = v,
            "slow" => self.power.slow = v,
            "split" => self.power.split = v,
            "bump" => self.power.bump = v,
            "rise" => self.power.rise = v,
            "load" => self.power.load = v,
            _ => {
                let Some((what, i)) = name.split_at_checked(name.len() - 1).and_then(|(a, b)| Some((a, b.parse::<usize>().ok()?))) else { return false };
                let Some(t) = self.tubes.get_mut(i) else { return false };
                match what {
                    "cap" => t.cap = v * 1e-9,
                    "over" => t.over = v * 1e3,
                    "under" => t.under = v * 1e3,
                    "jump" => t.jump = v * 1e-12,
                    "cathode" => t.cathode = v * 1e3,
                    "bypass" => t.bypass = v * 1e-6,
                    "plate" => t.plate = v * 1e3,
                    _ => return false,
                }
            }
        }
        true
    }
}
