//! Impulse responses: what a real loudspeaker, a box of springs or a room answers to a click, applied to anything.

use crate::dsp::SR;
use crate::fx::{Effect, Fir};
use std::f32::consts::{PI, TAU};

/// The speakers inside the program, in the order of their pack: 16 bit samples at 48 kHz. The README says what each one is.
const CABS: [&[u8]; 16] = [
    include_bytes!("ir/01.raw"),
    include_bytes!("ir/02.raw"),
    include_bytes!("ir/03.raw"),
    include_bytes!("ir/04.raw"),
    include_bytes!("ir/05.raw"),
    include_bytes!("ir/06.raw"),
    include_bytes!("ir/07.raw"),
    include_bytes!("ir/08.raw"),
    include_bytes!("ir/09.raw"),
    include_bytes!("ir/10.raw"),
    include_bytes!("ir/11.raw"),
    include_bytes!("ir/12.raw"),
    include_bytes!("ir/13.raw"),
    include_bytes!("ir/14.raw"),
    include_bytes!("ir/15.raw"),
    // the 14, with the balance of the guitars of alternative metal around 2000
    include_bytes!("ir/alt.raw"),
];
/// Those that also have a name.
const NAMES: [(&str, usize); 6] = [("alt", 16), ("v30", 1), ("g12f", 3), ("mix", 5), ("v30-air", 9), ("dv77", 10)];
/// A box of springs, for both ears.
const SPRING: &[u8] = include_bytes!("ir/spring.raw");

/// One answer, for one ear or for two.
#[derive(Clone)]
pub struct Ir(pub Vec<Vec<f32>>);
impl Ir {
    pub fn own(name: &str) -> Result<Ir, String> {
        let n = NAMES.iter().find(|x| x.0 == name).map(|x| x.1).or_else(|| name.parse().ok());
        let (ch, b) = match n.and_then(|n: usize| CABS.get(n.wrapping_sub(1))) {
            Some(b) => (1, *b),
            None if name == "spring" => (2, SPRING),
            None => return Err(format!("ir {name}: there are 1 to 16, {}, spring; or a file.wav", NAMES.map(|x| x.0).join(", "))),
        };
        let x: Vec<f32> = b.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        Ok(Ir((0..ch).map(|c| x.iter().skip(c).step_by(ch).copied().collect()).collect()))
    }
    pub fn file(path: &str) -> Result<Ir, String> {
        let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
        let (x, rate) = crate::wav::read(&b).map_err(|e| format!("{path}: {e}"))?;
        let mut x: Vec<Vec<f32>> = x.into_iter().take(2).map(|c| resample(&c, rate as f32)).collect();
        // files have silence before the click, which would only be delay
        let top = x.iter().flatten().fold(0.0f32, |a, v| a.max(v.abs()));
        if top <= 0.0 || !top.is_finite() {
            return Err(format!("{path}: there is nothing in it"));
        }
        let from = x.iter().filter_map(|c| c.iter().position(|v| v.abs() > top * 0.01)).min().unwrap_or(0);
        x.iter_mut().for_each(|c| {
            c.drain(..from);
            c.truncate(SR as usize * 12);
        });
        Ok(Ir(x))
    }
    /// The same loudness for all: as strong as a wire with noise that falls 3 dB per octave.
    pub fn level(mut self) -> Ir {
        let mut e = 0.0;
        for c in &self.0 {
            let mut low = 0.0;
            // halfway between white (the plain sum) and what the ear gives to the middle
            let g = 1.0 - (-TAU * 1500.0 / SR).exp();
            e += c.iter().map(|x| { low += (x - low) * g; low * low }).sum::<f32>() / self.0.len() as f32;
        }
        let g = (g_of_wire() / e.max(1e-20)).sqrt();
        self.0.iter_mut().flatten().for_each(|x| *x *= g);
        self
    }
    /// Only the first `ms`, that end softly.
    pub fn cut(mut self, ms: f32) -> Ir {
        for c in &mut self.0 {
            let n = ((ms * 0.001 * SR) as usize).clamp(16, c.len().max(16));
            c.resize(n, 0.0);
            let f = n / 4;
            for i in 0..f {
                c[n - 1 - i] *= 0.5 - 0.5 * (PI * i as f32 / f as f32).cos();
            }
        }
        self
    }
}
fn g_of_wire() -> f32 {
    let g = 1.0 - (-TAU * 1500.0 / SR).exp();
    g * g / (1.0 - (1.0 - g) * (1.0 - g))
}

fn resample(x: &[f32], rate: f32) -> Vec<f32> {
    if rate == SR {
        return x.to_vec();
    }
    let (step, fc) = (rate / SR, (SR / rate).min(1.0) * 0.95);
    let w = (24.0 / fc).ceil() as isize;
    (0..(x.len() as f32 / step) as usize)
        .map(|i| {
            let t = i as f64 * step as f64;
            let c = t as isize;
            (c - w + 1..=c + w)
                .filter_map(|k| x.get(usize::try_from(k).ok()?).map(|v| (k, v)))
                .map(|(k, v)| {
                    let d = (t - k as f64) as f32;
                    let s = if d.abs() < 1e-5 { 1.0 } else { (PI * d * fc).sin() / (PI * d * fc) };
                    v * s * (0.5 + 0.5 * (PI * d / (w as f32 + 1.0)).cos())
                })
                .sum::<f32>() * fc * step
        })
        .collect()
}

