// SPDX-License-Identifier: MIT
//! A file of music, read as 16 bits stereo. What it is, its first bytes say, not its name. MP3 is decoded by nanomp3-core, FLAC and WAV here.
//! Free of the unit. Every byte comes from a stranger.
use alloc::{boxed::Box, vec, vec::Vec};
use nanomp3_core::{Decoder, MAX_SAMPLES_PER_FRAME};
use crate::{flac::Flac, source::{Reader, Source}, wav::Wav};

enum Kind { Mp3(Box<Mp3>), Flac(Flac), Wav(Wav) }
/// kbps: 0 if it is not known
pub struct Song { from: Source, kind: Kind, pub rate: u32, pub channels: u32, pub ms: u32, pub kbps: u32, pcm: Vec<i16>, at: usize, /** frames that are not to be heard */ drop: u64, /** frames until the end */ left: u64 }
struct Mp3 { decoder: Decoder, start: u64, delay: u64, total: u64, /** for each hundredth of the time its share of the bytes, in 256ths */ places: Option<[u8; 100]>, rate: u32, /** the rate of the part that is read: files are joined out of several */ now: u32, /** another that some frames in a row agree on */ next: (u32, u32), turn: Turn }

impl Song {
    pub fn open(size: u64, read: Reader) -> Result<Song, &'static str> {
        let mut s = Source::new(size, read);
        let head = s.peek(12);
        let wav = head.len() == 12 && &head[..4] == b"RIFF" && &head[8..] == b"WAVE";
        let mut pcm = Vec::new();
        const NONE: &str = "neither MP3, FLAC nor WAV, or damaged";
        let (kind, rate, channels, total, drop) = if wav {
            let w = Wav::open(&mut s).ok_or(NONE)?;
            let (r, c, t) = (w.rate, w.channels, w.total);
            s.go(w.start);
            (Kind::Wav(w), r, c, Some(t), 0)
        } else {
            // a FLAC may have the tag of an MP3 in front
            for _ in 0..8 { let b = s.peek(10); if b.len() < 10 || &b[..3] != b"ID3" { break } let n = b[6..10].iter().fold(0u64, |n, c| n << 7 | (c & 127) as u64) + if b[5] & 0x10 != 0 { 20 } else { 10 }; s.skip(n) }
            if s.peek(4) == b"fLaC" {
                let f = Flac::open(&mut s).ok_or(NONE)?;
                let (r, c, t) = (f.rate, f.channels, f.total);
                (Kind::Flac(f), r, c, (t > 0).then_some(t), 0)
            } else {
                let (m, channels, total, drop) = Mp3::open(&mut s, &mut pcm).ok_or(NONE)?;
                let r = m.rate;
                (Kind::Mp3(Box::new(m)), r, channels, total, drop)
            }
        };
        if !(8000..=96000).contains(&rate) || channels > 8 { return Err("a rate that cannot be played") }
        let mut song = Song { from: s, kind, rate, channels, ms: 0, kbps: 0, pcm, at: 0, drop, left: total.unwrap_or(u64::MAX) };
        let ms = match (&song.kind, total) { (_, Some(t)) => t * 1000 / rate as u64, (Kind::Mp3(m), None) => m.total * 1000 / rate as u64, _ => 0 };
        song.ms = ms.min(0x7FFF_FFFF) as u32;
        song.kbps = if ms > 0 { (size * 8 / ms).min(99_999) as u32 } else { 0 };
        Ok(song)
    }
    fn next(&mut self) -> Option<()> {
        self.at = 0;
        let r = match &mut self.kind { Kind::Mp3(m) => m.next(&mut self.from, &mut self.pcm), Kind::Flac(f) => f.next(&mut self.from, &mut self.pcm), Kind::Wav(w) => w.next(&mut self.from, &mut self.pcm) };
        if r.is_none() { self.pcm.clear() }
        r
    }
    /// Left and right in turns. -> how many pairs; fewer than there is room for: the song is over
    pub fn read(&mut self, out: &mut [i16]) -> usize {
        let mut done = 0;
        while done + 1 < out.len() && self.left > 0 {
            if self.at >= self.pcm.len() { if self.next().is_none() { break } continue }
            let have = (self.pcm.len() - self.at) / 2;
            if self.drop > 0 { let n = self.drop.min(have as u64); self.drop -= n; self.at += n as usize * 2; continue }
            let n = have.min((out.len() - done) / 2).min(self.left.min(1 << 20) as usize);
            out[done..done + n * 2].copy_from_slice(&self.pcm[self.at..self.at + n * 2]);
            self.at += n * 2;
            done += n * 2;
            self.left -= n as u64;
        }
        done / 2
    }
    /// false: the song begins again from its start
    pub fn seek(&mut self, ms: u32) -> bool {
        (self.at, self.drop, self.left) = (0, 0, u64::MAX);
        self.pcm.clear();
        let to = ms as u64 * self.rate as u64 / 1000;
        match &mut self.kind {
            Kind::Wav(w) => { self.drop = w.seek(&mut self.from, to); self.left = w.total - to.min(w.total); true }
            Kind::Flac(f) => {
                let to = if f.total > 0 { to.min(f.total) } else { to };
                if f.total > 0 { self.left = f.total - to }
                self.drop = f.seek(&mut self.from, to);
                true
            }
            Kind::Mp3(m) => {
                m.decoder = Decoder::new();
                if ms == 0 || self.ms == 0 { self.from.go(m.start); self.drop = m.delay; if m.delay > 0 { self.left = m.total } return ms == 0 }
                // it has no list of places but perhaps a hundred of them, else its share of the bytes
                let (ms, all, bytes) = (ms.min(self.ms) as u64, self.ms as u64, self.from.size.saturating_sub(m.start));
                let place = match &m.places {
                    Some(p) => { let (i, part) = ((ms * 100 / all).min(99), ms * 100 % all); let a = p[i as usize] as u64; let b = p.get(i as usize + 1).map_or(256, |b| *b as u64).max(a); bytes as u128 * (a * all + (b - a) * part) as u128 / (256 * all) as u128 }
                    None => bytes as u128 * ms as u128 / all as u128,
                };
                self.from.go(m.start + place as u64);
                true
            }
        }
    }
}

