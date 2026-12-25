use msynth::dsp::*;
use msynth::midi::{parse, Writer};
use msynth::mix::{self, Options};
use msynth::perform::{perform, Do};
use msynth::{fx, patch};

fn dry() -> Options {
    Options { room: None, loud: None, human: false, ..Default::default() }
}
fn play(w: Writer, o: &Options) -> (Vec<f32>, Vec<f32>) {
    mix::render(&parse(&w.finish()).unwrap(), o)
}
fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |a, v| a.max(v.abs()))
}
fn hz(x: &[f32], at: f32, guess: f32) -> f32 {
    let i = (at * SR) as usize;
    pitch(&x[i..i + (SR * 0.08) as usize], guess).0
}
fn off(a: f32, b: f32) -> f32 {
    (a / b).log2() * 1200.0
}

/// Every program, at every height and strength: it sounds, it does not blow up, and it ends.
fn extremes(from: u8, to: u8) {
    std::thread::scope(|s| {
        for p in from..to {
            s.spawn(move || {
                let mut w = Writer::default();
                w.prog(0, p);
                for (i, k) in (0..128).step_by(9).enumerate() {
                    w.note(0, i as f64 * 0.5, 0.45, k, if i % 2 == 0 { 127 } else { 1 });
                }
                w.note(0, 8.0, 1.0, 60, 100);
                let song = parse(&w.finish()).unwrap();
                let o = dry();
                let (l, r) = mix::render(&song, &o);
                assert!(l.iter().chain(&r).all(|x| x.is_finite()), "{p}: not finite");
                let m = peak(&l[(4.0 * SR) as usize..]);
                assert!(m > 1e-3, "{p} {}: silent ({m})", patch::NAMES[p as usize]);
                assert!((l.len() as f32) < 22.0 * SR, "{p} {}: it does not end, {} s", patch::NAMES[p as usize], l.len() as f32 / SR);
            });
        }
    });
}
#[test]
fn extremes_a() {
    extremes(0, 32)
}
#[test]
fn extremes_b() {
    extremes(32, 64)
}
#[test]
fn extremes_c() {
    extremes(64, 96)
}
#[test]
fn extremes_d() {
    extremes(96, 128)
}

#[test]
fn all_the_drums_of_all_the_kits() {
    for kit in [0, 8, 16, 24, 25, 32, 40, 48] {
        for k in 27..=87 {
            let mut h = msynth::drums::drum(kit, k, 0.8, 3).unwrap();
            let mut b = [0.0; BLK];
            let mut m = 0.0f32;
            for _ in 0..300 {
                msynth::engine::Engine::render(&mut h.e, &mut b, &Default::default());
                m = m.max(peak(&b));
            }
            assert!(m > 0.01 && m < 8.0, "kit {kit} key {k}: peak {m}");
        }
    }
}

#[test]
fn bends_reach_their_note() {
    // a guitar, a sax, a trumpet, a violin, a harmonica, a synthesizer and a voice
    for p in [27, 65, 56, 40, 22, 81, 52] {
        let mut w = Writer::default();
        w.prog(0, p);
        w.cc(0, 0.0, 101, 0);
        w.cc(0, 0.0, 100, 0);
        w.cc(0, 0.0, 6, 12);
        w.cc(0, 0.0, 1, 1); // a written vibrato, so that the automatic one does not move the measure
        w.note(0, 0.0, 6.0, 64, 90);
        w.bend(0, 2.0, 3.0 / 12.0);
        w.bend(0, 4.0, -2.0 / 12.0);
        let (l, _) = play(w, &dry());
        for (t, semis) in [(0.8, 0.0), (1.7, 3.0), (2.7, -2.0)] {
            let want = midi_hz(64.0 + semis);
            let c = off(hz(&l, t, want), want);
            assert!(c.abs() < 20.0, "program {p}, {semis} semitones: {c:.0} cents off");
        }
    }
}

