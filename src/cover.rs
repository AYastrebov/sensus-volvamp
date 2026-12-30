// SPDX-License-Identifier: MIT
//! A song's cover for the driver display: JPEG or PNG in, a small BMP out. The car's own program reads the picture from the disk, so it
//! never gets a stranger's file, only one that was drawn here. Whatever is refused is a song without a cover.
use alloc::{vec, vec::Vec};
use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::{JpegDecoder, JpegScale};

/// What the unit sends to the display. It makes others fit itself, but in the emulated unit (lab/emu) a picture of 200 x 200 then came out empty
pub const SIDE: usize = 100;
/// Dots of a picture that has to be in the memory as a whole while it is read
const WHOLE: usize = 2_300_000;

struct Dots { w: usize, h: usize, rgb: Vec<u8> }
fn jpeg(b: &[u8]) -> Option<Dots> {
    let options = DecoderOptions::default().set_max_width(5000).set_max_height(5000).jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut d = JpegDecoder::new_with_options(ZCursor::new(b), options);
    d.decode_headers().ok()?;
    let i = d.info()?;
    let (w, h) = (i.width as usize, i.height as usize);
    if w == 0 || h == 0 || d.buffers_all_coefficients()? && w * h > WHOLE { return None }
    // the smallest that is still as large as wanted
    for s in [JpegScale::Eighth, JpegScale::Quarter, JpegScale::Half] {
        let Some((sw, sh)) = d.scaled_dimensions(s) else { continue };
        if sw.min(sh) < SIDE { continue }
        let mut rgb = vec![0; d.scaled_output_buffer_size(s).filter(|n| *n == sw * sh * 3 && *n <= WHOLE * 3)?];
        if d.decode_scaled_into(s, &mut rgb).is_ok() { return Some(Dots { w: sw, h: sh, rgb }) }
        break
    }
    if w * h > WHOLE { return None }
    let mut d = JpegDecoder::new_with_options(ZCursor::new(b), options);
    let rgb = d.decode().ok()?;
    (rgb.len() == w * h * 3).then_some(Dots { w, h, rgb })
}
fn png(b: &[u8]) -> Option<Dots> {
    let be = |i: usize| b.get(i..i + 4).map(|c| u32::from_be_bytes([c[0], c[1], c[2], c[3]]) as usize);
    if be(16)?.checked_mul(be(20)?)? > WHOLE { return None }
    let p = crate::png::decode(b)?;
    // over black
    let rgb = p.px.iter().flat_map(|c| { let a = c >> 24; [c & 255, c >> 8 & 255, c >> 16 & 255].map(|v| (v * a / 255) as u8) }).collect();
    Some(Dots { w: p.w as usize, h: p.h as usize, rgb })
}

/// The whole cover in a square, each dot the mean of what it covers; black where the cover is not square
pub fn small(b: &[u8]) -> Option<Vec<u8>> {
    let d = if b.starts_with(&[0xFF, 0xD8]) { jpeg(b)? } else { png(b)? };
    if d.w == 0 || d.h == 0 { return None }
    let most = d.w.max(d.h);
    let (w, h) = ((d.w * SIDE / most).max(1), (d.h * SIDE / most).max(1));
    let size = SIDE * SIDE * 3;
    let mut out = Vec::with_capacity(54 + size);
    out.extend_from_slice(b"BM");
    for v in [54 + size, 0, 54, 40, SIDE, SIDE, 1 | 24 << 16, 0, size, 2835, 2835, 0, 0] { out.extend_from_slice(&(v as u32).to_le_bytes()) }
    out.resize(54 + size, 0);
    for y in 0..h { for x in 0..w {
        let (x0, y0) = (x * d.w / w, y * d.h / h);
        let (x1, y1) = (((x + 1) * d.w / w).max(x0 + 1), ((y + 1) * d.h / h).max(y0 + 1));
        let (mut sum, mut n) = ([0u32; 3], 0);
        for q in y0..y1 { for p in x0..x1 { let i = (q * d.w + p) * 3; for c in 0..3 { sum[c] += d.rgb[i + c] as u32 } n += 1 } }
        // the lowest line first, blue before green before red
        let at = 54 + ((SIDE - 1 - (y + (SIDE - h) / 2)) * SIDE + x + (SIDE - w) / 2) * 3;
        for c in 0..3 { out[at + 2 - c] = (sum[c] / n) as u8 }
    } }
    Some(out)
}
