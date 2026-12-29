// SPDX-License-Identifier: MIT
//! WAV: whole numbers of 8 to 32 bits, floating point, A-law, mu-law, and the two old ADPCMs. All becomes 16 bits stereo.
use alloc::vec::Vec;
use crate::source::Source;

pub struct Wav { pub rate: u32, pub channels: u32, pub total: u64, kind: u16, bits: u32, block: u32, inside: u32, pub start: u64, end: u64 }
const PCM: u16 = 1; const MS: u16 = 2; const FLOAT: u16 = 3; const ALAW: u16 = 6; const MULAW: u16 = 7; const IMA: u16 = 0x11;

fn two(b: &[u8], i: usize) -> i32 { i16::from_le_bytes([b[i], b[i + 1]]) as i32 }
fn four(b: &[u8], i: usize) -> u32 { u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) }

impl Wav {
    /// The source stands at RIFF
    pub fn open(s: &mut Source) -> Option<Wav> {
        s.take::<12>()?;
        let (mut w, mut told) = (Wav { rate: 0, channels: 0, total: 0, kind: 0, bits: 0, block: 0, inside: 1, start: 0, end: 0 }, 0u64);
        for _ in 0..1000 {
            let h = s.take::<8>()?;
            let n = four(&h, 4) as u64;
            let next = s.place() + n + (n & 1);
            match &h[..4] {
                b"fmt " => {
                    let b = s.peek((n as usize).min(26));
                    if b.len() < 16 { return None }
                    let half = |i| two(b, i) as u16;
                    (w.kind, w.channels, w.rate, w.block, w.bits) = (half(0), half(2) as u32, four(b, 4), half(12) as u32, half(14) as u32);
                    if w.kind == 0xFFFE { w.kind = if b.len() >= 26 { half(24) } else { return None } }
                    if b.len() >= 20 && matches!(w.kind, MS | IMA) { w.inside = half(18) as u32 }
                }
                b"fact" => told = u32::from_le_bytes(s.take::<4>()?) as u64,
                b"data" => {
                    w.start = s.place();
                    // a recorder that was cut off leaves 0 or -1 here
                    w.end = if n == 0 || n >= 0xFFFF_FF00 { s.size } else { (w.start + n).min(s.size) };
                    break
                }
                _ => {}
            }
            s.go(next);
        }
        if w.start == 0 || w.channels == 0 || w.channels > 8 || w.block == 0 { return None }
        let c = w.channels;
        let good = match w.kind {
            PCM => matches!(w.bits, 8 | 16 | 24 | 32) && w.block == c * w.bits / 8,
            FLOAT => matches!(w.bits, 32 | 64) && w.block == c * w.bits / 8,
            ALAW | MULAW => w.bits == 8 && w.block == c,
            MS => c <= 2 && w.bits == 4 && w.block >= 7 * c && w.inside >= 2 && w.inside <= 2 + (w.block - 7 * c) * 2 / c,
            IMA => c <= 2 && w.bits == 4 && w.block >= 4 * c && w.inside >= 1 && w.inside <= 1 + (w.block - 4 * c) / (4 * c) * 8,
            _ => false,
        };
        if !good { return None }
        if !matches!(w.kind, MS | IMA) { w.inside = 1; told = 0 }
        w.total = (w.end - w.start) / w.block as u64 * w.inside as u64;
        if told > 0 { w.total = w.total.min(told) }
        Some(w)
    }
    /// Some more, 16 bits stereo. None: the song is over
    pub fn next(&mut self, s: &mut Source, out: &mut Vec<i16>) -> Option<()> {
        out.clear();
        let block = self.block as usize;
        let many = if self.inside > 1 { 1 } else { (16384 / block).max(1) };
        let n = (self.end.saturating_sub(s.place()) / block as u64).min(many as u64) as usize * block;
        let b = s.peek(n);
        let b = &b[..b.len() - b.len() % block];
        if b.is_empty() { return None }
        let c = self.channels as usize;
        let each = block / c;
        let right = if c > 1 { each } else { 0 };
        let mut all = |one: fn(&[u8]) -> i16| for f in b.chunks_exact(block) { out.extend_from_slice(&[one(&f[..each]), one(&f[right..right + each])]) };
        let whole = |v: f64| (v.clamp(-1.0, 1.0) * 32767.0) as i16;
        match (self.kind, self.bits) {
            (PCM, 8) => all(|b| (b[0] as i16 - 128) << 8),
            (PCM, _) => all(|b| i16::from_le_bytes([b[b.len() - 2], b[b.len() - 1]])),
            (FLOAT, 32) => for f in b.chunks_exact(block) { let v = |i| whole(f32::from_bits(four(f, i)) as f64); out.extend_from_slice(&[v(0), v(right)]) },
            (FLOAT, _) => for f in b.chunks_exact(block) { let v = |i| whole(f64::from_bits(four(f, i) as u64 | (four(f, i + 4) as u64) << 32)); out.extend_from_slice(&[v(0), v(right)]) },
            (ALAW, _) => all(|b| { let v = b[0] ^ 0x55; let (e, m) = (v >> 4 & 7, ((v & 15) as i16) << 4 | 8); let m = if e > 0 { (m | 0x100) << (e - 1) } else { m }; if v & 0x80 != 0 { m } else { -m } }),
            (MULAW, _) => all(|b| { let v = !b[0]; let m = ((((v & 15) as i32) << 3 | 0x84) << (v >> 4 & 7)) - 0x84; if v & 0x80 != 0 { -m as i16 } else { m as i16 } }),
            (MS, _) => ms(b, c, self.inside as usize, out),
            _ => ima(b, c, self.inside as usize, out),
        }
        let taken = b.len() as u64;
        s.skip(taken);
        Some(())
    }
    /// Puts the source at or before the sample. -> how many are to be left out from there
    pub fn seek(&mut self, s: &mut Source, to: u64) -> u64 {
        let n = to.min(self.total) / self.inside as u64;
        s.go(self.start + n * self.block as u64);
        to.min(self.total) - n * self.inside as u64
    }
}

