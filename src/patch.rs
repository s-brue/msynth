//! The 128 instruments of General MIDI: which model each one uses, and with what measurements.

use crate::drums::*;
use crate::dsp::*;
use crate::electric::*;
use crate::engine::*;
use crate::fx::BodyP;
use crate::guitar::{Alone, Make, STRAT};
use crate::strings::*;
use crate::winds::*;

pub struct Patch {
    pub body: Option<BodyP>,
    /// pedals, amplifier and studio that this instrument usually goes through
    pub fx: &'static [&'static str],
    /// place on the stage when the file does not say it, -1..1
    pub stage: f32,
    /// how much of the room it takes, on top of what the file asks
    pub room: f32,
}

/// One of the sounding things of a note: a player of the section, or the only one.
pub struct Player {
    pub e: Box<dyn Engine>,
    pub pan: f32,
    pub gain: f32,
    pub late: f32,
}
fn solo(e: impl Engine + 'static) -> Vec<Player> {
    vec![Player { e: Box::new(e), pan: 0.0, gain: 1.0, late: 0.0 }]
}

// ---------------------------------------------------------------- bodies

const VIOLIN: BodyP = BodyP {
    // air, the two corpus modes, and the hill of the bridge around 2.5 kHz
    modes: &[(275.0, 14.0, 1.1), (405.0, 25.0, 0.45), (462.0, 26.0, 1.25), (545.0, 28.0, 1.35), (700.0, 20.0, 0.6), (870.0, 20.0, 0.7), (1100.0, 18.0, 0.7), (2350.0, 5.0, 0.55), (2900.0, 5.0, 0.45)],
    scale: 1.0, field: (750.0, 7000.0, 48, 26.0, 0.55), dry: 0.34, shelf: (4200.0, -7.0), hp: 170.0, width: 0.6,
};
const VIOLA: BodyP = BodyP { scale: 0.79, field: (600.0, 6000.0, 48, 26.0, 0.55), hp: 115.0, shelf: (3600.0, -8.0), ..VIOLIN };
const CELLO: BodyP = BodyP {
    modes: &[(98.0, 12.0, 1.0), (175.0, 20.0, 1.2), (203.0, 22.0, 1.1), (290.0, 18.0, 0.6), (400.0, 16.0, 0.6), (620.0, 14.0, 0.6), (1300.0, 5.0, 0.5), (1900.0, 5.0, 0.4)],
    scale: 1.0, field: (350.0, 5000.0, 48, 24.0, 0.5), dry: 0.4, shelf: (2800.0, -9.0), hp: 58.0, width: 0.6,
};
const DBASS: BodyP = BodyP {
    modes: &[(61.0, 10.0, 1.0), (98.0, 16.0, 1.1), (118.0, 18.0, 1.0), (165.0, 16.0, 0.8), (240.0, 14.0, 0.6), (420.0, 10.0, 0.5), (900.0, 5.0, 0.35)],
    scale: 1.0, field: (220.0, 3500.0, 40, 20.0, 0.4), dry: 0.55, shelf: (1800.0, -9.0), hp: 34.0, width: 0.5,
};
const GUITAR: BodyP = BodyP {
    modes: &[(102.0, 14.0, 0.75), (204.0, 22.0, 0.9), (268.0, 26.0, 0.5), (390.0, 28.0, 0.45), (510.0, 28.0, 0.4), (680.0, 30.0, 0.35)],
    scale: 1.0, field: (450.0, 6000.0, 48, 32.0, 0.30), dry: 0.8, shelf: (3500.0, -3.0), hp: 70.0, width: 0.8,
};
const NYLON: BodyP = BodyP { scale: 0.96, dry: 0.75, shelf: (2600.0, -7.0), ..GUITAR };
const HARP: BodyP = BodyP { modes: &[(150.0, 14.0, 0.6), (250.0, 18.0, 0.5), (400.0, 20.0, 0.4)], field: (300.0, 4000.0, 36, 24.0, 0.25), dry: 0.9, shelf: (3500.0, -4.0), hp: 40.0, ..GUITAR };
const SKIN_BODY: BodyP = BodyP { modes: &[(310.0, 6.0, 1.1), (560.0, 9.0, 1.0), (880.0, 10.0, 0.9), (1350.0, 9.0, 0.7)], field: (700.0, 6500.0, 28, 12.0, 0.4), dry: 0.7, shelf: (5000.0, 0.0), hp: 130.0, ..GUITAR };
/// a wind instrument radiates from the bell: high pass, and the fixed resonances of its shape
const fn bell(modes: &'static [(f32, f32, f32)], dry: f32, shelf: (f32, f32), hp: f32) -> BodyP {
    BodyP { modes, scale: 1.0, field: (500.0, 5000.0, 0, 5.0, 0.0), dry, shelf, hp, width: 0.0 }
}

// ---------------------------------------------------------------- winds

const V_STR: Vib = Vib { rate: 5.9, cents: 17.0, delay: 0.22 };
const V_WIND: Vib = Vib { rate: 5.3, cents: 9.0, delay: 0.38 };

const BOW: WindP = WindP {
    kind: Kind::Bow { pole: 0.62, beta: 0.127, force: 0.8 }, noise: 0.05, air: 0.006, lo: 0.07, hi: 0.23, att: 0.055, rel: 0.12, vib: V_STR, throb: 0.05, slide: 0.045, open: (30.0, 700.0), swell: 0.16,
    shake: (0.0, 0.0), warp: 0.0,
};
const REED: WindP = WindP {
    kind: Kind::Cylinder { pole: 0.55, offset: 0.7, slope: -0.32 }, noise: 0.03, air: 0.010, lo: 0.62, hi: 0.95, att: 0.035, rel: 0.05, vib: Vib { rate: 5.0, cents: 2.0, delay: 0.6 }, throb: 0.02, slide: 0.012,
    open: (13.0, 1200.0), swell: 0.12, shake: (0.0, 0.0), warp: 0.10,
};
const SAX: WindP = WindP {
    kind: Kind::Cone { pole: 0.45, offset: 0.55, slope: 0.45, pos: 0.30 }, noise: 0.05, air: 0.020, lo: 0.62, hi: 0.68, att: 0.03, rel: 0.05, vib: Vib { rate: 5.1, cents: 15.0, delay: 0.32 }, throb: 0.05, slide: 0.022,
    open: (15.0, 1400.0), swell: 0.14, shake: (0.0, 0.0), warp: 0.45,
};
const JET: WindP = WindP {
    kind: Kind::Jet { pole: 0.62, ratio: 0.32, jet: 0.5, end: 0.5 }, noise: 0.05, air: 0.030, lo: 0.85, hi: 1.15, att: 0.045, rel: 0.07, vib: V_WIND, throb: 0.09, slide: 0.012, open: (9.0, 1500.0), swell: 0.10,
    shake: (0.0, 0.0), warp: 0.65,
};
const LIPS: WindP = WindP {
    kind: Kind::Lip { q: 28.0, steep: 2.4, pole: 0.25 }, noise: 0.012, air: 0.006, lo: 0.55, hi: 1.0, att: 0.035, rel: 0.06, vib: Vib { rate: 5.2, cents: 7.0, delay: 0.45 }, throb: 0.03, slide: 0.018,
    open: (22.0, 500.0), swell: 0.14, shake: (0.0, 0.0), warp: 0.0,
};

