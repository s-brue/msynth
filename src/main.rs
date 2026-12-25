use msynth::dsp::{midi_hz, pitch, SR};
use msynth::engine::Note;
use msynth::midi::{self, Writer};
use msynth::mix::{self, Options};
use msynth::{fx, patch, wav};
use std::io::Write;
use std::process::{exit, Command, Stdio};

const HELP: &str = "msynth: plays MIDI files with physical models of the instruments. No samples.

  msynth song.mid                 plays it (with pw-play, paplay, aplay, ffplay or mpv)
  msynth song.mid out.wav         writes it, 48 kHz and 24 bits; - writes to the standard output

  --reverb NAME[:AMOUNT]   studio, band, room, hall, plate, church, off
  --delay MS[:FEEDBACK]    the echo that controller 94 sends to (380:0.35)
  --fx WHERE EFFECT        puts an effect; WHERE is a channel 1-16, or master. It can be repeated:
                           they go in order, and take the place of the ones of the instrument
  --exact                  plays the file as written, without the touch of a player
  --loudness DB            average level (-16, -11.5 with dance drums); off leaves the level of the file
  --only 1,2,10            only those channels
  --voices 256             how many may sound at once; if there are more, the least missed fade out
  --seconds N              only the beginning
  --list                   the instruments
  --audition DIR           a short WAV of each instrument and of the drums

Effects (every knob is optional):
  amp:model=clean|tweed|plexi|lead|modern|bass,gain=0-10,bass=,mid=,treble=,master=,feel=0-1
      head=circuit|measured   the tubes one by one, or as the amplifier was measured from outside
      cab=1-16|alt|v30|v30-air|dv77|g12f|mix|none|FILE.wav   the speaker
  ir:name=spring|1-16|v30|...,mix=,ms=   ir:file=FILE.wav,mix=,ms=   (an impulse response over anything)
  drive:gain=,tone=   fuzz:gain=,tone=   comp:threshold=,ratio=,attack=,release=,gain=
  dirt:drive=dB,low=Hz,tone=Hz,mix=   crush:bits=,rate=Hz,mix=   punch:attack=dB,sustain=dB
  gate:ms=,low=Hz,tone=Hz,mix=   (the cut reverb of the snares of the eighties)
  smash:threshold=,ratio=,release=,gain=,low=Hz,mix=   (parallel compression)   clip:gain=,top=,out= (dB)
  eq:lowcut=,bass=,mid=,freq=,treble=    delay:ms=,feedback=,mix=,pingpong=1
  chorus:rate=,depth=,mix=   flanger:rate=,depth=,mix=,feedback=   phaser:rate=,mix=,feedback=
  tape:top=dB   tremolo:rate=,depth=   leslie:drive=,fast=0|1   wah:sens=

  msynth blues.mid out.wav --fx 1 drive:gain=4 --fx 1 amp:model=tweed,gain=7 --fx 1 delay:ms=420
";

fn die(m: impl std::fmt::Display) -> ! {
    eprintln!("msynth: {m}");
    exit(1)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut o = Options::default();
    let mut files = vec![];
    let mut i = 0;
    let next = |i: &mut usize| -> String {
        *i += 1;
        args.get(*i).cloned().unwrap_or_else(|| die(format!("{} needs something after it", args[*i - 1])))
    };
    fn num<T: std::str::FromStr>(s: &str) -> T {
        s.parse().unwrap_or_else(|_| die(format!("{s}: it is not a valid number")))
    }
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => return print!("{HELP}"),
            "-V" | "--version" => return println!("msynth {}", env!("CARGO_PKG_VERSION")),
            "--list" => {
                for (i, n) in patch::NAMES.iter().enumerate() {
                    match i.checked_sub(128) {
                        Some(j) => println!("{:3}  {n} (bank {})", patch::BANKS[j].0 + 1, patch::BANKS[j].1),
                        None => println!("{:3}  {n}", i + 1),
                    }
                }
                return;
            }
            "--reverb" => {
                let v = next(&mut i);
                let (n, a) = v.split_once(':').unwrap_or((&v, "1"));
                o.auto_room = false;
                o.room = if n == "off" { None } else { Some(mix::room(n).unwrap_or_else(|| die(format!("reverb {n}: there are studio, band, room, hall, plate, church and off")))) };
                o.room_amount = num(a);
            }
            "--delay" => {
                let v = next(&mut i);
                let (a, b) = v.split_once(':').unwrap_or((&v, "0.35"));
                o.delay = (num(a), num(b));
            }
            "--fx" => {
                let w = next(&mut i);
                let e = next(&mut i);
                let ch = if w == "master" { 0 } else { num::<u8>(&w) };
                if ch > 16 || (ch == 0 && w != "master") {
                    die(format!("--fx {w}: it has to be a channel from 1 to 16, or master"));
                }
                if let Err(m) = fx::parse(&e) {
                    die(m);
                }
                o.fx.push((ch, e));
            }
            "--exact" => o.human = false,
            "--loudness" => {
                o.auto_loud = false;
                let v = next(&mut i);
                o.loud = if v == "off" { None } else { Some(num(&v)) };
            }
            "--only" => o.only = next(&mut i).split(',').map(num).collect(),
            "--voices" => o.voices = next(&mut i).parse().unwrap_or_else(|_| die("--voices needs a number")),
            "--seconds" => o.max_secs = Some(num(&next(&mut i))),
            "--audition" => return audition(&next(&mut i)),
            "--levels" => return levels(),
            "--check" => return check(),
            a if a.starts_with("--") => die(format!("{a}: unknown option; --help shows the ones there are")),
            a => files.push(a.to_string()),
        }
        i += 1;
    }
    let Some(input) = files.first() else { return print!("{HELP}") };
    let data = std::fs::read(input).unwrap_or_else(|e| die(format!("{input}: {e}")));
    let song = midi::parse(&data).unwrap_or_else(|e| die(format!("{input}: {e}")));
    let t = std::time::Instant::now();
    let (l, r) = mix::render(&song, &o);
    let secs = l.len() as f32 / SR;
    if l.len() < 10 {
        die(format!("{input}: there is nothing to play in it"));
    }
    let took = t.elapsed().as_secs_f32();
    let w = wav::wav(&l, &r, SR as u32);
    match files.get(1).map(String::as_str) {
        Some("-") => {
            let _ = std::io::stdout().write_all(&w);
        }
        Some(out) => {
            std::fs::write(out, w).unwrap_or_else(|e| die(format!("{out}: {e}")));
            eprintln!("{out}: {}:{:02} of music in {took:.1} s", secs as u32 / 60, secs as u32 % 60);
        }
        None => play(&w),
    }
}

