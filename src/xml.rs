// SPDX-License-Identifier: MIT
//! The XML of skins, which is often not quite XML: tags left open or closed twice, bare &, attributes without quotes. What cannot be read is passed over.
use alloc::{string::{String, ToString}, vec::Vec};

/// Names in lower case
#[derive(Clone, Debug, Default)] pub struct Tag { pub name: String, pub attrs: Vec<(String, String)>, pub kids: Vec<Tag>, pub text: String }
impl Tag { pub fn get(&self, key: &str) -> Option<&str> { self.attrs.iter().rev().find(|a| a.0 == key).map(|a| &a.1[..]) } }

const DEEPEST: usize = 60;

pub fn text_of(b: &[u8]) -> String {
    let b = b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(b);
    match core::str::from_utf8(b) { Ok(s) => s.to_string(), Err(_) => b.iter().map(|c| *c as char).collect() } // Latin-1
}

fn plain(s: &str) -> String {
    if !s.contains('&') { return s.to_string() }
    let (mut out, mut rest) = (String::new(), s);
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let known = rest.char_indices().take(10).find(|c| c.1 == ';').and_then(|(e, _)| {
            let c = match &rest[1..e] { "amp" => '&', "lt" => '<', "gt" => '>', "quot" => '"', "apos" => '\'', n => {
                let n = n.strip_prefix('#')?;
                char::from_u32(match n.strip_prefix(['x', 'X']) { Some(h) => u32::from_str_radix(h, 16).ok()?, None => n.parse().ok()? })?
            } };
            Some((c, e + 1))
        });
        let (c, n) = known.unwrap_or(('&', 1));
        out.push(c);
        rest = &rest[n..];
    }
    out + rest
}

/// All tags at the top, for a file that is included need not have just one
pub fn parse(s: &str) -> Vec<Tag> {
    let mut open: Vec<Tag> = Vec::new();
    open.push(Tag::default());
    let mut rest = s;
    fn close(open: &mut Vec<Tag>) { if open.len() > 1 { let t = open.pop().unwrap(); open.last_mut().unwrap().kids.push(t) } }
    while let Some(i) = rest.find('<') {
        let text = rest[..i].trim();
        if !text.is_empty() { open.last_mut().unwrap().text.push_str(&plain(text)) }
        rest = &rest[i..];
        if let Some(r) = rest.strip_prefix("<!--") { rest = r.find("-->").map_or("", |e| &r[e + 3..]); continue }
        if let Some(r) = rest.strip_prefix("<![CDATA[") { let e = r.find("]]>").unwrap_or(r.len()); open.last_mut().unwrap().text.push_str(&r[..e]); rest = r.get(e + 3..).unwrap_or(""); continue }
        if rest.starts_with("<?") || rest.starts_with("<!") { rest = rest.find('>').map_or("", |e| &rest[e + 1..]); continue }
        if let Some(r) = rest.strip_prefix("</") {
            let e = r.find('>').unwrap_or(r.len());
            let name = r[..e].trim().to_lowercase();
            if let Some(at) = open.iter().rposition(|t| t.name == name) { if at > 0 { while open.len() > at { close(&mut open) } } }
            rest = r.get(e + 1..).unwrap_or("");
            continue
        }
        let r = &rest[1..];
        let e = r.find(|c: char| c.is_whitespace() || c == '>' || c == '/').unwrap_or(r.len());
        let mut t = Tag { name: r[..e].to_lowercase(), ..Tag::default() };
        let mut r = &r[e..];
        let mut done = false;
        loop {
            r = r.trim_start();
            if r.is_empty() { done = true; break }
            if let Some(x) = r.strip_prefix('>') { r = x; break }
            if let Some(x) = r.strip_prefix("/>") { r = x; done = true; break }
            if r.starts_with('<') { done = true; break } // the > was forgotten
            if let Some(x) = r.strip_prefix(['/', '"', '\'', '=']) { r = x; continue }
            let e = r.find(|c: char| c.is_whitespace() || matches!(c, '=' | '>' | '/' | '<' | '"')).unwrap_or(r.len());
            let key = r[..e].to_lowercase();
            r = r[e..].trim_start();
            let Some(x) = r.strip_prefix('=') else { t.attrs.push((key, String::new())); continue };
            r = x.trim_start();
            let (v, x) = match r.chars().next() {
                Some(q @ ('"' | '\'')) => { let b = &r[1..]; let e = b.find(q).unwrap_or(b.len()); (&b[..e], b.get(e + 1..).unwrap_or("")) }
                _ => { let e = r.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(r.len()); (&r[..e], &r[e..]) }
            };
            t.attrs.push((key, plain(v)));
            r = x;
        }
        rest = r;
        if done || open.len() >= DEEPEST { open.last_mut().unwrap().kids.push(t) } else { open.push(t) }
    }
    while open.len() > 1 { close(&mut open) }
    open.pop().unwrap().kids
}