fn wind(p: WindP, n: &Note) -> Vec<Player> {
    solo(Wind::new(p, n))
}
/// A section: several players who do not start, tune or vibrate alike.
fn section(p: WindP, n: &Note, count: usize, wide: f32, spread: f32, late: f32) -> Vec<Player> {
    let mut r = Rng::new(n.seed ^ 0xABCD);
    (0..count)
        .map(|i| {
            let m = Note { seed: n.seed.wrapping_add(i as u32 * 7717 + 1), key: n.key + r.gauss() * spread / 100.0, vel: (n.vel * r.range(0.9, 1.08)).min(1.0), ..*n };
            let mut p = p;
            p.att *= r.range(0.85, 1.3);
            Player { e: Box::new(Wind::new(p, &m)), pan: wide * (i as f32 / (count - 1).max(1) as f32 * 2.0 - 1.0), gain: 1.0 / (count as f32).sqrt(), late: r.uni() * late }
        })
        .collect()
}
fn choir(n: &Note, vowel: usize, count: usize, breath: f32) -> Vec<Player> {
    let mut r = Rng::new(n.seed ^ 0x77);
    (0..count)
        .map(|i| {
            let m = Note { seed: n.seed.wrapping_add(i as u32 * 5501 + 1), key: n.key + r.gauss() * 0.07, ..*n };
            Player { e: Box::new(Voice::new(&m, vowel, breath)), pan: 0.8 * (i as f32 / (count - 1) as f32 * 2.0 - 1.0), gain: 1.0 / (count as f32).sqrt(), late: r.uni() * 0.045 }
        })
        .collect()
}
fn ana(p: AnaP, n: &Note) -> Vec<Player> {
    solo(Ana::new(p, n))
}
/// Two different halves, one to each side: what makes a pad wide.
fn wide(p: AnaP, n: &Note, w: f32) -> Vec<Player> {
    [-w, w].iter().enumerate().map(|(i, &pan)| Player { e: Box::new(Ana::new(p, &Note { seed: n.seed ^ (i as u32 * 991 + 7), ..*n })) as Box<dyn Engine>, pan, gain: 0.72, late: 0.0 }).collect()
}

/// Violin, viola, cello or bass according to the height of the note.
fn strings_for(n: &Note) -> WindP {
    let mut p = BOW;
    if n.key < 55.0 {
        p.kind = Kind::Bow { pole: 0.70, beta: 0.127, force: 0.8 };
        p.vib = Vib { rate: 5.4, cents: 14.0, delay: 0.25 };
        p.open = (20.0, 3200.0);
        p.att = 0.075;
    }
    p
}

// ---------------------------------------------------------------- plucked

const V_GTR: Vib = Vib { rate: 5.2, cents: 6.0, delay: 0.35 };
// the guitars
const EL: FretP = FretP { pos: 0.13, pickup: Some(0.13), round: (3.2, 1.2), loss: 1.0, dull: 0.7, stiff: 1.0, noise: 0.03, sharp: 7.0, damp: 0.07, vib: V_GTR, slide: 0.012, low: 0.0 };
const JAZZ: AxeP = AxeP { damp: 0.09, vib: NO_VIB, slide: 0.02 };
const NYLS: FretP = FretP { pos: 0.17, pickup: None, round: (2.0, 0.9), loss: 1.6, dull: 0.9, stiff: 0.3, noise: 0.012, sharp: 3.0, damp: 0.12, ..EL };
const STL: FretP = FretP { pos: 0.13, pickup: None, round: (1.6, 0.6), loss: 0.9, dull: 0.45, noise: 0.03, damp: 0.1, ..EL };
const BS: FretP = FretP { pos: 0.17, pickup: Some(0.14), round: (3.4, 1.7), loss: 0.8, dull: 0.45, noise: 0.012, sharp: 5.0, damp: 0.08, vib: NO_VIB, slide: 0.02, low: 12.0, ..EL };

const STEEL: PluckP = PluckP { t60: 7.0, oct: 0.62, dull: 0.13, pos: 0.15, width: 0.16, noise: 0.06, stiff: 0.15, sharp: 7.0, vib: V_GTR, ..PLUCK };
const EBASS: PluckP = PluckP { t60: 5.0, oct: 0.75, dull: 0.30, pos: 0.17, width: 0.6, noise: 0.03, stiff: 0.35, pickup: Some((0.17, 2800.0, 1.0)), sharp: 5.0, damp: 0.07, slide: 0.02, ..PLUCK };

// ---------------------------------------------------------------- struck

const GRAND: PianoP = PianoP { hard: 1.25, detune: 1.0, sustain: 1.0, thump: 0.030, inharm: 1.0, strike_at: 0.12 };
const BAR: BarP = BarP { modes: &[], t60: 2.0, oct: 0.7, mass: 0.5, contact: 1.0, thump: 0.02, trem: 0.0, damp: None, ear: Ear::Air, speed: 1.0 };

/// A guitar with distortion: the notes that are short and low, or those with the left pedal, go with the palm on the bridge.
/// The electric guitars: wood, pickups and the hand that plays each one.
pub fn guitar(prog: u8) -> Option<Make> {
    Some(match prog {
        // a hollow one with flat strings, the pickup of the neck and the tone down
        26 => Make { scale: 0.628, pickups: &[(150.0, 1.0)], ring: (0.5, 0.6), pick: 45.0, out: 0.6, soft: 2.0, dull: 3.0, vib: 5.0, ..STRAT },
        // two single coils at once
        27 => Make { arm: 0.45, pick: 55.0, pickups: &[(98.0, 0.6), (160.0, 0.6)], coils: 0.0, ring: (1.5, 1.1), out: 1.4, free: 1.0, ..STRAT },
        28 => Make { arm: 0.7, free: 0.2, pickups: &[(48.0, 0.6), (98.0, 0.6)], out: 1.2, coils: 0.0, ring: (1.5, 1.3), ..STRAT },
        // a short neck, both humbuckers, and a hand that sings
        29 => Make { arm: 0.8, free: 0.6, scale: 0.628, pickups: &[(45.0, 0.45), (150.0, 0.65)], pick: 15.0, out: 1.0, vib: 22.0, lead: true, ..STRAT },
        30 => Make { free: 0.35, scale: 0.628, out: 0.85, vib: 18.0, ..STRAT },
        31 => Make { touch: true, ..STRAT },
        // single coils of the neck and the middle, and strings that move each other
        135 => Make { arm: 0.45, pickups: &[(98.0, 0.7), (160.0, 0.5)], coils: 0.0, ring: (1.6, 1.1), pick: 40.0, out: 1.5, free: 1.0, ..STRAT },
        // a long neck for low strings
        136 => Make { free: 0.25, scale: 0.673, vib: 14.0, ..STRAT },
        _ => return None,
    })
}
/// Whether the palm rests on the bridge: the file says it with the soft pedal, and what is short and low is played so.
pub fn palm(prog: u8, key: f32, dur: f32) -> bool {
    prog == 28 || dur <= 0.0 || matches!(prog, 29 | 30 | 136) && dur < 0.17 && key < 53.0
}