fn play(w: &[u8]) {
    let players: [&[&str]; 5] = [&["pw-play", "-"], &["paplay"], &["aplay", "-q"], &["ffplay", "-nodisp", "-autoexit", "-loglevel", "error", "-"], &["mpv", "--really-quiet", "-"]];
    for p in players {
        // pw-play reads from a file better than from a pipe
        let tmp = std::env::temp_dir().join(format!("msynth-{}.wav", std::process::id()));
        let piped = p[0] != "pw-play";
        let mut c = Command::new(p[0]);
        if piped {
            c.args(&p[1..]).stdin(Stdio::piped());
        } else {
            if std::fs::write(&tmp, w).is_err() {
                continue;
            }
            c.arg(&tmp);
        }
        let ok = c.spawn().ok().map(|mut k| {
            if let Some(mut s) = k.stdin.take() {
                let _ = s.write_all(w);
            }
            k.wait().map_or(false, |s| s.success())
        });
        let _ = std::fs::remove_file(&tmp);
        if ok == Some(true) {
            return;
        }
    }
    die("I have not found how to play it here (pw-play, paplay, aplay, ffplay, mpv). Give a second name to write a WAV");
}

/// Does the 128 programs at once, one per core, and gives the results in order.
fn each<T: Send>(list: Vec<u8>, f: impl Fn(u8) -> T + Sync) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out: Vec<std::sync::Mutex<Option<T>>> = list.iter().map(|_| Default::default()).collect();
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get()).min(list.len());
    std::thread::scope(|s| {
        for _ in 0..cores {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(&p) = list.get(i) else { break };
                let v = f(p);
                *out[i].lock().unwrap() = Some(v);
            });
        }
    });
    out.into_iter().map(|m| m.into_inner().unwrap().unwrap()).collect()
}