#[test]
fn slurred_notes_are_in_tune() {
    for p in [40, 56, 65, 71, 73, 57] {
        let mut w = Writer::default();
        w.prog(0, p);
        w.cc(0, 0.0, 1, 1);
        for (i, k) in [60, 64, 67, 72].iter().enumerate() {
            w.note(0, i as f64 * 2.0 + 0.5, 2.04, *k, 90);
        }
        let song = parse(&w.finish()).unwrap();
        let slurs = perform(&song, false)[0].ev.iter().filter(|e| matches!(e.what, Do::On { from: Some(_), .. })).count();
        assert_eq!(slurs, 3);
        let (l, _) = mix::render(&song, &dry());
        for (i, k) in [60, 64, 67, 72].iter().enumerate() {
            let c = off(hz(&l, i as f32 + 1.0, midi_hz(*k as f32)), midi_hz(*k as f32));
            assert!(c.abs() < 20.0, "program {p}, key {k}: {c:.0} cents off");
        }
    }
}

#[test]
fn chords_are_not_slurs() {
    let mut w = Writer::default();
    w.prog(0, 48);
    for k in [60, 64, 67] {
        w.note(0, 0.0, 2.0, k, 80);
    }
    let p = perform(&parse(&w.finish()).unwrap(), true);
    assert!(p[0].ev.iter().all(|e| !matches!(e.what, Do::On { from: Some(_), .. })));
}

#[test]
fn harder_is_louder_and_brighter() {
    for p in [0, 24, 27, 4, 12, 40, 56, 65] {
        let v = |vel| {
            let mut w = Writer::default();
            w.prog(0, p);
            w.note(0, 0.0, 1.5, 60, vel);
            let (l, _) = play(w, &dry());
            let x = &l[..(SR * 0.6) as usize];
            let e = x.iter().map(|x| x * x).sum::<f32>();
            let d = x.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>();
            (e, d / e)
        };
        let (a, b) = (v(40), v(120));
        assert!(b.0 > a.0 * 4.0, "program {p}: loudness {} {}", a.0, b.0);
        assert!(b.1 > a.1 * 1.02, "program {p}: brightness {} {}", a.1, b.1);
    }
}

#[test]
fn the_pedal_holds_and_releases() {
    let level = |ped: bool| {
        let mut w = Writer::default();
        if ped {
            w.cc(0, 0.0, 64, 127);
            w.cc(0, 6.0, 64, 0);
        }
        w.note(0, 0.0, 0.5, 48, 90);
        w.note(0, 9.0, 0.2, 100, 1);
        let (l, _) = play(w, &dry());
        (peak(&l[(1.5 * SR) as usize..(2.0 * SR) as usize]), peak(&l[(4.0 * SR) as usize..(4.3 * SR) as usize]))
    };
    let (yes, no) = (level(true), level(false));
    assert!(yes.0 > no.0 * 20.0, "{yes:?} {no:?}");
    assert!(yes.1 < yes.0 * 0.05, "it goes on after the pedal: {yes:?}");
}

