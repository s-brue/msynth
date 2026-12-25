//! Passes a sound through effects: through IN OUT EFFECT... Both files are raw mono f32 at 48 kHz.
use msynth::{dsp::BLK, fx};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut x: Vec<f32> = std::fs::read(&a[0]).unwrap().chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
    let mut y = x.clone();
    let mut e: Vec<_> = a[2..].iter().map(|s| fx::parse(s).unwrap()).collect();
    for (l, r) in x.chunks_mut(BLK).zip(y.chunks_mut(BLK)) {
        e.iter_mut().for_each(|e| e.run(l, r));
    }
    std::fs::write(&a[1], x.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
}