/// Comfortable range of each instrument, to try it and to measure it.
fn range(p: u8) -> (u8, u8) {
    match p {
        9 => (79, 103), 10 | 8 => (60, 96), 13 => (65, 100), 11 => (53, 84), 12 => (45, 90), 14 => (60, 77), 32..=39 | 128 | 129 | 131 | 138 => (28, 55), 135 | 136 => (38, 80), 40 | 110 => (55, 96), 41 => (48, 84), 42 => (36, 72), 43 => (28, 55), 47 => (40, 57),
        56 | 59 => (54, 84), 57 => (40, 72), 58 => (28, 55), 60 => (41, 77), 61 => (45, 82), 64 => (56, 87), 65 => (49, 80), 66 => (44, 75), 67 => (36, 68), 68 => (58, 89), 69 => (52, 81), 70 => (34, 67), 71 => (50, 91),
        72 => (74, 102), 73 => (60, 93), 74 => (72, 96), 75 => (60, 96), 76 => (55, 84), 77 => (55, 84), 78 => (72, 98), 79 => (67, 91), 24..=31 => (40, 79), 22 => (60, 91), 109 | 111 => (60, 81), 112 => (72, 96), 116 => (40, 60),
        _ => (40, 84),
    }
}
fn phrase(p: u8, ch: u8, vel: u8) -> Vec<u8> {
    let (lo, hi) = range(p);
    let c = ((lo as u32 * 11 + hi as u32 * 9) / 20) as u8;
    let mut w = Writer::default();
    w.tempo(0.0, 96.0);
    if p > 127 {
        let (prog, bank) = patch::BANKS[p as usize - 128];
        w.cc(ch, 0.0, 0, bank);
        w.prog(ch, prog);
    } else {
        w.prog(ch, p);
    }
    let mut t = 0.0;
    for (d, k) in [(0.5, 0), (0.5, 4), (0.5, 7), (0.5, 12), (1.0, 11), (0.5, 7), (0.5, 9), (2.0, 7)] {
        w.note(ch, t, d, c + k, vel);
        t += d;
    }
    for k in [0, 4, 7, 12] {
        w.note(ch, t + 0.25, 2.5, c + k, vel - 8);
    }
    w.finish()
}
fn audition(dir: &str) {
    std::fs::create_dir_all(dir).unwrap_or_else(|e| die(format!("{dir}: {e}")));
    let save = |name: String, mid: Vec<u8>| {
        let (l, r) = mix::render(&midi::parse(&mid).unwrap(), &Options::default());
        let f = format!("{dir}/{name}.wav");
        std::fs::write(&f, wav::wav(&l, &r, SR as u32)).unwrap_or_else(|e| die(format!("{f}: {e}")));
    };
    each((0..patch::NAMES.len() as u8).collect(), |p| save(format!("{:03}-{}", p + 1, patch::NAMES[p as usize].to_lowercase().replace(' ', "-")), phrase(p, 0, 92)));
    for (kit, name) in [(0, "standard"), (8, "room"), (16, "power"), (24, "electronic"), (25, "tr808"), (26, "breaks"), (30, "rave"), (31, "midnight"), (32, "jazz"), (40, "brush"), (48, "orchestra")] {
        let mut w = Writer::default();
        w.prog(9, kit);
        for b in 0..16 {
            let t = b as f64 * 0.5;
            w.note(9, t, 0.1, if b % 8 == 7 { 46 } else { 42 }, if b % 2 == 0 { 96 } else { 66 });
            if b % 8 == 0 || b % 8 == 5 {
                w.note(9, t, 0.1, 36, 110);
            }
            if b % 4 == 2 {
                w.note(9, t, 0.1, 38, 108);
            }
        }
        for (i, k) in (27..=87).enumerate() {
            w.note(9, 9.0 + i as f64 * 0.75, 0.1, k, 100);
        }
        save(format!("drums-{kit:02}-{name}"), w.finish());
    }
    eprintln!("{dir}: {} instruments and 10 drum kits", patch::NAMES.len());
}

/// Writes src/trim.rs: how much each program has to go up or down to be as loud as the rest.
fn levels() {
    let o = Options { room: None, loud: None, human: false, ..Options::default() };
    let v: Vec<f32> = each((0..patch::NAMES.len() as u8).collect(), |p| {
            let (l, r) = mix::render(&midi::parse(&phrase(p, 0, 92)).unwrap(), &o);
            let bass = if (32..40).contains(&p) || matches!(p, 43 | 58 | 128 | 129 | 131 | 138) { -1.0 } else { 0.0 };
            let g = msynth::trim::TRIM[p as usize] + (-27.0 + bass - mix::loudness(&l, &r));
            (g.clamp(-60.0, 60.0) * 10.0).round() / 10.0
        });
    println!("/// dB that each program needs to be as loud as the others. Written by `msynth --levels`.\npub const TRIM: [f32; {}] = [", v.len());
    v.chunks(16).for_each(|c| println!("    {},", c.iter().map(|x| format!("{x:.1}")).collect::<Vec<_>>().join(", ")));
    println!("];");
}

/// Plays every instrument over its range and measures whether it is in tune.
fn check() {
    let list = (0..112).filter(|p| !matches!(p, 14 | 47 | 55 | 96..=103)).collect();
    let lines = each(list, |p| {
        let (lo, hi) = range(p);
        let mut line = String::new();
        let mut bad = false;
        for j in 0..6 {
            let k = lo + ((hi - lo) as u32 * j / 5) as u8;
            let n = Note { prog: p, key: k as f32, vel: 0.7, dur: 0.2, seed: 5, glide: None };
            let mut e = patch::players(&n).swap_remove(0).e;
            let mut b = vec![0.0; 32 * 900];
            for c in b.chunks_mut(32) {
                e.render(c, &Default::default());
            }
            let win = &b[32 * 400..];
            let (f, q) = pitch(&win[..win.len().min((SR * (8.0 / midi_hz(k as f32)).max(0.1)) as usize)], midi_hz(k as f32));
            let c = (f / midi_hz(k as f32)).log2() * 1200.0;
            let pk = win.iter().fold(0.0f32, |a, x| a.max(x.abs()));
            bad |= c.abs() > 18.0 || q < 0.8 || !(pk > 1e-4);
            line += &format!(" {k}:{c:+.0}c/{q:.2}/{pk:.2}");
        }
        format!("{}{:3} {:22}{line}", if bad { "!! " } else { "   " }, p, patch::NAMES[p as usize])
    });
    println!("{}", lines.join("\n"));
}
