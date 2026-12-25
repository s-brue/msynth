//! Prints the harmonics of an instrument, in dB: spectrum PROGRAM(0-127) KEY VELOCITY [SECONDS]...
use msynth::{dsp::*, midi::*, mix::*};
use std::f32::consts::TAU;
fn main() {
    let a: Vec<f32> = std::env::args().skip(1).map(|x| x.parse().unwrap()).collect();
    let (p, k, v) = (a[0] as u8, a[1] as u8, a[2] as u8);
    let times = if a.len() > 3 { a[3..].to_vec() } else { vec![0.03, 0.8] };
    let mut w = Writer::default();
    w.prog(0, p);
    w.note(0, 0.0, 4.0, k, v);
    let o = Options { room: None, loud: None, human: false, ..Default::default() };
    let (l, r) = render(&parse(&w.finish()).unwrap(), &o);
    let f0 = midi_hz(k as f32);
    for t in times {
        let i0 = (t * SR) as usize;
        let n = ((SR * (0.25f32).min(24.0 / f0).max(0.05)) as usize).min(l.len() - i0);
        let x: Vec<f32> = (0..n).map(|i| (l[i0 + i] + r[i0 + i]) * 0.5 * (0.5 - 0.5 * (i as f32 / n as f32 * TAU).cos())).collect();
        let mag = |f: f32| {
            let (mut c, mut s) = (0.0, 0.0);
            for (i, x) in x.iter().enumerate() {
                let p = (i as f32 * f / SR).fract() * TAU;
                c += x * p.cos();
                s += x * p.sin();
            }
            (c * c + s * s).sqrt() * 4.0 / n as f32
        };
        let h: Vec<f32> = (1..=40).map(|h| f0 * h as f32).take_while(|&f| f < 16000.0).map(|f| [0.985, 0.993, 1.0, 1.007, 1.015].iter().map(|d| mag(f * d)).fold(0.0, f32::max)).collect();
        let m = h.iter().cloned().fold(1e-9, f32::max);
        let cen = h.iter().enumerate().map(|(i, x)| x * f0 * (i + 1) as f32).sum::<f32>() / h.iter().sum::<f32>();
        let rms = (l[i0..i0 + n].iter().map(|x| x * x).sum::<f32>() / n as f32).sqrt();
        print!("{p:3} k{k} v{v} t{t:.2} rms{:6.1} cen{cen:6.0} |", 20.0 * rms.max(1e-9).log10());
        h.iter().take(14).for_each(|x| print!("{:4.0}", 20.0 * (x / m).max(1e-5).log10()));
        println!();
    }
}
