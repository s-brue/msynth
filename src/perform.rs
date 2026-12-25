//! The musician: reads the whole part before playing it and decides what the file does not say.
//! Which notes are slurred, how a chord is strummed, where the accents of a flat part go.

use crate::dsp::Rng;
use crate::guitar::{finger, tuning, Place, Sheet};
use crate::midi::{Msg, Song};

#[derive(Clone, Copy, Debug)]
pub enum Do {
    On { key: u8, vel: f32, dur: f32, from: Option<u8>, place: Option<Place> },
    Off(u8),
    Msg(Msg),
}
#[derive(Clone, Copy, Debug)]
pub struct Ev {
    pub t: f64,
    pub what: Do,
}
pub struct Part {
    pub ch: u8,
    pub ev: Vec<Ev>,
    /// the file moves the modulation wheel or the bend: the vibrato is already written
    pub has_mod: bool,
    pub drums: bool,
    /// lowest note of each guitar of the part, which decides how it is tuned
    pub low: Vec<(u8, f32)>,
}

/// How the instrument joins two notes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Join {
    /// every note is struck
    No,
    /// same breath or same bow
    Slur,
    /// hammer-on and pull-off, on a fretted neck
    Fret,
}

pub fn join_of(prog: u8) -> Join {
    match prog {
        24..=39 | 104..=107 => Join::Fret,
        22 | 40..=43 | 48..=54 | 56..=87 | 109..=111 => Join::Slur,
        _ => Join::No,
    }
}

struct N {
    on: f64,
    off: f64,
    beat: f64,
    key: u8,
    vel: f32,
    prog: u8,
    from: Option<u8>,
}

pub fn perform(song: &Song, human: bool) -> Vec<Part> {
    let end = song.events.last().map_or(0.0, |e| e.t);
    let mut parts = vec![];
    for ch in 0..16u8 {
        let mut any_drums = ch == 9;
        let mut notes: Vec<N> = vec![];
        let mut open: Vec<usize> = vec![];
        let mut ev: Vec<Ev> = vec![];
        let (mut prog, mut mods, mut ped) = (0, false, false);
        for e in song.events.iter().filter(|e| e.ch == ch) {
            match e.msg {
                Msg::On(key, v) => {
                    open.push(notes.len());
                    notes.push(N { on: e.t, off: end, beat: e.beat, key, vel: v as f32 / 127.0, prog, from: None });
                }
                Msg::Off(key) => {
                    if let Some(i) = open.iter().position(|&i| notes[i].key == key) {
                        notes[open.remove(i)].off = e.t;
                    }
                }
                m => {
                    match m {
                        Msg::Prog(p) => prog = p,
                        Msg::Cc(1, v) if v > 0 => mods = true,
                        Msg::Cc(64, v) if v > 63 => ped = true,
                        Msg::Drums(d) => any_drums |= d,
                        Msg::Cc(0, 120 | 126 | 127) => any_drums = true,
                        _ => {}
                    }
                    ev.push(Ev { t: e.t, what: Do::Msg(m) });
                }
            }
        }
        if notes.is_empty() {
            continue;
        }
        let drums = any_drums;
        if !drums {
            slurs(&mut notes, song, ped);
        }
        if human {
            humanise(&mut notes, song, ch, drums);
        }
        let (places, low) = if drums { (vec![None; notes.len()], vec![]) } else { fingers(&notes) };
        for (n, place) in notes.iter().zip(places) {
            let dur = (n.off - n.on).max(0.0) as f32;
            ev.push(Ev { t: n.on, what: Do::On { key: n.key, vel: n.vel, dur, from: n.from, place } });
            ev.push(Ev { t: n.off.max(n.on + 0.01), what: Do::Off(n.key) });
        }
        // on the same instant: controllers, then the ends, then the beginnings
        let rank = |d: &Do| match d {
            Do::Msg(_) => 0,
            Do::Off(_) => 1,
            Do::On { .. } => 2,
        };
        ev.sort_by(|a, b| a.t.total_cmp(&b.t).then(rank(&a.what).cmp(&rank(&b.what))));
        parts.push(Part { ch, ev, has_mod: mods, drums, low });
    }
    parts
}

/// The left hand of the guitars, thought out before the first note.
fn fingers(n: &[N]) -> (Vec<Option<Place>>, Vec<(u8, f32)>) {
    let (mut places, mut low) = (vec![None; n.len()], vec![]);
    for prog in 0..128u8 {
        let Some(make) = crate::patch::guitar(prog) else { continue };
        let mut mine: Vec<usize> = (0..n.len()).filter(|&i| n[i].prog == prog).collect();
        if mine.is_empty() {
            continue;
        }
        mine.sort_by(|&a, &b| n[a].on.total_cmp(&n[b].on));
        let least = mine.iter().map(|&i| n[i].key as f32).fold(127.0, f32::min).min(40.0);
        low.push((prog, least));
        let sheet: Vec<Sheet> = mine.iter().map(|&i| Sheet { on: n[i].on, off: n[i].off, key: n[i].key as f32, from: n[i].from.map(f32::from) }).collect();
        for (i, p) in mine.into_iter().zip(finger(&sheet, &tuning(least), make.lead)) {
            places[i] = Some(p);
        }
    }
    (places, low)
}

