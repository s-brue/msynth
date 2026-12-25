//! Writes the MIDI files of demo/: songs DIR
use msynth::midi::Writer;

fn silent_night() -> Vec<u8> {
    let mut w = Writer::default();
    w.meter(3, 2);
    w.tempo(0.0, 84.0);
    // flute, guitar, piano, strings, cello, glockenspiel, choir, bass, horn
    for (c, p) in [73, 24, 0, 48, 42, 9, 52, 32, 60].iter().enumerate() {
        w.prog(c as u8, *p);
    }
    let tune: &[(f64, u8)] = &[
        (1.5, 67), (0.5, 69), (1.0, 67), (3.0, 64), (1.5, 67), (0.5, 69), (1.0, 67), (3.0, 64), (2.0, 74), (1.0, 74), (3.0, 71), (2.0, 72), (1.0, 72), (3.0, 67),
        (2.0, 69), (1.0, 69), (1.5, 72), (0.5, 71), (1.0, 69), (1.5, 67), (0.5, 69), (1.0, 67), (3.0, 64), (2.0, 69), (1.0, 69), (1.5, 72), (0.5, 71), (1.0, 69), (1.5, 67), (0.5, 69), (1.0, 67), (3.0, 64),
        (2.0, 74), (1.0, 74), (1.5, 77), (0.5, 74), (1.0, 71), (3.0, 72), (3.0, 76), (1.0, 72), (1.0, 67), (1.0, 64), (1.5, 67), (0.5, 65), (1.0, 62), (6.0, 60),
    ];
    let chords = [0, 0, 0, 0, 7, 7, 0, 0, 5, 5, 0, 0, 5, 5, 0, 0, 7, 7, 0, 0, 0, 7, 0, 0];
    let line = |w: &mut Writer, ch: u8, t0: f64, up: i32, vel: u8| {
        let mut t = t0;
        for &(d, k) in tune {
            let v = vel as f64 + 8.0 * (((t - t0) / 12.0).fract() * std::f64::consts::PI).sin();
            w.note(ch, t, d * 0.99, (k as i32 + up) as u8, v as u8);
            t += d;
        }
    };
    for verse in 0..2 {
        let t0 = verse as f64 * 72.0 + 3.0;
        for (b, &c) in chords.iter().enumerate() {
            let t = t0 + b as f64 * 3.0;
            let root = 48 + c as u8 - if c > 5 { 12 } else { 0 };
            if verse == 0 {
                for (i, k) in [0, 7, 12, 16, 12, 7].iter().enumerate() {
                    w.note(1, t + i as f64 * 0.5, 1.5, root + k, if i == 0 { 74 } else { 60 });
                }
            } else {
                w.cc(2, t, 64, 127);
                w.cc(2, t + 2.95, 64, 0);
                w.note(2, t, 2.9, root - 12, 66);
                for (i, k) in [7, 12, 16, 19, 16].iter().enumerate() {
                    w.note(2, t + 0.5 + i as f64 * 0.5, 0.6, root + k, 54 + (i * 3) as u8);
                }
                let v = if b < 16 { 58 } else { 72 };
                for k in [12, 16, 19] {
                    w.note(3, t, 2.98, root + k, v);
                    w.note(6, t, 2.98, root + k, v - 6);
                }
                w.note(7, t, 1.9, root - 12, 78);
                w.note(7, t + 2.0, 0.9, root - 5, 66);
                if b % 4 == 3 {
                    for (i, k) in [36, 40, 43].iter().enumerate() {
                        w.note(5, t + 1.0 + i as f64 * 0.5, 1.0, root + k, 52);
                    }
                }
            }
        }
    }
    line(&mut w, 0, 3.0, 0, 78);
    line(&mut w, 4, 75.0, -12, 88);
    w.note(8, 75.0 + 60.0, 5.9, 60, 70);
    w.note(8, 75.0 + 66.0, 5.0, 55, 74);
    w.tempo(141.0, 72.0);
    w.tempo(144.0, 58.0);
    for (i, k) in [48, 55, 60, 64, 67, 72].iter().enumerate() {
        w.note(1, 147.0 + i as f64 * 0.12, 5.0, *k, 62);
    }
    w.finish()
}

/// How the finger treats a note of the lead.
#[derive(Clone, Copy)]
enum Art {
    /// plain, with the pick
    N,
    /// hammered or pulled off from the one before
    H,
    /// left hand vibrato
    V,
    /// pushed up these semitones, held with vibrato
    B(f64),
    /// already pushed up when it is picked, and let down
    U(f64),
    /// a lazy quarter of a tone
    C,
    /// arrives sliding from so many semitones
    S(f64),
}
use Art::*;

