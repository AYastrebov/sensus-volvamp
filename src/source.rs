// SPDX-License-Identifier: MIT
//! A song's file, read ahead in large pieces: a stick is slow at small ones. Free of the unit; the bits of a FLAC are read here too.
//! Places in a file count in 64 bits everywhere: a length out of a file must not go past the unit's 32.
use alloc::{boxed::Box, vec, vec::Vec};

/// Reads at a place of the file; how many bytes came, 0 at the end or if the stick is gone
pub type Reader = Box<dyn FnMut(u64, &mut [u8]) -> usize>;
const PIECE: usize = 65536;
const ROOM: usize = PIECE + 32768;
/// What stays readable behind the place: bits are taken from up to 4 bytes ahead of it
const BEHIND: usize = 8;

pub struct Source { read: Reader, pub size: u64, ahead: Vec<u8>, first: u64, have: usize, at: usize, dry: bool, bits: u32, left: u32, summed: usize, sum: u16 }

const fn table16() -> [u16; 256] { let mut t = [0; 256]; let mut i = 0; while i < 256 { let mut c = (i as u16) << 8; let mut k = 0; while k < 8 { c = if c & 0x8000 != 0 { c << 1 ^ 0x8005 } else { c << 1 }; k += 1 } t[i] = c; i += 1 } t }
static SUM: [u16; 256] = table16();
fn sum(c: u16, b: &[u8]) -> u16 { b.iter().fold(c, |c, b| c << 8 ^ SUM[((c >> 8) as u8 ^ b) as usize]) }

impl Source {
    pub fn new(size: u64, read: Reader) -> Source { Source { read, size, ahead: vec![0; ROOM], first: 0, have: 0, at: 0, dry: false, bits: 0, left: 0, summed: 0, sum: 0 } }
    /// The place of the next byte; bits that were taken in advance do not count as read
    pub fn place(&self) -> u64 { self.first + self.at as u64 - (self.left / 8) as u64 }
    pub fn go(&mut self, to: u64) {
        (self.bits, self.left, self.dry) = (0, 0, false);
        if to >= self.first && to - self.first <= self.have as u64 { self.at = (to - self.first) as usize } else { (self.first, self.have, self.at) = (to, 0, 0) }
        self.summed = self.at;
    }
    pub fn skip(&mut self, n: u64) { let to = self.place().saturating_add(n); self.go(to) }
    /// Reads on; false if nothing came
    fn more(&mut self) -> bool {
        if self.dry { return false }
        let keep = self.at.saturating_sub(BEHIND);
        if keep > 0 {
            if self.summed < keep { self.sum = sum(self.sum, &self.ahead[self.summed..keep]) }
            self.summed = self.summed.max(keep) - keep;
            self.ahead.copy_within(keep..self.have, 0);
            (self.first, self.have, self.at) = (self.first + keep as u64, self.have - keep, self.at - keep);
        }
        let from = self.first + self.have as u64;
        let n = (self.size.saturating_sub(from).min(PIECE as u64) as usize).min(ROOM - self.have);
        let got = if n > 0 { (self.read)(from, &mut self.ahead[self.have..self.have + n]).min(n) } else { 0 };
        self.have += got;
        self.dry = got == 0;
        got > 0
    }
    /// The next bytes without taking them: n (32 KB at the most) or, at the end, what there is
    pub fn peek(&mut self, n: usize) -> &[u8] {
        let n = n.min(32768);
        while self.have - self.at < n && self.more() {}
        &self.ahead[self.at..self.have.min(self.at + n)]
    }
    /// Exactly N bytes, taken
    pub fn take<const N: usize>(&mut self) -> Option<[u8; N]> { let b = self.peek(N).try_into().ok()?; self.at += N; Some(b) }

    // ---- bits, the high ones first. After go() or align(); None: the file is over ----
    #[inline(always)] fn fill(&mut self) -> Option<()> {
        while self.left <= 24 {
            if self.at >= self.have && !self.more() { return if self.left > 0 { Some(()) } else { None } }
            self.bits |= (self.ahead[self.at] as u32) << (24 - self.left);
            self.at += 1;
            self.left += 8;
        }
        Some(())
    }
    /// n up to 25
    #[inline(always)] pub fn bits(&mut self, n: u32) -> Option<u32> {
        if n == 0 { return Some(0) }
        if self.left < n { self.fill()?; if self.left < n { return None } }
        let v = self.bits >> (32 - n);
        self.bits <<= n;
        self.left -= n;
        Some(v)
    }
    #[inline(always)] pub fn signed(&mut self, n: u32) -> Option<i32> { if n == 0 { return Some(0) } Some((self.bits(n)? << (32 - n)) as i32 >> (32 - n)) }
    /// Zeros up to a one, which is taken too; None if they are more than any sound needs
    #[inline(always)] pub fn zeros(&mut self) -> Option<u32> {
        let mut n = 0;
        loop {
            if self.left == 0 { self.fill()? }
            let z = self.bits.leading_zeros();
            if z < self.left { self.bits = self.bits << z << 1; self.left -= z + 1; return Some(n + z) }
            n += self.left;
            (self.bits, self.left) = (0, 0);
            if n > 1 << 26 { return None }
        }
    }
    /// Leaves out whole bytes that are to be summed; right after sum_from_here
    pub fn pass(&mut self, bytes: usize) { self.at += bytes.min(self.have - self.at) }
    /// On to a whole byte
    pub fn align(&mut self) { let k = self.left % 8; self.bits <<= k; self.left -= k }
    /// The sum of a FLAC's frame begins here
    pub fn sum_from_here(&mut self) { let p = self.place(); self.go(p); self.sum = 0 }
    pub fn sum(&mut self) -> u16 {
        let end = self.at - (self.left / 8) as usize;
        if self.summed < end { self.sum = sum(self.sum, &self.ahead[self.summed..end]); self.summed = end }
        self.sum
    }
}
