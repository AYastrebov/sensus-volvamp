// SPDX-License-Identifier: MIT
//! Songs on the unit's own disk: copied from a stick into data\\music, with the folders they had there, and deleted there. Nothing else is written or deleted.
//! All of it is slow work for a thread of its own.
use alloc::{format, string::String, vec, vec::Vec};
use sensus::{disk::FULL, sleep, unit::Line};
use crate::disk;

/// What stays free on the disk, for the unit needs it too
const SPARE: u64 = 200 << 20;
pub const MOST: usize = 2000;

/// "\\UH1" of "\\UH1\\Album\\a.mp3"
pub fn stick(path: &str) -> &str { &path[..path.get(1..).and_then(|p| p.find('\\')).map_or(path.len(), |n| n + 1)] }

pub enum Place { Here, Free(String) }
/// Where a song of a stick belongs. It is there already if its name and size are the same; another song of that name keeps its place, and this one gets a number
pub fn place(music: &str, path: &str, size: u64) -> Option<Place> {
    let there = format!("{music}{}", &path[stick(path).len()..]);
    let (name, end) = there.rsplit_once('.')?;
    for n in 1..100 {
        let p = if n == 1 { there.clone() } else { format!("{name} ({n}).{end}") };
        match disk::size(&p) { None => return Some(Place::Free(p)), Some(s) if s == Some(size) => return Some(Place::Here), _ => {} }
    }
    None
}

/// The songs in a folder and the folders in it
pub fn songs(from: String, line: &Line) -> Vec<disk::Item> {
    let (mut all, mut open) = (Vec::new(), vec![(from, 0)]);
    while let Some((f, deep)) = open.pop() {
        if line.stopped() { break }
        let l = disk::list(&f);
        if deep < 6 { for i in l.iter().rev().filter(|i| i.folder) { open.push((i.path.clone(), deep + 1)) } }
        all.extend(l.into_iter().filter(|i| !i.folder && crate::is_song(&i.name)));
        if all.len() >= MOST { all.truncate(MOST); break }
    }
    all
}

#[derive(Default)] pub struct Report { pub copied: u32, pub here: u32, pub failed: u32, pub full: bool, pub gone: bool, pub stopped: bool, pub error: u32 }
/// from: a song or a folder. part: a file for the piece that is not whole yet. Progress: 65536 times the songs that are done, and all of them
pub fn copy(from: disk::Item, music: &str, part: &str, line: &Line) -> Report {
    let mut r = Report::default();
    let root: String = stick(&from.path).into();
    let all = if from.folder { songs(from.path, line) } else { vec![from] };
    let mut piece = vec![0u8; 65536];
    disk::folders(&format!("{music}\\-"));
    for (n, s) in all.iter().enumerate() {
        line.progress((n as u32) << 16 | all.len() as u32);
        if line.stopped() { break }
        let to = match place(music, &s.path, s.size) { Some(Place::Here) => { r.here += 1; continue } Some(Place::Free(p)) => p, None => { r.failed += 1; continue } };
        if disk::free(music).is_some_and(|f| f < s.size.saturating_add(SPARE)) { r.full = true; break }
        match one(s, &to, part, &mut piece, line) {
            Ok(true) => r.copied += 1,
            Ok(false) => break,
            Err(e) => {
                disk::delete(part);
                (r.failed, r.error) = (r.failed + 1, e);
                if e == FULL { r.full = true; break }
                if !disk::sticks().contains(&root) { r.gone = true; break }
            }
        }
    }
    r.stopped = line.stopped();
    r
}
/// false: it was stopped
fn one(s: &disk::Item, to: &str, part: &str, piece: &mut [u8], line: &Line) -> Result<bool, u32> {
    let mut from = disk::File::open(&s.path).ok_or(2u32)?;
    let mut out = disk::Out::new(part)?;
    let mut at = 0;
    while at < s.size {
        if line.stopped() { drop(out); disk::delete(part); return Ok(false) }
        let got = from.read(at, piece);
        // the stick is gone, or the file is shorter than it says
        if got == 0 { return Err(38) }
        out.write(&piece[..got])?;
        at += got as u64;
        // the music and the screen come first
        sleep(1);
    }
    out.finish()?;
    disk::folders(to);
    disk::rename(part, to)?;
    Ok(true)
}

/// A song or a folder below `music`, with all that is in it. false: something is still there
pub fn delete(path: &str, folder: bool, music: &str, deep: u32) -> bool {
    if !path.strip_prefix(music).is_some_and(|p| p.len() > 1 && p.starts_with('\\')) || deep > 20 { return false }
    if folder {
        let mut good = true;
        for i in disk::list(path) { good &= delete(&i.path, i.folder, music, deep + 1) }
        return good && disk::delete_folder(path)
    }
    // the player may need a moment to close it
    for _ in 0..20 { if disk::deleted(path) { return true } sleep(100) }
    false
}