/// The variations that live in other banks (controller 0), numbered after the 128: (program, bank).
pub const BANKS: [(u8, u8); 11] = [(38, 8), (39, 8), (81, 8), (39, 9), (81, 9), (62, 8), (90, 8), (27, 8), (30, 8), (52, 8), (34, 8)];
pub fn variation(prog: u8, bank: u8) -> u8 {
    BANKS.iter().position(|&b| b == (prog, bank)).map_or(prog, |i| 128 + i as u8)
}
pub fn patch(prog: u8) -> Patch {
    let p = |body, fx, stage, room| Patch { body, fx, stage, room };
    const NO: &[&str] = &[];
    match prog {
        0 | 1 => p(None, &["board:t60=0.35,hi=4500,dry=0.6,wet=0.6"], 0.0, 1.0),
        2 => p(None, &["eq:lowcut=60,mid=-2,treble=3", "chorus:rate=0.6,depth=1.2,mix=0.3"], 0.0, 0.7),
        3 => p(None, &["board:t60=0.3,hi=4500,dry=0.7,wet=0.6", "eq:lowcut=90,mid=3,treble=1"], 0.0, 0.8),
        4 => p(None, &["amp:model=clean,gain=6", "tremolo:rate=4.6,depth=0.22"], 0.1, 0.7),
        5 => p(None, &["chorus:rate=0.7,depth=1.8,mix=0.5"], 0.1, 0.9),
        6 => p(Some(HARP), NO, 0.1, 1.0),
        7 => p(None, &["comp:threshold=-22,ratio=3,gain=3", "amp:model=clean,gain=6"], 0.2, 0.4),
        8..=11 | 14 => p(None, NO, 0.35, 1.2),
        12 | 13 | 15 => p(None, NO, 0.35, 1.0),
        16 | 17 => p(None, &["leslie:drive=0.15,fast=0"], -0.2, 0.7),
        18 => p(None, &["leslie:drive=0.7,fast=1"], -0.2, 0.6),
        19 => p(None, NO, 0.0, 2.2),
        20 => p(Some(bell(&[(420.0, 3.0, 0.4), (1100.0, 4.0, 0.4)], 0.9, (3500.0, -5.0), 90.0)), NO, 0.0, 1.0),
        21 | 23 => p(Some(bell(&[(480.0, 4.0, 0.4), (1300.0, 3.0, 0.5), (2600.0, 4.0, 0.3)], 0.8, (4500.0, -4.0), 90.0)), NO, -0.2, 0.8),
        22 => p(Some(bell(&[(800.0, 3.0, 0.6), (2100.0, 3.0, 0.6)], 0.7, (5000.0, -3.0), 220.0)), NO, 0.1, 0.9),
        24 => p(Some(NYLON), NO, -0.25, 0.9),
        25 => p(Some(GUITAR), &["comp:threshold=-22,ratio=2.5,gain=2"], -0.3, 0.8),
        26 => p(None, &["amp:model=clean,gain=6,bass=6,treble=3", "ir:name=spring,mix=0.1"], -0.3, 0.6),
        27 => p(None, &["comp:threshold=-18,ratio=2,attack=8,gain=2", "amp:model=clean,gain=5.5", "eq:lowcut=70,freq=350,mid=-1.5", "ir:name=spring,mix=0.14"], -0.35, 0.8),
        28 => p(None, &["comp:threshold=-26,ratio=4,gain=5", "amp:model=clean,gain=6.5"], -0.35, 0.6),
        29 => p(None, &["amp:model=plexi,gain=5,feel=0.15", "eq:lowcut=80,freq=350,mid=-1.5"], -0.3, 0.6),
        30 => p(None, &["eq:lowcut=70,freq=900,mid=2", "amp:model=lead,gain=4,feel=0.4", "eq:lowcut=65,freq=380,mid=-1.5"], 0.3, 0.6),
        31 => p(None, &["amp:model=lead,gain=4.5", "delay:ms=330,feedback=0.3,mix=0.2"], 0.2, 0.8),
        32 => p(Some(DBASS), &["comp:threshold=-22,ratio=2.5,gain=2"], 0.0, 0.35),
        33..=37 => p(None, &["comp:threshold=-24,ratio=4,attack=15,gain=4", "amp:model=bass,gain=5"], 0.0, 0.2),
        38 | 39 => p(None, &["eq:lowcut=30,bass=1"], 0.0, 0.15),
        40 | 110 => p(Some(VIOLIN), NO, -0.35, 1.2),
        41 => p(Some(VIOLA), NO, 0.2, 1.2),
        42 => p(Some(CELLO), NO, 0.4, 1.1),
        43 => p(Some(DBASS), NO, 0.5, 1.0),
        44 | 45 | 48 | 49 => p(Some(BodyP { scale: 0.86, field: (420.0, 6500.0, 64, 14.0, 0.42), dry: 0.42, hp: 45.0, shelf: (4200.0, -8.0), ..VIOLIN }), NO, 0.0, 1.5),
        46 => p(Some(HARP), NO, -0.4, 1.4),
        47 => p(None, NO, 0.2, 1.5),
        50 | 51 => p(None, &["chorus:rate=0.5,depth=3,mix=0.6"], 0.0, 1.0),
        52 | 53 => p(None, &["eq:lowcut=90,treble=2"], 0.0, 1.8),
        54 => p(None, &["chorus:rate=0.4,depth=3,mix=0.6"], 0.0, 1.4),
        55 => p(None, NO, 0.0, 1.5),
        56 => p(Some(bell(&[(1250.0, 2.0, 0.5), (2300.0, 3.0, 0.4)], 0.8, (5500.0, -3.0), 160.0)), NO, 0.25, 1.1),
        57 => p(Some(bell(&[(520.0, 2.0, 0.5), (1100.0, 2.5, 0.35)], 0.85, (3800.0, -5.0), 75.0)), NO, 0.3, 1.1),
        58 => p(Some(bell(&[(230.0, 1.8, 0.6), (430.0, 2.5, 0.3)], 0.8, (1800.0, -10.0), 32.0)), NO, 0.4, 1.0),
        // the mute lets only a band through, and it buzzes
        59 => p(Some(bell(&[(1500.0, 3.5, 1.4), (2900.0, 4.0, 1.0), (4300.0, 4.0, 0.5)], 0.14, (6000.0, 0.0), 420.0)), NO, 0.25, 1.1),
        // the horn sounds towards the wall behind
        60 => p(Some(bell(&[(340.0, 1.8, 0.6), (760.0, 2.5, 0.3)], 0.7, (2200.0, -9.0), 70.0)), NO, -0.3, 1.9),
        61 => p(Some(bell(&[(1100.0, 1.6, 0.4), (2200.0, 2.5, 0.3)], 0.85, (5500.0, -3.0), 90.0)), &["comp:threshold=-18,ratio=2,gain=1"], 0.15, 1.0),
        62 | 63 => p(None, &["chorus:rate=0.6,depth=1.5,mix=0.4"], 0.1, 0.9),
        64 => p(Some(bell(&[(1350.0, 2.5, 0.6), (3000.0, 3.0, 0.3)], 0.7, (5500.0, -4.0), 180.0)), NO, 0.1, 1.0),
        65 => p(Some(bell(&[(950.0, 2.2, 0.6), (2300.0, 3.0, 0.35)], 0.7, (5000.0, -4.0), 120.0)), NO, 0.1, 1.0),
        66 => p(Some(bell(&[(620.0, 2.0, 0.6), (1450.0, 2.5, 0.45)], 0.75, (4200.0, -5.0), 85.0)), NO, 0.1, 1.0),
        67 => p(Some(bell(&[(380.0, 2.0, 0.6), (980.0, 2.5, 0.45)], 0.75, (3500.0, -6.0), 55.0)), NO, 0.15, 0.9),
        68 => p(Some(bell(&[(1050.0, 4.0, 1.0), (2850.0, 4.5, 0.7)], 0.5, (5500.0, -5.0), 230.0)), NO, -0.1, 1.2),
        69 => p(Some(bell(&[(930.0, 4.0, 1.1), (2300.0, 4.0, 0.4)], 0.5, (4000.0, -7.0), 150.0)), NO, -0.1, 1.2),
        70 => p(Some(bell(&[(460.0, 3.5, 1.1), (1200.0, 4.0, 0.4)], 0.5, (3000.0, -8.0), 55.0)), NO, 0.1, 1.1),
        71 => p(Some(bell(&[(1500.0, 2.0, 0.25), (3500.0, 3.0, 0.2)], 0.9, (5000.0, -4.0), 130.0)), NO, 0.0, 1.2),
        72 | 73 => p(Some(bell(&[(820.0, 1.5, 0.3)], 0.9, (6000.0, -4.0), 220.0)), NO, -0.15, 1.3),
        74 | 79 => p(None, &["eq:lowcut=200"], -0.1, 1.2),
        75 | 77 => p(None, &["eq:lowcut=130"], 0.1, 1.6),
        76 | 78 => p(None, &["eq:lowcut=100"], 0.1, 1.2),
        80 | 81 => p(None, &["delay:ms=310,feedback=0.25,mix=0.15"], 0.0, 0.7),
        82 | 83 | 85..=87 => p(None, &["delay:ms=340,feedback=0.3,mix=0.2"], 0.0, 0.9),
        84 => p(None, &["amp:model=plexi,gain=5"], 0.1, 0.6),
        88..=103 => p(None, &["chorus:rate=0.35,depth=3.5,mix=0.5"], 0.0, 1.7),
        104 => p(Some(BodyP { scale: 1.3, dry: 0.9, hp: 90.0, shelf: (4000.0, 2.0), ..GUITAR }), NO, 0.1, 1.0),
        105 => p(Some(SKIN_BODY), NO, 0.25, 0.7),
        106 => p(Some(BodyP { scale: 0.9, ..SKIN_BODY }), NO, 0.2, 0.9),
        107 => p(Some(BodyP { scale: 0.85, dry: 0.95, ..HARP }), NO, -0.2, 1.2),
        108 => p(Some(BodyP { scale: 1.6, dry: 0.7, ..NYLON }), NO, 0.1, 1.0),
        109 => p(Some(bell(&[(1200.0, 3.0, 0.8), (2700.0, 3.0, 0.7)], 0.6, (6000.0, 0.0), 250.0)), NO, 0.1, 1.1),
        111 => p(Some(bell(&[(1300.0, 3.0, 1.0), (3100.0, 3.5, 0.8)], 0.5, (6500.0, 0.0), 260.0)), NO, 0.1, 1.1),
        112..=114 => p(None, NO, 0.25, 1.1),
        115..=119 => p(None, NO, 0.0, 1.0),
        128 => p(None, &["dirt:drive=16,low=70,tone=9000,mix=0.85", "comp:threshold=-22,ratio=3,attack=5,gain=3"], 0.0, 0.3),
        129 => p(None, &["dirt:drive=20,low=95,tone=6500", "phaser:rate=0.13,mix=0.35,feedback=0.3", "comp:threshold=-22,ratio=4,attack=8,gain=3", "eq:lowcut=30,freq=1100,mid=3"], 0.0, 0.2),
        130 => p(None, &["dirt:drive=9,low=60,tone=11000,mix=0.7", "chorus:rate=0.9,depth=4,mix=0.5"], 0.0, 1.0),
        131 => p(None, &["dirt:drive=24,low=85,tone=7500,mix=0.9", "comp:threshold=-22,ratio=4,attack=10,release=80,gain=3", "eq:lowcut=30,bass=1,freq=700,mid=2"], 0.0, 0.2),
        132 => p(None, &["dirt:drive=14,low=60,tone=10000,mix=0.75", "chorus:rate=0.5,depth=2.5,mix=0.35", "eq:lowcut=120,freq=2600,mid=2"], 0.0, 1.0),
        133 => p(None, &["dirt:drive=12,low=90,tone=9000,mix=0.7", "chorus:rate=0.6,depth=3,mix=0.4", "eq:lowcut=90"], 0.0, 1.0),
        134 => p(None, &["dirt:drive=8,low=60,tone=12000,mix=0.6", "chorus:rate=0.4,depth=2,mix=0.4", "eq:lowcut=150"], 0.0, 0.9),
        135 => p(None, &["comp:threshold=-24,ratio=3,attack=8,gain=4", "amp:model=clean,gain=5", "chorus:rate=0.45,depth=3,mix=0.5", "delay:ms=430,feedback=0.35,mix=0.22,pingpong=1"], -0.3, 1.2),
        // a pedal takes the fat out before the amplifier, so that the low strings are felt one by one
        136 => p(None, &["eq:lowcut=95,freq=850,mid=4", "amp:model=lead,gain=2.5,feel=0.5,cab=alt"], 0.3, 0.6),
        137 => p(None, &["comp:threshold=-22,ratio=3,gain=3", "eq:lowcut=140,treble=4", "chorus:rate=0.5,depth=2,mix=0.3"], 0.0, 1.6),
        138 => p(None, &["comp:threshold=-26,ratio=5,attack=8,gain=5", "dirt:drive=34,low=95,tone=4500", "eq:lowcut=30,freq=900,mid=5", "amp:model=bass,gain=5,treble=6.5"], 0.0, 0.2),
        _ => p(None, NO, 0.0, 0.8),
    }
}

