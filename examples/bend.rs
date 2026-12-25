//! Draws in text how the pitch of a channel moves: bend FILE.mid CHANNEL FROM TO KEY
use msynth::{dsp::*, midi::*, mix::*};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a[i].parse::<f32>().unwrap();
    let s = parse(&std::fs::read(&a[0]).unwrap()).unwrap();
    let o = Options { room: None, loud: None, only: vec![n(1) as u8], max_secs: Some(n(3) as f64 + 0.5), ..Default::default() };
    let (l, _) = render(&s, &o);
    let mut t = n(2);
    while t < n(3) {
        let i = (t * SR) as usize;
        let x = &l[i..i + (SR * 0.025) as usize];
        let best = (-4..=16).map(|k| { let g = n(4) + k as f32 * 0.5; let (f, q) = pitch(x, midi_hz(g)); (69.0 + 12.0 * (f / 440.0).log2(), q - 0.002 * (69.0 + 12.0 * (f / 440.0).log2() - n(4)).abs()) }).fold((0.0, -9.0), |a, b| if b.1 > a.1 { b } else { a });
        let e = 10.0 * (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).max(1e-9).log10();
        println!("{t:5.2}s {:6.2} {:4.2} {e:4.0}dB {}*", best.0, best.1, " ".repeat(((best.0 - n(4) + 2.0) * 8.0).clamp(0.0, 90.0) as usize));
        t += 0.06;
    }
}