/// So much that is no music may lie between two frames
const JUNK: u64 = 1 << 20;
impl Mp3 {
    /// -> it, channels, frames to be heard if the file says so, and those before that are the encoder's
    fn open(s: &mut Source, pcm: &mut Vec<i16>) -> Option<(Mp3, u32, Option<u64>, u64)> {
        let mut m = Mp3 { decoder: Decoder::new(), start: s.place(), delay: 0, total: 0, places: None, rate: 0, now: 0, next: (0, 0), turn: Turn::default() };
        let end = m.start + JUNK;
        // the first frame may be a note of the encoder
        let (info, note, place) = loop {
            let place = s.place();
            if place > end { return None }
            let b = s.peek(16384);
            if b.len() < 4 { return None }
            let mut sink = vec![0i16; MAX_SAMPLES_PER_FRAME];
            let (n, r) = m.decoder.decode(b, &mut sink);
            let info = match &r { Ok(i) => Some(*i), Err(e) => e.frame_info().copied() };
            match info { Some(i) if i.sample_rate > 0 => { let note = Note::find(&b[..n.min(b.len())]); if note.is_some() { s.skip(n as u64) } break (i, note, place) } _ => { let n = step(b.len(), n); s.skip(n) } }
        };
        m.rate = info.sample_rate;
        m.now = m.rate;
        m.decoder = Decoder::new();
        pcm.clear();
        let channels = info.channels.num() as u32;
        let size = if info.layer == 1 { 384 } else if info.layer == 3 && info.sample_rate < 32000 { 576 } else { 1152 };
        let bytes = s.size.saturating_sub(place);
        let guess = |kbps: u32| bytes * 8 * info.sample_rate as u64 / (if kbps > 0 { kbps } else { 128 } as u64 * 1000);
        m.start = s.place();
        let Some(note) = note else { m.total = guess(info.bitrate); return Some((m, channels, None, 0)) };
        m.places = note.places;
        // 0: the encoder never came back to write it. Of a file that is much longer it speaks of the first part only
        let short = note.bytes.is_some_and(|n| bytes > n as u64 + n as u64 / 8 + 65536);
        if short { m.places = None }
        let Some(frames) = note.frames.filter(|n| !short && *n as u64 * size > note.delay.unwrap_or(0) as u64 + 529 + note.padding as u64) else { m.total = guess(info.bitrate); return Some((m, channels, None, 0)) };
        // 529: what a decoder itself is late
        m.delay = note.delay.map_or(0, |d| d as u64 + 529);
        m.total = (frames as u64 * size).saturating_sub(m.delay + note.padding.saturating_sub(529) as u64);
        let (total, delay) = (m.total, m.delay);
        Some((m, channels, Some(total), delay))
    }
    fn next(&mut self, s: &mut Source, out: &mut Vec<i16>) -> Option<()> {
        out.resize(MAX_SAMPLES_PER_FRAME, 0);
        let end = s.place() + JUNK;
        while s.place() <= end {
            let b = s.peek(16384);
            if b.is_empty() { break }
            let (n, r) = self.decoder.decode(b, &mut out[..]);
            let n = if matches!(r, Err(nanomp3_core::DecodeError::NoFrame)) { step(b.len(), n) } else { n.max(1) as u64 };
            s.skip(n);
            let Ok(i) = r else { continue };
            if i.samples_produced == 0 { continue }
            // one that looks like a frame of another rate is none, three in a row are
            if i.sample_rate != self.now {
                self.next = (i.sample_rate, if self.next.0 == i.sample_rate { self.next.1 + 1 } else { 1 });
                if self.next.1 < 3 { continue }
                self.now = i.sample_rate;
                self.turn = Turn::default();
            }
            self.next = (0, 0);
            let n = i.samples_produced;
            if i.channels.num() == 1 { for k in (0..n).rev() { out[2 * k] = out[k]; out[2 * k + 1] = out[k] } }
            out.truncate(n * 2);
            if self.now != self.rate { self.turn.turn(out, self.now, self.rate) }
            return Some(())
        }
        None
    }
}
/// From one rate to another, in straight lines between the samples: for the odd part of a joined file only
#[derive(Default)] struct Turn { last: [i16; 2], /** from the last sample of the piece before, in 65536ths */ at: u64 }
impl Turn {
    fn turn(&mut self, pcm: &mut Vec<i16>, from: u32, to: u32) {
        let (n, step) = (pcm.len() as u64 / 2, ((from as u64) << 16) / to.max(1) as u64);
        let mut out = Vec::with_capacity((n as usize * to as usize / from.max(1) as usize + 2) * 2);
        while self.at >> 16 < n {
            let (i, part) = ((self.at >> 16) as usize * 2, (self.at & 0xFFFF) as i64);
            for c in 0..2 { let (a, b) = (if i == 0 { self.last[c] } else { pcm[i - 2 + c] } as i64, pcm[i + c] as i64); out.push((a + ((b - a) * part >> 16)) as i16) }
            self.at += step.max(1);
        }
        self.at -= n << 16;
        if let [.., l, r] = pcm[..] { self.last = [l, r] }
        *pcm = out;
    }
}
/// No frame in what there was: on, but not past one that only began there
fn step(had: usize, taken: usize) -> u64 { if had == 16384 { taken.min(had - 4096) } else { taken }.max(1) as u64 }

