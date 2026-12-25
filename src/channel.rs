//! One of the sixteen parts: its notes, its controllers, its instrument body and its pedals.

use crate::drums;
use crate::dsp::*;
use crate::engine::*;
use crate::guitar::{Guitar, Phys, Place};
use crate::fx::{self, Body, Effect};
use crate::midi::Msg;
use crate::patch::{self, Player};
use crate::perform::{Do, Ev, Part};
use crate::trim::TRIM;

const MAX_NOTES: usize = 64;
/// what a stolen voice falls in each block: 5 ms to a half, never a cut
const FADE: f32 = 0.86;
const DT: f64 = BLK as f64 / SR as f64;

struct Sounding {
    key: u8,
    players: Vec<(Player, i32)>,
    held: bool,
    /// the key is up but the pedal keeps it
    pedal: bool,
    sost: bool,
    group: u8,
    drum: bool,
    age: u32,
    quiet: u32,
    choke: Option<f32>,
}

pub struct Channel {
    pub ch: u8,
    ev: Vec<Ev>,
    next: usize,
    notes: Vec<Sounding>,
    c: Ctl,
    prog: u8,
    bank: u8,
    drums: bool,
    bend: f32,
    bend_range: f32,
    tune: f32,
    vol: f32,
    expr: f32,
    pan: Option<f32>,
    /// sends to the room, the chorus and the echo, 0..1
    pub send: f32,
    pub echo: f32,
    chorus_amt: f32,
    chorus: fx::Chorus,
    soft: bool,
    sost: bool,
    porta: (bool, f32),
    porta_from: Option<u8>,
    last_key: Option<u8>,
    bright: f32,
    tone: [Biquad; 2],
    rpn: (u8, u8, bool),
    nrpn: (u8, u8),
    body: Option<Body>,
    voice: Option<fx::Eq>,
    fx: Vec<Box<dyn Effect>>,
    user_fx: Option<Vec<String>>,
    stage: f32,
    pub room: f32,
    gain: (f32, f32),
    first: bool,
    seed: u32,
    /// the electric guitar is one, not one for each note; the one before is let ring when the program changes
    guitars: Vec<(u8, Guitar)>,
    low: Vec<(u8, f32)>,
    /// voices that the studio leaves to this part
    pub limit: usize,
    /// strings of the piano without dampers while the pedal is down
    symp: Option<Bank>,
    leslie_fast: Option<bool>,
    symp_g: f32,
    rest: u32,
}

impl Channel {
    pub fn new(p: Part, user_fx: Option<Vec<String>>, stage: bool) -> Self {
        let mut c = Channel {
            ch: p.ch, ev: p.ev, next: 0, notes: vec![], c: Ctl { written_vib: p.has_mod, ..Ctl::default() }, prog: 0, bank: 0, drums: p.ch == 9, bend: 0.0, bend_range: 2.0, tune: 0.0, vol: 100.0 / 127.0, expr: 1.0,
            pan: None, send: 40.0 / 127.0, echo: 0.0, chorus_amt: 0.0, chorus: fx::Chorus::new(0.6, 2.8, 10.0, 1.0, 0.1), soft: false, sost: false, porta: (false, 0.0), porta_from: None, last_key: None, bright: 0.0,
            tone: Default::default(), rpn: (127, 127, false), nrpn: (127, 127), body: None, voice: None, fx: vec![], user_fx, stage: if stage { 1.0 } else { 0.0 }, room: 1.0, gain: (0.0, 0.0), first: true, seed: p.ch as u32 * 10_007 + 1,
            guitars: vec![], low: p.low, limit: MAX_NOTES, symp: None, leslie_fast: None, symp_g: 0.0, rest: 0,
        };
        c.program(0);
        c
    }

