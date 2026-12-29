// SPDX-License-Identifier: MIT
//! FLAC, after RFC 9639: up to 24 bits and 8 channels, of which the first two are heard. A frame that is damaged is silent, and the song goes on.
use alloc::vec::Vec;
use crate::source::Source;

#[derive(Clone, Copy)] struct Point { sample: u64, place: u64 }
pub struct Flac { pub rate: u32, pub channels: u32, pub total: u64, bits: u32, block: u32, start: u64, points: Vec<Point>, at: u64, left: Vec<i32>, right: Vec<i32>, other: Vec<i32> }
struct Head { block: u32, pairs: u32, sample: u64, size: usize }

fn sum8(b: &[u8]) -> u8 { b.iter().fold(0, |c, b| (0..8).fold(c ^ b, |c: u8, _| if c & 0x80 != 0 { c << 1 ^ 7 } else { c << 1 })) }

impl Flac {
    /// The source stands at the mark fLaC
    pub fn open(s: &mut Source) -> Option<Flac> {
        if &s.take::<4>()? != b"fLaC" { return None }
        let mut f = Flac { rate: 0, channels: 0, total: 0, bits: 0, block: 0, start: 0, points: Vec::new(), at: 0, left: Vec::new(), right: Vec::new(), other: Vec::new() };
        loop {
            let [kind, a, b, c] = s.take::<4>()?;
            let n = u32::from_be_bytes([0, a, b, c]) as u64;
            let next = s.place() + n;
            match kind & 127 {
                0 => {
                    let b = s.take::<18>()?;
                    let v = u64::from_be_bytes(b[10..18].try_into().ok()?);
                    (f.block, f.rate, f.channels, f.bits, f.total) = (u16::from_be_bytes([b[2], b[3]]) as u32, (v >> 44) as u32, (v >> 41 & 7) as u32 + 1, (v >> 36 & 31) as u32 + 1, v & 0xF_FFFF_FFFF);
                }
                3 => for _ in 0..(n / 18).min(4096) {
                    let b = s.take::<18>()?;
                    let (sample, place) = (u64::from_be_bytes(b[..8].try_into().ok()?), u64::from_be_bytes(b[8..16].try_into().ok()?));
                    if sample != u64::MAX { f.points.push(Point { sample, place }) }
                }
                127 => return None,
                _ => {}
            }
            s.go(next);
            if kind & 128 != 0 { break }
        }
        f.start = s.place();
        (f.rate > 0 && f.bits >= 4 && f.bits <= 24).then_some(f)
    }

