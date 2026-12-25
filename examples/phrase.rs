//! A phrase on the electric guitar, dry, as raw f32: `phrase NOTES OUT PICKUP [name=value]...`. NOTES has a line for each note:
//! seconds, string (0 the low one), fret, velocity 0..1, length, and `palm` or `tie` if it is so. PICKUP: hum, single, neck or both.
//! It is what was compared with whole phrases of real players.
use msynth::{dsp::*, engine::*, guitar::*};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut p = Phys::new();
    for s in &a[3..] {
        let (n, v) = s.split_once('=').unwrap();
        assert!(p.set(n, v.parse().unwrap()), "{n}: there is no such thing");
    }
    let m = match a[2].as_str() {
        "single" => Make { pickups: &[(48.0, 1.0)], coils: 0.0, ring: (1.3, 1.2), ..STRAT },
        "neck" => Make { pickups: &[(155.0, 1.0)], ..STRAT },
        "both" => Make { pickups: &[(48.0, 0.5), (155.0, 0.5)], ..STRAT },
        _ => STRAT,
    };
    let text = std::fs::read_to_string(&a[0]).unwrap();
    // (time, is it a beginning, string, fret, velocity, length, how)
    let mut ev: Vec<(f32, bool, usize, f32, f32, f32, &str)> = vec![];
    for l in text.lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        let f = |i: usize| w[i].parse::<f32>().unwrap();
        ev.push((f(0), true, f(1) as usize, f(2), f(3), f(4), w.get(5).copied().unwrap_or("")));
        ev.push((f(0) + f(4), false, f(1) as usize, f(2), 0.0, 0.0, ""));
    }
    ev.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let end = ev.last().unwrap().0 + 1.0;
    let mut g = Guitar::new(m, p, 40.0, 11);
    let mut out = vec![0.0f32; (end * SR) as usize / BLK * BLK];
    let mut n = 0;
    for (i, b) in out.chunks_mut(BLK).enumerate() {
        while n < ev.len() && ev[n].0 * SR <= (i * BLK) as f32 {
            let (_, on, s, fret, vel, dur, how) = ev[n];
            let key = (s * 30) as u8 + fret as u8;
            if on { g.on((s, fret), key, vel, dur, how == "palm", how == "tie", false, None) } else { g.off(key, false) }
            n += 1;
        }
        g.render(b, &Ctl::default());
    }
    std::fs::write(&a[1], out.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
}