    fn program(&mut self, p: u8) {
        let p = if self.drums { p } else { patch::variation(p, self.bank) };
        self.prog = p;
        self.guitars.iter_mut().for_each(|g| g.1.all_off());
        if let (false, Some(m)) = (self.drums, patch::guitar(p)) {
            let raw = if p < 128 { p } else { patch::BANKS[p as usize - 128].0 };
            let low = self.low.iter().find(|l| l.0 == raw).map_or(40.0, |l| l.1);
            self.guitars.push((p, Guitar::new(m, Phys::new(), low, self.ch as u32 * 977 + p as u32)));
        }
        let name = |list: &[&str]| -> Vec<Box<dyn Effect>> { list.iter().map(|s| fx::parse(s).expect("built-in effects are valid")).collect() };
        if self.drums {
            self.body = None;
            self.voice = None;
            self.room = 0.75;
            self.fx = name(match p {
                // a break: hit hard, sampled at 12 bits, and the room pumping under it
                26 => &["punch:attack=5,sustain=1", "crush:bits=12,rate=27000", "dirt:drive=11,low=85,tone=13000,mix=0.7", "smash:mix=0.5,release=75", "eq:lowcut=34,bass=1,freq=330,mid=-3,treble=6", "clip:gain=3,top=-5,out=-6"],
                // drums of 1984 through a desk of today: the snare fills a room that shuts at once
                31 => &["gate:ms=270,low=170,tone=6500,mix=1.1", "dirt:drive=9,low=80,tone=14000,mix=0.6", "smash:mix=0.3,release=70", "eq:lowcut=30,bass=1,freq=380,mid=-3,treble=4", "clip:gain=3,top=-4,out=-5"],
                30 => &["dirt:drive=8,low=75,tone=15000,mix=0.6", "smash:mix=0.25,release=60", "eq:lowcut=28,freq=300,mid=-2,treble=3", "clip:gain=2,top=-4,out=-5"],
                24 | 25 => &["dirt:drive=5,low=80,tone=15000,mix=0.5", "comp:threshold=-20,ratio=2.5,attack=12,release=90,gain=3", "eq:lowcut=26,freq=330,mid=-2,treble=2", "clip:gain=2,top=-4,out=-4"],
                _ => &["eq:lowcut=34,freq=420,mid=-3,treble=3", "comp:threshold=-24,ratio=3,attack=9,release=110,gain=5", "tape:top=-10"],
            });
        } else {
            let q = patch::patch(p);
            self.body = q.body.as_ref().map(Body::new);
            self.voice = crate::voice::voice(p).map(fx::colour);
            self.room = q.room;
            self.fx = name(q.fx);
            self.symp = (p < 2 || p == 3).then(|| {
                let mut b = Bank::new();
                for k in 28..90 {
                    for h in 1..3 {
                        b.add(midi_hz(k as f32) * h as f32, 3.5, 0.000012, 1.0, 0.0, 0.0);
                    }
                }
                b
            });
        }
        if let Some(u) = &self.user_fx {
            // the ones of the user replace the pedals of the instrument, not its body
            self.fx = u.iter().filter_map(|s| fx::parse(s).ok()).collect();
        }
    }

