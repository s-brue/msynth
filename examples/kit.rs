//! Writes every measured drum, one file each, to compare it with the real one: `kit DIR [VEL]`.
use msynth::{drums::Real, engine::*, kit::RECS};
use std::{env, fs};
fn main() {
    let a: Vec<String> = env::args().collect();
    let vel: f32 = a.get(2).map_or(0.95, |v| v.parse().unwrap());
    let mut names: Vec<&str> = RECS.iter().map(|r| r.name.trim_end_matches("_hard")).filter(|n| !n.ends_with("_soft")).collect();
    names.dedup();
    std::thread::scope(|t| {
        for c in names.chunks(4) {
            let a = &a;
            t.spawn(move || c.iter().for_each(|n| {
        let mut b = vec![];
        // six different blows, five seconds each
        for seed in 0..6 {
            let mut e = Real::new(n, vel, 1.0, 1.0, 7 + seed * 1013);
            let mut x = [0.0; 32];
            for _ in 0..48000 * 5 / 32 {
                e.render(&mut x, &Ctl::default());
                x.iter().for_each(|v| b.extend(v.to_le_bytes()));
            }
        }
        fs::write(format!("{}/{n}.f32", a[1]), b).unwrap();
            }));
        }
    });
}