#[test]
fn every_effect_and_model() {
    let noise = |seed| {
        let mut r = Rng::new(seed);
        (0..48000).map(|i| ((i as f32 * 220.0 / SR * 6.2832).sin() + r.bi() * 0.1) * 0.3).collect::<Vec<f32>>()
    };
    let list = [
        "amp", "amp:model=clean,gain=3", "amp:model=tweed,gain=8", "amp:model=lead,gain=10,master=10", "amp:model=bass", "amp:model=modern", "amp:model=modern,gain=10", "amp:gain=0", "amp:model=tweed,head=circuit,gain=10,bass=10", "amp:model=lead,head=circuit,gain=0,treble=0,mid=0,bass=0", "amp:model=modern,head=circuit,gain=10,master=10", "amp:model=plexi,head=measured,cab=none", "amp:cab=dv77", "ir", "ir:name=g12f", "ir:name=15", "amp:cab=7", "amp:model=lead,feel=1,cab=alt", "ir:mix=0.2,ms=300", "drive", "fuzz", "comp", "eq:bass=6,mid=-6,treble=6", "chorus", "flanger", "phaser", "tremolo",
        "leslie", "delay:ms=100,pingpong=1", "wah", "crush", "crush:bits=4,rate=3000", "dirt", "dirt:drive=40,mix=0.5", "smash", "punch:attack=9,sustain=-6", "clip:gain=20", "gate", "gate:ms=650,mix=2",
    ];
    for e in list {
        let mut f = fx::parse(e).unwrap();
        let (mut l, mut r) = (noise(1), noise(2));
        for (a, b) in l.chunks_mut(BLK).zip(r.chunks_mut(BLK)) {
            f.run(a, b);
        }
        let m = peak(&l[4800..]).max(peak(&r[4800..]));
        assert!(l.iter().chain(&r).all(|x| x.is_finite()) && m > 0.03 && m < 4.0, "{e}: peak {m}");
    }
    for bad in ["nothing", "amp:model=x", "amp:volume=3", "delay:ms=abc", "comp:ratio", "amp:head=x", "amp:cab=x", "amp:cab=0", "amp:cab=17", "ir:name=x", "ir:file=/no/there.wav"] {
        assert!(fx::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn amplifiers_do_not_make_digital_noise() {
    // what is not a harmonic of the note has come back from above 24 kHz
    for (model, top) in [("amp:model=clean", -50.0), ("amp:model=plexi", -60.0), ("amp:model=tweed", -60.0), ("amp:model=lead", -60.0), ("amp:model=modern", -50.0), ("amp:model=lead,head=circuit", -48.0), ("amp:model=plexi,cab=none", -50.0), ("fuzz", -55.0), ("dirt:drive=24", -45.0), ("clip:gain=6,top=-6", -38.0), ("tape:top=-10", -45.0)] {
        let mut a = fx::parse(model).unwrap();
        let f = 1322.0;
        let mut l: Vec<f32> = (0..48000).map(|i| 0.25 * (i as f32 * f / SR * 6.283_185_5).sin()).collect();
        let mut r = l.clone();
        l.chunks_mut(BLK).zip(r.chunks_mut(BLK)).for_each(|(a_, b)| a.run(a_, b));
        // half a second holds 661 whole cycles: the harmonics fall out exactly
        let x = &l[24000..];
        let all = x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / 24000.0;
        let own: f64 = (1..18)
            .map(|h| {
                let (mut c, mut s) = (0.0f64, 0.0f64);
                for (i, v) in x.iter().enumerate() {
                    let p = ((i * h * 661) % 24000) as f64 / 24000.0 * std::f64::consts::TAU;
                    c += *v as f64 * p.cos();
                    s += *v as f64 * p.sin();
                }
                2.0 * (c * c + s * s) / 24000.0 / 24000.0
            })
            .sum();
        let noise = 10.0 * ((all - own).max(1e-12) / own).log10();
        assert!(noise < top, "{model}: {noise} dB");
    }
}
#[test]
fn the_palm_on_the_bridge() {
    // energy between 0.15 and 0.35 s against the first tenth
    let tail = |prog, dur, pedal: bool| {
        let mut w = Writer::default();
        w.tempo(0.0, 60.0);
        w.prog(0, prog);
        if pedal {
            w.cc(0, 0.0, 67, 127);
        }
        w.note(0, 0.0, dur, 40, 110);
        let mut o = dry();
        o.fx = vec![(1, "eq:lowcut=20".into())];
        let (l, _) = play(w, &o);
        let e = |a: f32, b: f32| l[(a * SR) as usize..((b * SR) as usize).min(l.len())].iter().map(|x| x * x).sum::<f32>();
        e(0.15, 0.35) / e(0.0, 0.1)
    };
    for prog in [27, 29, 30] {
        let (open, palm) = (tail(prog, 1.0, false), tail(prog, 1.0, true));
        // in the recordings, between 0.33 and 0.64 on the two low strings
        assert!(palm < open * 0.64, "{prog}: open {open} palm {palm}");
    }
}
#[test]
fn distortion_adds_harmonics() {
    // the open A of a guitar: at other notes the third harmonic can fall in a hole of the speaker
    let h3 = |fxs: &str| {
        let mut f = fx::parse(fxs).unwrap();
        let mut l: Vec<f32> = (0..48000).map(|i| (i as f32 * 110.0 / SR * std::f32::consts::TAU).sin() * 0.3).collect();
        let mut r = l.clone();
        for (a, b) in l.chunks_mut(BLK).zip(r.chunks_mut(BLK)) {
            f.run(a, b);
        }
        let m = |f: f32| {
            let (mut c, mut s) = (0.0, 0.0);
            for (i, x) in l[24000..].iter().enumerate() {
                let p = i as f32 * f / SR * std::f32::consts::TAU;
                c += x * p.cos();
                s += x * p.sin();
            }
            (c * c + s * s).sqrt()
        };
        m(330.0) / m(110.0)
    };
    let (clean, lead) = (h3("amp:model=clean,gain=1"), h3("amp:model=lead,gain=8"));
    assert!(clean < 0.02 && lead > 0.10, "clean {clean}, lead {lead}");
}

/// A blow by itself: loudest 5 ms, and how much of the energy is above 2 kHz.
fn blow(ch: u8, kit: u8, key: u8, vel: u8) -> (f32, f32) {
    let mut w = Writer::default();
    if ch != 9 {
        w.cc(ch, 0.0, 0, 120);
    }
    w.prog(ch, kit);
    w.note(ch, 0.0, 0.1, key, vel);
    let (l, _) = play(w, &dry());
    let top = l.chunks(240).map(|c| c.iter().map(|x| x * x).sum::<f32>() / 240.0).fold(0.0, f32::max).sqrt();
    let mut hp = Biquad::hp(2000.0, 0.7);
    let e = l.iter().map(|x| x * x).sum::<f32>();
    (top, l.iter().map(|x| hp.tick(*x).powi(2)).sum::<f32>() / e)
}
#[test]
fn dance_kits_hit() {
    for kit in [24, 25, 26, 30, 31] {
        let (kick, snare, ghost, hat) = (blow(9, kit, 36, 120), blow(9, kit, 38, 120), blow(9, kit, 38, 34), blow(9, kit, 42, 90));
        assert!(kick.0 > 0.2 && kick.0 < 0.8, "{kit}: kick {kick:?}");
        assert!(snare.0 > ghost.0 * 2.0, "{kit}: ghost note {ghost:?} against {snare:?}");
        assert!(hat.0 < kick.0 * 0.5, "{kit}: the hat {hat:?} covers the kick {kick:?}");
        assert!(kick.1 < 0.1 && snare.1 > 0.05 && hat.1 > 0.3, "{kit}: colour {kick:?} {snare:?} {hat:?}");
    }
}
#[test]
fn the_gated_snare_is_long_and_then_stops() {
    let e = |kit, a: f32, b: f32| {
        let mut w = Writer::default();
        w.prog(9, kit);
        w.note(9, 0.0, 0.1, 38, 120);
        w.note(9, 3.0, 0.1, 42, 1);
        let (l, _) = play(w, &dry());
        l[(a * SR) as usize..(b * SR) as usize].iter().map(|x| x * x).sum::<f32>() / (b - a)
    };
    let (room, after) = (e(31, 0.17, 0.24), e(31, 0.36, 0.43));
    assert!(room > 30.0 * after, "it does not shut: {room} {after}");
    assert!(room > 4.0 * e(30, 0.17, 0.24), "it has no room: {room}");
}
#[test]
fn dirt_is_silent_at_rest() {
    let mut f = fx::parse("dirt:drive=20").unwrap();
    let (mut l, mut r) = ([0.0; BLK], [0.0; BLK]);
    f.run(&mut l, &mut r);
    assert!(peak(&l) < 1e-4, "{}", peak(&l));
}
#[test]
fn the_file_chooses_its_reverb() {
    let v = |kind: Option<u8>| {
        let mut w = Writer::default();
        if let Some(k) = kind {
            w.at(0.0, &[0xF0, 10, 0x41, 0x10, 0x42, 0x12, 0x40, 1, 0x30, k, 0x0F - k, 0xF7]);
        }
        w.prog(0, 0);
        w.cc(0, 0.0, 91, 100);
        w.note(0, 0.0, 0.3, 60, 100);
        play(w, &Options::default()).0
    };
    let hall = v(None);
    assert!(v(Some(4)) != v(Some(0)) && v(Some(0)) != hall && v(Some(3)) == hall);
}
#[test]
fn a_second_drum_part_by_its_bank() {
    let (a, b) = (blow(9, 30, 36, 120), blow(10, 30, 36, 120));
    assert!((a.0 / b.0 - 1.0).abs() < 0.15, "{a:?} {b:?}");
}
#[test]
fn variations_live_in_their_bank() {
    let v = |bank, prog| {
        let mut w = Writer::default();
        w.cc(0, 0.0, 0, bank);
        w.prog(0, prog);
        w.note(0, 0.0, 1.0, 40, 100);
        play(w, &dry()).0
    };
    for (prog, bank) in patch::BANKS {
        let (plain, other) = (v(0, prog), v(bank, prog));
        assert!(peak(&other) > 0.01 && other.iter().all(|x| x.is_finite()) && other != plain, "{prog} bank {bank}");
        // a bank that does not exist is the instrument of always
        assert!(v(77, prog) == plain, "{prog}: unknown bank");
    }
}

#[test]
fn rooms_die_in_their_time() {
    for n in ["studio", "room", "hall", "plate", "church"] {
        let p = mix::room(n).unwrap();
        let mut v = fx::Reverb::new(p);
        let len = (p.t60 * 1.6 * SR) as usize / BLK * BLK;
        let mut r = Rng::new(1);
        let mut l: Vec<f32> = (0..len).map(|i| if i < 2400 { r.bi() } else { 0.0 }).collect();
        let mut q = l.clone();
        for (a, b) in l.chunks_mut(BLK).zip(q.chunks_mut(BLK)) {
            v.run(a, b);
        }
        let e = |t: f32| { let i = (t * SR) as usize; l[i..i + 4800].iter().map(|x| x * x).sum::<f32>() };
        let (a, b) = (0.2 * p.t60 + 0.1, 0.8 * p.t60 + 0.1);
        let fall = 10.0 * (e(a) / e(b)).log10() / 0.6;
        assert!(fall > 45.0 && fall < 110.0, "{n}: {fall:.0} dB in its time");
    }
}

// ---------------------------------------------------------------- the electric guitar

use msynth::engine::Ctl;
use msynth::guitar::{finger, tuning, Guitar, Make, Phys, Sheet, STRAT};

fn string(m: Make, place: (usize, f32), vel: f32, secs: f32) -> Vec<f32> {
    string_of(Phys::new(), m, place, vel, secs)
}
fn string_of(p: Phys, m: Make, place: (usize, f32), vel: f32, secs: f32) -> Vec<f32> {
    let mut g = Guitar::new(m, p, 40.0, 3);
    g.on(place, 60, vel, secs, false, false, false, None);
    let mut out = vec![0.0; (secs * SR) as usize / BLK * BLK];
    out.chunks_mut(BLK).for_each(|b| g.render(b, &Ctl::default()));
    out
}
/// Level of one frequency.
fn tone(x: &[f32], f: f32) -> f32 {
    let (mut c, mut s) = (0.0f64, 0.0f64);
    for (i, v) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (i as f64 / x.len() as f64 * std::f64::consts::TAU).cos();
        let p = i as f64 * f as f64 / SR as f64 * std::f64::consts::TAU;
        c += *v as f64 * w * p.cos();
        s += *v as f64 * w * p.sin();
    }
    10.0 * ((c * c + s * s) as f32).max(1e-20).log10()
}
#[test]
fn a_hard_note_begins_sharp() {
    let bend = |v: f32| { let x = string(STRAT, (0, 0.0), v, 2.0); off(hz(&x, 0.05, 82.4), hz(&x, 1.7, 82.4)) };
    let (soft, hard) = (bend(0.2), bend(1.0));
    // the recordings: 17 cents with a strong blow, nothing with a soft one
    assert!(hard > 6.0 && hard < 35.0 && soft < 4.0, "soft {soft} hard {hard}");
}
#[test]
fn a_pickup_is_deaf_where_the_string_does_not_move() {
    // a single coil at a quarter of the string: the fourth harmonic has a node over it
    let at = |mm: f32| {
        let p: &'static [(f32, f32)] = Box::leak(Box::new([(mm, 1.0)]));
        // from far away the field is even: near, its own bend would put there a little of what it does not hear
        let x = string_of(Phys { far: 60.0, ..Phys::new() }, Make { pickups: p, coils: 0.0, ..STRAT }, (1, 0.0), 0.3, 1.0);
        // a string that has just been struck is a little sharp
        let near = |f: f32| (-8..=16).map(|i| tone(&x[9600..], f + i as f32 * 0.25)).fold(-200.0, f32::max);
        near(440.0) - near(330.0)
    };
    let (node, bridge) = (at(162.0), at(48.0));
    assert!(node < bridge - 12.0, "over the node {node} dB, by the bridge {bridge} dB");
}
#[test]
fn the_string_goes_on_when_it_is_struck_again() {
    // the second blow finds the string moving: it is not a copy of the first
    let mut g = Guitar::new(STRAT, Phys::new(), 40.0, 3);
    let mut b = [0.0; BLK];
    for _ in 0..3 {
        g.on((2, 2.0), 52, 0.7, 0.3, false, false, false, None);
        let mut most = 0.0f32;
        for _ in 0..450 {
            g.render(&mut b, &Ctl::default());
            most = most.max(peak(&b));
        }
        assert!(most > 0.01 && most < 2.0, "{most}");
    }
    g.off(52, false);
    (0..1500).for_each(|_| g.render(&mut b, &Ctl::default()));
    assert!(g.quiet() || peak(&b) < 1e-3, "the finger did not stop it: {}", peak(&b));
}
#[test]
fn the_hand_can_play_it() {
    let chord = |keys: &[u8], low: f32| {
        let s: Vec<Sheet> = keys.iter().map(|&k| Sheet { on: 0.0, off: 1.0, key: k as f32, from: None }).collect();
        finger(&s, &tuning(low), false)
    };
    // the E of the campfire, with its open strings
    assert_eq!(chord(&[40, 47, 52, 56, 59, 64], 40.0), [(0, 0.0), (1, 2.0), (2, 2.0), (3, 1.0), (4, 0.0), (5, 0.0)]);
    // tuned down, a power chord is one finger
    let p = chord(&[39, 46, 51], 37.0);
    assert!(p.iter().all(|x| x.1 == p[0].1), "{p:?}");
    // what is tied stays on its string
    let s = [(57.0, None), (59.0, Some(57.0)), (57.0, Some(59.0))];
    let s: Vec<Sheet> = s.iter().enumerate().map(|(i, &(key, from))| Sheet { on: i as f64 * 0.2, off: i as f64 * 0.2 + 0.2, key, from }).collect();
    let p = finger(&s, &tuning(40.0), true);
    assert!(p[0].0 == p[1].0 && p[1].0 == p[2].0, "{p:?}");
}

// ---------------------------------------------------------------- voices and controllers

#[test]
fn stolen_voices_do_not_click() {
    // pads that never end, with the pedal down, and few voices
    let song = |n: usize| {
        let mut w = Writer::default();
        w.prog(0, 89);
        w.cc(0, 0.0, 64, 127);
        (0..n).for_each(|i| w.note(0, i as f64 * 0.25, 0.2, 48 + (i * 7 % 30) as u8, 90));
        w
    };
    let few = Options { voices: 6, ..dry() };
    let (l, _) = play(song(40), &few);
    let (all, _) = play(song(40), &dry());
    let jump = |x: &[f32]| x.windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).abs()).fold(0.0, f32::max) / peak(x);
    assert!(l.iter().all(|x| x.is_finite()));
    assert!(jump(&l) < jump(&all) * 1.6 + 0.002, "with few voices {} with all {}", jump(&l), jump(&all));
}
#[test]
fn registered_parameters() {
    // a bend range of an octave by RPN, and the vibrato by NRPN
    let last = |f: &dyn Fn(&mut Writer)| {
        let mut w = Writer::default();
        w.prog(0, 80);
        w.cc(0, 0.0, 1, 0);
        f(&mut w);
        w.note(0, 0.1, 2.0, 57, 100);
        play(w, &dry()).0
    };
    let plain = last(&|_| {});
    let deep = last(&|w| [(99, 1), (98, 9), (6, 127)].iter().for_each(|&(n, v)| w.cc(0, 0.0, n, v)));
    let flat = last(&|w| [(99, 1), (98, 9), (6, 0)].iter().for_each(|&(n, v)| w.cc(0, 0.0, n, v)));
    let swing = |x: &[f32]| {
        let v: Vec<f32> = (0..30).map(|i| off(hz(x, 1.0 + i as f32 * 0.025, 220.0), 220.0)).collect();
        v.iter().fold(-1e9f32, |a, &b| a.max(b)) - v.iter().fold(1e9f32, |a, &b| a.min(b))
    };
    assert!(swing(&deep) > swing(&plain) * 1.5 && swing(&flat) < swing(&plain) * 0.6, "{} {} {}", swing(&flat), swing(&plain), swing(&deep));
}

