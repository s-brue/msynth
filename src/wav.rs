/// 24 bit stereo WAV.
pub fn wav(l: &[f32], r: &[f32], rate: u32) -> Vec<u8> {
    let data = l.len() * 6;
    let mut o = Vec::with_capacity(data + 44);
    o.extend(b"RIFF");
    o.extend((36 + data as u32).to_le_bytes());
    o.extend(b"WAVEfmt ");
    o.extend(16u32.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend(2u16.to_le_bytes());
    o.extend(rate.to_le_bytes());
    o.extend((rate * 6).to_le_bytes());
    o.extend(6u16.to_le_bytes());
    o.extend(24u16.to_le_bytes());
    o.extend(b"data");
    o.extend((data as u32).to_le_bytes());
    for (a, b) in l.iter().zip(r) {
        for x in [a, b] {
            let v = (x.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
            o.extend(&v.to_le_bytes()[..3]);
        }
    }
    o
}

/// Reads a WAV of any usual kind: its channels, and its rate.
pub fn read(b: &[u8]) -> Result<(Vec<Vec<f32>>, u32), String> {
    let u16at = |i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]));
    let u32at = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("it is not a WAV".into());
    }
    let (mut i, mut fmt) = (12, None);
    while let (Some(id), Some(n)) = (b.get(i..i + 4), u32at(i + 4)) {
        let (from, n) = (i + 8, n as usize);
        if id == b"fmt " {
            let short = "the header is cut";
            let mut kind = u16at(from).ok_or(short)?;
            if kind == 0xFFFE {
                kind = u16at(from + 24).ok_or(short)?;
            }
            fmt = Some((kind, u16at(from + 2).ok_or(short)? as usize, u32at(from + 4).ok_or(short)?, u16at(from + 14).ok_or(short)?));
        } else if id == b"data" {
            let (kind, ch, rate, bits) = fmt.ok_or("it has no format")?;
            let get: fn(&[u8]) -> f32 = match (kind, bits) {
                (1, 16) => |x| i16::from_le_bytes([x[0], x[1]]) as f32 / 32768.0,
                (1, 24) => |x| (i32::from_le_bytes([0, x[0], x[1], x[2]]) >> 8) as f32 / 8_388_608.0,
                (1, 32) => |x| i32::from_le_bytes([x[0], x[1], x[2], x[3]]) as f32 / 2_147_483_648.0,
                (3, 32) => |x| f32::from_le_bytes([x[0], x[1], x[2], x[3]]),
                _ => return Err(format!("format {kind} of {bits} bits: only 16, 24 and 32")),
            };
            if ch == 0 || !(4000..=768_000).contains(&rate) {
                return Err("its header makes no sense".into());
            }
            let w = bits as usize / 8;
            let d = &b[from..from.saturating_add(n).min(b.len())];
            let mut o = vec![Vec::with_capacity(d.len() / w / ch); ch];
            for f in d.chunks_exact(w * ch) {
                f.chunks_exact(w).zip(&mut o).for_each(|(x, o)| o.push(get(x)));
            }
            return Ok((o, rate));
        }
        i = from.saturating_add(n).saturating_add(n & 1);
    }
    Err("there is no sound in it".into())
}
