// SPDX-License-Identifier: MIT
//! The unit's disk and the USB sticks, with paths as texts such as \UH1\Music\a.mp3. The kit's crate does the work.
use alloc::{string::String, vec, vec::Vec};
use sensus::disk;

fn units(s: &str) -> Vec<u16> { s.encode_utf16().collect() }

pub struct Item { pub name: String, pub folder: bool }
/// What is in the folder, folders first, by name. Hidden files are left out: a Mac puts one beside each song
pub fn list(folder: &str) -> Vec<Item> {
    let mut all = Vec::new();
    // what was read before a stick failed is good
    let _ = disk::list(&units(folder), &mut |e| {
        if let Ok(name) = String::from_utf16(&e.name) { if !name.starts_with('.') && e.attributes & 2 == 0 { all.push(Item { name, folder: e.dir }) } }
        all.len() < 5000
    });
    all.sort_by_cached_key(|i| (!i.folder, i.name.to_lowercase()));
    all
}
pub fn sticks() -> Vec<String> { disk::sticks().iter().map(|s| String::from_utf16_lossy(s)).collect() }

/// A file that stays open, to be read at any place
pub struct File { file: disk::File, pub size: u64 }
impl File {
    pub fn open(path: &str) -> Option<File> { let file = disk::File::open(&units(path)).ok()?; Some(File { size: file.size(), file }) }
    /// How many bytes came; 0 at the end or if the stick is gone
    pub fn read(&mut self, place: u64, to: &mut [u8]) -> usize { self.file.read_at(place, to).unwrap_or(0) }
}

/// The first bytes of a file, `most` at the most. None: it cannot be read
pub fn head(path: &str, most: usize) -> Option<Vec<u8>> {
    let (mut file, mut all, mut piece) = (disk::File::open(&units(path)).ok()?, Vec::new(), vec![0u8; 65536]);
    while all.len() < most {
        let n = piece.len().min(most - all.len());
        let got = file.read(&mut piece[..n]).ok()?;
        if got == 0 { break }
        all.extend_from_slice(&piece[..got]);
    }
    Some(all)
}
pub fn write(path: &str, bytes: &[u8]) -> bool {
    let put = || { let mut f = disk::File::replace(&units(path))?; for p in bytes.chunks(65536) { f.write(p)? } f.finish(0) };
    put().is_ok()
}
pub fn delete(path: &str) { let _ = disk::unlink(&units(path)); }