fn bar_phase(song: &Song, beat: f64) -> (f64, f64) {
    let &(b0, m) = song.meter.iter().rev().find(|m| m.0 <= beat + 1e-6).unwrap_or(&(0.0, 4.0));
    ((beat - b0 + 1e-6).rem_euclid(m), m)
}

fn slurs(n: &mut [N], song: &Song, ped: bool) {
    let mut taken = vec![false; n.len()];
    for i in 1..n.len() {
        let j = join_of(n[i].prog);
        if j == Join::No || ped && j == Join::Fret {
            continue;
        }
        let mut best: Option<(i32, usize)> = None;
        for p in (0..i).rev().take(24) {
            let gap = n[i].on - n[p].off;
            let iv = (n[i].key as i32 - n[p].key as i32).abs();
            let ok = match j {
                // notes that begin together are a chord, not a line
                Join::Slur => gap > -0.12 && gap < 0.035 && iv <= 12,
                _ => gap > -0.10 && gap < -0.012 && iv <= 4,
            };
            if ok && !taken[p] && iv > 0 && n[i].on - n[p].on > 0.055 && n[p].prog == n[i].prog && best.map_or(true, |b| iv < b.0) {
                best = Some((iv, p));
            }
        }
        if let Some((_, p)) = best {
            // notes that only touch: a player still articulates the strong beats
            let touching = (n[i].on - n[p].off).abs() < 0.004;
            if touching && j == Join::Slur && bar_phase(song, n[i].beat).0 < 0.02 {
                continue;
            }
            taken[p] = true;
            n[i].from = Some(n[p].key);
            n[p].off = n[p].off.max(n[i].on + 0.004);
        }
    }
}

fn humanise(n: &mut [N], song: &Song, ch: u8, drums: bool) {
    let mut rng = Rng::new(ch as u32 * 77 + 5);
    let on_grid = n.iter().filter(|x| (x.beat * 24.0 - (x.beat * 24.0).round()).abs() < 0.02).count();
    let quantised = on_grid as f32 > 0.9 * n.len() as f32;
    let mean = n.iter().map(|x| x.vel).sum::<f32>() / n.len() as f32;
    let var = n.iter().map(|x| (x.vel - mean).powi(2)).sum::<f32>() / n.len() as f32;
    let flat = var.sqrt() < 0.025;
    let mut drift = 0.0f64;
    let mut i = 0;
    while i < n.len() {
        // everything that begins together
        let mut j = i + 1;
        while j < n.len() && n[j].on - n[i].on < 0.004 {
            j += 1;
        }
        let (ph, bar) = bar_phase(song, n[i].beat);
        if quantised {
            drift = drift * 0.85 + rng.gauss() as f64 * if drums { 0.0009 } else { 0.0018 };
        }
        let strum = matches!(n[i].prog, 24..=30 | 105..=107 | 46) && !drums && j - i >= 3 && quantised;
        let down = ph.fract() < 0.05;
        let mut order: Vec<usize> = (i..j).collect();
        order.sort_by_key(|&k| if down { n[k].key as i32 } else { -(n[k].key as i32) });
        let top = (i..j).map(|k| n[k].key).max().unwrap();
        for (r, &k) in order.iter().enumerate() {
            let x = &mut n[k];
            let mut d = if quantised { drift + rng.gauss() as f64 * if drums { 0.0008 } else { 0.0016 } } else { 0.0 };
            // whoever doubles a guitar is never so exact
            if matches!(x.prog, 26..=30) && !drums {
                d *= 2.2;
            }
            if strum {
                d += r as f64 * if x.prog == 46 { 0.022 } else { 0.008 };
            }
            // a slurred note keeps its order with the one before
            x.on = (x.on + d).max(0.0);
            x.off = (x.off + d.min(0.004)).max(x.on + 0.015);
            let mut a = rng.gauss() * if quantised || flat { 0.022 } else { 0.0 };
            if flat {
                let beat = ph.rem_euclid(1.0);
                a += if ph < 0.05 {
                    0.07
                } else if (ph - bar / 2.0).abs() < 0.05 {
                    0.035
                } else if beat < 0.05 || beat > 0.95 {
                    0.0
                } else {
                    -0.05
                };
                if !drums {
                    // the tune over the chord, and phrases that grow and fall every four bars
                    a += if j - i > 1 && x.key != top { -0.06 } else { 0.0 };
                    a += 0.05 * ((x.beat / (bar * 4.0)).fract() as f32 * std::f32::consts::PI).sin() - 0.02;
                }
            }
            x.vel = (x.vel + a).clamp(0.03, 1.0);
        }
        i = j;
    }
}