/// A shuffle in A for a small band: two rounds of twelve bars and an ending.
fn blues() -> Vec<u8> {
    const RANGE: f64 = 4.0;
    let bpm = 104.0;
    let sec = bpm / 60.0; // beats in a second
    let mut w = Writer::default();
    w.tempo(0.0, bpm);
    // lead guitar, organ, bass, rhythm guitar
    for (c, p) in [29, 18, 33, 27].iter().enumerate() {
        w.prog(c as u8, *p);
    }
    for (c, vol, pan) in [(0, 110, 80), (1, 84, 112), (2, 104, 62), (3, 98, 12), (9, 108, 64)] {
        w.cc(c, 0.0, 7, vol);
        w.cc(c, 0.0, 10, pan);
        w.cc(c, 0.0, 91, match c { 2 => 16, 9 => 58, _ => 48 });
    }
    for (c, r) in [(0u8, RANGE as u8), (3, 2)] {
        w.cc(c, 0.0, 101, 0);
        w.cc(c, 0.0, 100, 0);
        w.cc(c, 0.0, 6, r);
    }
    let mut seed = 20u32;
    let mut rnd = |a: f64, b: f64| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        a + (b - a) * (seed >> 8) as f64 / (1u32 << 24) as f64
    };
    let roots = [0, 5, 0, 0, 5, 5, 0, 0, 7, 5, 0, 7];
    let t0 = 4.0; // a bar of pick-up

    // ------------------------------------------------ drums
    {
        let mut hit = |w: &mut Writer, t: f64, k: u8, v: f64, late: f64| {
            // the snare lies back a little, the cymbals pull
            let ms = late + rnd(-4.0, 4.0);
            w.note(9, t + ms * 0.001 * sec, 0.1, k, (v + rnd(-6.0, 6.0)).clamp(8.0, 127.0) as u8);
        };
        for (i, v) in [(2.0, 40.0), (2.67, 62.0), (3.0, 84.0), (3.33, 74.0), (3.67, 104.0)] {
            hit(&mut w, i, 38, v, 4.0);
        }
        for bar in 0..24 {
            let t = t0 + bar as f64 * 4.0;
            let (b, second) = (bar % 12, bar >= 12);
            let end = bar == 23;
            let cym = if second { 51 } else { 42 };
            for q in 0..4 {
                let q_ = q as f64;
                if end && q > 0 {
                    break;
                }
                let open = !second && q == 3 && (b == 3 || b == 7);
                if !(b == 11 && q >= 2) {
                    hit(&mut w, t + q_, cym, if q % 2 == 1 { 98.0 } else { 80.0 }, -2.0);
                    hit(&mut w, t + q_ + 0.667, if open { 46 } else { cym }, if open { 84.0 } else { 54.0 }, 0.0);
                }
                if second && q % 2 == 1 {
                    hit(&mut w, t + q_, 44, 66.0, 0.0);
                }
            }
            if bar % 12 == 0 || bar == 16 {
                hit(&mut w, t, if bar == 16 { 57 } else { 49 }, 104.0, 0.0);
            }
            if end {
                hit(&mut w, t, 36, 112.0, 0.0);
                hit(&mut w, t, 38, 100.0, 4.0);
                continue;
            }
            hit(&mut w, t, 36, 104.0, 0.0);
            hit(&mut w, t + 2.0, 36, 92.0, 0.0);
            match b % 4 {
                1 => hit(&mut w, t + 1.667, 36, 74.0, 0.0),
                2 => hit(&mut w, t + 3.667, 36, 80.0, 0.0),
                3 => hit(&mut w, t + 2.667, 36, 78.0, 0.0),
                _ => {}
            }
            hit(&mut w, t + 1.0, 38, 106.0, 9.0);
            if b == 11 {
                // the drummer comes back round
                for (i, (k, v)) in [(38, 70.0), (38, 58.0), (38, 92.0), (48, 96.0), (45, 98.0), (41, 108.0)].iter().enumerate() {
                    hit(&mut w, t + 2.0 + i as f64 / 3.0, *k, *v, 3.0);
                }
            } else {
                hit(&mut w, t + 3.0, 38, 110.0, 9.0);
                for g in [0.667, 2.333, 2.667] {
                    if (bar * 7 + (g * 3.0) as usize * 5) % 3 != 0 {
                        hit(&mut w, t + g, 38, 24.0, 6.0);
                    }
                }
                if b % 4 == 3 {
                    hit(&mut w, t + 3.667, 38, 62.0, 4.0);
                }
            }
        }
    }

    // ------------------------------------------------ bass
    w.note(2, 3.0, 0.6, 40, 84);
    w.note(2, 3.667, 0.3, 32, 78);
    for bar in 0..23 {
        let t = t0 + bar as f64 * 4.0;
        let low = |c: i32| if c == 7 { 28 } else { 33 + c };
        let r = low(roots[bar % 12]);
        let next = low(roots[(bar + 1) % 12]);
        let up = [0, 4, 7, 9];
        let down = [12, 10, 9, 7];
        let line = if roots[bar % 12] == 7 { [0, 12, 10, 8] } else if bar % 2 == 1 && r <= 33 { down } else { up };
        for q in 0..4 {
            let mut k = r + line[q];
            if q == 3 && next != r {
                k = next + if (k - next).abs() > 6 && k < next { -1 } else { 1 };
            }
            let v = if q % 2 == 0 { 96.0 } else { 88.0 } + rnd(-6.0, 6.0);
            w.note(2, t + q as f64 + rnd(0.0, 0.012), 0.90 + rnd(-0.04, 0.04), k as u8, v as u8);
            // the thumb rests and the string speaks a little before the beat
            if (bar + q * 5) % 4 == 1 {
                w.note(2, t + q as f64 + 0.68, 0.13, (r + line[q]) as u8, 46);
            }
        }
    }

    // ------------------------------------------------ rhythm guitar
    // the boogie goes with the palm resting on the bridge
    w.cc(3, 0.0, 67, 127);
    w.cc(3, t0 + 48.0 - 0.1, 67, 0);
    for bar in 0..23 {
        let t = t0 + bar as f64 * 4.0;
        let c = roots[bar % 12];
        if bar < 12 {
            // boogie on the two low strings: fifth, sixth, seventh
            let root = if c == 7 { 40 } else { 45 + c } as u8;
            for i in 0..8 {
                let up = [7, 7, 9, 9, 10, 9, 7, 7][if bar % 2 == 0 && i > 3 { i - 4 } else { i }];
                let off = i % 2 == 1;
                let (b, d, v) = (t + (i / 2) as f64 + if off { 0.667 } else { 0.0 }, if off { 0.22 } else { 0.55 }, if off { 74.0 } else { 94.0 });
                for (j, k) in [root, root + up].iter().enumerate() {
                    w.note(3, b + rnd(0.0, 0.01) + j as f64 * 0.012, d, *k, (v + rnd(-7.0, 7.0)) as u8);
                }
            }
        } else {
            // ninths, short, answering the snare
            let chord: [u8; 4] = match c {
                0 => [55, 61, 64, 71],
                5 => [54, 60, 64, 69],
                _ => [56, 62, 66, 71],
            };
            let hits: &[(f64, f64, f64)] = if bar % 2 == 0 { &[(1.0, 0.2, 100.0), (1.667, 0.16, 70.0), (3.0, 0.2, 102.0)] } else { &[(1.0, 0.2, 100.0), (2.667, 0.14, 74.0), (3.0, 0.62, 104.0)] };
            for &(b, d, v) in hits {
                for (j, k) in chord.iter().enumerate() {
                    let j = if b.fract() > 0.1 { 3 - j } else { j };
                    w.note(3, t + b + j as f64 * 0.013 + rnd(0.0, 0.008), d, *k, (v + rnd(-6.0, 6.0)) as u8);
                }
                if d > 0.5 {
                    // slid a semitone from below
                    for i in 0..=6 {
                        w.bend(3, t + b + i as f64 * 0.02, (i as f64 / 6.0 - 1.0) * 0.5);
                    }
                }
            }
        }
    }

    // ------------------------------------------------ organ
    for bar in 4..23 {
        let t = t0 + bar as f64 * 4.0;
        let k: [u8; 3] = match roots[bar % 12] {
            0 => [61, 64, 67],
            5 => [60, 64, 66],
            _ => [62, 64, 68],
        };
        let same = bar > 4 && roots[(bar - 1) % 12] == roots[bar % 12];
        if !same {
            let long = if roots[(bar + 1) % 12] == roots[bar % 12] && bar < 22 { 7.8 } else { 3.85 };
            k.iter().enumerate().for_each(|(i, &k)| w.note(1, t + i as f64 * 0.01, long, k, 80));
        }
        for i in 0..8 {
            let x = i as f64 / 8.0;
            w.cc(1, t + x * 4.0, 11, (78.0 + 26.0 * (x * std::f64::consts::PI).sin() + if bar >= 12 { 12.0 } else { 0.0 }) as u8);
        }
    }
    w.cc(1, 0.0, 1, 0);
    for (b, v) in [(12.0, 127), (16.0, 0), (20.0, 127)] {
        w.cc(1, t0 + b * 4.0, 1, v);
    }

    // ------------------------------------------------ lead guitar
    const T: f64 = 1.0 / 3.0;
    // bar, beat, length, key, strength, how
    #[rustfmt::skip]
    let lead: &[(i32, f64, f64, u8, u8, Art)] = &[
        (-1, 2.0, 0.6, 64, 84, S(2.0)), (-1, 2.67, 0.3, 67, 88, N), (-1, 3.0, 0.3, 69, 80, H), (-1, 3.33, 0.3, 72, 98, N), (-1, 3.67, 0.3, 69, 88, N),
        (0, 0.0, 1.85, 74, 116, B(2.0)), (0, 2.0, 0.3, 72, 96, N), (0, 2.33, 0.3, 69, 78, H), (0, 2.67, 0.6, 72, 104, C), (0, 3.33, 0.55, 69, 92, N),
        (1, 0.0, 0.3, 67, 90, N), (1, 0.33, 1.3, 69, 92, H), (1, 2.67, 0.3, 64, 84, N), (1, 3.0, 0.3, 66, 88, N), (1, 3.33, 0.3, 67, 92, N), (1, 3.67, 0.3, 69, 84, H),
        (2, 0.0, 0.6, 72, 108, C), (2, 0.67, 0.3, 69, 92, N), (2, 1.0, 0.6, 67, 98, C), (2, 1.67, 0.3, 64, 86, N), (2, 2.0, 0.3, 62, 90, N), (2, 2.33, 0.3, 64, 80, H), (2, 2.67, 1.2, 57, 100, V),
        (3, 1.67, 0.3, 69, 92, N), (3, 2.0, 0.3, 72, 98, N), (3, 2.33, 0.3, 74, 86, H), (3, 2.67, 0.3, 75, 102, N), (3, 3.0, 0.62, 76, 90, H), (3, 3.67, 0.3, 79, 108, N),
        (4, 0.0, 1.3, 79, 121, B(2.0)), (4, 1.33, 0.62, 79, 104, U(2.0)), (4, 2.0, 0.3, 76, 98, N), (4, 2.33, 0.3, 79, 100, N), (4, 2.67, 0.3, 76, 84, H), (4, 3.0, 0.3, 74, 96, N), (4, 3.33, 0.6, 72, 104, C),
        (5, 0.0, 0.3, 74, 98, N), (5, 0.33, 0.3, 72, 82, H), (5, 0.67, 1.5, 69, 100, V), (5, 2.67, 0.3, 66, 88, N), (5, 3.0, 0.3, 69, 92, N), (5, 3.33, 0.6, 72, 102, C),
        (6, 0.0, 0.14, 72, 100, N), (6, 0.12, 0.86, 73, 96, H), (6, 1.0, 0.6, 76, 104, S(2.0)), (6, 1.67, 0.3, 73, 90, N), (6, 2.0, 1.5, 69, 102, V),
        (7, 1.67, 0.3, 64, 84, N), (7, 2.0, 0.3, 67, 92, N), (7, 2.33, 0.3, 69, 82, H), (7, 2.67, 0.3, 72, 98, N), (7, 3.0, 0.3, 74, 88, H), (7, 3.33, 0.3, 72, 96, N), (7, 3.67, 0.3, 74, 104, N),
        (8, 0.0, 0.95, 74, 118, B(2.0)), (8, 1.0, 0.6, 74, 112, B(2.0)), (8, 1.67, 0.3, 72, 96, N), (8, 2.0, 0.62, 71, 102, V), (8, 2.67, 0.3, 68, 92, N), (8, 3.0, 0.3, 71, 96, N), (8, 3.33, 0.55, 74, 104, N),
        (9, 0.0, 0.6, 72, 108, C), (9, 0.67, 0.3, 69, 92, N), (9, 1.0, 0.6, 66, 98, V), (9, 1.67, 0.3, 69, 90, N), (9, 2.0, 0.3, 72, 98, N), (9, 2.33, 0.3, 69, 80, H), (9, 2.67, 0.3, 67, 92, N), (9, 3.0, 0.3, 66, 78, H), (9, 3.33, 0.55, 62, 94, N),
        (10, 0.0, 0.3, 64, 92, N), (10, 0.33, 0.3, 67, 100, C), (10, 0.67, 1.5, 69, 104, V),
        (11, 0.67, 0.3, 64, 88, N), (11, 1.0, 0.3, 67, 92, N), (11, 1.33, 0.3, 68, 84, H), (11, 1.67, 0.3, 71, 98, N), (11, 2.0, 0.3, 74, 100, N), (11, 2.33, 0.3, 76, 88, H), (11, 2.67, 0.3, 79, 106, N), (11, 3.0, 0.3, 76, 92, N), (11, 3.33, 0.3, 79, 108, N), (11, 3.67, 0.3, 81, 96, H),
        // up the neck
        (12, 0.0, 1.2, 81, 118, V), (12, 1.33, 0.6, 84, 112, C), (12, 2.0, 0.3, 81, 98, N), (12, 2.33, 0.62, 79, 116, B(2.0)), (12, 3.0, 0.3, 79, 108, U(2.0)), (12, 3.33, 0.6, 76, 100, V),
        (13, 0.0, 0.3, 74, 94, N), (13, 0.33, 0.3, 76, 82, H), (13, 0.67, 0.3, 79, 102, N), (13, 1.0, 0.3, 81, 88, H), (13, 1.33, 0.62, 84, 114, C), (13, 2.0, 0.3, 81, 98, N), (13, 2.33, 0.3, 79, 82, H), (13, 2.67, 0.3, 76, 96, N), (13, 3.0, 0.85, 78, 104, V),
        // two strings at once
        (14, 0.0, 0.6, 76, 112, S(1.0)), (14, 0.0, 0.6, 81, 112, N), (14, 0.67, 0.28, 76, 100, N), (14, 0.67, 0.28, 81, 100, N), (14, 1.0, 0.6, 76, 112, N), (14, 1.0, 0.6, 81, 112, N), (14, 1.67, 0.28, 76, 98, N), (14, 1.67, 0.28, 81, 98, N),
        (14, 2.0, 0.6, 76, 114, S(1.0)), (14, 2.0, 0.6, 81, 114, N), (14, 2.67, 0.28, 74, 100, N), (14, 2.67, 0.28, 79, 100, N), (14, 3.0, 0.85, 73, 108, V), (14, 3.0, 0.85, 76, 104, N),
        (15, 0.0, T, 74, 110, B(2.0)), (15, 0.33, T, 76, 96, N), (15, 0.67, T, 72, 98, N), (15, 1.0, T, 74, 112, B(2.0)), (15, 1.33, T, 76, 96, N), (15, 1.67, T, 72, 98, N), (15, 2.0, T, 74, 114, B(2.0)), (15, 2.33, T, 76, 98, N), (15, 2.67, T, 79, 104, N), (15, 3.0, T, 81, 108, N), (15, 3.33, 0.62, 84, 114, N),
        (16, 0.0, 2.1, 84, 124, B(2.0)), (16, 2.33, 0.6, 84, 112, U(2.0)), (16, 3.0, 0.3, 81, 100, N), (16, 3.33, 0.3, 84, 104, N), (16, 3.67, 0.3, 81, 84, H),
        (17, 0.0, 0.3, 78, 102, N), (17, 0.33, 0.3, 76, 82, H), (17, 0.67, 0.3, 74, 96, N), (17, 1.0, 0.3, 72, 82, H), (17, 1.33, 1.3, 69, 104, V), (17, 3.0, 0.3, 60, 92, N), (17, 3.33, 0.3, 62, 82, H), (17, 3.67, 0.3, 63, 96, N),
        (18, 0.0, 0.3, 64, 90, H), (18, 0.33, 0.3, 67, 98, C), (18, 0.67, 0.3, 64, 92, N), (18, 1.0, 0.3, 62, 80, H), (18, 1.33, 0.3, 60, 98, C), (18, 1.67, 1.1, 57, 102, V), (18, 3.0, 0.3, 64, 92, N), (18, 3.33, 0.3, 67, 96, N), (18, 3.67, 0.3, 69, 84, H),
        (19, 0.0, 0.6, 72, 108, C), (19, 0.67, 0.3, 69, 92, N), (19, 1.0, 0.3, 72, 102, N), (19, 1.33, 0.3, 74, 88, H), (19, 1.67, 0.3, 76, 104, N), (19, 2.0, 0.3, 79, 108, N), (19, 2.33, 0.3, 81, 92, H), (19, 2.67, 0.3, 84, 112, N), (19, 3.0, 0.9, 81, 110, V),
        (20, 0.0, 2.4, 86, 126, B(2.0)), (20, 2.67, 0.3, 84, 104, N), (20, 3.0, 0.3, 81, 88, H), (20, 3.33, 0.3, 80, 102, N), (20, 3.67, 0.3, 83, 104, N),
        (21, 0.0, T, 84, 108, N), (21, 0.33, T, 81, 86, H), (21, 0.67, T, 79, 100, N), (21, 1.0, T, 81, 100, N), (21, 1.33, T, 78, 92, N), (21, 1.67, T, 76, 82, H), (21, 2.0, T, 78, 98, N), (21, 2.33, T, 74, 94, N), (21, 2.67, T, 72, 82, H), (21, 3.0, T, 74, 98, N), (21, 3.33, 0.6, 72, 104, C),
        // the turnaround, coming down against the open string
        (22, 0.0, 0.62, 69, 106, V), (22, 1.0, 0.3, 67, 100, N), (22, 1.0, 0.3, 73, 96, N), (22, 1.67, 0.3, 66, 98, N), (22, 1.67, 0.3, 72, 94, N), (22, 2.0, 0.3, 66, 100, N), (22, 2.0, 0.3, 72, 96, N), (22, 2.67, 0.3, 65, 98, N), (22, 2.67, 0.3, 71, 94, N), (22, 3.0, 0.6, 64, 104, N), (22, 3.0, 0.6, 70, 100, N),
        (23, 1.0, 0.3, 64, 92, N), (23, 1.33, 0.3, 67, 96, C), (23, 1.67, 2.3, 69, 108, V),
    ];
    for (i, &(bar, beat, d, k, v, art)) in lead.iter().enumerate() {
        let grid = |b: f64| (b * 3.0).round() / 3.0;
        let exact = (beat - grid(beat)).abs() < 0.02;
        let mut t = t0 + bar as f64 * 4.0 + if exact { grid(beat) } else { beat };
        // the soloist leans back on the long ones and hurries the runs a little
        t += if d > 0.9 { 0.022 } else { rnd(-0.008, 0.014) };
        let v = (v as f64 + rnd(-4.0, 4.0)).min(127.0) as u8;
        let hammered = lead.get(i + 1).filter(|n| matches!(n.5, H)).map(|n| (n.0 - bar) as f64 * 4.0 + n.1 - beat);
        // for a hammer-on the first note must still be sounding when the second lands
        w.note(0, t, hammered.map_or(d * 0.97, |to| to + 0.08), k, v);
        if i > 0 && lead[i - 1].0 == bar && lead[i - 1].1 == beat {
            continue; // the second string of a pair goes with the first
        }
        let (rate, secs) = (rnd(5.1, 5.7), d / sec);
        let n = (secs * 90.0) as i32;
        let mut last = f64::NAN;
        for j in 0..=n {
            let x = j as f64 / 90.0;
            let ease = |x: f64| { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
            // the hand begins to shake when the note is settled, and wider little by little
            let shake = |from: f64, deep: f64| deep * ((x - from) / 0.45).clamp(0.0, 1.0) * (0.5 - 0.5 * ((x - from).max(0.0) * rate * std::f64::consts::TAU).cos());
            let y = match art {
                N | H => 0.0,
                V => shake(0.16, 0.38),
                B(s) => s * ease(x / (0.11 + s * 0.03)) - shake(0.30, 0.5),
                U(s) => s * (1.0 - ease((x - 0.10) / 0.16)),
                C => 0.42 * ease((x - 0.03) / 0.20),
                S(s) => -s * (1.0 - ease(x / 0.075)),
            };
            if y != last {
                w.bend(0, t + x * sec, y / RANGE);
                last = y;
            }
        }
    }

    // ------------------------------------------------ the last chord, all together
    let e = t0 + 23.0 * 4.0;
    for (i, k) in [45, 55, 61, 64, 71].iter().enumerate() {
        w.note(3, e + i as f64 * 0.02, 5.0, *k, 96);
    }
    for k in [57, 61, 64, 67] {
        w.note(1, e, 4.6, k, 84);
    }
    w.note(2, e, 5.0, 33, 100);
    w.note(9, e, 0.1, 49, 112);
    w.finish()
}

