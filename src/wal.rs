// SPDX-License-Identifier: MIT
//! A skin's archive: a .wal is a zip. Everything in it comes from strangers: every number is checked before it is used, and nothing is written to the disk.
use alloc::{string::String, vec::Vec};

const LARGEST: usize = 24 << 20; // one file, unpacked
const MOST: usize = 4000;

struct Item { name: String, packed: bool, at: usize, size: usize, full: usize }
pub struct Wal { data: Vec<u8>, items: Vec<Item> }

fn u16_at(d: &[u8], i: usize) -> Option<usize> { Some(u16::from_le_bytes(d.get(i..i.checked_add(2)?)?.try_into().ok()?) as usize) }
fn u32_at(d: &[u8], i: usize) -> Option<usize> { Some(u32::from_le_bytes(d.get(i..i.checked_add(4)?)?.try_into().ok()?) as usize) }

/// Skins write names in any case and with either slash; "a/../b" is b
pub fn tidy(name: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for p in name.split(['/', '\\']) { match p { "" | "." => {} ".." => { parts.pop(); } p => parts.push(p) } }
    parts.join("/").to_lowercase()
}

impl Wal {
    pub fn open(data: Vec<u8>) -> Result<Wal, &'static str> { let items = Self::list(&data).ok_or("not a zip archive")?; let mut w = Wal { data, items }; w.lift()?; Ok(w) }

    fn list(d: &[u8]) -> Option<Vec<Item>> {
        let from = d.len().saturating_sub(22 + 65535);
        let end = (from..=d.len().checked_sub(22)?).rev().find(|i| d[*i..].starts_with(b"PK\x05\x06"))?;
        let (n, mut at) = (u16_at(d, end + 10)?, u32_at(d, end + 16)?);
        let mut items = Vec::new();
        for _ in 0..n.min(MOST) {
            if !d.get(at..)?.starts_with(b"PK\x01\x02") { return None }
            let (how, size, full) = (u16_at(d, at + 10)?, u32_at(d, at + 20)?, u32_at(d, at + 24)?);
            let (name, extra, note, head) = (u16_at(d, at + 28)?, u16_at(d, at + 30)?, u16_at(d, at + 32)?, u32_at(d, at + 42)?);
            let text = String::from_utf8_lossy(d.get(at + 46..at + 46 + name)?);
            at += 46 + name + extra + note;
            // the lengths in the file's own head may differ from those in the list
            let Some(body) = (|| Some(head.checked_add(30)?.checked_add(u16_at(d, head.checked_add(26)?)?)?.checked_add(u16_at(d, head.checked_add(28)?)?)?))() else { continue };
            if text.ends_with(['/', '\\']) || full > LARGEST || !matches!(how, 0 | 8) || body.checked_add(size).is_none_or(|e| e > d.len()) { continue }
            items.push(Item { name: tidy(&text), packed: how == 8, at: body, size, full });
        }
        Some(items)
    }

    /// Some archives have the whole skin in a folder
    fn lift(&mut self) -> Result<(), &'static str> {
        let root = self.items.iter().filter(|i| i.name == "skin.xml" || i.name.ends_with("/skin.xml")).map(|i| i.name.len() - 8).min().ok_or("no skin.xml in it")?;
        if root > 0 {
            let folder = String::from(self.items.iter().find(|i| i.name.len() == root + 8 && i.name.ends_with("/skin.xml")).map_or("", |i| &i.name[..root]));
            self.items.retain_mut(|i| i.name.starts_with(&folder) && { i.name.drain(..root); true });
        }
        Ok(())
    }

    pub fn has(&self, name: &str) -> bool { let n = tidy(name); self.items.iter().any(|i| i.name == n) }
    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        let n = tidy(name);
        let i = self.items.iter().find(|i| i.name == n)?;
        let raw = self.data.get(i.at..i.at + i.size)?;
        if !i.packed { return Some(raw.to_vec()) }
        miniz_oxide::inflate::decompress_to_vec_with_limit(raw, i.full).ok()
    }
}
