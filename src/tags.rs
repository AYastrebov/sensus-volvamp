// SPDX-License-Identifier: MIT
//! What a song's file says about itself: artist, album and title, and where its cover is. ID3v2 of an MP3, the blocks of a FLAC.
//! Only the pieces that are wanted are read, for a cover before the names may be megabytes long.
use alloc::{format, string::String, vec, vec::Vec};

/// Reads at a place of the file; how many bytes came
pub type Read<'a> = &'a mut dyn FnMut(u64, &mut [u8]) -> usize;
/// Longer covers are left out
const PICTURE: usize = 4 << 20;
#[derive(Default)] pub struct Tag { pub artist: String, pub album: String, pub title: String, /** its place, its length, and whether each FF 00 in it stands for FF */ pub cover: Option<(u64, usize, bool)> }
impl Tag {
    /// As the list shows it. None: the file names no title
    pub fn name(&self) -> Option<String> { if self.title.is_empty() { None } else if self.artist.is_empty() { Some(self.title.clone()) } else { Some(format!("{} - {}", self.artist, self.title)) } }
}
/// All of these bytes, or none
fn get(read: Read, at: u64, n: usize) -> Option<Vec<u8>> { let mut b = vec![0; n]; let mut have = 0; while have < n { let k = read(at + have as u64, &mut b[have..]); if k == 0 { return None } have += k.min(n - have) } Some(b) }
/// The bytes of the cover, as they were before they were put into the tag
pub fn cover(read: Read, t: &Tag) -> Option<Vec<u8>> {
    let (at, n, stuffed) = t.cover?;
    let mut b = get(read, at, n)?;
    if stuffed { let mut last = 0; b.retain(|c| { let keep = !(last == 0xFF && *c == 0); last = *c; keep }) }
    Some(b)
}

fn words(kind: u8, b: &[u8]) -> String {
    let pairs = |b: &[u8], big: bool| { let w: Vec<u16> = b.chunks_exact(2).map(|c| if big { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).take_while(|c| *c != 0).collect(); String::from_utf16_lossy(&w) };
    let s = match kind {
        1 if b.starts_with(&[0xFE, 0xFF]) => pairs(&b[2..], true),
        1 if b.starts_with(&[0xFF, 0xFE]) => pairs(&b[2..], false),
        1 => pairs(b, false), 2 => pairs(b, true),
        k => { let b = b.split(|c| *c == 0).next().unwrap_or(b); if k == 3 { String::from_utf8_lossy(b).into() } else { b.iter().map(|c| *c as char).collect() } }
    };
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).take(200).collect::<String>().trim().into()
}

pub fn tag(read: Read) -> Tag {
    let mut t = Tag::default();
    let head = get(read, 0, 10).unwrap_or_default();
    if head.starts_with(b"ID3") { id3(read, &head, &mut t); } else if head.starts_with(b"fLaC") { flac(read, &mut t); }
    t
}