/// A bit of everything, one family after another, over the same harmony.
fn tour() -> Vec<u8> {
    let mut w = Writer::default();
    w.tempo(0.0, 104.0);
    let mel = [(0.0, 1.0, 76), (1.0, 0.5, 74), (1.5, 0.5, 72), (2.0, 1.0, 74), (3.0, 1.0, 67), (4.0, 1.0, 69), (5.0, 0.5, 72), (5.5, 0.5, 71), (6.0, 1.9, 72)];
    let list: [(u8, i32); 32] = [
        (0, 0), (4, 0), (6, 0), (11, 0), (12, 0), (16, 0), (19, 0), (21, 0), (22, 0), (24, -12), (25, -12), (30, -12), (32, -36), (35, -36), (40, 0), (42, -24), (45, 0), (46, 0), (48, 0), (52, -5), (56, 0), (57, -17), (59, 0),
        (60, -12), (65, -5), (68, 0), (70, -24), (71, 0), (73, 0), (77, 0), (104, -12), (114, 0),
    ];
    for (i, (p, up)) in list.iter().enumerate() {
        let t = i as f64 * 8.0;
        let ch = [0u8, 1, 2][i % 3];
        w.at(t, &[0xC0 | ch, *p]);
        for (b, d, k) in mel {
            w.note(ch, t + b, d, (k + up) as u8, 92);
        }
    }
    w.finish()
}

/// Big beat in E: a sampled break with a rave machine under it, a dirty bass that asks and answers, a hoover, and
/// power chords. What moves here is the drummer: no two bars in a row are the same.
fn riot() -> Vec<u8> {
    const REESE: u8 = 0;
    const ACID: u8 = 1;
    const HOOVER: u8 = 2;
    // the same guitar played twice, one at each side
    const GTR: [u8; 2] = [3, 7];
    const PAD: u8 = 4;
    const RISE: u8 = 5;
    const SUB: u8 = 6;
    const BRK: u8 = 9;
    const RAVE: u8 = 10;
    let mut w = Writer::default();
    w.tempo(0.0, 140.0);
    // channel, bank, program, volume, pan, reverb, echo
    for (c, bank, p, vol, pan, rev, echo) in [
        (REESE, 8, 39, 120, 64, 0, 0), (ACID, 8, 38, 108, 80, 18, 30), (HOOVER, 8, 81, 116, 64, 46, 44), (GTR[0], 0, 30, 100, 8, 16, 0), (GTR[1], 0, 30, 100, 120, 16, 0), (PAD, 0, 95, 82, 64, 80, 0),
        (RISE, 0, 119, 100, 64, 60, 0), (SUB, 0, 39, 108, 64, 0, 0), (BRK, 0, 26, 92, 64, 26, 0), (RAVE, 120, 30, 76, 64, 10, 0),
    ] {
        w.cc(c, 0.0, 0, bank);
        w.prog(c, p);
        w.cc(c, 0.0, 7, vol);
        w.cc(c, 0.0, 10, pan);
        w.cc(c, 0.0, 91, rev);
        w.cc(c, 0.0, 94, echo);
    }
    let mut seed = 7u32;
    let mut rnd = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f64 / (1u32 << 24) as f64
    };
    // the off sixteenths come late: a break swings, a machine does not
    let swing = |s: f64| if (s as i32) % 2 == 1 && s.fract() == 0.0 { s * 0.25 + 0.03 } else { s * 0.25 };

    // One bar of break: a letter each sixteenth. In the kick, X strong and x weaker; in the snare, X the blow, g a ghost,
    // r a drag of two; in the hats, x closed, o open, . nothing.
    struct Brk(&'static str, &'static str, &'static str);
    const A: Brk = Brk("X.x.......xX....", "....X..g.g..X..g", "x.x.x.x.x.x.x.o.");
    const B: Brk = Brk("X.x....x..X...x.", "....X..g.g..X.g.", "x.x.x.o.x.x.x.x.");
    const C: Brk = Brk("X..x..X...X..x..", "....X..g.X.g..X.", "x.xxx.x.o.x.xxx.");
    const D: Brk = Brk("X.x...x...X.....", "....X.gX.g..X.rX", "x.x.x.x.x.o.x...");
    const HALF: Brk = Brk("X......x..x.....", "........X....g.g", "x...x...x...x.x.");
    const F1: Brk = Brk("X..X..X...X.X...", "..X..X..X.rX.XXX", "x.......o.......");
    const F2: Brk = Brk("X.....X.X.......", "....X.X...X.rrrr", "o...x.x.o.......");
    let mut brk = |w: &mut Writer, bar: i32, b: &Brk, push: f64| {
        let t = bar as f64 * 4.0;
        let mut v = |x: f64| ((x + rnd() * 8.0 - 4.0) * push).clamp(6.0, 127.0) as u8;
        for (s, c) in b.0.chars().enumerate() {
            match c {
                'X' => w.note(BRK, t + swing(s as f64), 0.1, 36, v(116.0)),
                'x' => w.note(BRK, t + swing(s as f64), 0.1, 36, v(84.0)),
                _ => {}
            }
        }
        for (s, c) in b.1.chars().enumerate() {
            match c {
                'X' => w.note(BRK, t + swing(s as f64), 0.1, 38, v(if s % 8 == 4 { 120.0 } else { 104.0 })),
                'g' => w.note(BRK, t + swing(s as f64), 0.1, 38, v(34.0)),
                'r' => {
                    w.note(BRK, t + s as f64 * 0.25, 0.1, 38, v(62.0));
                    w.note(BRK, t + s as f64 * 0.25 + 0.125, 0.1, 38, v(80.0));
                }
                _ => {}
            }
        }
        for (s, c) in b.2.chars().enumerate() {
            match c {
                'x' => w.note(BRK, t + swing(s as f64), 0.1, 42, v(if s % 4 == 0 { 92.0 } else { 66.0 })),
                'o' => w.note(BRK, t + swing(s as f64), 0.1, 46, v(88.0)),
                _ => {}
            }
        }
    };

    let (riff, first, calm, build, drop, solo, last, end) = (8, 16, 32, 40, 44, 60, 64, 80);
    for bar in 0..end {
        let t = bar as f64 * 4.0;
        let n = bar % 8;
        let main = (first..calm).contains(&bar) || (drop..solo).contains(&bar) || bar >= last;

        // ---------------------------------------- the break
        match bar {
            _ if bar < 4 => brk(&mut w, bar, &Brk("X.x.......xX....", "................", "x.x.x.x.x.x.x.x."), 0.72),
            _ if bar == 31 || bar == 59 => brk(&mut w, bar, &F1, 1.0),
            _ if bar == 79 => {}
            _ if (calm..build).contains(&bar) => if bar >= calm + 2 { brk(&mut w, bar, &HALF, 0.8) },
            _ if (build..drop).contains(&bar) => {}
            // the drummer alone, and the hand on the button of the sampler: the first slice, again and again, shorter each time
            _ if bar == solo => brk(&mut w, bar, &C, 1.05),
            _ if bar == solo + 1 => {
                for i in 0..4 {
                    w.note(BRK, t + i as f64 * 0.5, 0.1, 36, 116);
                    w.note(BRK, t + i as f64 * 0.5 + 0.25, 0.1, 38, 100 + i * 5);
                }
                for i in 0..8 {
                    w.note(BRK, t + 2.0 + i as f64 * 0.125, 0.05, 40, 70 + i * 6);
                }
                w.note(BRK, t + 3.0, 0.1, 36, 120);
                w.note(BRK, t + 3.0, 0.1, 46, 100);
                w.note(BRK, t + 3.5, 0.1, 38, 120);
            }
            _ if bar == solo + 2 => brk(&mut w, bar, &D, 1.05),
            _ if bar == solo + 3 => brk(&mut w, bar, &F1, 1.05),
            _ => brk(&mut w, bar, [&A, &B, &A, &D, &A, &C, &B, &F2][n as usize], if bar < first { 0.92 } else { 1.0 }),
        }

        // ---------------------------------------- the machine under it: weight on the one, clap on the snare
        if main && bar != 31 && bar != 59 && bar != 79 {
            for (i, s) in [0.0, 2.5].iter().enumerate() {
                w.note(RAVE, t + s, 0.1, 36, if i == 0 { 122 } else { 108 });
            }
            if bar >= drop {
                // from the second time on, the whole floor jumps
                for s in [1.0, 2.0, 3.0] {
                    w.note(RAVE, t + s, 0.1, 36, 100);
                }
                for s in 0..4 {
                    w.note(RAVE, t + s as f64 + 0.5, 0.1, 46, 74);
                }
            }
            for s in [1.0, 3.0] {
                w.note(RAVE, t + s, 0.1, 39, 92);
                w.note(RAVE, t + s, 0.1, 38, 88);
            }
        }
        if [riff, first, first + 8, drop, drop + 8, last, last + 8].contains(&bar) {
            w.note(BRK, t, 0.1, 49, 96);
            w.note(RAVE, t, 0.1, 57, 84);
        }
        if (drop + 8..solo).contains(&bar) || bar >= last && bar < end - 1 {
            for s in 0..16 {
                w.note(RAVE, t + s as f64 * 0.25, 0.1, 70, [70, 38, 58, 44][s % 4]);
            }
        }

        // ---------------------------------------- the roll: quarters, eighths, sixteenths, and it goes up a drum
        if (build..drop).contains(&bar) {
            let k = bar - build;
            let hits = [4, 8, 16, 32][k as usize];
            for i in 0..hits {
                let x = i as f64 * 4.0 / hits as f64;
                if k < 3 || x < 2.5 {
                    let v = 52.0 + 17.0 * (k as f64 + x / 4.0);
                    w.note(RAVE, t + x, 0.05, if k < 2 { 38 } else { 40 }, v as u8);
                    if k > 0 && i % 2 == 0 {
                        w.note(RAVE, t + x, 0.05, 36, (v * 0.9) as u8);
                    }
                }
            }
            if k == 3 {
                // everything stops, and only the drummer calls
                for (s, key, v) in [(3.0, 38, 118), (3.25, 38, 70), (3.5, 36, 118), (3.75, 38, 122)] {
                    w.note(BRK, t + s, 0.1, key, v);
                }
            }
        }
    }

    // ------------------------------------------------ bass: a question in E, an answer that falls by semitones
    let ask: &[(f64, f64, u8)] = &[(0.0, 0.45, 28), (0.75, 0.2, 28), (1.5, 0.22, 40), (1.75, 0.22, 38), (2.25, 0.2, 28), (2.5, 0.42, 31), (3.25, 0.2, 28), (3.5, 0.4, 29)];
    let answer: &[(f64, f64, u8)] = &[(0.0, 0.45, 28), (0.75, 0.2, 28), (1.5, 0.45, 35), (2.0, 0.45, 34), (2.5, 0.45, 33), (3.0, 0.22, 31), (3.25, 0.22, 29), (3.5, 0.45, 26)];
    for bar in riff..end - 1 {
        let t = bar as f64 * 4.0;
        if (calm..drop).contains(&bar) || (solo..solo + 3).contains(&bar) {
            continue;
        }
        let line = if bar % 2 == 0 { ask } else { answer };
        let quiet = bar < first;
        for &(s, d, k) in line {
            w.note(REESE, t + s, d, k, if quiet { 84 } else if s == 0.0 { 118 } else { 104 });
            if !quiet && k < 36 {
                w.note(SUB, t + s, d, k, 96);
            }
        }
        // the filter speaks: open on the question, closing on the answer
        for i in 0..16 {
            let x = i as f64 / 16.0;
            let base = if quiet { 20.0 + 5.0 * (bar - riff) as f64 } else { 66.0 };
            let y = if bar % 2 == 0 { base + 26.0 * (x * 2.0 * std::f64::consts::PI).sin().abs() } else { base + 28.0 * (1.0 - x) };
            w.cc(REESE, t + x * 4.0, 74, y as u8);
        }
    }

    // ------------------------------------------------ acid: far away at first, then it climbs over everything
    let acid = [28u8, 28, 40, 28, 31, 28, 29, 40, 28, 38, 28, 28, 41, 40, 28, 35];
    for bar in 0..end - 1 {
        if !(bar < first || (calm + 4..drop).contains(&bar) || (drop + 8..solo).contains(&bar) || bar >= last) || bar == drop - 1 {
            continue;
        }
        for (s, k) in acid.iter().enumerate() {
            let t = bar as f64 * 4.0 + s as f64 * 0.25;
            if (s * 7 + bar as usize) % 11 == 0 {
                continue;
            }
            // some notes hold on until the next, and slide into it
            let d = if s % 4 == 2 { 0.27 } else { 0.15 };
            let up = if bar >= calm && bar < drop { 12 } else { 0 };
            w.note(ACID, t, d, k + 12 + up, if s % 8 == 2 || s % 8 == 7 { 122 } else { 78 });
        }
    }
    let mut ramp = |ch: u8, cc: u8, from: i32, to: i32, a: f64, b: f64| {
        let n = (to - from) * 8;
        for i in 0..n {
            w.cc(ch, from as f64 * 4.0 + i as f64 * 0.5, cc, (a + (b - a) * i as f64 / n as f64) as u8);
        }
    };
    ramp(ACID, 74, 0, first, 14.0, 96.0);
    ramp(ACID, 74, calm + 4, drop, 24.0, 118.0);
    ramp(ACID, 74, drop + 8, solo, 50.0, 90.0);
    ramp(ACID, 74, last, end - 1, 60.0, 112.0);
    ramp(ACID, 7, 0, 8, 84.0, 124.0);
    ramp(ACID, 7, drop + 8, drop + 9, 116.0, 116.0);
    ramp(PAD, 74, calm, drop - 1, 34.0, 112.0);

    // ------------------------------------------------ the hoover calls in the calm and comes back with everything
    let call: &[(f64, f64, u8)] = &[(0.0, 1.4, 64), (1.5, 0.45, 67), (2.0, 1.9, 65), (4.0, 1.4, 64), (5.5, 0.45, 62), (6.0, 1.9, 59)];
    let shout: &[(f64, f64, u8)] = &[(0.0, 0.7, 64), (0.75, 0.7, 64), (1.5, 0.4, 67), (2.0, 0.9, 70), (3.0, 0.9, 69), (4.0, 0.7, 64), (4.75, 0.7, 64), (5.5, 0.4, 62), (6.0, 1.7, 65)];
    for (bar, line, vel) in [
        (calm, call, 80), (calm + 2, call, 86), (calm + 4, call, 92), (calm + 6, call, 98), (drop + 8, shout, 108), (drop + 10, shout, 108), (drop + 12, shout, 112), (drop + 14, call, 112), (last + 8, shout, 110), (last + 10, shout, 110),
        (last + 12, shout, 114),
    ] {
        for &(s, d, k) in line {
            w.note(HOOVER, bar as f64 * 4.0 + s, d, k, vel);
        }
    }
    for b in calm..drop - 1 {
        for k in [40, 52, 59, if b % 4 < 2 { 65 } else { 64 }] {
            w.note(PAD, b as f64 * 4.0, 3.95, k, 78);
        }
    }

    // ------------------------------------------------ guitar: short and dry, off the beat, against the snare
    for bar in first + 8..end - 1 {
        if !((first + 8..calm).contains(&bar) || (drop..solo).contains(&bar) || bar >= last) || bar == 31 || bar == 59 {
            continue;
        }
        let hits: &[(f64, f64, u8)] = if bar % 2 == 0 { &[(0.0, 0.6, 40), (1.5, 0.35, 40), (2.5, 0.6, 43), (3.5, 0.4, 41)] } else { &[(0.0, 0.6, 40), (1.5, 0.4, 47), (2.0, 0.4, 46), (2.5, 0.9, 45)] };
        for &(s, d, k) in hits {
            for i in [0, 7, 12] {
                GTR.iter().for_each(|&g| w.note(g, bar as f64 * 4.0 + s, d, k + i, 108));
            }
        }
    }
    // what comes in backwards before each change
    for bar in [riff, first, calm, drop, last, last + 8] {
        w.note(RISE, bar as f64 * 4.0 - 3.0, 3.0, 60, if bar == drop { 80 } else { 100 });
    }

    // ------------------------------------------------ the last bar: three blows and out
    let e = (end - 1) as f64 * 4.0;
    for (s, long) in [(0.0, 0.4), (0.75, 0.4), (1.5, 2.5)] {
        w.note(BRK, e + s, 0.1, 36, 122);
        w.note(BRK, e + s, 0.1, 38, 118);
        w.note(RAVE, e + s, 0.1, 36, 122);
        w.note(REESE, e + s, long, 28, 118);
        w.note(SUB, e + s, long, 28, 100);
        for i in [0, 7, 12] {
            GTR.iter().for_each(|&g| w.note(g, e + s, long, 40 + i, 114));
        }
    }
    w.note(BRK, e + 1.5, 0.1, 49, 104);
    w.finish()
}

