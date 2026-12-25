//! Every blow of the kits by itself, in numbers: hits KEY VELOCITY KIT... Level, crest, length to -20 dB and octaves from 31 Hz.
use msynth::{dsp::*, midi::*, mix::*};
fn main() {
    let a: Vec<u8> = std::env::args().skip(1).map(|x| x.parse().unwrap()).collect();
    for &kit in &a[2..] {
        let mut w = Writer::default();
        w.prog(9, kit);
        w.cc(9, 0.0, 7, 127);
        w.note(9, 1.0, 0.1, a[0], a[1]);
        w.note(9, 7.0, 0.1, 0, 1);
        let o = Options { room: None, loud: None, human: false, ..Default::default() };
        let (l, _) = render(&parse(&w.finish()).unwrap(), &o);
        let x = &l[(SR * 0.495) as usize..];
        let peak = x.iter().fold(0.0f32, |a, v| a.max(v.abs()));
        let e: Vec<f32> = x.chunks(240).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / 240.0).sqrt()).collect();
        let top = e.iter().cloned().fold(0.0, f32::max);
        let len = e.iter().rposition(|&v| v > top * 0.1).unwrap_or(0) as f32 * 5.0;
        let n = ((len / 1000.0 * SR) as usize + 480).min(x.len());
        let tot = x[..n].iter().map(|v| v * v).sum::<f32>();
        print!("kit {kit:2} key {} v{:3} peak {:5.1} rms5ms {:5.1} crest {:4.1} len {len:4.0} ms |", a[0], a[1], 20.0 * peak.log10(), 20.0 * top.log10(), 20.0 * (peak / (tot / n as f32).sqrt()).log10());
        for f in [31.0, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0] {
            let mut q = [Biquad::bp(f, 1.414); 2];
            let e: f32 = x[..n].iter().map(|v| { let a = q[0].tick(*v); let y = q[1].tick(a); y * y }).sum();
            print!(" {:3.0}", 10.0 * (e / tot).max(1e-9).log10());
        }
        println!();
    }
}