fn id3(read: Read, h: &[u8], t: &mut Tag) -> Option<()> {
    let seven = |b: &[u8]| b.iter().take(4).fold(0usize, |n, c| n << 7 | (*c & 127) as usize);
    let plain = |b: &[u8]| b.iter().fold(0usize, |n, c| n << 8 | *c as usize);
    let version = h[3];
    let end = 10 + seven(&h[6..10]) as u64;
    let (mut at, name, head) = (10u64, if version == 2 { 3 } else { 4 }, if version == 2 { 6 } else { 10 });
    if version > 2 && h[5] & 0x40 != 0 { let b = get(read, 10, 4)?; at += if version == 4 { seven(&b) as u64 } else { plain(&b) as u64 + 4 } }
    for _ in 0..300 {
        if at + head >= end { break }
        let f = get(read, at, head as usize)?;
        if f[0] == 0 { break }
        let n = match version { 2 => plain(&f[3..6]), 4 => seven(&f[4..8]), _ => plain(&f[4..8]) };
        let from = at + head;
        // places are counted in 64 bits: a length from a file may go past 32
        let next = from + n as u64;
        if n == 0 || next > end { break }
        at = next;
        let marks = if version == 4 { f[9] } else { 0 };
        // packed or locked
        if marks & 0x0C != 0 || version == 3 && f[9] & 0xC0 != 0 { continue }
        let (from, n) = if marks & 1 != 0 { if n <= 4 { continue } (from + 4, n - 4) } else { (from, n) };
        let to = match &f[..name] { b"TIT2" | b"TT2" => &mut t.title, b"TPE1" | b"TP1" => &mut t.artist, b"TALB" | b"TAL" => &mut t.album, b"APIC" | b"PIC" => { if let Some((c, front)) = apic(read, from, n, version == 2) { if front || t.cover.is_none() { t.cover = Some((c.0, c.1, marks & 2 != 0 || h[5] & 0x80 != 0)) } } continue } _ => continue };
        let b = get(read, from, n.min(1024))?;
        *to = words(b[0], &b[1..]);
    }
    Some(())
}
/// Where the picture of such a frame begins, and whether it is the front cover
fn apic(read: Read, from: u64, n: usize, old: bool) -> Option<((u64, usize), bool)> {
    let b = get(read, from, n.min(600))?;
    let kind = if old { 4 } else { 1 + b.get(1..)?.iter().position(|c| *c == 0)? + 1 };
    let text = b.get(kind + 1..)?;
    let skip = if matches!(b[0], 1 | 2) { text.chunks_exact(2).position(|c| c == [0, 0])? * 2 + 2 } else { text.iter().position(|c| *c == 0)? + 1 };
    let start = kind + 1 + skip;
    if start >= n || n - start > PICTURE { return None }
    Some(((from + start as u64, n - start), b[kind] == 3))
}
fn flac(read: Read, t: &mut Tag) -> Option<()> {
    let mut at = 4u64;
    for _ in 0..200 {
        let h = get(read, at, 4)?;
        let n = (h[1] as usize) << 16 | (h[2] as usize) << 8 | h[3] as usize;
        match h[0] & 127 {
            4 => { let mut b = vec![0; n.min(64 << 10)]; let got = read(at + 4, &mut b).min(b.len()); b.truncate(got); comments(&b, t); }
            6 => if let Some((c, front)) = picture(read, at + 4, n) { if front || t.cover.is_none() { t.cover = Some((c.0, c.1, false)) } },
            _ => {}
        }
        if h[0] & 128 != 0 { break }
        at += 4 + n as u64;
    }
    Some(())
}
fn picture(read: Read, from: u64, n: usize) -> Option<((u64, usize), bool)> {
    let mut be = |at: u64| { if at + 4 > n as u64 { return None } get(read, from + at, 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as u64) };
    let front = be(0)? == 3;
    let mime = be(4)?;
    let text = be(8 + mime)?;
    // width, height, depth and colours lie between
    let place = 12 + mime + text + 16;
    let size = be(place)?;
    if size == 0 || size > PICTURE as u64 || place + 4 + size > n as u64 { return None }
    Some(((from + place + 4, size as usize), front))
}
fn comments(b: &[u8], t: &mut Tag) -> Option<()> {
    let little = |at: usize| b.get(at..at + 4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as usize);
    let mut at = little(0)?.checked_add(4)?;
    if at > b.len() { return None }
    let many = little(at)?;
    at += 4;
    for _ in 0..many.min(500) {
        let n = little(at)?;
        let (c, e) = n.checked_add(at + 4).and_then(|e| Some((b.get(at + 4..e)?, e)))?;
        at = e;
        let Some(i) = c.iter().position(|c| *c == b'=') else { continue };
        let to = if c[..i].eq_ignore_ascii_case(b"title") { &mut t.title } else if c[..i].eq_ignore_ascii_case(b"artist") { &mut t.artist } else if c[..i].eq_ignore_ascii_case(b"album") { &mut t.album } else { continue };
        *to = words(3, &c[i + 1..]);
    }
    Some(())
}