/// Darksynth in D minor: a horror film of 1984 scored by a metal band. Everything breathes with the kick; the theme comes
/// back three times, each one bigger, and the last a tone higher.
fn slasher() -> Vec<u8> {
    const BASS: u8 = 0;
    const SUB: u8 = 1;
    const LEAD: u8 = 2;
    const ARP: u8 = 3;
    const GTR: [u8; 2] = [4, 5];
    const STAB: u8 = 6;
    const PAD: u8 = 7;
    const CHOIR: u8 = 8;
    const DR: u8 = 9;
    const CYM: u8 = 10;
    const ORGAN: u8 = 11;
    const BELL: u8 = 12;
    const RISE: u8 = 13;
    const TWIN: u8 = 14;
    const SOLO: u8 = 15;
    let mut w = Writer::default();
    // at this tempo the echo of 380 ms is a dotted eighth
    w.tempo(0.0, 118.42);
    // GS: the reverb is a plate
    w.at(0.0, &[0xF0, 10, 0x41, 0x10, 0x42, 0x12, 0x40, 0x01, 0x30, 0x05, 0x0A, 0xF7]);
    // channel, bank, program, volume, pan, reverb, echo
    for (c, bank, p, vol, pan, rev, echo) in [
        (BASS, 9, 39, 126, 64, 0, 0), (SUB, 0, 39, 106, 64, 0, 0), (LEAD, 9, 81, 122, 64, 44, 46), (ARP, 8, 90, 96, 84, 30, 40), (GTR[0], 8, 30, 125, 6, 12, 0), (GTR[1], 0, 30, 125, 122, 12, 0),
        (STAB, 8, 62, 104, 64, 36, 20), (PAD, 0, 50, 92, 64, 60, 0), (CHOIR, 0, 52, 77, 64, 80, 0), (DR, 0, 31, 76, 64, 14, 0), (CYM, 120, 30, 72, 64, 18, 0), (ORGAN, 0, 19, 88, 64, 70, 0),
        (BELL, 0, 14, 112, 52, 80, 20), (RISE, 0, 119, 104, 64, 60, 0), (TWIN, 9, 81, 102, 34, 44, 40), (SOLO, 0, 30, 122, 76, 34, 40),
    ] {
        w.cc(c, 0.0, 0, bank);
        w.prog(c, p);
        w.cc(c, 0.0, 7, vol);
        w.cc(c, 0.0, 10, pan);
        w.cc(c, 0.0, 91, rev);
        w.cc(c, 0.0, 94, echo);
    }

    let (pulse, riff, theme, riff2, organ, calm, build, big, solo, stomp, last, coda, end) = (8, 16, 32, 48, 56, 64, 72, 80, 96, 112, 120, 136, 144);
    let at = |bar: i32| bar as f64 * 4.0;

    // (root as the bass plays it, minor)
    type Ch = (u8, bool);
    const DM: Ch = (26, true);
    const F: Ch = (29, false);
    const EB: Ch = (27, false);
    const GM: Ch = (31, true);
    const A: Ch = (33, false);
    const BB: Ch = (34, false);
    const THEME: [Ch; 16] = [DM, DM, BB, BB, GM, GM, EB, A, DM, F, BB, GM, EB, EB, A, A];
    const DUEL: [Ch; 8] = [DM, A, BB, F, GM, DM, EB, A];
    const TOCCATA: [Ch; 8] = [DM, DM, GM, A, BB, EB, A, A];
    let tones = |(r, minor): Ch| [r, r + if minor { 3 } else { 4 }, r + 7];
    // the same chord kept around one height, so that the voices move little
    let close = |c: Ch, low: u8| -> Vec<u8> {
        let mut v: Vec<u8> = tones(c).iter().map(|&k| low + (k + 120 - low) % 12).collect();
        v.sort();
        v
    };

    // ------------------------------------------------ drums
    // a letter each sixteenth: X strong, x weaker, g ghost, c the snare with the clap; 1 to 6, the toms from high to low
    let kit = |w: &mut Writer, bar: i32, kick: &str, snare: &str, push: f64| {
        let hit = |w: &mut Writer, s: usize, key: u8, v: f64| {
            // the hand is never twice the same
            let v = v + ((bar as usize * 31 + s * 17 + key as usize) % 9) as f64 - 4.0;
            w.note(DR, at(bar) + s as f64 * 0.25, 0.1, key, (v * push).clamp(8.0, 127.0) as u8);
        };
        for (s, c) in kick.chars().enumerate() {
            match c {
                'X' => hit(w, s, 36, 120.0),
                'x' => hit(w, s, 36, 96.0),
                _ => {}
            }
        }
        for (s, c) in snare.chars().enumerate() {
            match c {
                'c' => {
                    hit(w, s, 38, 121.0);
                    hit(w, s, 39, 84.0);
                }
                'X' => hit(w, s, 38, 118.0),
                'x' => hit(w, s, 38, 92.0),
                'g' => hit(w, s, 38, 36.0),
                '1'..='6' => hit(w, s, [50, 48, 47, 45, 43, 41][c as usize - '1' as usize], 114.0),
                _ => {}
            }
        }
    };
    let hats = |w: &mut Writer, bar: i32, kind: u8| {
        for s in 0..16 {
            let t = at(bar) + s as f64 * 0.25;
            match kind {
                // sixteenths, with the open one between the kicks
                0 if s % 4 == 2 => w.note(CYM, t, 0.1, 46, 84),
                0 => w.note(CYM, t, 0.1, 42, if s % 4 == 0 { 70 } else { 48 }),
                1 if s % 4 == 2 => w.note(CYM, t, 0.1, 42, 74),
                // crashes and china in quarters: the chorus
                2 if s % 4 == 0 => w.note(CYM, t, 0.1, 57, if s % 8 == 0 { 76 } else { 62 }),
                2 if s % 4 == 2 => w.note(CYM, t, 0.1, 46, 80),
                2 => w.note(CYM, t, 0.1, 70, 50),
                3 if s % 4 == 0 => w.note(CYM, t, 0.1, 53, 70),
                _ => {}
            }
        }
    };
    const FLOOR: &str = "X...X...X...X...";
    const BACK: &str = "....c.......c...";
    let fills = [("X...X...X.......", "....c...x.XX1133"), ("X...X...X...X...", "....c..x11223456"), ("X..X..X...X.....", "x..X..X.x.XXXXXX"), ("X.X.....X.......", "....1.12.23.3456")];
    for bar in 0..end {
        // which part this is, and how far inside it
        let from = *[0, pulse, riff, theme, riff2, organ, calm, build, big, solo, stomp, last, coda, end].iter().rev().find(|&&s| s <= bar).unwrap();
        let n = bar - from;
        let to = [pulse, riff, theme, riff2, organ, calm, build, big, solo, stomp, last, coda, end].into_iter().find(|&s| s > bar).unwrap();
        let fill = bar == to - 1;
        if from == pulse {
            // only the heart, and then the hats
            if !fill {
                kit(&mut w, bar, FLOOR, "", 0.9);
                if n >= 4 {
                    hats(&mut w, bar, 1);
                }
            } else {
                kit(&mut w, bar, "X.......X.......", "........11223456", 1.0);
            }
        } else if from == riff || from == riff2 || from == coda && bar < end - 2 {
            let (k, s) = match n % 8 {
                _ if fill => fills[(bar / 8) as usize % 2],
                7 => fills[3],
                3 => ("X...X...X.X.X...", "....c.......c..g"),
                1 | 5 => ("X...X..xX...X.x.", BACK),
                _ => (FLOOR, BACK),
            };
            kit(&mut w, bar, k, s, 1.0);
            hats(&mut w, bar, 0);
        } else if from == theme || from == big || from == last {
            let (k, s) = match n % 8 {
                _ if fill => fills[2],
                7 => fills[1],
                2 | 6 => ("X...X...X..xX.x.", BACK),
                3 => ("X...X..xX...X...", "....c..g....c.gg"),
                _ => (FLOOR, BACK),
            };
            // from the big one on, the feet of a metal drummer
            let k = if from != theme && !fill && n % 4 == 1 { "X.xxX.xxX.xxX.xx" } else { k };
            kit(&mut w, bar, k, s, 1.0);
            hats(&mut w, bar, if from == theme { 0 } else { 2 });
        } else if from == organ && n >= 4 {
            // the toms walk under the organ
            kit(&mut w, bar, "X.......X.......", if fill { "5.5.4.4.3.3.2211" } else if n % 2 == 0 { "......65......65" } else { "......65....3456" }, 0.92);
        } else if from == calm && n >= 4 {
            kit(&mut w, bar, "X.........x.....", if fill { "........c...3456" } else { "........c......." }, 0.86);
            hats(&mut w, bar, 1);
        } else if from == build {
            let k = n / 2;
            for i in 0..[4, 8, 16, 16][k as usize] {
                let x = i as f64 * 4.0 / [4, 8, 16, 16][k as usize] as f64;
                if bar == to - 1 && x >= 2.0 {
                    break;
                }
                let v = 50.0 + 8.5 * (n as f64 + x / 4.0);
                w.note(DR, at(bar) + x, 0.05, 38, v as u8);
                if x.fract() == 0.0 {
                    w.note(DR, at(bar) + x, 0.05, 36, (v + 10.0) as u8);
                }
            }
            if fill {
                // silence, and three blows of the toms
                for (x, k) in [(3.0, 47), (3.25, 45), (3.5, 43), (3.75, 41)] {
                    w.note(DR, at(bar) + x, 0.1, k, 122);
                }
            }
        } else if from == solo {
            let (k, s) = match n % 8 {
                _ if fill => fills[2],
                7 => fills[1],
                _ if n < 8 => (["X...X...X...X...", "X...X..xX...X.x."][n as usize % 2], BACK),
                // double bass under the last half
                _ => ("XxxxXxxxXxxxXxxx", BACK),
            };
            kit(&mut w, bar, k, s, 1.0);
            hats(&mut w, bar, if n < 8 { 0 } else { 3 });
        } else if from == stomp {
            // half the speed, twice the weight
            let (k, s) = if fill { ("X...............", "....XX..XX..XXXX") } else if n % 2 == 0 { ("X.....X.x.......", "........c.......") } else { ("X..X..X.....x.x.", "........c.....g.") };
            kit(&mut w, bar, k, s, 1.05);
            hats(&mut w, bar, if fill { 9 } else { 3 });
            w.note(CYM, at(bar), 0.1, 49, 84);
        }
    }
    for bar in [riff, riff + 8, theme, theme + 8, riff2, calm, big, big + 8, solo, solo + 8, stomp, last, last + 8, coda, coda + 4] {
        w.note(CYM, at(bar), 0.1, 49, 100);
        w.note(DR, at(bar), 0.1, 57, 72);
    }

    // ------------------------------------------------ the riff: a pedal on the low D that jumps an octave and falls by a semitone
    // four bars, semitones over D in base 13 (c is the octave); a dot is silence
    let line = ["0.00c.000.003.1.", "0.00c.006.653.1.", "0.00c.000.003.1.", "0.00c.008.87665."];
    let play_line = |w: &mut Writer, bar: i32, n: usize, up: u8, chs: &[(u8, u8)]| {
        let l = line[n % 4].as_bytes();
        for (s, c) in l.iter().enumerate() {
            let Some(k) = (*c as char).to_digit(13) else { continue };
            let long = l.get(s + 1) == Some(&b'.');
            for &(ch, vel) in chs {
                let v = vel + if s % 4 == 0 { 12 } else { 0 };
                w.note(ch, at(bar) + s as f64 * 0.25, if long { 0.42 } else { 0.2 }, 26 + up + k as u8, v.min(127));
            }
        }
    };
    let power = |w: &mut Writer, t: f64, d: f64, root: u8, vel: u8| {
        for k in [0, 7, 12] {
            GTR.iter().for_each(|&g| w.note(g, t, d, root + k, vel));
        }
    };
    // guitar with the hand on the bridge: single low notes, and the chords where the line leaves the pedal
    let chug = |w: &mut Writer, bar: i32, n: usize, up: u8| {
        let l = line[n % 4].as_bytes();
        for (s, c) in l.iter().enumerate() {
            let t = at(bar) + s as f64 * 0.25;
            match (*c as char).to_digit(13) {
                Some(0) => GTR.iter().for_each(|&g| w.note(g, t, 0.13, 38 + up, if s % 4 == 0 { 112 } else { 92 })),
                Some(k) if k < 12 => power(w, t, if l.get(s + 1) == Some(&b'.') { 0.42 } else { 0.2 }, 38 + up + k as u8, 112),
                _ => {}
            }
        }
    };
    let stab = |w: &mut Writer, t: f64, d: f64, c: Ch, vel: u8| {
        for k in close(c, 57) {
            w.note(STAB, t, d, k, vel);
        }
        w.note(STAB, t, d, 38 + (c.0 - 26) % 12, vel);
    };
    for bar in (pulse..riff - 1).chain(riff..theme).chain(riff2..organ).chain(coda..end - 2) {
        let up = if bar >= coda { 2 } else { 0 };
        let n = (bar % 4) as usize;
        if bar < riff {
            // from far away, with the filter almost closed: only the pedal
            for s in 0..16 {
                if s % 4 != 1 {
                    w.note(BASS, at(bar) + s as f64 * 0.25, 0.2, if s % 8 == 4 { 38 } else { 26 }, if s % 4 == 0 { 96 } else { 78 });
                }
            }
            continue;
        }
        play_line(&mut w, bar, n, up, &[(BASS, 100), (SUB, 84)]);
        if bar >= riff + 8 {
            chug(&mut w, bar, n, up);
        }
        let c = |c: Ch| (c.0 + up, c.1);
        if bar >= riff + 4 && bar < theme || bar >= riff2 {
            match n {
                0 | 2 => {
                    stab(&mut w, at(bar), 0.3, c(DM), 108);
                    stab(&mut w, at(bar) + 1.5, 0.3, c(DM), 96);
                    stab(&mut w, at(bar) + 3.0, 0.42, c(F), 104);
                    stab(&mut w, at(bar) + 3.5, 0.42, c(EB), 104);
                }
                1 => {
                    stab(&mut w, at(bar), 0.3, c(DM), 108);
                    stab(&mut w, at(bar) + 2.0, 1.8, c(EB), 112);
                }
                _ => {
                    stab(&mut w, at(bar), 0.3, c(DM), 108);
                    stab(&mut w, at(bar) + 2.0, 0.9, c(BB), 110);
                    stab(&mut w, at(bar) + 3.0, 0.9, c(A), 114);
                }
            }
        }
    }

    // ------------------------------------------------ under the chords: sixteenths that gallop and jump
    let gallop = |w: &mut Writer, bar: i32, (r, _): Ch, up: u8, next: u8| {
        for s in 0..16 {
            if s % 4 == 1 {
                continue;
            }
            let t = at(bar) + s as f64 * 0.25;
            // the last two notes walk to the next chord
            let k = match s {
                14 | 15 if next > r => next - (16 - s as u8),
                14 | 15 if next < r => next + (16 - s as u8),
                _ if s % 8 == 6 => r + 12,
                _ => r,
            };
            w.note(BASS, t, 0.2, k + up, if s % 4 == 0 { 114 } else { 98 });
            w.note(SUB, t, 0.2, k.min(37) + up, 84);
        }
    };
    let song = |bar: i32| -> Option<(Ch, u8, Ch)> {
        let (list, from, up): (&[Ch], i32, u8) = match bar {
            _ if (theme..riff2).contains(&bar) => (&THEME, theme, 0),
            _ if (big..solo).contains(&bar) => (&THEME, big, 0),
            _ if (solo..stomp).contains(&bar) => (&DUEL, solo, 0),
            _ if (last..coda).contains(&bar) => (&THEME, last, 2),
            _ => return None,
        };
        let n = (bar - from) as usize;
        Some((list[n % list.len()], up, list[(n + 1) % list.len()]))
    };
    for bar in theme..coda {
        let Some((c, up, next)) = song(bar) else { continue };
        gallop(&mut w, bar, c, up, next.0);
        let quiet = bar < riff2;
        let high = (c.0 + up, c.1);
        // the wall: strings and, in the big ones, the choir and the guitars
        for k in close(high, 57) {
            w.note(PAD, at(bar), 4.0, k, if quiet { 74 } else { 88 });
            if !quiet && !(solo..stomp).contains(&bar) {
                w.note(CHOIR, at(bar), 4.0, k, 98);
                w.note(CHOIR, at(bar), 4.0, k + 12, 88);
            }
        }
        let g = 38 + (c.0 - 26) + up;
        let g = if g > 45 { g - 12 } else { g }.max(38);
        if (solo..stomp).contains(&bar) {
            // short, to leave room for the duel
            for (s, d) in [(0.0, 0.6), (0.75, 0.4), (1.5, 0.4), (2.0, 0.6), (2.75, 0.4), (3.5, 0.4)] {
                power(&mut w, at(bar) + s, d, g, 104);
            }
        } else if !quiet {
            for (s, d) in [(0.0, 1.4), (1.5, 1.4), (3.0, 0.45), (3.5, 0.45)] {
                power(&mut w, at(bar) + s, d, g, 110);
            }
        } else if bar >= theme + 8 {
            power(&mut w, at(bar), 3.9, g, 100);
        }
        if quiet {
            for s in [0.0, 1.5] {
                stab(&mut w, at(bar) + s, 0.3, c, 84);
            }
        }
    }

    // ------------------------------------------------ the clockwork: an arpeggio that is almost never silent
    let clock = |w: &mut Writer, bar: i32, c: Ch, up: u8, vel: u8| {
        let t = close((c.0 + up, c.1), 62);
        for (s, i) in [0, 3, 1, 4, 2, 3, 1, 5, 0, 3, 2, 4, 1, 3, 2, 5].into_iter().enumerate() {
            let k = t[i % 3] + 12 * (i / 3) as u8;
            w.note(ARP, at(bar) + s as f64 * 0.25, 0.16, k, if s % 4 == 0 { vel + 16 } else if s % 4 == 2 { vel } else { vel - 14 });
        }
    };
    const NIGHT: [Ch; 4] = [DM, DM, EB, DM];
    for bar in 4..riff - 1 {
        clock(&mut w, bar, NIGHT[bar as usize % 4], 0, 84);
    }
    for bar in (theme..riff2).chain(big..solo).chain(last..coda) {
        let (c, up, _) = song(bar).unwrap();
        clock(&mut w, bar, c, up, 88);
    }
    const FAR: [Ch; 8] = [DM, DM, BB, BB, GM, GM, A, A];
    for bar in calm..big - 1 {
        clock(&mut w, bar, if bar < build { FAR[(bar - calm) as usize] } else { [DM, EB, F, GM, EB, GM, A, A][(bar - build) as usize] }, if bar >= build + 4 { 12 } else { 0 }, 84);
    }
    let mut ramp = |ch: u8, cc: u8, from: i32, to: i32, a: f64, b: f64| {
        let n = (to - from) * 8;
        for i in 0..=n {
            w.cc(ch, (at(from) + i as f64 * 0.5 - 0.02).max(0.0), cc, (a + (b - a) * i as f64 / n as f64) as u8);
        }
    };
    ramp(ARP, 74, 4, riff, 16.0, 88.0);
    ramp(ARP, 74, theme, theme + 1, 64.0, 64.0);
    ramp(ARP, 74, calm, build, 22.0, 60.0);
    ramp(ARP, 74, build, big, 60.0, 112.0);
    ramp(ARP, 74, big, big + 1, 70.0, 70.0);
    ramp(BASS, 74, pulse, riff - 1, 6.0, 70.0);
    ramp(BASS, 74, riff, riff + 1, 64.0, 64.0);
    ramp(STAB, 74, build, big - 1, 20.0, 92.0);
    ramp(STAB, 74, big, big + 1, 64.0, 64.0);
    ramp(PAD, 74, 0, pulse, 20.0, 50.0);
    ramp(PAD, 74, theme, theme + 1, 60.0, 60.0);
    ramp(PAD, 74, calm, big - 1, 30.0, 100.0);
    ramp(PAD, 74, big, big + 1, 64.0, 64.0);

    // ------------------------------------------------ the beginning: a bell, and somebody breathing in the dark
    for (bar, k) in [(0, 62), (2, 62), (4, 62), (6, 63)] {
        w.note(BELL, at(bar), 7.0, k, 104);
    }
    for (bar, ks) in [(0, [38, 50, 57]), (2, [38, 51, 57]), (4, [38, 50, 53]), (6, [39, 51, 55])] {
        for k in ks {
            w.note(PAD, at(bar), 8.0, k, 78);
            if bar >= 2 {
                w.note(CHOIR, at(bar), 8.0, k + 12, 70 + bar as u8 * 2);
            }
        }
    }
    for (bar, c) in [(pulse, DM), (pulse + 2, EB), (pulse + 4, DM), (pulse + 6, A)] {
        for k in close(c, 50) {
            w.note(PAD, at(bar), if bar == pulse + 6 { 4.0 } else { 8.0 }, k, 78);
        }
    }

    // ------------------------------------------------ the theme
    let tune: &[(f64, u8)] = &[
        (1.5, 69), (1.5, 74), (1.0, 76), (3.0, 77), (0.5, 76), (0.5, 74), (1.5, 74), (1.5, 77), (1.0, 79), (2.5, 77), (1.5, 74),
        (1.5, 82), (1.5, 81), (1.0, 79), (2.0, 74), (1.0, 79), (1.0, 77), (1.5, 79), (0.5, 77), (2.0, 75), (2.0, 76), (2.0, 73),
        (1.5, 81), (1.5, 77), (1.0, 74), (1.5, 84), (1.5, 81), (1.0, 77), (1.5, 82), (0.5, 81), (2.0, 77), (1.5, 79), (0.5, 81), (2.0, 82),
        (1.5, 82), (1.5, 79), (1.0, 75), (3.0, 79), (0.5, 77), (0.5, 75), (1.0, 76), (1.0, 81), (2.0, 85), (1.5, 88), (0.5, 86), (2.0, 85),
    ];
    // the notes of the chord just under each one: the second voice
    let under = |t: f64, k: u8, from: i32| -> u8 {
        let c = THEME[((t / 4.0) as i32 - from) as usize % 16];
        let set = tones(c).map(|x| x % 12);
        (1..12).map(|d| k - d).filter(|x| set.contains(&(x % 12))).find(|x| k - x >= 3).unwrap()
    };
    for (from, up, twin, high) in [(theme, 0, false, false), (big, 0, true, false), (last, 2, true, true)] {
        let mut t = at(from);
        for (i, &(d, k)) in tune.iter().enumerate() {
            let v = if d >= 2.0 { 114 } else { 104 };
            // it breathes at the end of each four bars; the rest is tied
            let d2 = if (t + d) % 16.0 == 0.0 { d - 0.25 } else { d };
            w.note(LEAD, t, d2, k + up, v);
            if twin {
                w.note(TWIN, t, d2, under(t, k, from) + up, v - 6);
            }
            if high && i >= 22 {
                // the guitar joins the last half, an octave below
                w.note(SOLO, t, d2 + 0.02, k + up - 12, 108);
            }
            t += d;
        }
    }

    // ------------------------------------------------ the organ: a chapel, and nobody has opened it in years
    for (n, &c) in TOCCATA.iter().enumerate() {
        let t = at(organ + n as i32);
        let up = close(c, 69);
        for k in close(c, 50) {
            w.note(ORGAN, t, if n == 7 { 3.8 } else { 3.95 }, k, 92);
            if n >= 4 {
                w.note(CHOIR, t, 4.0, k + 12, 104);
            }
        }
        w.note(ORGAN, t, 3.95, c.0 + 12, 100);
        // the right hand: the pedal note against a voice that climbs and falls
        let run = [2, 1, 0, 1, 2, 3, 2, 1];
        for s in 0..16 {
            let i: usize = if n % 2 == 0 { run[s / 2] } else { run[7 - s / 2] };
            let k = if s % 2 == 1 { up[0] } else { up[i % 3] + 12 * (i / 3) as u8 };
            // a leading note before the turn
            let k = if s == 14 { up[0] - 1 } else if s % 2 == 0 && k == up[0] { k + 12 } else { k };
            w.note(ORGAN, t + s as f64 * 0.25, 0.23, k, 96);
        }
        if n >= 4 {
            w.note(SUB, t, 3.8, c.0, 92);
            w.note(BASS, t, 3.8, c.0, 84);
        }
    }

    // ------------------------------------------------ calm: the theme, remembered by a bell and a choir
    for (b, c) in FAR.iter().enumerate() {
        let t = at(calm + b as i32);
        for k in close(*c, 53) {
            w.note(PAD, t, 4.0, k, 72);
            w.note(CHOIR, t, 4.0, k + 12, 76);
        }
        w.note(SUB, t, 3.9, c.0, 80);
    }
    for (b, d, k) in [(0.0, 1.5, 69), (1.5, 1.5, 74), (3.0, 1.0, 76), (4.0, 4.0, 77), (8.0, 1.5, 74), (9.5, 1.5, 77), (11.0, 1.0, 79), (12.0, 4.0, 77), (16.0, 1.5, 82), (17.5, 1.5, 81), (19.0, 1.0, 79), (20.0, 4.0, 74), (24.0, 2.0, 76), (26.0, 2.0, 73), (28.0, 4.0, 69)] {
        w.note(BELL, at(calm) + b, d, k, 90);
        if b >= 16.0 {
            w.note(TWIN, at(calm) + b, d, k - 12, 76);
        }
    }

    // ------------------------------------------------ the build: the stabs come nearer, everything climbs
    for (n, c) in [DM, EB, F, GM, EB, GM, A, A].into_iter().enumerate() {
        let bar = build + n as i32;
        let long = if bar == big - 1 { 2.0 } else { 4.0 };
        for k in close(c, 57) {
            w.note(PAD, at(bar), long, k, 84);
            w.note(CHOIR, at(bar), long, k + 12, 80 + n as u8 * 4);
        }
        for i in 0..(long * 2.0) as i32 {
            w.note(BASS, at(bar) + i as f64 * 0.5, 0.4, c.0, 84 + n as u8 * 4);
            if n >= 4 || i % 2 == 0 {
                stab(&mut w, at(bar) + i as f64 * 0.5, 0.25, c, 80 + n as u8 * 5);
            }
        }
        if n >= 4 && n < 7 {
            power(&mut w, at(bar), 3.9, 38 + (c.0 - 26), 100);
        }
    }
    power(&mut w, at(big - 1), 1.9, 45, 110);

    // ------------------------------------------------ the duel: the guitar speaks, the machine answers, and they end together
    let say: &[(f64, u8)] = &[
        (1.0, 74), (0.5, 77), (0.5, 76), (0.5, 74), (0.5, 73), (1.0, 74), (1.5, 76), (0.5, 73), (0.5, 76), (0.5, 79), (1.0, 81),
        (1.0, 82), (0.5, 81), (0.5, 79), (0.5, 77), (0.5, 74), (1.0, 77), (2.5, 81), (0.5, 79), (0.5, 77), (0.5, 76),
    ];
    let mut t = at(solo);
    for &(d, k) in say {
        w.note(SOLO, t, d + 0.03, k, if d >= 1.0 { 118 } else { 106 });
        t += d;
    }
    // sixteenths over the chord: it goes up in threes, turns at the top and falls
    let sweep = [0usize, 1, 2, 1, 2, 3, 2, 3, 4, 3, 4, 5, 4, 3, 2, 1];
    let run = |w: &mut Writer, ch: u8, bar: i32, c: Ch, low: u8, from: usize, vel: u8| {
        let t = close(c, low);
        for (s, i) in sweep.iter().enumerate() {
            // every other bar upside down, so that the hand does not go back to look for the beginning
            let i = if bar % 2 == 1 { 5 - i } else { *i } + from;
            w.note(ch, at(bar) + s as f64 * 0.25, 0.25, t[i % 3] + 12 * (i / 3) as u8, if s % 4 == 0 { vel + 12 } else { vel });
        }
    };
    for n in 0..4 {
        run(&mut w, LEAD, solo + 4 + n, DUEL[4 + n as usize], 62, 0, 98);
    }
    for n in 0..7 {
        let c = DUEL[n as usize];
        run(&mut w, LEAD, solo + 8 + n, c, 62, 1, 98);
        // the same notes one step of the chord below: two hands
        run(&mut w, SOLO, solo + 8 + n, c, 62, 0, 100);
    }
    for (ch, off) in [(LEAD, 0), (SOLO, 12)] {
        // the last bar climbs the harmonic minor scale up to the top
        for (s, k) in [69, 70, 73, 74, 76, 77, 79, 81, 82, 85, 86, 88].into_iter().enumerate() {
            w.note(ch, at(solo + 15) + s as f64 * 0.25, 0.25, k - off, 112);
        }
        w.note(ch, at(solo + 15) + 3.0, 1.0, 93 - off, 120);
    }

    // ------------------------------------------------ the stomp
    for n in 0..8 {
        let bar = stomp + n;
        let hits: &[(f64, f64, u8)] = match n {
            7 => &[(0.0, 0.9, 7), (1.0, 0.9, 7), (2.0, 0.9, 8), (3.0, 0.9, 7)],
            _ if n % 2 == 0 => &[(0.0, 1.4, 0), (1.5, 0.4, 0), (2.5, 0.4, 0), (3.0, 0.45, 3), (3.5, 0.45, 1)],
            _ => &[(0.0, 0.7, 0), (0.75, 0.7, 0), (1.5, 0.9, 0), (2.5, 0.4, 6), (3.0, 0.45, 5), (3.5, 0.45, 1)],
        };
        for &(s, d, k) in hits {
            let t = at(bar) + s;
            power(&mut w, t, d, 38 + k, 118);
            w.note(BASS, t, d, 26 + k, 120);
            w.note(SUB, t, d, 26 + k, 96);
            if n >= 4 {
                stab(&mut w, t, d, (26 + k, n != 7), 108);
            }
        }
        if n >= 2 {
            // one long note that rubs against the riff
            let k = [62, 62, 63, 63, 65, 65, 69, 69][n as usize];
            w.note(CHOIR, at(bar), 4.0, k, 112);
            w.note(CHOIR, at(bar), 4.0, k + 12, 104);
        }
        if n % 4 == 0 {
            w.note(BELL, at(bar), 8.0, 62, 116);
        }
    }

    // ------------------------------------------------ what comes in backwards before each change
    for bar in [pulse, riff, theme, riff2, calm, big, solo, stomp, last, coda] {
        w.note(RISE, at(bar) - 3.0, 3.0, 60, if bar == big || bar == last { 116 } else { 98 });
    }
    // the end of the stabs falls like a tape that stops
    for bar in [theme, organ, big] {
        for i in 0..=16 {
            w.bend(STAB, at(bar) - 1.0 + i as f64 / 16.0, -(i as f64 / 16.0).powi(2));
        }
        w.bend(STAB, at(bar) - 0.01, 0.0);
    }

    // ------------------------------------------------ everything makes way for the kick
    for bar in pulse..end - 2 {
        let straight = (pulse..organ).contains(&bar) || (big..stomp).contains(&bar) || bar >= last;
        if !straight || bar == riff - 1 {
            continue;
        }
        for q in 0..4 {
            for (ch, deep) in [(BASS, 0.62), (SUB, 0.75), (PAD, 0.72), (CHOIR, 0.55), (STAB, 0.4), (ARP, 0.5), (GTR[0], 0.35), (GTR[1], 0.35), (LEAD, 0.22), (TWIN, 0.22)] {
                for i in 0..9 {
                    let x = i as f64 / 8.0;
                    // gone at once, and back in the middle of the beat
                    let g = 1.0 - deep * (1.0 - x).powf(1.4);
                    w.cc(ch, at(bar) + q as f64 + x * 0.55, 11, (127.0 * g) as u8);
                }
            }
        }
    }
    // and in the parts without it, everything is open; a wave for the choir
    for bar in [organ, stomp, end - 2, riff - 1] {
        for ch in [BASS, SUB, PAD, CHOIR, STAB, ARP, GTR[0], GTR[1], LEAD, TWIN] {
            w.cc(ch, at(bar) - 0.01, 11, 127);
        }
    }

    // ------------------------------------------------ the last blows, and the bell stays alone
    let e = at(end - 2);
    for (s, long) in [(0.0, 0.4), (0.75, 0.4), (1.5, 0.4), (2.5, 5.0)] {
        for (k, v) in [(36, 124), (38, 122), (39, 90)] {
            w.note(DR, e + s, 0.1, k, v);
        }
        power(&mut w, e + s, long, 40, 118);
        stab(&mut w, e + s, long, (28, true), 114);
        w.note(BASS, e + s, long, 28, 120);
        w.note(SUB, e + s, long, 28, 98);
    }
    w.note(CYM, e + 2.5, 0.1, 49, 112);
    w.note(DR, e + 2.5, 0.1, 57, 90);
    for k in [52, 64, 67, 71] {
        w.note(CHOIR, e + 2.5, 6.0, k, 104);
    }
    w.note(BELL, e + 2.5, 9.0, 64, 112);
    w.note(BELL, e + 8.0, 9.0, 64, 84);
    w.finish()
}

