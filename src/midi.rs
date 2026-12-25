//! Standard MIDI files: formats 0, 1 and 2, tempo map, running status, SMPTE time and SysEx.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Msg {
    On(u8, u8),
    Off(u8),
    Cc(u8, u8),
    Prog(u8),
    /// -1..1
    Bend(f32),
    Press(u8),
    PolyPress(u8, u8),
    /// GS: this channel is a drum part (or stops being it)
    Drums(bool),
    Reset,
}
#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub t: f64,
    pub beat: f64,
    pub ch: u8,
    pub msg: Msg,
}
pub struct Song {
    pub events: Vec<Event>,
    /// beats per bar in force from each beat
    pub meter: Vec<(f64, f64)>,
    /// GS: the kind of reverb that the file asks for (rooms 1 to 3, halls 1 and 2, plate)
    pub room: Option<u8>,
}

struct Rd<'a>(&'a [u8]);
impl<'a> Rd<'a> {
    fn u8(&mut self) -> Option<u8> {
        let (&a, r) = self.0.split_first()?;
        self.0 = r;
        Some(a)
    }
    fn take(&mut self, n: usize) -> &'a [u8] {
        let (a, r) = self.0.split_at(n.min(self.0.len()));
        self.0 = r;
        a
    }
    fn be(&mut self, n: usize) -> Option<u32> {
        (0..n).try_fold(0u32, |v, _| Some(v << 8 | self.u8()? as u32))
    }
    fn var(&mut self) -> Option<u32> {
        let mut v = 0;
        for _ in 0..4 {
            let b = self.u8()?;
            v = v << 7 | (b & 127) as u32;
            if b < 128 {
                break;
            }
        }
        Some(v)
    }
}

pub fn parse(data: &[u8]) -> Result<Song, String> {
    // a RIFF wrapper (.rmi), or garbage before the header
    let start = data.windows(4).take(4096).position(|w| w == b"MThd").ok_or("not a MIDI file (no MThd header)")?;
    let mut r = Rd(&data[start + 4..]);
    let cut = "the header is cut";
    let len = r.be(4).ok_or(cut)? as usize;
    let mut h = Rd(r.take(len));
    let format = h.be(2).ok_or(cut)?;
    let _tracks = h.be(2).ok_or(cut)?;
    let div = h.be(2).ok_or(cut)?;
    if div == 0 {
        return Err("the time division is zero".into());
    }
    enum Raw {
        M(u8, Msg),
        Tempo(f64),
        Meter(f64),
    }
    let mut raw: Vec<(u64, usize, Raw)> = vec![];
    let mut room = None;
    let mut offset = 0u64;
    let mut n = 0;
    while r.0.len() >= 8 {
        let id = r.take(4);
        let len = r.be(4).unwrap_or(0) as usize;
        let body = r.take(len);
        if id != b"MTrk" {
            continue;
        }
        let mut k = Rd(body);
        let (mut tick, mut status) = (offset, 0u8);
        // a cut or broken track is played up to where it can be read
        let _ = (|| -> Option<()> {
            loop {
                tick += k.var()? as u64;
                let mut b = k.u8()?;
                let mut first = None;
                if b < 128 {
                    if status == 0 {
                        return None;
                    }
                    first = Some(b);
                    b = status;
                }
                let ch = b & 15;
                let mut arg = |k: &mut Rd| first.take().or_else(|| k.u8()).map(|v| v & 127);
                match b {
                    0xFF => {
                        let ty = k.u8()?;
                        let len = k.var()? as usize;
                        let d = k.take(len);
                        match (ty, d) {
                            (0x51, [a, b, c, ..]) => {
                                let us = (*a as u32) << 16 | (*b as u32) << 8 | *c as u32;
                                raw.push((tick, n, Raw::Tempo(us.max(1) as f64 / 1e6)));
                            }
                            (0x58, [num, den, ..]) => {
                                let q = *num as f64 * 4.0 / (1u32 << (*den).min(8)) as f64;
                                raw.push((tick, n, Raw::Meter(q.max(0.25))));
                            }
                            (0x2F, _) => return None,
                            _ => {}
                        }
                    }
                    0xF0 | 0xF7 => {
                        let len = k.var()? as usize;
                        let d = k.take(len);
                        match d {
                            [0x7E, _, 9, 1 | 3, ..] | [0x41, _, 0x42, 0x12, 0x40, 0, 0x7F, 0, ..] | [0x43, _, 0x4C, 0, 0, 0x7E, 0, ..] => {
                                (0..16).for_each(|c| raw.push((tick, n, Raw::M(c, Msg::Reset))))
                            }
                            [0x41, _, 0x42, 0x12, 0x40, p, 0x15, v, ..] if p & 0xF0 == 0x10 => {
                                let c = match p & 15 {
                                    0 => 9,
                                    x if x <= 9 => x - 1,
                                    x => x,
                                };
                                raw.push((tick, n, Raw::M(c, Msg::Drums(*v != 0))));
                            }
                            [0x41, _, 0x42, 0x12, 0x40, 1, 0x30, v @ 0..=5, ..] => room = Some(*v),
                            _ => {}
                        }
                    }
                    0x80..=0xEF => {
                        status = b;
                        let a = arg(&mut k)?;
                        let msg = match b >> 4 {
                            8 => {
                                arg(&mut k)?;
                                Msg::Off(a)
                            }
                            9 => match arg(&mut k)? {
                                0 => Msg::Off(a),
                                v => Msg::On(a, v),
                            },
                            10 => Msg::PolyPress(a, arg(&mut k)?),
                            11 => Msg::Cc(a, arg(&mut k)?),
                            12 => Msg::Prog(a),
                            13 => Msg::Press(a),
                            _ => Msg::Bend((((arg(&mut k)? as i32) << 7 | a as i32) - 8192) as f32 / 8192.0),
                        };
                        raw.push((tick, n, Raw::M(ch, msg)));
                    }
                    _ => {}
                }
            }
        })();
        n += 1;
        if format == 2 {
            offset = tick; // its tracks are independent patterns: one after another
        }
    }
    if n == 0 {
        return Err("it has no tracks".into());
    }
    raw.sort_by_key(|e| (e.0, e.1));
    let smpte = div & 0x8000 != 0;
    let (per_beat, fixed) = if smpte {
        let fps = match 256 - (div >> 8) {
            29 => 29.97,
            f => f as f64,
        };
        let tps = fps * (div & 255).max(1) as f64;
        (tps / 2.0, 0.5)
    } else {
        (div as f64, 0.0)
    };
    let (mut t, mut last, mut spb) = (0.0, 0u64, 0.5);
    let mut song = Song { events: vec![], meter: vec![(0.0, 4.0)], room };
    for (tick, _, e) in raw {
        t += (tick - last) as f64 / per_beat * spb;
        last = tick;
        let beat = tick as f64 / per_beat;
        match e {
            Raw::M(ch, msg) => song.events.push(Event { t, beat, ch, msg }),
            Raw::Tempo(s) if !smpte => spb = s,
            Raw::Meter(m) => song.meter.push((beat, m)),
            _ => {}
        }
        if smpte {
            spb = fixed;
        }
    }
    Ok(song)
}