struct Note { frames: Option<u32>, bytes: Option<u32>, places: Option<[u8; 100]>, delay: Option<u32>, padding: u32 }
impl Note {
    /// Xing's, with LAME's words behind it, in the bytes up to the end of a frame
    fn find(b: &[u8]) -> Option<Note> {
        let at = (0..b.len().saturating_sub(4)).find_map(|i| {
            if b[i] != 0xFF || b[i + 1] & 0xE0 != 0xE0 { return None }
            let (first, mono) = (b[i + 1] >> 3 & 3 == 3, b[i + 3] >> 6 == 3);
            let at = i + 4 + match (first, mono) { (true, false) => 32, (true, true) | (false, false) => 17, _ => 9 };
            let mark = b.get(at..at + 8)?;
            (&mark[..4] == b"Xing" || &mark[..4] == b"Info").then_some(at)
        })?;
        let (has, even) = (b[at + 7], &b[at..at + 4] == b"Xing");
        let mut b = &b[at + 8..];
        let mut take = |n: usize, want: bool| -> Option<&[u8]> { if !want { return None } let (a, c) = b.split_at_checked(n)?; b = c; Some(a) };
        let frames = take(4, has & 1 != 0).and_then(|b| b.try_into().ok()).map(u32::from_be_bytes);
        let bytes = take(4, has & 2 != 0).and_then(|b| b.try_into().ok()).map(u32::from_be_bytes).filter(|n| *n > 0);
        // Info: one rate of bits all through, and then the share of the bytes is nearer than a list in 256ths
        let places = take(100, has & 4 != 0).filter(|_| even).and_then(|b| b.try_into().ok()).filter(|p: &[u8; 100]| p.is_sorted() && p[99] > 0);
        take(4, has & 8 != 0);
        let lame = take(36, true).filter(|l| l[0] != 0);
        Some(Note { frames, bytes, places, delay: lame.map(|l| (l[21] as u32) << 4 | l[22] as u32 >> 4), padding: lame.map_or(0, |l| (l[22] as u32 & 15) << 8 | l[23] as u32) })
    }
}
