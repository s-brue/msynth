//! The studio: every part on its own thread, the room, the echo and the master.

use crate::channel::Channel;
use crate::dsp::*;
use crate::fx::*;
use crate::midi::Song;
use crate::perform;

#[derive(Clone)]
pub struct Options {
    pub human: bool,
    pub room: Option<RoomP>,
    /// nobody asked for a room: a band with drums is recorded in a studio, and not in a hall
    pub auto_room: bool,
    pub room_amount: f32,
    /// effects per channel (1..16), and of the master (0)
    pub fx: Vec<(u8, String)>,
    pub delay: (f32, f32),
    /// average loudness that is looked for, in dBFS; None leaves the level as it is
    pub loud: Option<f32>,
    /// nobody asked for a level: dance music is mastered louder
    pub auto_loud: bool,
    /// voices that may sound at once in the whole song
    pub voices: usize,
    pub only: Vec<u8>,
    pub max_secs: Option<f64>,
}
impl Default for Options {
    fn default() -> Self {
        Options { human: true, room: Some(HALL), auto_room: true, room_amount: 1.0, fx: vec![], delay: (380.0, 0.35), loud: Some(-16.0), auto_loud: true, voices: 256, only: vec![], max_secs: None }
    }
}
pub const HALL: RoomP = RoomP { t60: 2.1, size: 1.0, pre_ms: 22.0, damp: 4800.0, early: 0.6 };
/// The live room of a studio.
pub const BAND: RoomP = RoomP { t60: 0.62, size: 0.5, pre_ms: 9.0, damp: 5200.0, early: 1.0 };
pub fn room(name: &str) -> Option<RoomP> {
    Some(match name {
        "studio" => RoomP { t60: 0.45, size: 0.35, pre_ms: 4.0, damp: 6500.0, early: 1.0 },
        "room" => RoomP { t60: 0.9, size: 0.55, pre_ms: 8.0, damp: 5500.0, early: 0.9 },
        "band" => BAND,
        "hall" => HALL,
        "plate" => RoomP { t60: 1.8, size: 0.6, pre_ms: 2.0, damp: 9000.0, early: 0.0 },
        "church" => RoomP { t60: 5.0, size: 1.8, pre_ms: 40.0, damp: 3300.0, early: 0.4 },
        _ => return None,
    })
}

pub fn render(song: &Song, o: &Options) -> (Vec<f32>, Vec<f32>) {
    let parts = perform::perform(song, o.human);
    let band = parts.iter().any(|p| p.drums) && song.events.iter().any(|e| matches!(e.msg, crate::midi::Msg::Prog(26..=39)));
    let drum_parts: Vec<u8> = parts.iter().filter(|p| p.drums).map(|p| p.ch).collect();
    let room = match song.room {
        // the file asks for one, with the names of GS
        Some(m) if o.auto_room && o.room.is_some() => room(["studio", "room", "band", "hall", "church", "plate"][m.min(5) as usize]),
        _ if o.auto_room && o.room.is_some() && band => Some(BAND),
        _ => o.room,
    };
    // if the file places its instruments, it is respected; if everything is in the middle, they are placed
    let placed = song.events.iter().any(|e| matches!(e.msg, crate::midi::Msg::Cc(10, v) if v != 64));
    let several = parts.len() > 2;
    let mut chans: Vec<Channel> = parts
        .into_iter()
        .filter(|p| o.only.is_empty() || o.only.contains(&(p.ch + 1)))
        .map(|p| {
            let user: Vec<String> = o.fx.iter().filter(|f| f.0 == p.ch + 1).map(|f| f.1.clone()).collect();
            Channel::new(p, (!user.is_empty()).then_some(user), several && !placed)
        })
        .collect();
    let end = song.events.last().map_or(0.0, |e| e.t);
    let mut rev = room.map(Reverb::new);
    let tail = room.map_or(0.3, |r| r.t60 as f64 * 1.1 + 0.3);
    let mut echo = Delay::new(o.delay.0, o.delay.1, 1.0, true);
    const CHUNK: usize = BLK * 750; // half a second
    let (mut l, mut r): (Vec<f32>, Vec<f32>) = (vec![], vec![]);
    let limit_t = o.max_secs.unwrap_or(end + 20.0);
    let mut extra = None;
    loop {
        let t0 = l.len() as f64 / SR as f64;
        if t0 >= limit_t || extra.map_or(false, |x| t0 >= x) {
            break;
        }
        share(&mut chans, o.voices);
        // (dry left, dry right, room left, room right, echo)
        let outs: Vec<[Vec<f32>; 5]> = std::thread::scope(|s| {
            let hs: Vec<_> = chans
                .iter_mut()
                .map(|c| {
                    s.spawn(move || {
                        let mut v = [vec![0.0; CHUNK], vec![0.0; CHUNK], vec![0.0; CHUNK], vec![0.0; CHUNK], vec![0.0; CHUNK]];
                        if c.finished() && c.idle() {
                            return v;
                        }
                        for b in 0..CHUNK / BLK {
                            let k = b * BLK..(b + 1) * BLK;
                            let [dl, dr, rl, rr, e] = &mut v;
                            let (a, b) = (&mut dl[k.clone()], &mut dr[k.clone()]);
                            c.render(t0 + (k.start as f64) / SR as f64, a, b);
                            let (s, ec) = (c.send * c.room, c.echo);
                            for (i, j) in k.enumerate() {
                                rl[j] = a[i] * s;
                                rr[j] = b[i] * s;
                                e[j] = (a[i] + b[i]) * 0.5 * ec;
                            }
                        }
                        v
                    })
                })
                .collect();
            hs.into_iter().map(|h| h.join().expect("a part has failed")).collect()
        });
        let mut m = [vec![0.0f32; CHUNK], vec![0.0; CHUNK], vec![0.0; CHUNK], vec![0.0; CHUNK], vec![0.0; CHUNK]];
        for o in &outs {
            for (a, b) in m.iter_mut().zip(o) {
                a.iter_mut().zip(b).for_each(|(x, y)| *x += y);
            }
        }
        let [mut dl, mut dr, mut rl, mut rr, e] = m;
        for i in 0..CHUNK {
            let (a, b) = echo.wet(e[i], 0.0);
            dl[i] += a * 0.7;
            dr[i] += b * 0.7;
            rl[i] += a * 0.2;
            rr[i] += b * 0.2;
        }
        if let Some(v) = &mut rev {
            v.run(&mut rl, &mut rr);
            for i in 0..CHUNK {
                dl[i] += rl[i] * 0.85 * o.room_amount;
                dr[i] += rr[i] * 0.85 * o.room_amount;
            }
        }
        l.append(&mut dl);
        r.append(&mut dr);
        if extra.is_none() && chans.iter().all(|c| c.finished()) {
            extra = Some(l.len() as f64 / SR as f64 + tail);
        }
    }
    let mut o = o.clone();
    let floor = |ch: u8| song.events.iter().any(|e| e.ch == ch && matches!(e.msg, crate::midi::Msg::Prog(24..=31)));
    if o.auto_loud && o.loud.is_some() && drum_parts.iter().any(|&c| floor(c)) {
        o.loud = Some(-11.5);
    } else if o.auto_loud && o.loud.is_some() && !drum_parts.is_empty() && song.events.iter().any(|e| !drum_parts.contains(&e.ch) && matches!(e.msg, crate::midi::Msg::Prog(30))) {
        // and a band with a wall of guitars, half way
        o.loud = Some(-13.0);
    }
    master(&mut l, &mut r, &o);
    (l, r)
}