#[test]
fn an_impulse_response_from_a_file() {
    // a click half a second late, in stereo and at another rate, puts the sound there
    let mut l = vec![0.0f32; 30000];
    let mut r = l.clone();
    (l[0], r[0], l[22050]) = (0.5, 0.5, 0.5);
    let f = std::env::temp_dir().join(format!("msynth-ir-{}.wav", std::process::id()));
    std::fs::write(&f, msynth::wav::wav(&l, &r, 44100)).unwrap();
    let mut e = fx::parse(&format!("ir:file={}", f.display())).unwrap();
    let (mut a, mut b) = (vec![0.0f32; 48000], vec![0.0f32; 48000]);
    (a[100..200].fill(0.5), b[100..200].fill(0.5));
    a.chunks_mut(BLK).zip(b.chunks_mut(BLK)).for_each(|(a, b)| e.run(a, b));
    std::fs::remove_file(&f).unwrap();
    let (first, late, none) = (peak(&a[90..220]), peak(&a[24090..24220]), peak(&a[1000..23000]));
    assert!(first > 0.1 && (late / first - 1.0).abs() < 0.1 && none < first * 0.01, "{first} {late} {none}");
    assert!(peak(&b[24090..24220]) < first * 0.01);
    for bad in [&b"RIFF"[..], &b"RIFF\0\0\0\0WAVEdata\xff\xff\xff\xff"[..], &[0u8; 64][..]] {
        assert!(msynth::wav::read(bad).is_err());
    }
}
#[test]
fn striking_again_does_not_make_energy() {
    // a second soft blow on a string that moves a lot leaves it with less, not with more
    for gap in [0.05f32, 0.09, 0.15, 0.25] {
        let mut g = Guitar::new(STRAT, Phys::new(), 40.0, 3);
        let mut out = vec![0.0; (SR * 1.2) as usize / BLK * BLK];
        for (i, b) in out.chunks_mut(BLK).enumerate() {
            if i == 0 {
                g.on((3, 17.0), 72, 0.9, 2.0, false, false, false, None);
            } else if i == (gap * SR) as usize / BLK {
                g.on((3, 17.0), 72, 0.1, 2.0, false, false, false, None);
            }
            g.render(b, &Ctl::default());
        }
        let n = (gap * SR) as usize;
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let (before, after) = (rms(&out[n - 1500..n]), rms(&out[n + 9600..n + 24000]));
        assert!(after < before, "after {gap} s: {before} and then {after}");
    }
}
