//! What an ear would complain about, in numbers: analyse FILE.wav... (24 bit stereo, as msynth writes them)
use msynth::dsp::*;
fn one(f: &str) -> String {
    let b = std::fs::read(f).unwrap();
    let s: Vec<[f32; 2]> = b[44..].chunks_exact(6).map(|c| [0, 3].map(|i| i32::from_le_bytes([0, c[i], c[i + 1], c[i + 2]]) as f32 / 2147483648.0)).collect();
    let n = s.len() as f32;
    let rms = (s.iter().map(|x| x[0] * x[0] + x[1] * x[1]).sum::<f32>() / 2.0 / n).sqrt();
    let peak = s.iter().fold(0.0f32, |a, x| a.max(x[0].abs()).max(x[1].abs()));
    let lr = s.iter().map(|x| x[0] * x[1]).sum::<f32>() / (s.iter().map(|x| x[0] * x[0]).sum::<f32>() * s.iter().map(|x| x[1] * x[1]).sum::<f32>()).sqrt();
    let mut o = format!("{:<34} {:5.1}s rms {:5.1} peak {:5.1} L/R corr {:+.2} | octaves", f.rsplit('/').next().unwrap(), n / SR, 20.0 * rms.log10(), 20.0 * peak.log10(), lr);
    for f in [31.0, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0] {
        let mut q = [Biquad::bp(f, 1.414); 2];
        let e = s.iter().map(|x| { let a = q[0].tick(x[0] + x[1]); let y = q[1].tick(a); y * y }).sum::<f32>() / n;
        o += &format!(" {:.0}", 10.0 * (e / 4.0 / rms / rms).max(1e-9).log10());
    }
    // a click is a jump much bigger than the ones around it
    let d: Vec<f32> = s.windows(4).map(|w| (w[3][0] - 3.0 * w[2][0] + 3.0 * w[1][0] - w[0][0]).abs()).collect();
    let mut env = 1e-3f32;
    let mut clicks = vec![];
    for (i, x) in d.iter().enumerate() {
        if *x > env * 14.0 && *x > 0.02 && clicks.last().map_or(true, |l| i as f32 / SR - l > 0.05) {
            clicks.push(i as f32 / SR);
        }
        env += (x - env) * 0.004;
    }
    o + &format!(" | jumps {} {:.2?}", clicks.len(), &clicks[..clicks.len().min(5)])
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let r: Vec<String> = std::thread::scope(|s| a.iter().map(|f| s.spawn(move || one(f))).collect::<Vec<_>>().into_iter().map(|h| h.join().unwrap()).collect());
    println!("{}", r.join("\n"));
}
