//! Only the head of an amplifier, without speaker, over raw 32-bit floats: `head NAME IN OUT [knob=value]...`. With `fit-` before the
//! name, the one that was fitted by ear of a machine, and not drawn.
use msynth::{amps::*, fx::Amp, valves::*};
use std::{env, fs};
fn main() {
    let a: Vec<String> = env::args().collect();
    let mut x: Vec<f32> = fs::read(&a[2]).unwrap().chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
    if let Some(n) = a[1].strip_prefix("fit-") {
        let mut p = Amp::raw(match n { "twin" => &TWIN, "vox" => &VOX, "jcm" => &JCM, "modern" => &SAVAGE, _ => &LEAD }, None);
        x.chunks_mut(32).for_each(|b| p.mono(b));
    } else {
        let mut d = diagram(&a[1]).expect("twin, vox, jcm, lead or modern");
        for s in &a[4..] {
            let (n, v) = s.split_once('=').unwrap();
            assert!(d.set(n, v.parse().unwrap()), "{n}: there is no such thing");
        }
        let mut p = Valves::new(&d);
        x.chunks_mut(32).for_each(|b| p.run(b));
    }
    fs::write(&a[3], x.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap();
}