    /// The head of a frame if one is here, and all of it is of this song
    fn head(&self, b: &[u8]) -> Option<Head> {
        if b.len() < 6 || b[0] != 0xFF || b[1] & 0xFE != 0xF8 || b[3] & 1 != 0 { return None }
        let (size, rate, pairs, bits) = (b[2] >> 4, b[2] & 15, (b[3] >> 4) as u32, b[3] >> 1 & 7);
        if size == 0 || rate == 15 || pairs > 10 { return None }
        if (if pairs < 8 { pairs + 1 } else { 2 }) != self.channels { return None }
        if bits == 3 || bits != 0 && [0, 8, 12, 0, 16, 20, 24, 32][bits as usize] != self.bits { return None }
        // a number as in UTF-8, of up to 36 bits
        let more = match b[4].leading_ones() { 0 => 0, 1 | 8 => return None, n => n as usize - 1 };
        let mut n = if more == 0 { b[4] as u64 } else { (b[4] as u32 & (0x3F >> more)) as u64 };
        for c in b.get(5..5 + more)? { if c & 0xC0 != 0x80 { return None } n = n << 6 | (c & 63) as u64 }
        let mut at = 5 + more;
        let block = match size { 1 => 192, 2..=5 => 576 << (size - 2), 6 => { at += 1; *b.get(at - 1)? as u32 + 1 } 7 => { at += 2; u16::from_be_bytes([*b.get(at - 2)?, *b.get(at - 1)?]) as u32 + 1 } _ => 256 << (size - 8) };
        at += match rate { 12 => 1, 13 | 14 => 2, _ => 0 };
        if *b.get(at)? != sum8(&b[..at]) { return None }
        Some(Head { block, pairs, sample: if b[1] & 1 != 0 { n } else { n * self.block as u64 }, size: at + 1 })
    }
    /// On to the next frame, `most` bytes away at the most
    fn find(&self, s: &mut Source, most: u64) -> Option<Head> {
        let end = s.place() + most;
        loop {
            let b = s.peek(8192);
            if b.len() < 6 || s.place() > end { return None }
            let b = s.peek(8192);
            let last = b.len() - 5;
            let far = b[..last].iter().position(|c| *c == 0xFF).unwrap_or(last);
            let h = if far < last { self.head(&b[far..]) } else { None };
            s.skip(far as u64 + (h.is_none() && far < last) as u64);
            if h.is_some() { return h }
        }
    }
    /// The next frame, 16 bits stereo. None: the song is over
    pub fn next(&mut self, s: &mut Source, out: &mut Vec<i16>) -> Option<()> {
        let h = self.find(s, 1 << 20)?;
        let (place, n) = (s.place(), h.block as usize);
        self.at = h.sample + n as u64;
        s.sum_from_here();
        s.pass(h.size);
        let good = self.frame(s, &h).is_some() && { s.align(); let have = s.sum(); s.bits(16) == Some(have as u32) };
        out.clear();
        if good {
            let (p, right) = (self.bits, if self.channels > 1 { &self.right[..n] } else { &self.left[..n] });
            let to16 = |v: i32| if p > 16 { (v >> (p - 16)) as i16 } else { (v << (16 - p)) as i16 };
            for (l, r) in self.left[..n].iter().zip(right) { out.extend_from_slice(&[to16(*l), to16(*r)]) }
            let p = s.place();
            s.go(p);
        } else {
            out.resize(n * 2, 0);
            s.go(place + 1);
        }
        Some(())
    }
    fn frame(&mut self, s: &mut Source, h: &Head) -> Option<()> {
        let n = h.block as usize;
        for c in 0..self.channels {
            let to = match c { 0 => &mut self.left, 1 => &mut self.right, _ => &mut self.other };
            to.clear();
            to.resize(n, 0);
            // the difference of two channels has one bit more
            part(s, to, self.bits + matches!((h.pairs, c), (8 | 10, 1) | (9, 0)) as u32)?;
        }
        let both = self.left.iter_mut().zip(&mut self.right);
        match h.pairs {
            8 => for (l, r) in both { *r = l.wrapping_sub(*r) },
            9 => for (l, r) in both { *l = l.wrapping_add(*r) },
            10 => for (l, r) in both { let (m, d) = (*l << 1 | *r & 1, *r); (*l, *r) = (m.wrapping_add(d) >> 1, m.wrapping_sub(d) >> 1) },
            _ => {}
        }
        Some(())
    }

    /// Puts the source at a frame at or before the sample. -> how many are to be left out from there
    pub fn seek(&mut self, s: &mut Source, to: u64) -> u64 {
        let (mut low, mut high) = (Point { sample: 0, place: self.start }, Point { sample: self.total, place: s.size });
        for p in &self.points {
            // of a list that is wrong in places the rest is still good
            let Some(place) = self.start.checked_add(p.place).filter(|p| *p < s.size) else { continue };
            let p = Point { sample: p.sample, place };
            if p.sample <= to && p.sample >= low.sample && place >= low.place { low = p } else if p.sample > to && (p.sample < high.sample || high.sample == 0) { high = p }
        }
        s.go(low.place);
        if high.place <= low.place || self.find(s, 65536).is_none_or(|h| h.sample != low.sample) { (low, high) = (Point { sample: 0, place: self.start }, Point { sample: self.total, place: s.size }) }
        for i in 0..24 {
            if to - low.sample < self.rate as u64 / 2 || high.place <= low.place + 16384 { break }
            let wide = high.place - low.place;
            // in turns by the share of the time and by halves
            let step = if i % 2 == 0 && high.sample > low.sample { (wide as u128 * (to - low.sample) as u128 / (high.sample - low.sample) as u128) as u64 } else { wide / 2 };
            let guess = low.place + step.min(wide - 1).saturating_sub(8192);
            if guess <= low.place { if i % 2 == 0 { continue } break }
            s.go(guess);
            match self.find(s, high.place - guess) {
                Some(h) if h.sample <= to && h.sample >= low.sample => { let p = s.place(); if p <= low.place { break } low = Point { sample: h.sample, place: p } }
                Some(h) => high = Point { sample: h.sample.max(low.sample), place: guess },
                None => high.place = guess,
            }
        }
        s.go(low.place);
        self.at = low.sample;
        to - low.sample
    }
}

