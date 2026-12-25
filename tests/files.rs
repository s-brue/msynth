use msynth::dsp::Rng;
use msynth::midi::*;
use msynth::mix::{render, Options};

#[test]
fn writes_what_it_reads() {
    let mut w = Writer::default();
    w.tempo(0.0, 60.0);
    w.tempo(2.0, 120.0);
    w.prog(3, 40);
    w.note(3, 1.0, 1.0, 60, 100);
    w.note(3, 4.0, 1.0, 62, 90);
    w.bend(3, 4.5, 0.5);
    let s = parse(&w.finish()).unwrap();
    let on: Vec<f64> = s.events.iter().filter(|e| matches!(e.msg, Msg::On(..))).map(|e| e.t).collect();
    assert!((on[0] - 1.0).abs() < 1e-6 && (on[1] - 3.0).abs() < 1e-6, "{on:?}");
    assert!(s.events.iter().any(|e| matches!(e.msg, Msg::Bend(b) if (b - 0.5).abs() < 0.001)));
}

#[test]
fn running_status_and_note_on_with_zero() {
    let mut f = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk\0\0\0\x0f".to_vec();
    f.extend([0, 0x90, 60, 100, 0x60, 60, 0, 0, 62, 100, 0x60, 62, 0, 0, 0xFF]);
    let s = parse(&f).unwrap();
    assert_eq!(s.events.iter().map(|e| e.msg).collect::<Vec<_>>(), [Msg::On(60, 100), Msg::Off(60), Msg::On(62, 100), Msg::Off(62)]);
    assert!((s.events[3].t - 1.0).abs() < 1e-9);
}

#[test]
fn garbage_does_not_break_it() {
    let mut w = Writer::default();
    for i in 0..40 {
        w.note(i % 16, i as f64 * 0.1, 0.3, 40 + i, 90);
        w.prog(i % 16, i * 3);
        w.cc(i % 16, i as f64 * 0.1, i * 3, 100);
    }
    let good = w.finish();
    let mut r = Rng::new(8);
    for n in 0..3000 {
        let mut f = good.clone();
        for _ in 0..1 + n % 8 {
            let i = r.next() as usize % f.len();
            f[i] = r.next() as u8;
        }
        f.truncate(f.len() - r.next() as usize % 200);
        let _ = parse(&f);
    }
    for f in [&b""[..], b"MThd", b"hello", b"MThd\0\0\0\x06\0\0\0\x01\0\0"] {
        assert!(parse(f).is_err());
    }
}

#[test]
fn broken_files_still_render() {
    let mut w = Writer::default();
    for i in 0..60u8 {
        w.note(i % 16, i as f64 * 0.05, 0.2, 40 + i % 50, 90);
        w.at(i as f64 * 0.05, &[0xC0 | i % 16, i * 2]);
        w.cc(i % 16, i as f64 * 0.05, i * 2, 100);
    }
    let good = w.finish();
    std::thread::scope(|s| {
        for n in 0..16u32 {
            let good = &good;
            s.spawn(move || {
                let mut r = Rng::new(n + 50);
                let mut f = good.clone();
                for _ in 0..12 {
                    let i = 30 + r.next() as usize % (f.len() - 30);
                    f[i] = r.next() as u8;
                }
                if let Ok(song) = parse(&f) {
                    let (l, r) = render(&song, &Options { max_secs: Some(4.0), ..Default::default() });
                    assert!(l.iter().chain(&r).all(|x| x.is_finite() && x.abs() <= 1.0));
                }
            });
        }
    });
}

#[test]
fn a_file_with_no_notes() {
    let (l, _) = render(&parse(&Writer::default().finish()).unwrap(), &Options::default());
    assert!(l.len() < 48000 * 4);
}