/// Splits the voices for the next half second: each part keeps what it uses while there are enough, and if there are not,
/// the ones that will be missed the least give theirs up.
fn share(c: &mut [Channel], most: usize) {
    let used: usize = c.iter().map(Channel::voices).sum();
    let n = c.len().max(1);
    if used <= most {
        let free = (most - used) / n;
        c.iter_mut().for_each(|c| c.limit = c.voices() + free.max(1));
    } else {
        let need: f32 = c.iter().map(|c| c.voices() as f32 / c.weight()).sum();
        let over = (used - most) as f32;
        c.iter_mut().for_each(|c| c.limit = c.voices().saturating_sub((over * c.voices() as f32 / c.weight() / need).ceil() as usize).max(1));
    }
}

/// Loudness of what sounds, leaving out the silences (close to EBU R128, without its weighting curve).
pub fn loudness(l: &[f32], r: &[f32]) -> f32 {
    let mut lp = [Biquad::hp(60.0, 0.6), Biquad::hp(60.0, 0.6)];
    let mut sh = [Biquad::shelf(1700.0, 4.0, true); 2];
    let n = (SR * 0.4) as usize;
    let e: Vec<f32> = l
        .chunks(n)
        .zip(r.chunks(n))
        .map(|(a, b)| {
            let mut s = 0.0;
            for i in 0..a.len() {
                let (x, y) = (sh[0].tick(lp[0].tick(a[i])), sh[1].tick(lp[1].tick(b[i])));
                s += x * x + y * y;
            }
            s / (2 * a.len()) as f32
        })
        .collect();
    let avg = |v: &[f32], th: f32| {
        let k: Vec<f32> = v.iter().copied().filter(|&x| x > th).collect();
        k.iter().sum::<f32>() / k.len().max(1) as f32
    };
    let m = avg(&e, 1e-7);
    10.0 * avg(&e, m * 0.1).max(1e-12).log10()
}

fn master(l: &mut Vec<f32>, r: &mut Vec<f32>, o: &Options) {
    let mut user: Vec<Box<dyn Effect>> = o.fx.iter().filter(|f| f.0 == 0).filter_map(|f| parse(&f.1).ok()).collect();
    // something that goes wrong in one sample must not take the rest with it
    l.iter_mut().chain(r.iter_mut()).for_each(|x| {
        if !x.is_finite() {
            *x = 0.0
        }
    });
    if let Some(want) = o.loud {
        let g = db((want - loudness(l, r)).clamp(-40.0, 40.0));
        l.iter_mut().chain(r.iter_mut()).for_each(|x| *x *= g);
        // glue: it moves one or two dB, no more
        let mut c = Comp::new(want + 1.0, 1.7, 25.0, 180.0, 0.5);
        for (a, b) in l.chunks_mut(BLK).zip(r.chunks_mut(BLK)) {
            c.run(a, b);
        }
    }
    for (a, b) in l.chunks_mut(BLK).zip(r.chunks_mut(BLK)) {
        for e in &mut user {
            e.run(a, b);
        }
    }
    limit(l, r, 0.93);
    // what is left at the end below -80 dB is not music
    let last = (0..l.len()).rev().find(|&i| l[i].abs().max(r[i].abs()) > 1e-4).unwrap_or(0);
    let keep = (last + SR as usize / 10).min(l.len());
    l.truncate(keep);
    r.truncate(keep);
    let n = (SR as usize / 20).min(keep);
    for i in 0..n {
        let g = i as f32 / n as f32;
        l[keep - 1 - i] *= g;
        r[keep - 1 - i] *= g;
    }
}
