// SPDX-License-Identifier: MIT
//! Music files on the PC, with the app's own src/song.rs:
//!   pc songs whole FILE...            decodes each: a line with its numbers and a sum of its sound
//!   pc songs fuzz FROM TO FILE...     damages FROM to TO: each a file, a kind of damage and a way to play it, always the same for its number
//!   pc songs write FOLDER FROM TO FILE...   those damaged files, for the simulator
//!   pc songs raw FILE OUT [MS]        its sound, 16 bits stereo, from there on
use crate::song::Song;
use std::{path::Path, sync::{atomic::{AtomicU32, Ordering::Relaxed}, Arc}, time::Instant};

struct Dice(u64);
impl Dice {
    fn of(n: u64) -> Dice { let mut d = Dice(n.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1); for _ in 0..4 { d.next(1); } d }
    fn next(&mut self, below: usize) -> usize { let x = &mut self.0; *x ^= *x << 13; *x ^= *x >> 7; *x ^= *x << 17; (*x >> 20) as usize % below.max(1) }
}
/// reads: after so many the stick is gone
fn open(b: Arc<Vec<u8>>, mut reads: usize) -> Result<Song, &'static str> {
    Song::open(b.len() as u64, Box::new(move |at, to| {
        if reads == 0 { return 0 }
        reads -= 1;
        let from = b.get(at.min(b.len() as u64) as usize..).unwrap_or(&[]);
        let n = from.len().min(to.len());
        to[..n].copy_from_slice(&from[..n]);
        n
    }))
}
fn all(s: &mut Song) -> Vec<i16> { let mut out = Vec::new(); let mut b = [0i16; 4096]; loop { let n = s.read(&mut b); out.extend_from_slice(&b[..n * 2]); if n < 2048 { return out } } }

fn damaged(d: &mut Dice, good: &[Vec<u8>]) -> (usize, Vec<u8>) {
    let k = d.next(good.len());
    let mut b = good[k].clone();
    if d.next(4) == 0 { b.truncate(d.next(b.len() + 1)) }
    // the head decides the most: half of the damage goes there
    for _ in 0..d.next(14) {
        if b.is_empty() { break }
        let at = if d.next(2) == 0 { d.next(b.len()) } else { d.next(b.len().min(128)) };
        match d.next(6) {
            0 => b[at] = 0, 1 => b[at] = 255, 2 => b[at] ^= 1 << d.next(8),
            5 if at + 4 <= b.len() => { let v = [0u32, 1, 0x7FFF_FFFF, 0x8000_0000, 0xFFFF_FFFF, 0xFFFF, 0x10000, 0xFFFF_FFF0][d.next(8)]; b[at..at + 4].copy_from_slice(&v.to_le_bytes()) }
            _ => b[at] = d.next(256) as u8,
        }
    }
    (k, b)
}
fn try_one(n: u64, good: &[Vec<u8>], opened: &AtomicU32, sounded: &AtomicU32) -> Result<(), String> {
    let mut d = Dice::of(n);
    let b = Arc::new(damaged(&mut d, good).1);
    let reads = if d.next(5) == 0 { d.next(6) } else { 100_000 };
    let Ok(mut s) = open(b.clone(), reads) else { return Ok(()) };
    opened.fetch_add(1, Relaxed);
    if !(8000..=96000).contains(&s.rate) || !(1..=8).contains(&s.channels) { return Err(format!("{} a second, {} channels", s.rate, s.channels)) }
    let (mut out, mut heard) = ([0i16; 4096], 0);
    for _ in 0..d.next(4) {
        for _ in 0..3 { heard += s.read(&mut out) }
        let to = if d.next(4) > 0 { d.next(s.ms as usize + 1) } else { d.next(0x7FFF_FFFF) };
        s.seek(to as u32);
    }
    for _ in 0..400 { let n = s.read(&mut out); heard += n; if n < 2048 { break } }
    sounded.fetch_add((heard > 0) as u32, Relaxed);
    Ok(())
}

pub fn main(a: &[String]) {
    let read = |f: &String| std::fs::read(f).unwrap();
    match &a[0][..] {
        "whole" => for f in &a[1..] {
            let name = Path::new(f).file_name().unwrap().to_string_lossy();
            match open(Arc::new(read(f)), usize::MAX) {
                Err(e) => println!("{name}: {e}"),
                Ok(mut s) => {
                    let pcm = all(&mut s);
                    let sum = pcm.iter().flat_map(|v| v.to_le_bytes()).fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
                    println!("{name}: {} a second, {} channels, {} ms, {} kbps, {} frames, sum {sum:016x}", s.rate, s.channels, s.ms, s.kbps, pcm.len() / 2);
                    // from the middle on it must be what it is when all is played: to the sample, but for an MP3
                    if !name.ends_with("mp3") { for part in [3u64, 2, 7] {
                        let ms = s.ms / part as u32;
                        let from = (ms as u64 * s.rate as u64 / 1000) as usize * 2;
                        if !s.seek(ms) || all(&mut s) != pcm[from..] { println!("{name}: another sound after going to {ms} ms") }
                    } }
                }
            }
        },
        "raw" => { let mut s = open(Arc::new(read(&a[1])), usize::MAX).unwrap(); if let Some(ms) = a.get(3) { s.seek(ms.parse().unwrap()); } let t = Instant::now(); let pcm = all(&mut s); println!("{:?}", t.elapsed()); std::fs::write(&a[2], pcm.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap() }
        "write" => {
            let good: Vec<_> = a[4..].iter().map(read).collect();
            for n in a[2].parse().unwrap()..a[3].parse().unwrap() { let (k, b) = damaged(&mut Dice::of(n), &good); std::fs::write(format!("{}/{n:03}.{}", a[1], a[4 + k].rsplit('.').next().unwrap()), b).unwrap() }
        }
        "fuzz" => {
            let (from, to): (u64, u64) = (a[1].parse().unwrap(), a[2].parse().unwrap());
            let good: Vec<_> = a[3..].iter().map(read).collect();
            std::panic::set_hook(Box::new(|i| println!("panicked at {i}")));
            let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() as u64 / 2).max(1));
            let [bad, opened, sounded] = [const { AtomicU32::new(0) }; 3];
            std::thread::scope(|s| for t in 0..threads { let (good, bad, opened, sounded) = (&good, &bad, &opened, &sounded); s.spawn(move || for n in (from + t..to).step_by(threads as usize) {
                let since = Instant::now();
                let r = std::panic::catch_unwind(|| try_one(n, good, opened, sounded)).unwrap_or(Err("a panic".into()));
                let r = if since.elapsed().as_secs() > 3 { Err(format!("{:?}", since.elapsed())) } else { r };
                if let Err(e) = r { println!("damage {n}: {e}"); bad.fetch_add(1, Relaxed); }
            }); });
            println!("{} damaged songs, {} opened, {} sounded, {} bad", to - from, opened.into_inner(), sounded.into_inner(), bad.into_inner());
        }
        _ => panic!("whole, fuzz, write or raw"),
    }
}