    fn msg(&mut self, m: Msg) {
        match m {
            Msg::Prog(p) => {
                if self.drums && p != self.prog || !self.drums && patch::variation(p, self.bank) != self.prog || self.first {
                    self.program(p);
                }
            }
            Msg::Drums(d) if d != self.drums => {
                self.drums = d;
                self.program(self.prog);
            }
            Msg::Bend(b) => self.bend = b,
            Msg::Press(v) => self.c.press = v as f32 / 127.0,
            Msg::Reset => {
                self.bend_range = 2.0;
                self.tune = 0.0;
                self.reset();
            }
            Msg::Cc(n, v) => self.cc(n, v),
            _ => {}
        }
    }
    fn reset(&mut self) {
        self.bend = 0.0;
        self.c.modw = 0.0;
        self.c.press = 0.0;
        self.expr = 1.0;
        self.soft = false;
        self.porta.0 = false;
        self.pedal(false);
        self.sostenuto(false);
    }
    fn pedal(&mut self, down: bool) {
        self.c.pedal = down;
        if !down {
            self.guitars.iter_mut().for_each(|g| g.1.pedal_up());
            for n in &mut self.notes {
                if n.pedal && !n.sost {
                    n.pedal = false;
                    n.players.iter_mut().for_each(|p| p.0.e.release());
                }
            }
        }
    }
    fn sostenuto(&mut self, down: bool) {
        self.sost = down;
        for n in &mut self.notes {
            if down {
                n.sost = n.held;
            } else if n.sost {
                n.sost = false;
                if n.pedal && !self.c.pedal {
                    n.pedal = false;
                    n.players.iter_mut().for_each(|p| p.0.e.release());
                }
            }
        }
    }
    fn cc(&mut self, n: u8, v: u8) {
        let x = v as f32 / 127.0;
        match n {
            0 if self.ch != 9 && matches!(v, 120 | 126 | 127) && !self.drums => {
                self.drums = true;
                self.program(self.prog);
            }
            0 if self.ch != 9 && self.drums && v < 120 => {
                self.drums = false;
                self.program(self.prog);
            }
            0 => self.bank = v,
            1 => self.c.modw = x,
            // breath: for a wind it is the same as expression
            2 => self.expr = x.max(0.02),
            5 => self.porta.1 = x,
            6 => match (self.rpn.0, self.rpn.1) {
                _ if self.rpn.2 => match (self.nrpn, v) {
                    // the ones of GS and XG that a player understands
                    ((1, 8), _) => self.cc(76, v),
                    ((1, 9), _) => self.cc(77, v),
                    ((1, 10), _) => self.cc(78, v),
                    ((1, 32), _) => self.cc(74, v),
                    _ => {}
                },
                (0, 0) => self.bend_range = v.min(24) as f32 + self.bend_range.fract(),
                (0, 1) => self.tune = self.tune.trunc() + (v as f32 - 64.0) / 64.0,
                (0, 5) => self.c.wheel = v as f32 * 100.0,
                (0, 2) => self.tune = (v as f32 - 64.0) + self.tune.fract(),
                _ => {}
            },
            38 if !self.rpn.2 && (self.rpn.0, self.rpn.1) == (0, 5) => self.c.wheel = (self.c.wheel / 100.0).trunc() * 100.0 + v as f32 / 1.28,
            38 if !self.rpn.2 && (self.rpn.0, self.rpn.1) == (0, 0) => self.bend_range = self.bend_range.trunc() + v.min(99) as f32 / 100.0,
            7 => self.vol = x,
            8 | 10 => self.pan = Some(((v as f32 - 64.0) / 63.0).clamp(-1.0, 1.0)),
            11 => self.expr = x,
            64 => self.pedal(v > 63),
            65 => self.porta.0 = v > 63,
            66 => self.sostenuto(v > 63),
            67 => self.soft = v > 63,
            // the vibrato of the player: speed, depth and how long it takes to come
            76 => self.c.vib.0 = (x * 2.0 - 1.0).exp2(),
            77 => self.c.vib.1 = (v as f32 / 64.0).powi(2),
            78 => self.c.vib.2 = (x * 4.0 - 2.0).exp2(),
            74 => self.bright = (v as f32 - 64.0) / 64.0 * 12.0,
            84 => self.porta_from = Some(v),
            91 => self.send = x,
            93 => self.chorus_amt = x,
            94 => self.echo = x,
            96 | 97 if !self.rpn.2 && (self.rpn.0, self.rpn.1) == (0, 0) => self.bend_range = (self.bend_range + if n == 96 { 1.0 } else { -1.0 }).clamp(0.0, 24.0),
            98 => (self.nrpn.1, self.rpn.2) = (v, true),
            99 => (self.nrpn.0, self.rpn.2) = (v, true),
            100 => (self.rpn.1, self.rpn.2) = (v, false),
            101 => (self.rpn.0, self.rpn.2) = (v, false),
            120 => {
                self.notes.iter_mut().for_each(|n| n.choke = n.choke.or(Some(1.0)));
                self.guitars.iter_mut().for_each(|g| g.1.all_off());
            }
            121 => self.reset(),
            123..=127 => {
                let keys: Vec<u8> = self.notes.iter().filter(|n| n.held).map(|n| n.key).collect();
                keys.into_iter().for_each(|k| self.off(k));
                self.guitars.iter_mut().for_each(|g| g.1.all_off());
            }
            _ => {}
        }
        // the wheel over a Leslie is the lever of its speed
        if n == 1 && matches!(self.prog, 16..=18) && !self.drums && self.user_fx.is_none() {
            let fast = v > 63;
            if self.leslie_fast != Some(fast) {
                self.leslie_fast = Some(fast);
                self.fx = vec![Box::new(fx::Leslie::new(if self.prog == 18 { 0.7 } else { 0.15 }, fast))];
            }
        }
    }