pub fn players(n: &Note) -> Vec<Player> {
    let v = n.vel;
    match n.prog {
        // ------------------------------------------------ pianos
        0 => solo(piano(GRAND, n)),
        1 => solo(piano(PianoP { hard: 2.0, thump: 0.035, ..GRAND }, n)),
        2 => solo(piano(PianoP { hard: 1.5, sustain: 0.55, inharm: 2.5, thump: 0.01, ..GRAND }, n)),
        3 => solo(piano(PianoP { hard: 1.6, detune: 16.0, sustain: 0.6, inharm: 1.8, ..GRAND }, n)),
        4 => solo(bar(
            // the tine is a cantilever: its second mode is the bell of the attack
            &BarP { modes: &[(1.0, 1.0, 0.7, 1.0), (6.27, 0.13, 0.55, 0.22), (17.5, 0.04, 0.3, 0.07), (2.0, 0.5, 0.05, 0.3)], t60: 11.0, oct: 0.62, mass: 1.2, contact: 2.6, thump: 0.0, damp: Some(0.12), ear: Ear::Tine(0.42, 1.0), ..BAR },
            n,
        )),
        5 => solo(Fm::new(
            FmP { ops: &[(1.0, 1.0, 1.1, 1.2, 0.55, 2.6), (1.0, 14.0, 0.85, 0.22, 0.42, 1.5), (1.003, 1.0, 0.7, 1.8, 0.45, 2.2)], rel: 0.09 },
            n,
        )),
        6 => solo(Pluck::new(
            // a quill plucks almost with the same strength whatever the finger does; two strings, 8' and 4'
            PluckP { t60: 9.0, oct: 0.65, dull: 0.05, pos: 0.11, width: 0.09, noise: 0.05, stiff: 0.08, course: &[(1.0, 0.7), (1.0012, 0.5), (2.001, 0.35)], sharp: 0.0, damp: 0.11, ..PLUCK },
            &Note { vel: 0.55 + 0.25 * v, ..*n },
        )),
        7 => solo(Pluck::new(PluckP { t60: 4.0, oct: 0.6, dull: 0.10, pos: 0.42, width: 0.12, noise: 0.10, stiff: 0.2, pickup: Some((0.13, 5200.0, 1.5)), sharp: 10.0, damp: 0.04, ..PLUCK }, n)),
        // ------------------------------------------------ bars and bells
        8 => solo(bar(&BarP { modes: &[(1.0, 1.0, 1.0, 1.0), (2.76, 0.25, 0.4, 0.4), (5.4, 0.08, 0.3, 0.3)], t60: 2.6, oct: 0.72, mass: 0.6, contact: 0.9, thump: 0.04, damp: Some(0.25), ..BAR }, n)),
        9 => solo(bar(&BarP { modes: &[(1.0, 1.0, 1.0, 1.0), (2.756, 0.55, 0.9, 0.7), (5.404, 0.3, 0.75, 0.5), (8.933, 0.15, 0.6, 0.35)], t60: 6.0, oct: 0.78, mass: 0.35, contact: 0.32, thump: 0.02, ..BAR }, n)),
        10 => solo(bar(&BarP { modes: &[(1.0, 1.0, 0.8, 1.0), (6.27, 0.3, 0.5, 0.35), (17.55, 0.1, 0.3, 0.15)], t60: 3.4, oct: 0.75, mass: 0.2, contact: 0.35, thump: 0.10, ..BAR }, n)),
        11 => solo(bar(&BarP { modes: &[(1.0, 1.0, 1.0, 1.0), (3.984, 0.28, 0.8, 0.30), (10.668, 0.07, 0.6, 0.22), (17.98, 0.03, 0.4, 0.12)], t60: 9.0, oct: 0.68, mass: 0.7, contact: 1.5, trem: 0.32, thump: 0.012, damp: Some(0.18), ..BAR }, n)),
        12 => solo(bar(&BarP { modes: &[(1.0, 1.0, 1.0, 1.0), (3.932, 0.22, 0.8, 0.5), (9.538, 0.07, 0.7, 0.5), (16.7, 0.03, 0.5, 0.35)], t60: 1.7, oct: 0.52, mass: 0.8, contact: 1.9, thump: 0.05, ..BAR }, n)),
        13 => solo(bar(&BarP { modes: &[(1.0, 1.0, 1.0, 1.0), (3.0, 0.4, 0.9, 0.5), (6.1, 0.18, 0.8, 0.4), (10.2, 0.08, 0.6, 0.25)], t60: 0.75, oct: 0.6, mass: 0.5, contact: 0.45, thump: 0.05, ..BAR }, n)),
        // the note of a tubular bell is not in its spectrum: the ear makes it from modes 4, 5 and 6
        14 => solo(bar(
            &BarP { modes: &[(0.225, 1.2, 0.3, 0.2), (0.625, 1.1, 0.5, 0.3), (1.216, 1.0, 0.7, 0.45), (2.0, 0.9, 0.9, 1.0), (2.98, 0.65, 0.9, 0.9), (4.15, 0.45, 0.8, 0.7), (5.5, 0.3, 0.6, 0.5), (7.0, 0.2, 0.5, 0.35)], t60: 9.0, oct: 0.8, mass: 0.6, contact: 0.8, thump: 0.015, damp: Some(1.2), ..BAR },
            n,
        )),
        15 => solo(piano(PianoP { hard: 2.6, detune: 4.0, sustain: 0.55, inharm: 0.8, thump: 0.02, strike_at: 0.10 }, n)),
        // ------------------------------------------------ organs
        16 => solo(Tonewheel::new(n, [8, 8, 8, 0, 0, 0, 0, 0, 3], false, 0.05)),
        17 => solo(Tonewheel::new(n, [8, 8, 8, 0, 0, 0, 0, 0, 0], true, 0.07)),
        18 => solo(Tonewheel::new(n, [8, 8, 8, 6, 5, 3, 3, 4, 6], false, 0.09)),
        19 => {
            let mut r = Rng::new(n.key as u32);
            // the pipes go in turns to each side of the case
            vec![Player { e: Box::new(Pipes::new(n)), pan: r.range(-0.6, 0.6), gain: 1.0, late: 0.0 }]
        }
        20 => solo(Free::new(FreeP { reeds: &[(1.0, 0.0, 1.0), (2.0, 2.0, 0.5)], gap: 0.05, bright: 2300.0, att: 0.09, vib: NO_VIB, throb: 0.0, air: 0.02, slide: 0.0 }, n)),
        21 => solo(Free::new(FreeP { reeds: &[(1.0, 0.0, 0.8), (1.0, 14.0, 0.7), (1.0, -13.0, 0.6), (0.5, 0.0, 0.4)], gap: 0.04, bright: 4200.0, att: 0.05, vib: NO_VIB, throb: 0.0, air: 0.012, slide: 0.0 }, n)),
        22 => solo(Free::new(FreeP { reeds: &[(1.0, 0.0, 1.0)], gap: 0.03, bright: 4600.0, att: 0.035, vib: Vib { rate: 5.2, cents: 10.0, delay: 0.25 }, throb: 0.22, air: 0.04, slide: 0.05 }, n)),
        23 => solo(Free::new(FreeP { reeds: &[(1.0, 0.0, 0.9), (2.0, 1.0, 0.6)], gap: 0.05, bright: 3600.0, att: 0.04, vib: NO_VIB, throb: 0.0, air: 0.015, slide: 0.0 }, n)),
        // ------------------------------------------------ guitars
        24 => solo(Fret::new(NYLS, n)),
        25 => solo(Fret::new(STL, n)),
        // touching the string in the middle leaves only the even harmonics: the octave, almost pure
        26..=31 | 135 | 136 => solo(Alone::new(guitar(n.prog).unwrap(), n, palm(n.prog, n.key, n.dur))),
        // ------------------------------------------------ basses
        32 => solo(Fret::new(FretP { pos: 0.2, pickup: None, round: (4.2, 3.0), loss: 2.6, dull: 1.0, noise: 0.012, damp: 0.09, slide: 0.04, vib: Vib { rate: 4.8, cents: 6.0, delay: 0.3 }, ..BS }, n)),
        33 => solo(Axe::new(JAZZ, n)),
        34 => solo(Fret::new(FretP { round: (2.4, 1.0), pos: 0.12, dull: 0.35, noise: 0.03, ..BS }, n)),
        35 => solo(Pluck::new(PluckP { dull: 0.36, buzz: 0.35, vib: Vib { rate: 4.9, cents: 11.0, delay: 0.2 }, slide: 0.07, sharp: 3.0, ..EBASS }, n)),
        36 => solo(Pluck::new(PluckP { width: 0.12, pos: 0.30, dull: 0.12, noise: 0.10, buzz: 0.5, sharp: 14.0, ..EBASS }, n)),
        37 => solo(Pluck::new(PluckP { width: 0.10, pos: 0.06, dull: 0.10, noise: 0.10, buzz: 0.7, sharp: 16.0, t60: 3.5, ..EBASS }, n)),
        38 => ana(AnaP { n: 2, det: 5.0, sub: 0.6, cut: 260.0, track: 0.4, res: 1.6, env: 3.0, fe: (0.002, 0.35, 0.15), ae: (0.002, 0.4, 0.8, 0.06), vib: NO_VIB, ..ANA }, n),
        39 => ana(AnaP { wave: Wave::Pulse(0.35), n: 1, sub: 0.8, cut: 190.0, track: 0.4, res: 2.6, env: 3.6, fe: (0.002, 0.18, 0.05), ae: (0.002, 0.5, 0.7, 0.05), vib: NO_VIB, ..ANA }, n),
        // ------------------------------------------------ bowed
        40 => wind(BOW, n),
        41 => wind(WindP { kind: Kind::Bow { pole: 0.66, beta: 0.127, force: 0.8 }, open: (20.0, 4200.0), att: 0.06, ..BOW }, n),
        42 => wind(WindP { kind: Kind::Bow { pole: 0.70, beta: 0.127, force: 0.8 }, open: (22.0, 2900.0), att: 0.07, vib: Vib { rate: 5.5, cents: 14.0, delay: 0.25 }, ..BOW }, n),
        43 => wind(WindP { kind: Kind::Bow { pole: 0.76, beta: 0.127, force: 0.8 }, open: (20.0, 1700.0), att: 0.09, vib: Vib { rate: 4.9, cents: 8.0, delay: 0.3 }, ..BOW }, n),
        44 => section(WindP { shake: (13.5, 0.75), att: 0.05, ..strings_for(n) }, n, 7, 0.75, 7.0, 0.04),
        45 => {
            let mut r = Rng::new(n.seed);
            (0..6)
                .map(|i| {
                    let m = Note { seed: n.seed + i * 331 + 1, key: n.key + r.gauss() * 0.05, ..*n };
                    let p = PluckP { t60: 0.75, oct: 0.6, dull: 0.42, pos: 0.25, width: 1.1, noise: 0.04, sharp: 6.0, damp: 0.12, ..PLUCK };
                    Player { e: Box::new(Pluck::new(p, &m)), pan: 0.7 * (i as f32 / 2.5 - 1.0), gain: 0.41, late: r.uni() * 0.016 }
                })
                .collect()
        }
        46 => solo(Pluck::new(PluckP { t60: 5.5, oct: 0.62, dull: 0.26, pos: 0.36, width: 0.9, noise: 0.015, sharp: 3.0, damp: 0.7, ..PLUCK }, n)),
        // kettledrum: the air inside brings its modes close to 1 : 1.5 : 2 : 2.5
        47 => solo(
            bar(
                &BarP { modes: &[(1.0, 1.0, 1.0, 1.0), (1.504, 0.8, 0.8, 0.8), (1.742, 0.12, 0.6, 0.5), (2.0, 0.7, 0.65, 0.6), (2.494, 0.55, 0.5, 0.45), (2.979, 0.4, 0.4, 0.35), (3.46, 0.3, 0.35, 0.3), (0.85, 0.06, 0.8, 1.0), (4.0, 0.15, 0.3, 0.25), (5.1, 0.08, 0.3, 0.2)], t60: 4.2, oct: 0.8, mass: 0.7, contact: 3.6, thump: 0.03, damp: None, ..BAR },
                n,
            )
            .bendable(n),
        ),
        48 => section(strings_for(n), n, 7, 0.8, 7.0, 0.035),
        49 => section(WindP { att: 0.26, rel: 0.32, lo: 0.07, hi: 0.17, swell: 0.22, ..strings_for(n) }, n, 8, 0.85, 8.0, 0.07),
        50 => wide(AnaP { n: 3, det: 13.0, cut: 2600.0, res: 0.4, env: 0.7, fe: (0.12, 0.8, 0.7), ae: (0.07, 0.5, 0.9, 0.35), vib: NO_VIB, ..ANA }, n, 0.7),
        51 => wide(AnaP { n: 3, det: 17.0, cut: 1300.0, res: 0.6, env: 1.0, fe: (0.5, 1.5, 0.7), ae: (0.28, 0.5, 0.9, 0.7), vib: NO_VIB, ..ANA }, n, 0.8),
        // ------------------------------------------------ voices
        52 => choir(n, 0, 8, 0.05),
        53 => choir(n, 2, 8, 0.07),
        54 => choir(n, 1, 3, 0.02),
        55 => {
            let mut o = section(WindP { att: 0.012, swell: 0.0, ..strings_for(n) }, n, 4, 0.8, 9.0, 0.006);
            o.extend(section(WindP { att: 0.015, swell: 0.0, ..LIPS }, n, 3, 0.5, 6.0, 0.006));
            let low = Note { key: (n.key - 24.0).max(28.0), ..*n };
            o.push(Player { e: Box::new(melodic_drum(116, &Note { key: low.key.min(45.0), ..low })), pan: 0.0, gain: 0.5, late: 0.0 });
            o
        }
        // ------------------------------------------------ brass
        56 => wind(LIPS, n),
        57 => wind(WindP { open: (24.0, 350.0), slide: 0.06, att: 0.04, kind: Kind::Lip { q: 28.0, steep: 3.6, pole: 0.30 }, ..LIPS }, n),
        58 => wind(WindP { open: (14.0, 500.0), att: 0.05, kind: Kind::Lip { q: 6.0, steep: 2.6, pole: 0.4 }, lo: 0.50, hi: 0.60, ..LIPS }, n),
        59 => wind(WindP { open: (20.0, 1500.0), ..LIPS }, n),
        60 => wind(WindP { open: (8.0, 250.0), att: 0.05, kind: Kind::Lip { q: 30.0, steep: 1.8, pole: 0.42 }, ..LIPS }, n),
        61 => section(WindP { att: 0.024, vib: NO_VIB, ..LIPS }, n, 4, 0.55, 5.0, 0.012),
        62 => wide(AnaP { n: 2, det: 9.0, cut: 900.0, res: 0.7, env: 2.4, fe: (0.05, 0.5, 0.55), ae: (0.02, 0.4, 0.85, 0.12), ..ANA }, n, 0.5),
        63 => wide(AnaP { wave: Wave::Pulse(0.4), n: 2, det: 12.0, cut: 700.0, res: 0.9, env: 2.2, fe: (0.09, 0.6, 0.5), ae: (0.04, 0.5, 0.85, 0.2), ..ANA }, n, 0.5),
        // ------------------------------------------------ reeds
        64 => wind(WindP { kind: Kind::Cone { pole: 0.38, offset: 0.55, slope: 0.45, pos: 0.30 }, ..SAX }, n),
        65 => wind(SAX, n),
        66 => wind(WindP { kind: Kind::Cone { pole: 0.46, offset: 0.55, slope: 0.45, pos: 0.30 }, open: (16.0, 1100.0), air: 0.03, ..SAX }, n),
        67 => wind(WindP { kind: Kind::Cone { pole: 0.50, offset: 0.55, slope: 0.45, pos: 0.30 }, open: (18.0, 800.0), att: 0.04, ..SAX }, n),
        68 => wind(WindP { kind: Kind::Cone { pole: 0.30, offset: 0.55, slope: 0.38, pos: 0.27 }, noise: 0.02, air: 0.006, open: (14.0, 2600.0), vib: V_WIND, throb: 0.06, lo: 0.73, hi: 0.77, warp: 0.6, ..SAX }, n),
        69 => wind(WindP { kind: Kind::Cone { pole: 0.42, offset: 0.55, slope: 0.38, pos: 0.27 }, noise: 0.02, air: 0.006, open: (12.0, 1700.0), vib: V_WIND, throb: 0.06, lo: 0.73, hi: 0.77, warp: 0.6, ..SAX }, n),
        70 => wind(WindP { kind: Kind::Cone { pole: 0.50, offset: 0.55, slope: 0.38, pos: 0.27 }, noise: 0.02, air: 0.006, open: (14.0, 900.0), vib: Vib { cents: 6.0, ..V_WIND }, lo: 0.73, hi: 0.77, warp: 0.6, ..SAX }, n),
        71 => wind(REED, n),
        // ------------------------------------------------ flutes
        72 => wind(WindP { kind: Kind::Jet { pole: 0.45, ratio: 0.32, jet: 0.5, end: 0.5 }, open: (7.0, 3000.0), ..JET }, n),
        73 => wind(JET, n),
        74 => wind(WindP { open: (6.0, 900.0), air: 0.018, vib: Vib { cents: 5.0, ..V_WIND }, throb: 0.04, att: 0.03, ..JET }, n),
        75 => wind(WindP { open: (5.0, 900.0), air: 0.10, noise: 0.09, att: 0.05, vib: Vib { cents: 7.0, ..V_WIND }, ..JET }, n),
        76 => wind(WindP { open: (2.5, 350.0), air: 0.13, noise: 0.10, att: 0.08, vib: NO_VIB, ..JET }, n),
        77 => wind(WindP { open: (9.0, 1200.0), air: 0.085, noise: 0.10, att: 0.06, slide: 0.10, vib: Vib { rate: 4.6, cents: 24.0, delay: 0.35 }, throb: 0.16, ..JET }, n),
        78 => wind(WindP { open: (1.6, 300.0), air: 0.035, att: 0.05, slide: 0.07, vib: Vib { rate: 5.8, cents: 26.0, delay: 0.2 }, ..JET }, n),
        79 => wind(WindP { open: (2.4, 400.0), air: 0.03, att: 0.04, vib: Vib { cents: 6.0, ..V_WIND }, ..JET }, n),
        // ------------------------------------------------ leads
        80 => ana(AnaP { wave: Wave::Pulse(0.5), n: 1, cut: 5000.0, env: 0.3, res: 0.3, ..ANA }, n),
        81 => ana(AnaP { n: 3, det: 11.0, cut: 3600.0, env: 1.2, res: 0.6, ..ANA }, n),
        82 => wind(WindP { kind: Kind::Jet { pole: 0.55, ratio: 0.32, jet: 0.5, end: 0.5 }, open: (5.0, 1200.0), air: 0.05, ..JET }, n),
        83 => ana(AnaP { wave: Wave::Pulse(0.2), n: 2, det: 7.0, cut: 1800.0, res: 2.4, env: 1.6, noise: 0.05, fe: (0.004, 0.12, 0.3), ..ANA }, n),
        84 => ana(AnaP { n: 2, det: 6.0, cut: 3800.0, env: 1.0, res: 1.2, ..ANA }, n),
        85 => choir(n, 0, 3, 0.03),
        86 => ana(AnaP { n: 2, det: 6.0, fifth: 0.9, cut: 2800.0, env: 1.2, res: 0.8, ..ANA }, n),
        87 => {
            let mut o = ana(AnaP { n: 3, det: 9.0, sub: 0.8, cut: 1500.0, env: 2.0, res: 1.2, fe: (0.003, 0.5, 0.35), ..ANA }, n);
            o.extend(solo(Pluck::new(EBASS, n)));
            o
        }
        // ------------------------------------------------ the variations
        // acid: one saw and a filter about to whistle, that barks more the harder it is hit
        128 => ana(AnaP { n: 1, cut: 210.0, track: 0.3, res: 3.5, env: 4.2, fe: (0.002, 0.24, 0.04), ae: (0.002, 0.5, 0.75, 0.04), vib: NO_VIB, slide: 0.045, ..ANA }, n),
        // reese: saws that fight each other over a clean sub
        129 => ana(AnaP { n: 4, det: 24.0, sub: 0.7, cut: 620.0, track: 0.4, res: 1.3, env: 1.8, fe: (0.004, 0.35, 0.4), ae: (0.003, 0.3, 0.9, 0.05), lfo: (0.35, 0.5), vib: NO_VIB, slide: 0.05, ..ANA }, n),
        // hoover: it arrives falling from above, wide and with its octave below
        130 => {
            let n = &Note { glide: n.glide.or(Some((n.key + 9.0, 0.13))), ..*n };
            wide(AnaP { wave: Wave::Pulse(0.3), n: 5, det: 28.0, sub: 0.7, fifth: 0.35, cut: 3400.0, res: 0.9, env: 1.0, fe: (0.01, 0.5, 0.6), ae: (0.012, 0.4, 0.9, 0.12), vib: Vib { rate: 6.0, cents: 16.0, delay: 0.25 }, slide: 0.09, ..ANA }, n, 0.9)
        }
        // the bass of the horror films: each note bites and closes, and the drive brings the teeth back
        131 => ana(AnaP { n: 3, det: 11.0, sub: 0.6, cut: 330.0, track: 0.35, res: 1.9, env: 3.4, fe: (0.002, 0.26, 0.12), ae: (0.002, 0.3, 0.85, 0.035), vib: NO_VIB, slide: 0.03, ..ANA }, n),
        // the lead that sings over all of it
        132 => wide(AnaP { n: 4, det: 13.0, sub: 0.25, cut: 4200.0, res: 0.9, env: 0.9, fe: (0.004, 0.5, 0.5), ae: (0.006, 0.3, 0.9, 0.16), vib: Vib { rate: 5.7, cents: 24.0, delay: 0.28 }, slide: 0.055, ..ANA }, n, 0.6),
        // stabs
        133 => wide(AnaP { n: 5, det: 17.0, sub: 0.4, cut: 750.0, res: 0.9, env: 3.0, fe: (0.006, 0.4, 0.3), ae: (0.004, 0.4, 0.85, 0.11), vib: NO_VIB, ..ANA }, n, 0.8),
        134 => wide(AnaP { wave: Wave::Pulse(0.38), n: 2, det: 7.0, cut: 560.0, res: 2.1, env: 3.3, fe: (0.002, 0.17, 0.06), ae: (0.002, 0.25, 0.5, 0.07), vib: NO_VIB, ..ANA }, n, 0.5),
        // one singer, close to the microphone, recorded twice
        137 => {
            let mut o = choir(n, 0, 2, 0.16);
            o.iter_mut().for_each(|p| p.pan *= 0.5);
            o
        }
        138 => solo(Fret::new(FretP { round: (2.4, 1.0), pos: 0.12, dull: 0.3, noise: 0.03, ..BS }, n)),
        // ------------------------------------------------ pads
        88 => {
            let mut o = wide(AnaP { n: 3, det: 10.0, cut: 1500.0, env: 0.8, fe: (0.8, 3.0, 0.5), ae: (0.15, 2.0, 0.7, 1.4), ..ANA }, n, 0.8);
            o.extend(solo(Fm::new(FmP { ops: &[(1.0, 3.5, 1.2, 0.8, 0.12, 2.0), (2.0, 7.0, 0.8, 0.4, 0.08, 1.2)], rel: 0.8 }, n)));
            o
        }
        89 => wide(AnaP { n: 4, det: 14.0, cut: 900.0, res: 0.4, env: 0.8, fe: (1.0, 2.0, 0.8), ae: (0.5, 1.0, 0.9, 1.2), ..ANA }, n, 0.8),
        90 => wide(AnaP { n: 4, det: 11.0, cut: 1900.0, res: 0.8, env: 1.4, fe: (0.05, 1.2, 0.4), ae: (0.03, 1.0, 0.75, 0.6), ..ANA }, n, 0.7),
        91 => {
            let mut o = choir(n, 0, 4, 0.10);
            o.extend(wide(AnaP { wave: Wave::Tri, n: 3, det: 12.0, cut: 2500.0, ae: (0.4, 1.0, 0.9, 1.4), ..ANA }, n, 0.8).into_iter().map(|p| Player { gain: p.gain * 0.10, ..p }));
            o
        }
        92 => {
            // a glass and its wet finger: a mode fed all the time
            let mut o = wide(AnaP { wave: Wave::Sine, n: 3, det: 7.0, cut: 9000.0, env: 0.0, ae: (0.35, 1.0, 0.9, 1.3), vib: Vib { rate: 4.0, cents: 6.0, delay: 0.3 }, ..ANA }, n, 0.7);
            o.extend(solo(bar(&BarP { modes: &[(2.32, 1.0, 0.5, 0.05), (4.25, 0.8, 0.5, 0.05), (6.63, 0.6, 0.5, 0.04)], t60: 5.0, ..BAR }, n)));
            o
        }
        93 => wide(AnaP { wave: Wave::Pulse(0.15), n: 3, det: 9.0, cut: 1200.0, res: 2.2, env: 1.6, fe: (0.9, 2.0, 0.4), ae: (0.25, 1.0, 0.8, 1.3), lfo: (0.23, 0.5), ..ANA }, n, 0.8),
        94 => {
            let mut o = choir(n, 1, 5, 0.12);
            o.iter_mut().for_each(|p| p.late += 0.08);
            o
        }
        95 => wide(AnaP { n: 3, det: 12.0, cut: 420.0, res: 2.6, env: 2.8, fe: (1.8, 2.5, 0.3), ae: (0.6, 1.0, 0.9, 1.5), lfo: (0.13, 0.6), ..ANA }, n, 0.8),
        // ------------------------------------------------ effects of synthesizer
        96 => {
            let mut o = wide(AnaP { wave: Wave::Tri, n: 2, det: 9.0, cut: 4000.0, ae: (0.02, 1.8, 0.3, 1.2), ..ANA }, n, 0.7);
            for i in 0..4 {
                let m = Note { key: n.key + [12.0, 19.0, 24.0, 31.0][i], vel: v * 0.5, ..*n };
                o.push(Player { e: Box::new(Fm::new(FmP { ops: &[(1.0, 2.7, 0.8, 0.3, 0.3, 0.7)], rel: 0.5 }, &m)), pan: [-0.8, 0.5, 0.8, -0.4][i], gain: 0.4, late: 0.12 * (i + 1) as f32 });
            }
            o
        }
        97 => wide(AnaP { n: 4, det: 16.0, fifth: 0.5, cut: 700.0, res: 0.8, env: 1.8, fe: (1.2, 3.0, 0.5), ae: (0.5, 1.0, 0.9, 1.3), lfo: (0.17, 0.3), ..ANA }, n, 0.9),
        98 => solo(Fm::new(FmP { ops: &[(1.0, 3.53, 2.2, 0.9, 0.5, 1.6), (2.0, 5.19, 1.4, 0.5, 0.3, 1.1), (4.01, 1.0, 0.4, 0.4, 0.15, 0.8)], rel: 0.7 }, n)),
        99 => {
            let mut o = wide(AnaP { n: 2, det: 9.0, cut: 1500.0, ae: (0.4, 1.0, 0.8, 1.2), noise: 0.05, ..ANA }, n, 0.8);
            o.extend(solo(Pluck::new(STEEL, n)));
            o
        }
        100 => {
            let mut o = wide(AnaP { n: 2, det: 8.0, cut: 3200.0, env: 1.0, ae: (0.02, 1.5, 0.4, 1.0), ..ANA }, n, 0.8);
            o.extend(solo(Fm::new(FmP { ops: &[(1.0, 7.0, 1.4, 0.4, 0.3, 1.5), (3.0, 1.0, 0.6, 0.6, 0.12, 1.0)], rel: 0.6 }, n)));
            o
        }
        101 => wide(AnaP { wave: Wave::Pulse(0.3), n: 3, det: 28.0, cut: 1000.0, res: 1.8, env: 1.2, fe: (1.0, 2.0, 0.5), ae: (0.4, 1.0, 0.8, 1.6), lfo: (4.6, 0.35), noise: 0.05, ..ANA }, n, 0.9),
        102 => (0..4)
            .map(|i| Player {
                e: Box::new(Ana::new(AnaP { n: 2, det: 9.0, cut: 2200.0, res: 1.0, env: 1.0, ae: (0.02, 0.5, 0.3, 0.5), ..ANA }, &Note { seed: n.seed + i, ..*n })) as Box<dyn Engine>, pan: [0.0, -0.7, 0.7, -0.3][i as usize],
                gain: 0.7f32.powi(i as i32), late: 0.19 * i as f32,
            })
            .collect(),
        103 => wide(AnaP { n: 3, det: 6.0, fifth: 0.4, cut: 900.0, res: 2.8, env: 2.0, fe: (0.02, 1.6, 0.25), ae: (0.01, 1.0, 0.8, 0.9), lfo: (0.3, 0.7), ..ANA }, n, 0.8),
        // ------------------------------------------------ of the world
        104 => {
            // the sympathetic strings answer under the one that is plucked
            let mut o = solo(Pluck::new(PluckP { t60: 6.0, dull: 0.13, pos: 0.07, width: 0.16, noise: 0.04, buzz: 0.6, sharp: 12.0, slide: 0.07, vib: Vib { rate: 4.5, cents: 14.0, delay: 0.3 }, ..STEEL }, n));
            o.push(Player { e: Box::new(Pluck::new(PluckP { t60: 9.0, dull: 0.14, buzz: 0.6, width: 1.8, course: &[(1.0, 0.5), (1.5, 0.35), (2.0, 0.3)], damp: 3.0, ..STEEL }, &Note { vel: v * 0.5, ..*n })), pan: 0.3, gain: 0.16, late: 0.02 });
            o
        }
        105 => solo(Pluck::new(PluckP { t60: 1.5, oct: 0.6, dull: 0.10, pos: 0.10, width: 0.12, noise: 0.06, stiff: 0.1, sharp: 9.0, ..PLUCK }, n)),
        106 => solo(Pluck::new(PluckP { t60: 1.1, oct: 0.65, dull: 0.22, pos: 0.08, width: 0.15, noise: 0.28, buzz: 0.5, sharp: 14.0, vib: Vib { rate: 5.0, cents: 10.0, delay: 0.2 }, ..PLUCK }, n)),
        107 => solo(Pluck::new(PluckP { t60: 4.2, oct: 0.6, dull: 0.17, pos: 0.10, width: 0.16, noise: 0.07, stiff: 0.05, sharp: 11.0, vib: Vib { rate: 5.0, cents: 10.0, delay: 0.3 }, slide: 0.06, damp: 0.6, ..PLUCK }, n)),
        108 => solo(bar(&BarP { modes: &[(1.0, 1.0, 0.9, 1.0), (5.4, 0.12, 0.5, 0.35), (14.2, 0.04, 0.4, 0.2), (2.01, 0.3, 0.12, 0.4)], t60: 2.0, oct: 0.68, mass: 0.5, contact: 1.3, thump: 0.06, ..BAR }, n)),
        109 => {
            let mut o = wind(WindP { kind: Kind::Cone { pole: 0.22, offset: 0.55, slope: 0.38, pos: 0.27 }, noise: 0.01, air: 0.0, open: (18.0, 3500.0), vib: NO_VIB, throb: 0.0, swell: 0.0, lo: 0.73, hi: 0.77, warp: 0.6, ..SAX }, &Note { vel: 0.85, ..*n });
            o[0].gain = 1.0;
            o
        }
        110 => wind(WindP { kind: Kind::Bow { pole: 0.62, beta: 0.127, force: 0.8 }, att: 0.03, noise: 0.08, vib: Vib { rate: 6.0, cents: 8.0, delay: 0.35 }, ..BOW }, n),
        111 => wind(WindP { kind: Kind::Cone { pole: 0.22, offset: 0.55, slope: 0.38, pos: 0.27 }, noise: 0.03, open: (20.0, 3000.0), slide: 0.06, vib: Vib { rate: 5.6, cents: 24.0, delay: 0.2 }, lo: 0.73, hi: 0.77, warp: 0.6, ..SAX }, n),
        // ------------------------------------------------ percussive
        112 => solo(bar(&BarP { modes: &[(1.0, 1.0, 0.9, 1.0), (1.002, 0.9, 0.5, 0.8), (1.794, 0.8, 0.8, 0.6), (2.52, 0.6, 0.8, 0.5), (3.786, 0.4, 0.7, 0.4), (5.03, 0.3, 0.6, 0.3), (7.08, 0.2, 0.5, 0.2)], t60: 3.6, mass: 0.3, contact: 0.2, ..BAR }, n)),
        113 => solo(bar(&BarP { modes: &[(1.0, 1.0, 1.0, 1.0), (2.71, 0.6, 0.8, 0.5), (4.2, 0.4, 0.6, 0.3), (5.7, 0.25, 0.5, 0.2)], t60: 0.55, mass: 0.4, contact: 0.3, ..BAR }, n)),
        // the notes of a steel drum are tuned in octaves, and its neighbours answer
        114 => solo(bar(&BarP { modes: &[(1.0, 1.0, 0.9, 1.0), (2.003, 0.9, 0.7, 0.75), (3.01, 0.6, 0.5, 0.4), (4.02, 0.5, 0.45, 0.35), (1.502, 0.5, 0.15, 0.4), (5.1, 0.3, 0.4, 0.25), (6.2, 0.25, 0.35, 0.2)], t60: 1.5, oct: 0.8, mass: 0.6, contact: 0.8, thump: 0.03, ..BAR }, n)),
        115 => solo(bar(&BarP { modes: &[(1.0, 1.0, 1.0, 1.0), (2.42, 0.5, 0.7, 0.4), (4.3, 0.3, 0.5, 0.2)], t60: 0.12, oct: 0.8, mass: 0.6, contact: 0.35, thump: 0.05, ..BAR }, n)),
        116..=118 => solo(melodic_drum(n.prog, n)),
        _ => solo(Fx::new(n.prog, n)),
    }
}

