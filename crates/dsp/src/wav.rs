//! WAV impulse responses: reading and their magnitude response on the grid.

use crate::grid::{grid, Curve, NG};
use std::f64::consts::PI;

pub struct Wav {
    pub rate: u32,
    pub channels: Vec<Vec<f32>>,
}

impl Wav {
    pub fn describe(&self) -> String {
        let ch = if self.channels.len() == 1 { "Mono".to_string() } else { format!("{} channels", self.channels.len()) };
        let ms = self.channels.first().map_or(0.0, |c| c.len() as f64 / self.rate as f64 * 1000.0);
        format!("{ch}, {} Hz, {ms:.0} ms", self.rate)
    }
}

/// Read a PCM (8/16/24/32-bit) or float (32/64-bit) WAV, including WAVE_FORMAT_EXTENSIBLE.
pub fn parse_wav(b: &[u8]) -> Result<Wav, String> {
    let u16le = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
    let u32le = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("Not a WAV file".into());
    }
    let (mut o, mut fmt, mut data) = (12usize, None, None);
    while o + 8 <= b.len() {
        let id = &b[o..o + 4];
        let sz = u32le(o + 4) as usize;
        if id == b"fmt " && o + 24 <= b.len() {
            let mut tag = u16le(o + 8);
            let (ch, rate, bits) = (u16le(o + 10), u32le(o + 12), u16le(o + 22));
            if tag == 0xFFFE {
                // extensible: the real format is the first two bytes of the SubFormat GUID
                tag = if sz >= 40 && o + 34 <= b.len() { u16le(o + 32) } else if bits == 64 { 3 } else { 1 };
            }
            fmt = Some((tag, ch as usize, rate, bits as usize));
        }
        if id == b"data" {
            data = Some((o + 8, sz.min(b.len() - o - 8)));
            break;
        }
        o += 8 + sz + (sz & 1);
    }
    let ((tag, ch, rate, bits), (start, len)) = match (fmt, data) {
        (Some(f), Some(d)) => (f, d),
        _ => return Err("Unsupported WAV".into()),
    };
    let ok = match tag {
        1 => matches!(bits, 8 | 16 | 24 | 32),
        3 => matches!(bits, 32 | 64),
        _ => false,
    };
    if !ok || ch == 0 || rate == 0 {
        return Err("Unsupported WAV format".into());
    }
    let bytes = bits / 8;
    let n = len / bytes / ch;
    let mut channels = vec![Vec::with_capacity(n); ch];
    for i in 0..n {
        for (c, out) in channels.iter_mut().enumerate() {
            let p = start + (i * ch + c) * bytes;
            let s = &b[p..p + bytes];
            let x = match (tag, bits) {
                (3, 64) => f64::from_le_bytes(s.try_into().unwrap()) as f32,
                (3, _) => f32::from_le_bytes(s.try_into().unwrap()),
                (_, 8) => (s[0] as f32 - 128.0) / 128.0,
                (_, 16) => i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0,
                (_, 24) => (i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) as f32 / 8_388_608.0,
                _ => i32::from_le_bytes(s.try_into().unwrap()) as f32 / 2_147_483_648.0,
            };
            out.push(x);
        }
    }
    Ok(Wav { rate, channels })
}

/// Magnitude (dB) of an impulse response on the grid (direct DFT at each grid frequency).
pub fn ir_response(h: &[f32], rate: u32) -> Curve {
    let n = h.len().min(131_072);
    let mut out = vec![0.0; NG];
    for (k, &f) in grid().iter().enumerate() {
        let w = 2.0 * PI * f / rate as f64;
        let (cr, ci) = (w.cos(), -w.sin());
        let (mut zr, mut zi, mut sr, mut si) = (1.0f64, 0.0f64, 0.0, 0.0);
        for (j, &x) in h[..n].iter().enumerate() {
            let x = x as f64;
            sr += x * zr;
            si += x * zi;
            let t = zr * cr - zi * ci;
            zi = zr * ci + zi * cr;
            zr = t;
            if j & 4095 == 4095 {
                let m = zr.hypot(zi);
                zr /= m;
                zi /= m;
            }
        }
        out[k] = 20.0 * sr.hypot(si).max(1e-9).log10();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(tag: u16, bits: u16, ext: bool, samples: &[f64]) -> Vec<u8> {
        let bytes = bits as usize / 8;
        let fsz: u32 = if ext { 40 } else { 16 };
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&fsz.to_le_bytes());
        b.extend_from_slice(&(if ext { 0xFFFE } else { tag }).to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&48000u32.to_le_bytes());
        b.extend_from_slice(&(48000 * bytes as u32).to_le_bytes());
        b.extend_from_slice(&(bytes as u16).to_le_bytes());
        b.extend_from_slice(&bits.to_le_bytes());
        if ext {
            b.extend_from_slice(&22u16.to_le_bytes());
            b.extend_from_slice(&bits.to_le_bytes());
            b.extend_from_slice(&0u32.to_le_bytes());
            b.extend_from_slice(&tag.to_le_bytes());
            b.extend_from_slice(&[0; 14]);
        }
        b.extend_from_slice(b"data");
        b.extend_from_slice(&((samples.len() * bytes) as u32).to_le_bytes());
        for &s in samples {
            match (tag, bits) {
                (3, 32) => b.extend_from_slice(&(s as f32).to_le_bytes()),
                (_, 8) => b.push((s * 127.0 + 128.0).round() as u8),
                (_, 16) => b.extend_from_slice(&((s * 32767.0).round() as i16).to_le_bytes()),
                (_, 24) => b.extend_from_slice(&((s * 8_388_607.0).round() as i32).to_le_bytes()[..3]),
                _ => b.extend_from_slice(&((s * 2_147_483_647.0).round() as i32).to_le_bytes()),
            }
        }
        b
    }

    #[test]
    fn reads_every_supported_format() {
        let s = [0.5, -0.25, 0.125, 0.0];
        for (tag, bits, ext) in [(1, 8, false), (1, 16, false), (1, 24, false), (1, 32, true), (3, 32, true), (3, 32, false)] {
            let w = parse_wav(&wav(tag, bits, ext, &s)).unwrap();
            for (a, b) in w.channels[0].iter().zip(s) {
                assert!((*a as f64 - b).abs() < 0.01, "tag {tag} bits {bits} ext {ext}: {a} vs {b}");
            }
        }
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_wav(b"hello").is_err());
    }

    #[test]
    fn unit_impulse_is_flat() {
        let r = ir_response(&[1.0, 0.0, 0.0], 48000);
        assert!(r.iter().all(|v| v.abs() < 1e-9));
    }
}