    fn on(&mut self, key: u8, vel: f32, dur: f32, from: Option<u8>, place: Option<Place>) {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        // the left pedal of a guitar is the palm on the bridge
        let palm = self.soft && !self.drums && matches!(self.prog, 25..=30 | 135 | 136);
        let vel = if self.soft && !palm { vel * 0.72 } else { vel };
        let dur = if palm { 0.0 } else { dur };
        if self.drums {
            let Some((mut ps, group)) = drums::hit(self.prog, key, vel, self.seed) else { return };
            if group > 0 {
                self.notes.iter_mut().filter(|n| n.group == group).for_each(|n| n.choke = Some(1.0));
            }
            ps.iter_mut().for_each(|p| p.gain *= 0.42);
            self.push(Sounding { key, players: ps.into_iter().map(|p| (p, 0)).collect(), held: true, pedal: false, sost: false, group, drum: true, age: 0, quiet: 0, choke: None });
            return;
        }
        let porta = self.porta_from.take().or(if self.porta.0 { self.last_key } else { None });
        let secs = 0.02 + self.porta.1 * self.porta.1 * 1.5;
        let glide = porta.filter(|&p| p != key).map(|p| (p as f32 + self.tune, secs));
        self.last_key = Some(key);
        if let (Some((_, g)), Some(place)) = (self.guitars.last_mut().filter(|g| g.0 == self.prog && !self.drums), place) {
            let alone = !g.busy(key);
            g.on(place, key, vel, dur, patch::palm(self.prog, key as f32, dur), from.is_some(), alone, glide.map(|(k, s)| (k - self.tune, s)));
            return;
        }
        let n = Note { prog: self.prog, key: key as f32 + self.tune, vel, dur, seed: self.seed, glide };
        if let Some(f) = from {
            if let Some(s) = self.notes.iter_mut().rev().find(|s| s.key == f && !s.drum && s.choke.is_none()) {
                let count = s.players.len();
                let mut ok = true;
                for (i, (p, _)) in s.players.iter_mut().enumerate() {
                    // the players of a section keep their small differences
                    let d = if count > 1 { ((i * 37 % 11) as f32 - 5.0) * 0.012 } else { 0.0 };
                    ok &= p.e.slur(&Note { key: n.key + d, seed: n.seed + i as u32, ..n });
                }
                if ok {
                    (s.key, s.held, s.pedal, s.age) = (key, true, false, 0);
                    return;
                }
            }
        }
        // the same key again: the old sound gives way to the new one
        for s in self.notes.iter_mut().filter(|s| s.key == key && s.choke.is_none()) {
            if s.held || s.pedal || matches!(self.prog, 0..=15 | 24..=39 | 135 | 136 | 138 | 45..=47 | 104..=108) {
                s.players.iter_mut().for_each(|p| p.0.e.release());
                (s.held, s.pedal) = (false, false);
                if matches!(self.prog, 24..=39 | 135 | 136 | 138 | 104..=107) {
                    s.choke = Some(1.0);
                }
            }
        }
        let players = patch::players(&n).into_iter().map(|p| { let l = (p.late / DT as f32) as i32; (p, l) }).collect();
        self.push(Sounding { key, players, held: true, pedal: false, sost: false, group: 0, drum: false, age: 0, quiet: 0, choke: None });
    }
    /// Voices that sound and nobody has stolen yet.
    pub fn voices(&self) -> usize {
        self.notes.iter().filter(|n| n.choke.is_none()).count()
    }
    /// How much it hurts to lose a voice of this part: the drums and whoever plays a line, more than a thick pad.
    pub fn weight(&self) -> f32 {
        if self.drums { 4.0 } else if self.voices() <= 2 { 3.0 } else if matches!(self.prog, 88..=103) { 0.5 } else { 1.0 }
    }
    /// Leaves room for one more. The one that goes fades in a few milliseconds.
    fn steal(&mut self) {
        while self.voices() >= self.limit.clamp(1, MAX_NOTES) {
            let bass = self.notes.iter().filter(|n| n.held && n.choke.is_none()).map(|n| n.key).min();
            // first what is ending, then what only the pedal holds, then the oldest; the bass of the chord, last of all
            let rank = |n: &Sounding| if n.quiet > 0 { 0 } else if n.drum && n.age > 300 { 1 } else if !n.held && !n.pedal && !n.sost { 1 } else if !n.held { 2 } else if Some(n.key) != bass { 3 } else { 4 };
            let Some(n) = self.notes.iter_mut().filter(|n| n.choke.is_none()).min_by_key(|n| (rank(n), u32::MAX - n.age)) else { return };
            n.choke = Some(1.0);
        }
    }
    fn push(&mut self, s: Sounding) {
        self.steal();
        self.notes.push(s);
    }
    fn off(&mut self, key: u8) {
        let hold = self.c.pedal;
        self.guitars.iter_mut().for_each(|g| g.1.off(key, hold));
        if let Some(n) = self.notes.iter_mut().find(|n| n.key == key && n.held) {
            n.held = false;
            if self.c.pedal || n.sost {
                n.pedal = true;
            } else {
                n.players.iter_mut().for_each(|p| p.0.e.release());
            }
        }
    }