/// Alternative metal, slow and tuned down to C sharp: verses under water, choruses like a wall, and a riff that drags.
fn abyss() -> Vec<u8> {
    // two players of the wall, each with his amplifier
    const WALL: [u8; 2] = [0, 1];
    const CLEAN: u8 = 2;
    const FAR: u8 = 3;
    const HIGH: u8 = 4;
    const VOICE: u8 = 5;
    const VOICE2: u8 = 6;
    const BASS: u8 = 7;
    const DIRTY: u8 = 8;
    const DR: u8 = 9;
    const PAD: u8 = 10;
    const RISE: u8 = 11;
    let mut w = Writer::default();
    // the echo of 380 ms is an eighth
    w.tempo(0.0, 78.95);
    // channel, bank, program, volume, pan, reverb, echo
    for (c, bank, p, vol, pan, rev, echo) in [
        (WALL[0], 8, 30, 125, 4, 14, 0), (WALL[1], 0, 30, 125, 124, 14, 0), (CLEAN, 8, 27, 104, 40, 60, 20), (FAR, 8, 27, 92, 98, 84, 70), (HIGH, 0, 30, 80, 78, 50, 60), (VOICE, 8, 52, 104, 64, 56, 30),
        (VOICE2, 8, 52, 70, 76, 64, 30), (BASS, 0, 33, 108, 64, 8, 0), (DIRTY, 8, 34, 104, 64, 4, 0), (DR, 0, 16, 108, 64, 52, 0), (PAD, 0, 89, 48, 64, 80, 0), (RISE, 0, 119, 92, 64, 70, 0),
    ] {
        w.cc(c, 0.0, 0, bank);
        w.prog(c, p);
        w.cc(c, 0.0, 7, vol);
        w.cc(c, 0.0, 10, pan);
        w.cc(c, 0.0, 91, rev);
        w.cc(c, 0.0, 94, echo);
    }
    let (riff, verse, pre, chorus, riff2, verse2, pre2, chorus2, bridge, fall, last, out, end) = (4, 12, 20, 24, 32, 36, 44, 48, 56, 64, 72, 84, 90);
    let at = |bar: i32| bar as f64 * 4.0;
    let mut seed = 11u32;
    let mut rnd = move |a: f64, b: f64| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        a + (b - a) * (seed >> 8) as f64 / (1u32 << 24) as f64
    };

    // ------------------------------------------------ drums
    // kick, snare, and what the right hand does: x hat, o open hat, r ride, b its bell, c crash, h china; g is a ghost, d a drag
    let mut kit = |w: &mut Writer, bar: i32, k: &str, s: &str, h: &str, push: f64| {
        let mut hit = |w: &mut Writer, i: f64, key: u8, v: f64, late: f64| {
            // the snare drags its feet: that is half of the weight
            w.note(DR, at(bar) + i * 0.25 + late + rnd(-0.004, 0.004), 0.1, key, ((v + rnd(-5.0, 5.0)) * push).clamp(6.0, 127.0) as u8);
        };
        for (i, c) in k.chars().enumerate() {
            match c {
                'X' => hit(w, i as f64, 36, 118.0, 0.0),
                'x' => hit(w, i as f64, 36, 92.0, 0.0),
                _ => {}
            }
        }
        for (i, c) in s.chars().enumerate() {
            let i = i as f64;
            match c {
                'X' => hit(w, i, 38, 121.0, 0.018),
                'x' => hit(w, i, 38, 90.0, 0.012),
                'g' => hit(w, i, 38, 32.0, 0.006),
                'd' => {
                    hit(w, i, 38, 36.0, 0.0);
                    hit(w, i + 0.5, 38, 46.0, 0.0);
                }
                '1'..='4' => hit(w, i, [48, 45, 43, 41][c as usize - '1' as usize], 114.0, 0.0),
                _ => {}
            }
        }
        for (i, c) in h.chars().enumerate() {
            let strong = i % 4 == 0;
            let (key, v) = match c {
                'x' => (42, if strong { 86.0 } else if i % 2 == 0 { 66.0 } else { 44.0 }),
                'o' => (46, 84.0),
                'r' => (51, if strong { 92.0 } else { 70.0 }),
                'b' => (53, 90.0),
                'c' => (49, 112.0),
                'C' => (57, 108.0),
                'h' => (52, 104.0),
                _ => continue,
            };
            hit(w, i as f64, key, v, 0.0);
        }
    };
    const GROOVE: [(&str, &str, &str); 4] = [
        ("X.....x...X..x..", "....X..g.g..X..g", "x.xxx.x.x.xxx.o."), ("X..x......X.....", "....X.g..g..X.g.", "x.x.x.xxx.x.x.x."), ("X.....x..xX.....", "....X..g.g..X..g", "x.xxx.x.x.xxx.x."),
        ("X..x....x.X...x.", "....X.gd.g..Xg.x", "x.x.x.o.x.x.o..."),
    ];
    const WIDE: [(&str, &str, &str); 4] = [
        ("X..x..X...X..x..", "....X.......X..g", "c...C...c...C..."), ("X..x..X.x...X...", "....X..g....X...", "c...C...c...C..."), ("X..x..X...X..xx.", "....X.......X.g.", "c...C...c...C..."),
        ("X..x..X.x.X.....", "....X..g....X.xx", "c...C...c...C..."),
    ];
    const FILL: [(&str, &str, &str); 3] = [("X..x..X...x...x.", "....X..xx.11223d", "c...C..........."), ("X.....X.....X...", "....X.xx11.2233.", "x.x.x..........."), ("X...X...X...X...", "x.x.xxxx1122334X", "c...............")];
    for bar in 2..end {
        let (k, s, h, push) = match bar {
            _ if bar < riff => if bar == riff - 1 { ("..............x.", "............1.34", "", 0.9) } else { continue },
            _ if bar < verse || (riff2..verse2).contains(&bar) => {
                let n = if bar < verse { bar - riff } else { bar - riff2 };
                if bar == verse - 1 || bar == verse2 - 1 { ("X..xx.X..xXX....", "....X.......X.xx", "c...o...o.......", 1.0) } else if n % 2 == 0 { ("X..xx.X...xXX...", "....X..g.g..X...", if n % 4 == 0 { "c...o...o...o..." } else { "o...o...o...o..." }, 1.0) } else { ("X..xx.X...xXX.X.", "....X..g.g..X..g", "o...o...o...o...", 1.0) }
            }
            _ if (verse..pre).contains(&bar) || (verse2..pre2).contains(&bar) => { let g = GROOVE[bar as usize % 4]; (g.0, g.1, g.2, if bar < pre { 0.74 } else { 0.82 }) }
            _ if bar == chorus - 1 || bar == chorus2 - 1 => { let f = FILL[2]; (f.0, f.1, f.2, 0.98) }
            _ if (pre..chorus).contains(&bar) || (pre2..chorus2).contains(&bar) => ("X.....X...X.....", "............X...", "r.r.r.r.r.r.b.r.", 0.84),
            _ if (chorus..riff2).contains(&bar) || (chorus2..bridge).contains(&bar) || (last..out).contains(&bar) => {
                let to = if bar < riff2 { riff2 } else if bar < bridge { bridge } else { out };
                if bar == to - 1 { let f = FILL[0]; (f.0, f.1, f.2, 1.0) } else { let g = WIDE[bar as usize % 4]; (g.0, g.1, g.2, 1.0) }
            }
            _ if (bridge..fall).contains(&bar) => match bar - bridge {
                0..=1 => continue,
                2..=5 => ("X.........x.....", "......4......4.3", "r...r...r...r...", 0.62),
                6 => ("X...x...X...x...", "4.4.4.4.4.4.4.4.", "r...r...r...r...", 0.76),
                _ => ("X...X...X.......", "4.4.3.3.22......", "", 0.95),
            },
            _ if (fall..last).contains(&bar) => match (bar - fall) % 4 {
                _ if bar == last - 1 => ("X.....X.X.......", "....X...X.XX1234", "h...h...h.......", 1.02),
                0 => ("X.......x.xX....", "........X.......", "h...h...h...h...", 1.0),
                2 => ("X.......x.xX....", "........X......g", "h...h...h...h...", 1.0),
                _ => ("X.....x.X...X...", "........X.....g.", "h...h...h...h...", 1.0),
            },
            _ => continue,
        };
        kit(&mut w, bar, k, s, h, push);
    }

    // ------------------------------------------------ the riff. A letter each sixteenth: a chord that begins, - it goes on,
    // o the low string with the palm
    // `hard`: with how much of the arm. What falls on a beat is hit, and what goes between is only touched
    let wall = |w: &mut Writer, bar: i32, line: &str, low: bool, hard: f64| {
        let l: Vec<char> = line.chars().collect();
        for (i, &c) in l.iter().enumerate() {
            let t = at(bar) + i as f64 * 0.25;
            let arm = |v: f64| (v * hard).clamp(8.0, 127.0) as u8;
            let weight = if i == 0 { 1.0 } else if i % 8 == 0 { 0.92 } else if i % 4 == 0 { 0.84 } else if i % 2 == 0 { 0.7 } else { 0.62 };
            let long = l[i + 1..].iter().take_while(|&&x| x == '-').count() as f64 * 0.25 + 0.25;
            let root = match c {
                'o' => {
                    WALL.iter().for_each(|&g| w.note(g, t, 0.15, 37, arm(if i % 4 == 0 { 92.0 } else if i % 2 == 0 { 70.0 } else { 54.0 })));
                    w.note(DIRTY, t, 0.18, 25, arm(90.0));
                    continue;
                }
                'C' => 37,
                'D' => 38,
                'E' => 40,
                'F' => 42,
                'G' => 43,
                'g' => 44,
                'A' => 45,
                'B' => 47,
                _ => continue,
            };
            for g in WALL {
                for (k, v) in [(0, 124.0), (7, 112.0), (12, 102.0)] {
                    w.note(g, t, long - 0.03, root + k, arm(v * weight));
                }
                // the second hand opens the chord with its ninth when there is time to hear it
                if g == WALL[1] && long >= 1.0 && low {
                    w.note(g, t, long - 0.03, root + 14, arm(96.0 * weight));
                }
            }
            w.note(DIRTY, t, long - 0.04, root - 12, arm(118.0 * (0.4 + 0.6 * weight)));
        }
    };
    const RIFF: [&str; 4] = ["C--oo.C---oDD---", "C--oo.C---oGE-D-", "C--oo.C---oDD---", "C--oo.C--oEEG---"];
    for bar in (riff..verse).chain(riff2..verse2) {
        wall(&mut w, bar, RIFF[(bar % 4) as usize], false, if bar % 4 == 3 { 1.0 } else { 0.9 });
        // the last chord of the second bar is pushed with the whole hand
        if bar % 4 == 3 {
            for g in WALL.iter().chain(&[DIRTY]) {
                for i in 0..=12 {
                    let x = i as f64 / 12.0;
                    w.bend(*g, at(bar) + 3.1 + x * 0.8, 0.5 * (x * std::f64::consts::PI).sin());
                }
            }
        }
    }
    const FALL: [&str; 4] = ["C-------o.oD----", "C-----o.E---D---", "C-------o.oD----", "C-----o.G-----E-"];
    for bar in fall..last {
        wall(&mut w, bar, if bar == last - 1 { "C-----C-C-------" } else { FALL[(bar % 4) as usize] }, false, 1.02);
        if bar < last - 1 {
            // two notes that rub, far away and crying
            if (bar - fall) % 2 == 0 {
                for k in [73, 74] {
                    w.note(HIGH, at(bar), 5.5, k, 92);
                }
            } else {
                for i in 0..=16 {
                    w.bend(HIGH, at(bar) + i as f64 / 16.0 * 1.4, -0.5 * (i as f64 / 16.0));
                }
                w.bend(HIGH, at(bar) + 3.9, 0.0);
            }
        }
    }

    // ------------------------------------------------ the chorus: the chords ring whole, and change before the bar
    const SONG: [(char, char); 8] = [('C', 'C'), ('A', 'A'), ('E', 'E'), ('B', 'B'), ('C', 'C'), ('A', 'A'), ('F', 'F'), ('A', 'B')];
    let line = |n: usize| -> String {
        let (a, b) = SONG[n % 8];
        if n % 2 == 0 { format!("{a}-----{a}---{b}-----") } else { format!("{a}-----{a}---{b}---{b}-") }
    };
    for (from, to) in [(chorus, riff2), (chorus2, bridge), (last, out)] {
        for bar in from..to {
            wall(&mut w, bar, &line((bar - from) as usize), true, if from == last { 1.04 } else { 0.98 });
        }
    }

    // ------------------------------------------------ under water: chords that ring over each other
    const DEEP: [[u8; 5]; 4] = [[49, 56, 59, 63, 64], [45, 52, 56, 61, 64], [52, 56, 59, 64, 66], [47, 54, 59, 61, 66]];
    let drops = |w: &mut Writer, bar: i32, c: &[u8; 5], v: u8| {
        for (i, s) in [0usize, 2, 4, 3, 1, 4, 2, 3].into_iter().enumerate() {
            let t = i as f64 * 0.5;
            w.note(CLEAN, at(bar) + t, (4.0 - t).min(2.6), c[s], (v as i32 + [30, -18, 8, -10, 18, -20, 2, -14][i]) as u8);
        }
    };
    for bar in (0..riff).chain(verse..chorus).chain(verse2..chorus2).chain(bridge..fall).chain(out..end - 2) {
        let n = bar as usize % 4;
        let c = if (pre..chorus).contains(&bar) || (pre2..chorus2).contains(&bar) { DEEP[if n < 2 { 1 } else { 3 }] } else { DEEP[n] };
        drops(&mut w, bar, &c, if bar < riff || bar >= out { 74 } else { 66 });
    }
    // the other guitar only leaves drops of light, that the echo multiplies
    for bar in (verse..pre).step_by(2).chain(verse2..pre2).chain(bridge..fall).chain(out..end - 2) {
        let k: [u8; 2] = [[75, 80], [73, 76], [71, 78], [75, 78]][bar as usize % 4];
        for (s, k) in [(1.5, k[0]), (2.0, k[1])] {
            w.note(FAR, at(bar) + s, 1.8, k, 78);
        }
    }

    // ------------------------------------------------ bass
    const ROOT: [u8; 4] = [25, 33, 28, 35];
    for bar in (verse..chorus).chain(verse2..chorus2).chain(bridge..fall - 1) {
        let rising = (pre..chorus).contains(&bar) || (pre2..chorus2).contains(&bar);
        let r = if rising { ROOT[if bar % 4 < 2 { 1 } else { 3 }] } else { ROOT[bar as usize % 4] };
        let hits: &[(f64, f64, u8, u8)] = if bar >= bridge {
            &[(0.0, 3.8, 0, 88)]
        } else if rising {
            &[(0.0, 0.48, 0, 98), (0.5, 0.48, 0, 84), (1.0, 0.48, 0, 90), (1.5, 0.48, 0, 86), (2.0, 0.48, 0, 98), (2.5, 0.48, 0, 86), (3.0, 0.48, 0, 94), (3.5, 0.48, 0, 90)]
        } else if bar % 2 == 0 {
            &[(0.0, 1.3, 0, 102), (1.5, 0.45, 0, 82), (2.5, 0.6, 7, 94), (3.25, 0.6, 12, 86)]
        } else {
            &[(0.0, 1.3, 0, 102), (1.5, 0.9, 7, 84), (2.5, 1.0, 0, 94), (3.5, 0.45, 12, 80)]
        };
        for &(s, d, k, v) in hits {
            w.note(BASS, at(bar) + s + 0.008, d, r + k, v);
        }
    }

    // ------------------------------------------------ the voice: almost breath in the verse, open in the chorus
    let sing = |w: &mut Writer, ch: u8, from: f64, tune: &[(f64, f64, u8)], up: i32, v: u8| {
        for &(s, d, k) in tune {
            w.note(ch, from + s, d, (k as i32 + up) as u8, v);
        }
    };
    #[rustfmt::skip]
    let low: &[(f64, f64, u8)] = &[
        (0.5, 0.5, 64), (1.0, 0.5, 63), (1.5, 1.9, 61), (4.5, 0.5, 61), (5.0, 0.5, 64), (5.5, 1.0, 63), (6.5, 1.3, 59),
        (8.5, 0.5, 59), (9.0, 0.5, 63), (9.5, 2.0, 64), (12.5, 0.5, 66), (13.0, 0.5, 64), (13.5, 2.2, 63),
    ];
    #[rustfmt::skip]
    let open: &[(f64, f64, u8)] = &[
        (0.0, 1.5, 68), (1.5, 1.5, 71), (3.0, 1.0, 73), (4.0, 2.5, 73), (6.5, 0.5, 71), (7.0, 0.9, 68), (8.0, 3.0, 71), (11.0, 1.0, 68), (12.0, 2.0, 66), (14.0, 1.8, 63),
        (16.0, 1.5, 68), (17.5, 1.5, 71), (19.0, 1.0, 73), (20.0, 3.0, 76), (23.0, 1.0, 73), (24.0, 1.5, 73), (25.5, 1.5, 71), (27.0, 1.0, 68), (28.0, 2.0, 69), (30.0, 1.8, 71),
    ];
    // under each note, the one of the chord that is a third or a fourth below
    #[rustfmt::skip]
    let under: &[(f64, f64, u8)] = &[
        (0.0, 1.5, 64), (1.5, 1.5, 68), (3.0, 1.0, 68), (4.0, 2.5, 69), (6.5, 0.5, 68), (7.0, 0.9, 64), (8.0, 3.0, 68), (11.0, 1.0, 64), (12.0, 2.0, 63), (14.0, 1.8, 59),
        (16.0, 1.5, 64), (17.5, 1.5, 68), (19.0, 1.0, 68), (20.0, 3.0, 73), (23.0, 1.0, 69), (24.0, 1.5, 70), (25.5, 1.5, 66), (27.0, 1.0, 64), (28.0, 2.0, 64), (30.0, 1.8, 66),
    ];
    for from in [verse, verse + 4, verse2, verse2 + 4] {
        sing(&mut w, VOICE, at(from), low, 0, 62);
        if from >= verse2 {
            sing(&mut w, VOICE2, at(from), low, 12, 40);
        }
    }
    for from in [pre, pre2] {
        sing(&mut w, VOICE, at(from), &[(0.0, 3.0, 64), (3.0, 1.0, 66), (4.0, 3.5, 68), (8.0, 3.0, 66), (11.0, 1.0, 68), (12.0, 3.6, 71)], 0, 84);
    }
    for from in [chorus, chorus2, last] {
        sing(&mut w, VOICE, at(from), open, 0, 116);
        sing(&mut w, VOICE2, at(from), under, 0, 98);
    }
    // the end of the song goes round the first half once more
    sing(&mut w, VOICE, at(last + 8), &open[..10], 0, 118);
    sing(&mut w, VOICE2, at(last + 8), &under[..10], 0, 102);
    sing(&mut w, VOICE, at(bridge), &[(4.0, 3.5, 68), (8.0, 6.0, 71), (16.0, 3.5, 73), (20.0, 3.5, 71), (24.0, 5.5, 75)], 0, 74);
    sing(&mut w, VOICE, at(out), &[(4.5, 0.5, 64), (5.0, 0.5, 63), (5.5, 2.4, 61)], 0, 52);

    // ------------------------------------------------ a third guitar over the wall, in octaves
    let sky: &[(f64, f64, u8)] = &[(0.0, 3.0, 75), (3.0, 1.0, 76), (4.0, 4.0, 73), (8.0, 3.0, 71), (11.0, 1.0, 73), (12.0, 4.0, 75), (16.0, 3.0, 75), (19.0, 1.0, 76), (20.0, 4.0, 80), (24.0, 3.0, 78), (27.0, 1.0, 76), (28.0, 2.0, 73), (30.0, 2.0, 75)];
    for (from, notes) in [(chorus2, sky), (last, sky), (last + 8, &sky[..6])] {
        for &(s, d, k) in notes {
            for k in [k - 12, k] {
                w.note(HIGH, at(from) + s, d + 0.03, k, 100);
            }
        }
    }

    // ------------------------------------------------ how far away everything is
    // before each chorus a palm that comes from nothing
    for to in [chorus, chorus2] {
        for i in 0..16 {
            let v = 26.0 + 92.0 * (i as f64 / 15.0).powf(1.5);
            for g in WALL {
                w.note(g, at(to - 2) + i as f64 * 0.5, if i == 15 { 0.45 } else { 0.2 }, if i < 8 { 45 } else { 47 }, (v * if i % 2 == 0 { 1.0 } else { 0.8 }) as u8);
            }
        }
    }
    let far = |w: &mut Writer, from: f64, to: f64, a: f64, b: f64| {
        let n = ((to - from) * 4.0).max(1.0) as usize;
        for i in 0..=n {
            let x = i as f64 / n as f64;
            for c in [WALL[0], WALL[1], CLEAN, FAR, HIGH, VOICE, VOICE2, BASS, DIRTY, DR, PAD] {
                w.cc(c, from + (to - from) * x, 11, (a + (b - a) * x) as u8);
            }
        }
    };
    far(&mut w, 0.0, 0.2, 84.0, 84.0);
    for (a, b, v) in [(riff, verse, 112.0), (verse, pre, 92.0), (chorus, riff2, 127.0), (riff2, verse2, 114.0), (verse2, pre2, 96.0), (chorus2, bridge, 127.0), (fall, last, 120.0), (last, out, 127.0), (out, end, 88.0)] {
        far(&mut w, at(a) - 0.05, at(b) - 0.2, v, v);
    }
    far(&mut w, at(pre), at(chorus) - 0.2, 94.0, 116.0);
    far(&mut w, at(pre2), at(chorus2) - 0.2, 98.0, 118.0);
    // the bottom of the song, and the way up
    far(&mut w, at(bridge) + 0.1, at(bridge + 4), 58.0, 62.0);
    far(&mut w, at(bridge + 4) + 0.1, at(fall) - 0.2, 62.0, 108.0);

    // ------------------------------------------------ fog
    for bar in (0..riff).chain(pre..chorus).chain(pre2..chorus2).chain(bridge..fall).chain(out..end - 2) {
        let n = bar as usize % 4;
        let c = if (pre..chorus).contains(&bar) || (pre2..chorus2).contains(&bar) { DEEP[if n < 2 { 1 } else { 3 }] } else { DEEP[n] };
        for k in &c[1..4] {
            w.note(PAD, at(bar), 4.0, *k, 70);
        }
    }
    for (from, to) in [(chorus, riff2), (chorus2, bridge), (last, out)] {
        for bar in from..to {
            for k in &DEEP[[0, 1, 2, 3, 0, 1, 2, 3][(bar - from) as usize % 8]][2..5] {
                w.note(PAD, at(bar), 4.0, *k + 12, 78);
            }
        }
    }
    for bar in [riff, chorus, riff2, chorus2, fall, last] {
        w.note(RISE, at(bar) - 3.0, 3.0, 60, 96);
    }

    // ------------------------------------------------ the last chord stays until nothing is left
    for (i, k) in [37, 49, 56, 59, 63, 64].into_iter().enumerate() {
        w.note(CLEAN, at(end - 2) + i as f64 * 0.09, 7.5, k, 78);
    }
    w.note(BASS, at(out), 7.0, 25, 84);
    w.note(BASS, at(end - 2), 7.0, 25, 80);
    w.finish()
}

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("demo".into());
    std::fs::create_dir_all(&dir).unwrap();
    for (n, b) in [("silent-night", silent_night()), ("blues", blues()), ("tour", tour()), ("riot", riot()), ("slasher", slasher()), ("abyss", abyss())] {
        std::fs::write(format!("{dir}/{n}.mid"), b).unwrap();
    }
}
