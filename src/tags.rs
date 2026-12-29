// SPDX-License-Identifier: MIT
//! The artist and the title that a song's file names: ID3v2 of an MP3, the comments of a FLAC. Of the file's first bytes only.
use alloc::{format, string::String, vec::Vec};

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
fn joined(artist: String, title: String) -> Option<String> { if title.is_empty() { None } else if artist.is_empty() { Some(title) } else { Some(format!("{artist} - {title}")) } }

pub fn title(b: &[u8]) -> Option<String> { if b.starts_with(b"ID3") { id3(b) } else if b.starts_with(b"fLaC") { flac(b) } else { None } }

fn id3(b: &[u8]) -> Option<String> {
    let seven = |b: &[u8]| b.iter().take(4).fold(0usize, |n, c| n << 7 | (*c & 127) as usize);
    let plain = |b: &[u8]| b.iter().fold(0usize, |n, c| n << 8 | *c as usize);
    let version = *b.get(3)?;
    let end = (10 + seven(b.get(6..10)?)).min(b.len());
    let (mut at, name, head) = (10, if version == 2 { 3 } else { 4 }, if version == 2 { 6 } else { 10 });
    if version > 2 && b[5] & 0x40 != 0 {
        // the unit counts in 32 bits: a length from a file may go past them
        at = if version == 4 { seven(b.get(10..14)?) } else { plain(b.get(10..14)?).checked_add(4)? }.checked_add(at).filter(|a| *a < end)?
    }
    let (mut artist, mut title) = (String::new(), String::new());
    while at + head < end && b[at] != 0 {
        let n = match version { 2 => plain(&b[at + 3..at + 6]), 4 => seven(&b[at + 4..at + 8]), _ => plain(&b[at + 4..at + 8]) };
        let from = at + head;
        let Some(next) = from.checked_add(n).filter(|e| *e <= end && n > 0) else { break };
        match &b[at..at + name] { b"TIT2" | b"TT2" => title = words(b[from], &b[from + 1..next]), b"TPE1" | b"TP1" => artist = words(b[from], &b[from + 1..next]), _ => {} }
        at = next;
    }
    joined(artist, title)
}
fn flac(b: &[u8]) -> Option<String> {
    let little = |at: usize| b.get(at..at + 4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as usize);
    let mut at = 4;
    loop {
        let h = b.get(at..at + 4)?;
        let n = (h[1] as usize) << 16 | (h[2] as usize) << 8 | h[3] as usize;
        if h[0] & 127 == 4 { break }
        if h[0] & 128 != 0 { return None }
        at += 4 + n;
    }
    at += 4;
    at = little(at)?.checked_add(4)?.checked_add(at)?;
    let many = little(at)?;
    at += 4;
    let (mut artist, mut title) = (String::new(), String::new());
    for _ in 0..many.min(500) {
        let n = little(at)?;
        let Some((c, e)) = n.checked_add(at + 4).and_then(|e| Some((b.get(at + 4..e)?, e))) else { break };
        at = e;
        let Some(i) = c.iter().position(|c| *c == b'=') else { continue };
        if c[..i].eq_ignore_ascii_case(b"title") { title = words(3, &c[i + 1..]) } else if c[..i].eq_ignore_ascii_case(b"artist") { artist = words(3, &c[i + 1..]) }
    }
    joined(artist, title)
}