/// One channel of a frame
fn part(s: &mut Source, to: &mut [i32], bits: u32) -> Option<()> {
    let v = s.bits(8)?;
    if v & 0x80 != 0 { return None }
    let kind = v >> 1;
    let waste = if v & 1 != 0 { s.zeros()? + 1 } else { 0 };
    let bits = bits.checked_sub(waste).filter(|b| *b > 0)?;
    match kind {
        0 => { let v = s.signed(bits)?; to.fill(v) }
        1 => for v in &mut *to { *v = s.signed(bits)? },
        8..=12 => {
            let order = kind as usize - 8;
            for v in to.get_mut(..order)? { *v = s.signed(bits)? }
            rest(s, to, order)?;
            // each from the ones before it
            let (mut a, mut b, mut c, mut d) = (0i32, 0i32, 0i32, 0i32);
            for (i, v) in to.iter_mut().enumerate() {
                if i >= order { *v = v.wrapping_add(match order {
                    0 => 0, 1 => a, 2 => a.wrapping_mul(2).wrapping_sub(b), 3 => a.wrapping_sub(b).wrapping_mul(3).wrapping_add(c),
                    _ => a.wrapping_add(c).wrapping_mul(4).wrapping_sub(b.wrapping_mul(6)).wrapping_sub(d) }) }
                (d, c, b, a) = (c, b, a, *v);
            }
        }
        32.. => {
            let order = kind as usize - 31;
            for v in to.get_mut(..order)? { *v = s.signed(bits)? }
            let fine = s.bits(4)? + 1;
            let shift = s.signed(5)?;
            if fine == 16 || shift < 0 { return None }
            let mut by = [0i32; 32];
            for c in by[..order].iter_mut().rev() { *c = s.signed(fine)? }       // the last one first, as the samples lie
            rest(s, to, order)?;
            let by = &by[..order];
            if bits + fine + order.ilog2() < 32 {
                for i in order..to.len() { let (had, new) = to.split_at_mut(i); let p = had[i - order..].iter().zip(by).fold(0i32, |p, (v, c)| p.wrapping_add(v.wrapping_mul(*c))); new[0] = new[0].wrapping_add(p >> shift) }
            } else {
                for i in order..to.len() { let (had, new) = to.split_at_mut(i); let p = had[i - order..].iter().zip(by).fold(0i64, |p, (v, c)| p.wrapping_add(*v as i64 * *c as i64)); new[0] = new[0].wrapping_add((p >> shift) as i32) }
            }
        }
        _ => return None,
    }
    if waste > 0 { for v in to { *v <<= waste } }
    Some(())
}
/// What the forecast was wrong by
fn rest(s: &mut Source, to: &mut [i32], order: usize) -> Option<()> {
    let long = match s.bits(2)? { 0 => 4, 1 => 5, _ => return None };
    let cut = s.bits(4)?;
    let each = to.len() >> cut;
    if each << cut != to.len() || each < order { return None }
    let mut from = order;
    for i in 1..=1usize << cut {
        let k = s.bits(long)?;
        let piece = &mut to[from..each * i];
        from = each * i;
        if k == (1 << long) - 1 {
            let raw = s.bits(5)?;
            for v in piece { *v = if raw > 25 { let high = s.signed(raw - 16)?; high << 16 | s.bits(16)? as i32 } else { s.signed(raw)? } }
        } else {
            for v in piece {
                let q = s.zeros()?;
                let u = q.checked_mul(1 << k)? | if k > 25 { s.bits(k - 16)? << 16 | s.bits(16)? } else { s.bits(k)? };
                *v = (u >> 1) as i32 ^ -((u & 1) as i32);
            }
        }
    }
    Some(())
}