pub const NAMES: [&str; 139] = [
    "Acoustic Grand Piano", "Bright Acoustic Piano", "Electric Grand Piano", "Honky-tonk Piano", "Electric Piano 1", "Electric Piano 2", "Harpsichord", "Clavinet", "Celesta", "Glockenspiel", "Music Box",
    "Vibraphone", "Marimba", "Xylophone", "Tubular Bells", "Dulcimer", "Drawbar Organ", "Percussive Organ", "Rock Organ", "Church Organ", "Reed Organ", "Accordion", "Harmonica", "Bandoneon",
    "Nylon Guitar", "Steel Guitar", "Jazz Guitar", "Clean Guitar", "Muted Guitar", "Overdriven Guitar", "Distortion Guitar", "Guitar Harmonics", "Acoustic Bass", "Finger Bass", "Pick Bass", "Fretless Bass",
    "Slap Bass 1", "Slap Bass 2", "Synth Bass 1", "Synth Bass 2", "Violin", "Viola", "Cello", "Contrabass", "Tremolo Strings", "Pizzicato Strings", "Orchestral Harp", "Timpani", "String Ensemble 1",
    "String Ensemble 2", "Synth Strings 1", "Synth Strings 2", "Choir Aahs", "Voice Oohs", "Synth Voice", "Orchestra Hit", "Trumpet", "Trombone", "Tuba", "Muted Trumpet", "French Horn", "Brass Section",
    "Synth Brass 1", "Synth Brass 2", "Soprano Sax", "Alto Sax", "Tenor Sax", "Baritone Sax", "Oboe", "English Horn", "Bassoon", "Clarinet", "Piccolo", "Flute", "Recorder", "Pan Flute", "Blown Bottle",
    "Shakuhachi", "Whistle", "Ocarina", "Square Lead", "Saw Lead", "Calliope Lead", "Chiff Lead", "Charang Lead", "Voice Lead", "Fifths Lead", "Bass and Lead", "New Age Pad", "Warm Pad", "Polysynth Pad",
    "Choir Pad", "Bowed Pad", "Metallic Pad", "Halo Pad", "Sweep Pad", "Rain FX", "Soundtrack FX", "Crystal FX", "Atmosphere FX", "Brightness FX", "Goblins FX", "Echoes FX", "Sci-fi FX", "Sitar", "Banjo",
    "Shamisen", "Koto", "Kalimba", "Bagpipe", "Fiddle", "Shanai", "Tinkle Bell", "Agogo", "Steel Drums", "Woodblock", "Taiko Drum", "Melodic Tom", "Synth Drum", "Reverse Cymbal", "Guitar Fret Noise",
    "Breath Noise", "Seashore", "Bird Tweet", "Telephone Ring", "Helicopter", "Applause", "Gunshot",
    "Acid Bass", "Reese Bass", "Hoover", "Dark Bass", "Dark Lead", "Dark Brass", "Dark Arp", "Chorus Guitar", "Heavy Guitar", "Close Voice", "Drive Bass",
];