    pub fn finished(&self) -> bool {
        self.next >= self.ev.len() && self.notes.is_empty() && self.guitars.iter().all(|g| g.1.quiet())
    }

    /// Nothing is left in its delays: the last chunks were silent.
    pub fn idle(&self) -> bool {
        self.rest > 3000
    }

    /// Renders one block that begins at time `t`. Overwrites l and r.
    pub fn render(&mut self, t: f64, l: &mut [f32], r: &mut [f32]) {
        while self.next < self.ev.len() && self.ev[self.next].t < t + DT {
            let e = self.ev[self.next];
            self.next += 1;
            match e.what {
                Do::On { key, vel, dur, from, place } => {
                    self.on(key, vel, dur, from, place);
                    self.first = false;
                }
                Do::Off(k) => self.off(k),
                Do::Msg(m) => self.msg(m),
            }
        }
        self.rest = if self.notes.is_empty() && self.guitars.iter().all(|g| g.1.quiet()) { self.rest + 1 } else { 0 };
        l.fill(0.0);
        r.fill(0.0);
        // a hand moves the string or the lips in about 6 ms, not in the steps of the file
        let goal = (self.bend * self.bend_range / 12.0).exp2();
        self.c.bend += (goal - self.c.bend) * 0.11;
        let trim = if self.drums { 1.6 } else { db(TRIM[self.prog as usize]) };
        let mut buf = [0.0f32; BLK];
        let buf = &mut buf[..l.len()];
        let ctl = self.c;
        for n in &mut self.notes {
            let mut peak = 0.0f32;
            n.age += 1;
            // piano, harp and mallets: low notes to the left, as the player sees them
            let spread = if n.drum { 0.0 } else { match self.prog { 0..=3 | 6 => 0.45, 8..=15 | 46 => 0.5, _ => 0.0 } };
            let kp = spread * ((n.key as f32 - 62.0) / 36.0).clamp(-1.0, 1.0);
            let (c0, c1) = match &mut n.choke {
                Some(c) => {
                    let a = *c;
                    *c *= FADE;
                    (a, *c)
                }
                None => (1.0, 1.0),
            };
            for (p, wait) in &mut n.players {
                if *wait > 0 {
                    *wait -= 1;
                    peak = 1.0;
                    continue;
                }
                p.e.render(buf, &ctl);
                let a = ((p.pan + kp).clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
                let (gl, gr) = (a.cos() * p.gain * 1.414, a.sin() * p.gain * 1.414);
                let len = buf.len() as f32;
                for (i, &x) in buf.iter().enumerate() {
                    let x = x * lerp(c0, c1, i as f32 / len);
                    peak = peak.max(x.abs());
                    l[i] += x * gl;
                    r[i] += x * gr;
                }
                peak = if peak.is_finite() { peak } else { 0.0 };
            }
            n.quiet = if peak * trim < 1.5e-5 { n.quiet + 1 } else { 0 };
        }
        let now = self.guitars.len();
        for (_, g) in &mut self.guitars {
            // the tuning of the channel moves all the strings at once
            g.render(buf, &Ctl { bend: ctl.bend * cents(self.tune * 100.0), ..ctl });
            for (i, &x) in buf.iter().enumerate() {
                l[i] += x;
                r[i] += x;
            }
        }
        if now > 1 {
            let mut i = 0;
            self.guitars.retain(|g| { i += 1; i == now || !g.1.quiet() });
        }
        // 0.12 s of silence after having had time to speak
        self.notes.retain(|n| !(n.quiet > 180 && n.age > 600) && n.choke.map_or(true, |c| c > 1e-3));

        if let Some(b) = &mut self.symp {
            // the dampers fall on them in a few hundredths, they do not cut
            let from = self.symp_g;
            self.symp_g += (if self.c.pedal { 1.0 } else { 0.0 } - self.symp_g) * 0.03;
            if self.symp_g > 1e-3 {
                let (mut o, mut inp) = ([0.0; BLK], [0.0; BLK]);
                for i in 0..l.len() {
                    inp[i] = (l[i] + r[i]) * self.symp_g;
                }
                b.drive(&inp[..l.len()], &mut o[..l.len()]);
                for i in 0..l.len() {
                    let x = o[i] * lerp(from, self.symp_g, i as f32 / BLK as f32);
                    l[i] += x;
                    r[i] += x * 0.4;
                }
            } else if from > 1e-3 {
                b.hush();
            }
        }
        if let Some(b) = &mut self.body {
            b.run(l, r);
        }
        if let Some(v) = &mut self.voice {
            v.run(l, r);
        }
        for e in &mut self.fx {
            e.run(l, r);
        }
        if self.bright.abs() > 0.5 {
            for t in &mut self.tone {
                t.set(Biquad::shelf(1800.0, self.bright, true));
            }
            l.iter_mut().for_each(|x| *x = self.tone[0].tick(*x));
            r.iter_mut().for_each(|x| *x = self.tone[1].tick(*x));
        }
        if self.chorus_amt > 0.02 {
            let (mut a, mut b) = ([0.0; BLK], [0.0; BLK]);
            let n = l.len();
            a[..n].copy_from_slice(l);
            b[..n].copy_from_slice(r);
            self.chorus.run(&mut a[..n], &mut b[..n]);
            for i in 0..n {
                l[i] += (a[i] - l[i] * 0.5) * self.chorus_amt * 0.7;
                r[i] += (b[i] - r[i] * 0.5) * self.chorus_amt * 0.7;
            }
        }
        let stage = if self.drums { 0.0 } else { patch_stage(self.prog) * self.stage };
        let pan = self.pan.unwrap_or(stage);
        // the level goes after the amplifier: before it, it would be more or less distortion
        let g = self.vol * self.vol * self.expr * self.expr * trim;
        // the side that goes away still arrives a little
        let goal = (g * (1.0 - pan.max(0.0) * 0.92), g * (1.0 + pan.min(0.0) * 0.92));
        if self.gain == (0.0, 0.0) {
            self.gain = goal;
        }
        let from = self.gain;
        self.gain.0 += (goal.0 - self.gain.0) * 0.1;
        self.gain.1 += (goal.1 - self.gain.1) * 0.1;
        let n = l.len() as f32;
        for i in 0..l.len() {
            let k = i as f32 / n;
            l[i] *= lerp(from.0, self.gain.0, k);
            r[i] *= lerp(from.1, self.gain.1, k);
        }
    }
}

fn patch_stage(p: u8) -> f32 {
    static S: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    S.get_or_init(|| (0..patch::NAMES.len() as u8).map(|p| patch::patch(p).stage).collect())[p as usize]
}
