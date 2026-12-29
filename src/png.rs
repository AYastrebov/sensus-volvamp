// SPDX-License-Identifier: MIT
//! PNG pictures, all kinds the format has, to 32 bits. A pixel is red, green, blue, alpha in memory, as OpenGL takes it.
use alloc::{vec, vec::Vec};

/// k: dots a side for each of w and h. Skins count in w and h; a picture for a large screen has more dots than that
#[derive(Clone, Default)] pub struct Image { pub w: i32, pub h: i32, pub k: i32, pub px: Vec<u32> }
impl Image {
    pub fn new(w: i32, h: i32) -> Image { Image::dense(w, h, 1) }
    pub fn dense(w: i32, h: i32, k: i32) -> Image { let k = k.clamp(1, 4); let (w, h) = (w.clamp(0, 4096 / k), h.clamp(0, 4096 / k)); Image { w, h, k, px: vec![0; (w * k * h * k) as usize] } }
    pub fn dot(&self, x: i32, y: i32) -> u32 { self.px[(y * self.k * self.w * self.k + x * self.k) as usize] }
}

const LARGEST: usize = 4 << 20; // pixels: 16 MB

/// Not multiplied by alpha
pub fn decode(d: &[u8]) -> Option<Image> {
    if !d.starts_with(b"\x89PNG\r\n\x1a\n") { return None }
    let be = |i: usize| Some(u32::from_be_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize);
    let (mut at, mut data) = (8, Vec::new());
    let (mut w, mut h, mut depth, mut kind, mut laced) = (0, 0, 0usize, 0, 0);
    let (mut colors, mut clear): (&[u8], &[u8]) = (&[], &[]);
    while let Some(n) = be(at) {
        let name = d.get(at + 4..at + 8)?;
        let Some(body) = d.get(at + 8..(at + 8).checked_add(n)?) else { break };
        match name {
            b"IHDR" if n >= 13 => { (w, h) = (be(at + 8)?, be(at + 12)?); depth = body[8] as usize; kind = body[9]; laced = body[12] }
            b"PLTE" => colors = body, b"tRNS" => clear = body, b"IDAT" => data.extend_from_slice(body), b"IEND" => break, _ => {}
        }
        at += n + 12;
    }
    if w == 0 || h == 0 || w > 8192 || h > 8192 || w * h > LARGEST || !matches!(depth, 1 | 2 | 4 | 8 | 16) { return None }
    let parts = match kind { 0 | 3 => 1, 2 => 3, 4 => 2, 6 => 4, _ => return None };
    let bits = parts * depth;
    let step = bits.div_ceil(8);
    let passes: &[[usize; 4]] = if laced == 1 { &[[0, 0, 8, 8], [4, 0, 8, 8], [0, 4, 4, 8], [2, 0, 4, 4], [0, 2, 2, 4], [1, 0, 2, 2], [0, 1, 1, 2]] } else { &[[0, 0, 1, 1]] };
    let size = |p: &[usize; 4]| ((w + p[2] - 1).saturating_sub(p[0]) / p[2], (h + p[3] - 1).saturating_sub(p[1]) / p[3]);
    let total: usize = passes.iter().map(|p| { let (w, h) = size(p); if w == 0 { 0 } else { h * (1 + (w * bits).div_ceil(8)) } }).sum();
    let mut raw = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&data, total + 64).unwrap_or_else(|e| e.output);
    raw.resize(total, 0); // a picture cut short shows what is there
    let mut out = Image { w: w as i32, h: h as i32, k: 1, px: vec![0; w * h] };
    let mut start = 0;
    for p in passes {
        let (pw, ph) = size(p);
        if pw == 0 { continue }
        let line = (pw * bits).div_ceil(8);
        for y in 0..ph {
            let row = start + y * (line + 1);
            let filter = raw[row];
            for i in 0..line {
                let left = if i >= step { raw[row + 1 + i - step] } else { 0 };
                let up = if y > 0 { raw[row - line + i] } else { 0 };
                let corner = if y > 0 && i >= step { raw[row - line + i - step] } else { 0 };
                let add = match filter { 1 => left, 2 => up, 3 => ((left as u16 + up as u16) / 2) as u8, 4 => {
                    let (a, b, c) = (left as i32, up as i32, corner as i32);
                    let (pa, pb, pc) = ((b - c).abs(), (a - c).abs(), (a + b - 2 * c).abs());
                    if pa <= pb && pa <= pc { left } else if pb <= pc { up } else { corner }
                } _ => 0 };
                raw[row + 1 + i] = raw[row + 1 + i].wrapping_add(add);
            }
            let r = &raw[row + 1..row + 1 + line];
            for x in 0..pw {
                let part = |k: usize| -> u32 { match depth { 16 => r[(x * parts + k) * 2] as u32, 8 => r[x * parts + k] as u32, _ => (r[x * depth / 8] >> (8 - depth - x * depth % 8)) as u32 & ((1 << depth) - 1) } };
                let exact = |k: usize| if depth == 16 { u16::from_be_bytes([r[(x * parts + k) * 2], r[(x * parts + k) * 2 + 1]]) as u32 } else { part(k) };
                let key = |k: usize| clear.get(k * 2..k * 2 + 2).map(|b| u16::from_be_bytes([b[0], b[1]]) as u32);
                let (r8, g8, b8, a8) = match kind {
                    0 => { let v = part(0); let g = if depth < 8 { v * 255 / ((1 << depth) - 1) } else { v }; (g, g, g, if key(0) == Some(exact(0)) { 0 } else { 255 }) }
                    2 => (part(0), part(1), part(2), if key(0) == Some(exact(0)) && key(1) == Some(exact(1)) && key(2) == Some(exact(2)) { 0 } else { 255 }),
                    3 => { let i = part(0) as usize; let c = colors.get(i * 3..i * 3 + 3).unwrap_or(&[0; 3]); (c[0] as u32, c[1] as u32, c[2] as u32, clear.get(i).copied().unwrap_or(255) as u32) }
                    4 => (part(0), part(0), part(0), part(1)),
                    _ => (part(0), part(1), part(2), part(3)),
                };
                out.px[(p[1] + y * p[3]) * w + p[0] + x * p[2]] = r8 | g8 << 8 | b8 << 16 | a8 << 24;
            }
        }
        start += ph * (line + 1);
    }
    Some(out)
}