/// In place, for lengths that are powers of two.
fn fft(re: &mut [f32], im: &mut [f32], tw: &[(f32, f32)]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut b = n >> 1;
        while j & b != 0 {
            j ^= b;
            b >>= 1;
        }
        j |= b;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let (h, step) = (len / 2, n / len);
        for (r, m) in re.chunks_exact_mut(len).zip(im.chunks_exact_mut(len)) {
            let ((r0, r1), (m0, m1)) = (r.split_at_mut(h), m.split_at_mut(h));
            for k in 0..h {
                let (c, s) = tw[k * step];
                let (a, b) = (r1[k] * c - m1[k] * s, r1[k] * s + m1[k] * c);
                (r1[k], m1[k]) = (r0[k] - a, m0[k] - b);
                (r0[k], m0[k]) = (r0[k] + a, m0[k] + b);
            }
        }
        len *= 2;
    }
}

const PART: usize = 512;
/// Convolution without delay: the beginning is done by hand, and the rest in pieces, by its spectrum.
pub struct Conv {
    head: Fir,
    tw: Vec<(f32, f32)>,
    /// spectra of the answer, and of what came in, one after another
    h: Vec<(Vec<f32>, Vec<f32>)>,
    x: Vec<(Vec<f32>, Vec<f32>)>,
    at: usize,
    take: Vec<f32>,
    give: Vec<f32>,
    rest: Vec<f32>,
}
impl Conv {
    pub fn new(ir: &[f32]) -> Self {
        let tw: Vec<_> = (0..PART).map(|k| { let a = -PI * k as f32 / PART as f32; (a.cos(), a.sin()) }).collect();
        let mut first = ir[..ir.len().min(PART)].to_vec();
        first.resize(first.len().next_multiple_of(16).max(16), 0.0);
        let h: Vec<_> = ir.get(PART..).unwrap_or(&[]).chunks(PART).map(|c| {
            let (mut re, mut im) = (vec![0.0; 2 * PART], vec![0.0; 2 * PART]);
            re[..c.len()].copy_from_slice(c);
            fft(&mut re, &mut im, &tw);
            (re, im)
        }).collect();
        let x = vec![(vec![0.0; 2 * PART], vec![0.0; 2 * PART]); h.len()];
        Conv { head: Fir::new(first), tw, h, x, at: 0, take: Vec::with_capacity(PART), give: vec![0.0; PART], rest: vec![0.0; PART] }
    }
    pub fn run(&mut self, b: &mut [f32]) {
        if self.h.is_empty() {
            return self.head.run(b);
        }
        let mut i = 0;
        while i < b.len() {
            let n = (b.len() - i).min(PART - self.take.len());
            let (part, at) = (&mut b[i..i + n], self.take.len());
            self.take.extend_from_slice(part);
            self.head.run(part);
            part.iter_mut().zip(&self.give[at..]).for_each(|(o, g)| *o += g);
            if self.take.len() == PART {
                self.turn();
            }
            i += n;
        }
    }
    fn turn(&mut self) {
        let n = self.h.len();
        self.at = (self.at + n - 1) % n;
        let (re, im) = &mut self.x[self.at];
        re[..PART].copy_from_slice(&self.take);
        re[PART..].fill(0.0);
        im.fill(0.0);
        self.take.clear();
        fft(re, im, &self.tw);
        let (mut re, mut im) = ([0.0f32; 2 * PART], [0.0f32; 2 * PART]);
        for (k, (hr, hi)) in self.h.iter().enumerate() {
            let (xr, xi) = &self.x[(self.at + k) % n];
            // what goes in is real: half is enough
            for j in 0..=PART {
                re[j] += xr[j] * hr[j] - xi[j] * hi[j];
                im[j] += xr[j] * hi[j] + xi[j] * hr[j];
            }
        }
        for j in 1..PART {
            (re[2 * PART - j], im[2 * PART - j]) = (re[j], -im[j]);
        }
        // backwards is forwards with the parts swapped
        fft(&mut im, &mut re, &self.tw);
        let g = 0.5 / PART as f32;
        for j in 0..PART {
            self.give[j] = re[j] * g + self.rest[j];
            self.rest[j] = re[PART + j] * g;
        }
    }
}

/// Any answer over any sound.
pub struct Echo {
    c: Vec<Conv>,
    dry: f32,
    wet: f32,
}
impl Echo {
    pub fn new(ir: &Ir, dry: f32, wet: f32) -> Self {
        // one ear for two: each side goes through its own copy
        Echo { c: (0..2).map(|i| Conv::new(&ir.0[i.min(ir.0.len() - 1)])).collect(), dry, wet }
    }
}
impl Effect for Echo {
    fn run(&mut self, l: &mut [f32], r: &mut [f32]) {
        for (b, c) in [l, r].into_iter().zip(&mut self.c) {
            let mut w = [0.0; crate::dsp::BLK];
            for part in b.chunks_mut(crate::dsp::BLK) {
                let w = &mut w[..part.len()];
                w.copy_from_slice(part);
                c.run(w);
                part.iter_mut().zip(w).for_each(|(x, w)| *x = *x * self.dry + *w * self.wet);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pieces_and_whole_agree() {
        let mut g = crate::dsp::Rng::new(3);
        let ir: Vec<f32> = (0..3000).map(|i| g.bi() * (-(i as f32) / 700.0).exp()).collect();
        let x: Vec<f32> = (0..5000).map(|_| g.bi()).collect();
        let mut y = x.clone();
        let mut c = Conv::new(&ir);
        let mut i = 0;
        for n in [32, 7, 32, 500, 1300].into_iter().cycle() {
            let j = (i + n).min(y.len());
            c.run(&mut y[i..j]);
            i = j;
            if i == x.len() { break }
        }
        for t in (0..5000).step_by(37) {
            let s: f32 = (0..=t.min(2999)).map(|k| ir[k] * x[t - k]).sum();
            assert!((s - y[t]).abs() < 2e-3, "{t}: {s} {}", y[t]);
        }
    }
}
