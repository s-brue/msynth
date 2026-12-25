//! One string of the guitar, alone, as raw f32: `pluck DIR [name=value]... -- string:fret:how:velocity:seconds:file...`, with how =
//! open, palm, hammer, pull (from three frets away). It is what was compared with the recordings to adjust the model.
use msynth::{dsp::*, engine::*, guitar::*};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let cut = a.iter().position(|x| x == "--").expect("-- before the notes");
    let mut p = Phys::new();
    for s in &a[1..cut] {
        let (n, v) = s.split_once('=').unwrap();
        assert!(p.set(n, v.parse().unwrap()), "{n}: there is no such thing");
    }
    for j in &a[cut + 1..] {
            let (p, dir) = (p.clone(), &a[0]);
            {
                let f: Vec<&str> = j.split(':').collect();
                let (s, fret, vel, secs): (usize, f32, f32, f32) = (f[0].parse().unwrap(), f[1].parse().unwrap(), f[3].parse().unwrap(), f[4].parse().unwrap());
                let mut g = Guitar::new(STRAT, p, 40.0, 7 + s as u32);
                let mut out = vec![0.0f32; (secs * SR) as usize / BLK * BLK];
                let c = Ctl::default();
                let from = match f[2] { "hammer" => Some((fret - 3.0).max(0.0)), "pull" => Some(fret + 3.0), _ => None };
                if let Some(x) = from {
                    g.on((s, x), 1, 0.7, 1.0, false, false, false, None);
                    let mut b = [0.0; BLK];
                    (0..450).for_each(|_| g.render(&mut b, &c));
                }
                g.on((s, fret), 1, vel, secs, f[2] == "palm", from.is_some(), false, None);
                out.chunks_mut(BLK).for_each(|b| g.render(b, &c));
                std::fs::write(format!("{dir}/{}", f[5]), out.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
            }
    }
}