fn ms(b: &[u8], c: usize, many: usize, out: &mut Vec<i16>) {
    const TURN: [i32; 16] = [230, 230, 230, 230, 307, 409, 512, 614, 768, 614, 512, 409, 307, 230, 230, 230];
    const BY: [(i32, i32); 7] = [(256, 0), (512, -256), (0, 0), (192, 64), (240, 0), (460, -208), (392, -232)];
    struct One { by: (i32, i32), step: i32, a: i32, b: i32 }
    let mut o: [One; 2] = core::array::from_fn(|i| { let i = i.min(c - 1); One { by: BY[(b[i] as usize).min(6)], step: two(b, c + 2 * i), a: two(b, 3 * c + 2 * i), b: two(b, 5 * c + 2 * i) } });
    let r = c - 1;
    out.extend_from_slice(&[o[0].b as i16, o[r].b as i16, o[0].a as i16, o[r].a as i16]);
    let mut n = b[7 * c..].iter().flat_map(|v| [v >> 4, v & 15]);
    for _ in 2..many {
        for o in &mut o[..c] {
            let Some(v) = n.next() else { return };
            let far = (v as i32 ^ 8) - 8;
            let p = ((o.a * o.by.0 + o.b * o.by.1) >> 8).wrapping_add(far.wrapping_mul(o.step)).clamp(-32768, 32767);
            (o.b, o.a) = (o.a, p);
            o.step = (TURN[v as usize].wrapping_mul(o.step) >> 8).max(16);
        }
        out.extend_from_slice(&[o[0].a as i16, o[r].a as i16]);
    }
}
fn ima(b: &[u8], c: usize, many: usize, out: &mut Vec<i16>) {
    const TURN: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
    const STEP: [i32; 89] = [7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963,
        1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767];
    let mut o: [(i32, i32); 2] = core::array::from_fn(|i| { let i = i.min(c - 1); (two(b, 4 * i), (b[4 * i + 2] as i32).min(88)) });
    let r = c - 1;
    let from = out.len();
    out.extend_from_slice(&[o[0].0 as i16, o[r].0 as i16]);
    // eight of the left, eight of the right
    for piece in b[4 * c..].chunks_exact(4 * c) {
        let mut got = [[0i16; 8]; 2];
        for (i, (o, got)) in o[..c].iter_mut().zip(&mut got).enumerate() { for (j, to) in got.iter_mut().enumerate() {
            let v = (piece[4 * i + j / 2] >> (j % 2 * 4) & 15) as i32;
            let step = STEP[o.1 as usize];
            let far = (step >> 3) + if v & 1 != 0 { step >> 2 } else { 0 } + if v & 2 != 0 { step >> 1 } else { 0 } + if v & 4 != 0 { step } else { 0 };
            o.0 = (if v & 8 != 0 { o.0 - far } else { o.0 + far }).clamp(-32768, 32767);
            o.1 = (o.1 + TURN[v as usize & 7]).clamp(0, 88);
            *to = o.0 as i16;
        } }
        for j in 0..8 { out.extend_from_slice(&[got[0][j], got[r][j]]) }
    }
    out.truncate(from + many * 2);
}
