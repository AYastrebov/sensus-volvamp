// SPDX-License-Identifier: MIT
//! Pictures onto pictures. All are multiplied by alpha.
use crate::png::Image;
#[derive(Clone, Copy, Debug, PartialEq, Default)] pub struct Rect { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Rect { Rect { x, y, w, h } }
    pub fn cut(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        Rect { x, y, w: ((self.x + self.w).min(o.x + o.w) - x).max(0), h: ((self.y + self.h).min(o.y + o.h) - y).max(0) }
    }
    pub fn has(&self, x: i32, y: i32) -> bool { x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h }
    pub fn empty(&self) -> bool { self.w <= 0 || self.h <= 0 }
}

/// s times a / 256
#[inline] fn dim(s: u32, a: u32) -> u32 { ((s & 0x00FF_00FF) * a >> 8 & 0x00FF_00FF) | ((s >> 8 & 0x00FF_00FF) * a & 0xFF00_FF00) }
#[inline] fn over(d: u32, s: u32) -> u32 { match s >> 24 { 255 => s, 0 if s == 0 => d, a => s.wrapping_add(dim(d, 256 - a)) } }

pub fn fill(to: &mut Image, clip: &Rect, r: &Rect, c: u32) {
    let r = r.cut(clip).cut(&Rect::new(0, 0, to.w, to.h));
    for y in r.y..r.y + r.h { for d in &mut to.px[(y * to.w + r.x) as usize..(y * to.w + r.x + r.w) as usize] { *d = over(*d, c) } }
}
/// The part `from` of s, made as large as r. alpha: 0 to 255
pub fn put(to: &mut Image, clip: &Rect, s: &Image, from: &Rect, r: &Rect, alpha: i32) {
    let v = r.cut(clip).cut(&Rect::new(0, 0, to.w, to.h));
    let from = from.cut(&Rect::new(0, 0, s.w, s.h));
    if v.empty() || from.empty() || alpha <= 0 { return }
    let a = (alpha.min(255) + (alpha > 127) as i32) as u32;
    let straight = r.w == from.w;
    for y in v.y..v.y + v.h {
        let sy = from.y + if r.h == from.h { y - r.y } else { ((y - r.y) as i64 * from.h as i64 / r.h as i64) as i32 };
        let line = &s.px[(sy * s.w + from.x) as usize..(sy * s.w + from.x + from.w) as usize];
        let out = &mut to.px[(y * to.w + v.x) as usize..(y * to.w + v.x + v.w) as usize];
        for (i, d) in out.iter_mut().enumerate() {
            let x = v.x - r.x + i as i32;
            let p = line[if straight { x } else { (x as i64 * from.w as i64 / r.w as i64) as i32 } as usize];
            *d = over(*d, if a >= 256 { p } else { dim(p, a) });
        }
    }
}
pub fn whole(to: &mut Image, clip: &Rect, s: &Image, r: &Rect, alpha: i32) { put(to, clip, s, &Rect::new(0, 0, s.w, s.h), r, alpha) }
pub fn tile(to: &mut Image, clip: &Rect, s: &Image, r: &Rect, alpha: i32) {
    if s.w <= 0 || s.h <= 0 { return }
    let clip = clip.cut(r).cut(&Rect::new(0, 0, to.w, to.h));
    if clip.empty() { return }
    let mut y = r.y + (clip.y - r.y) / s.h * s.h;
    while y < clip.y + clip.h {
        let mut x = r.x + (clip.x - r.x) / s.w * s.w;
        while x < clip.x + clip.w { whole(to, &clip, s, &Rect::new(x, y, s.w, s.h), alpha); x += s.w }
        y += s.h;
    }
}
pub fn dots(to: &mut Image, clip: &Rect, w: i32, h: i32, dots: &[u8], x: i32, y: i32, c: u32, alpha: i32) {
    let v = Rect::new(x, y, w, h).cut(clip).cut(&Rect::new(0, 0, to.w, to.h));
    for r in v.y..v.y + v.h { for q in v.x..v.x + v.w {
        let a = dots[((r - y) * w + q - x) as usize] as u32 * alpha.clamp(0, 255) as u32 / 255;
        if a > 0 { let d = &mut to.px[(r * to.w + q) as usize]; *d = over(*d, crate::skin::faded(c, a)) }
    } }
}