/// Writes MIDI files; the examples and the tests use it.
#[derive(Default)]
pub struct Writer {
    ev: Vec<(u32, u32, Vec<u8>)>,
}
impl Writer {
    pub const TPQ: u32 = 480;
    pub fn at(&mut self, beat: f64, bytes: &[u8]) {
        let n = self.ev.len() as u32;
        self.ev.push(((beat * Self::TPQ as f64).round().max(0.0) as u32, n + 1_000_000, bytes.to_vec()));
    }
    pub fn note(&mut self, ch: u8, beat: f64, dur: f64, key: u8, vel: u8) {
        self.at(beat, &[0x90 | ch, key, vel]);
        self.at(beat + dur, &[0x80 | ch, key, 0]);
        let n = self.ev.len();
        self.ev[n - 1].1 -= 1_000_000; // on the same tick, a note ends before another begins
    }
    pub fn cc(&mut self, ch: u8, beat: f64, c: u8, v: u8) {
        self.at(beat, &[0xB0 | ch, c, v]);
    }
    pub fn prog(&mut self, ch: u8, p: u8) {
        self.at(0.0, &[0xC0 | ch, p]);
    }
    pub fn bend(&mut self, ch: u8, beat: f64, v: f64) {
        let b = ((v * 8192.0) as i32 + 8192).clamp(0, 16383);
        self.at(beat, &[0xE0 | ch, (b & 127) as u8, (b >> 7) as u8]);
    }
    pub fn tempo(&mut self, beat: f64, bpm: f64) {
        let us = (60e6 / bpm) as u32;
        self.at(beat, &[0xFF, 0x51, 3, (us >> 16) as u8, (us >> 8) as u8, us as u8]);
    }
    pub fn meter(&mut self, num: u8, den_pow: u8) {
        self.at(0.0, &[0xFF, 0x58, 4, num, den_pow, 24, 8]);
    }
    pub fn finish(mut self) -> Vec<u8> {
        self.ev.sort_by_key(|e| (e.0, e.1));
        let mut b = vec![];
        let mut last = 0;
        for (t, _, m) in self.ev {
            let d = t - last;
            last = t;
            for s in [21, 14, 7] {
                if d >> s > 0 {
                    b.push((d >> s & 127) as u8 | 128);
                }
            }
            b.push((d & 127) as u8);
            b.extend(m);
        }
        b.extend([0, 0xFF, 0x2F, 0]);
        let mut o = b"MThd\0\0\0\x06\0\0\0\x01".to_vec();
        o.extend((Self::TPQ as u16).to_be_bytes());
        o.extend(b"MTrk");
        o.extend((b.len() as u32).to_be_bytes());
        o.extend(b);
        o
    }
}
