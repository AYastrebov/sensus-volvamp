// SPDX-License-Identifier: MIT
//! What a skin declares: pictures, fonts, colours, colour themes, group definitions and windows. Pictures are read when they are first drawn.
use alloc::{collections::BTreeMap, rc::Rc, string::{String, ToString}, vec::Vec};
use ab_glyph::{Font as _, FontArc, FontVec, ScaleFont as _};
use crate::{png::{self, Image}, wal::{tidy, Wal}, xml::{self, Tag}};

#[derive(Clone, Default)] pub struct Gamma { add: [i32; 3], boost: i32, gray: i32 }
/// VolvAmp's own colour, in the parts that other skins borrow
static BLUE: Gamma = Gamma { add: [-2249, -1542, -1028], boost: 0, gray: 0 };
impl Gamma {
    fn of(t: &Tag) -> Gamma {
        let mut add = [0; 3];
        for (a, v) in add.iter_mut().zip(t.get("value").unwrap_or("").split(',')) { *a = number(v).clamp(-4096, 4096) }
        Gamma { add, boost: number(t.get("boost").unwrap_or("0")), gray: number(t.get("gray").unwrap_or("0")) }
    }
    pub fn turn(&self, c: u32) -> u32 {
        let mut p = [c & 255, c >> 8 & 255, c >> 16 & 255].map(|v| v as i32);
        if self.gray == 1 { p = [p[0].max(p[1]).max(p[2]); 3] }
        if self.gray == 2 { p = [(p[0] + p[1] + p[2]) / 3; 3] }
        let (plus, times) = match self.boost { 1 => (128, 1), 2 => (32, 4), _ => (0, 1) };
        let q = |i: usize| ((p[i] + plus) * times * (4096 + self.add[i]) / 4096).clamp(0, 255) as u32;
        q(0) | q(1) << 8 | q(2) << 16 | c & 0xFF00_0000
    }
}

struct Picture { file: String, x: i32, y: i32, w: i32, h: i32, k: i32, gamma: String }
pub enum Letters { Bitmap { picture: String, w: i32, h: i32, gap: i32 }, Outline(FontArc) }
/// The font of VolvAmp's own skin: the unit's, if it is there
pub const OWN: &str = "va.sans";
pub struct Glyph { pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub next: f32, pub dots: Vec<u8> }

/// The last definition of an id counts, but one of the skin always before one of the base
#[derive(Default)] pub struct Skin {
    pub name: String,
    pictures: BTreeMap<String, Picture>,
    colors: BTreeMap<String, (u32, String)>,
    pub fonts: BTreeMap<String, Letters>,
    pub themes: Vec<(String, BTreeMap<String, Gamma>)>,
    pub theme: usize,
    pub groups: BTreeMap<String, Rc<Tag>>,
    /// tags of the skin's own, and the group each stands for
    pub own_tags: BTreeMap<String, String>,
    pub windows: Vec<Rc<Tag>>,
    pub loose: Vec<Rc<Tag>>,
    archives: Vec<Wal>,
    sheets: BTreeMap<String, Option<Rc<Image>>>,
    cut: BTreeMap<String, Option<Rc<Image>>>,
    glyphs: BTreeMap<(String, i32, char), Rc<Glyph>>,
    tags_left: usize,
}

pub fn number(s: &str) -> i32 {
    let s = s.trim();
    let end = s.char_indices().find(|(i, c)| !(c.is_ascii_digit() || (*i == 0 && (*c == '-' || *c == '+')))).map_or(s.len(), |c| c.0);
    s[..end].parse::<i32>().unwrap_or(0).clamp(-100_000, 100_000)
}
pub fn yes(s: &str) -> bool { number(s) != 0 || s.eq_ignore_ascii_case("true") }

impl Skin {
    /// The archives in the order in which they are asked: the skin, then the base
    pub fn load(archives: Vec<Wal>) -> Skin {
        let mut s = Skin { tags_left: 60_000, ..Skin::default() };
        for i in (0..archives.len()).rev() {
            let base = core::mem::take(&mut s.windows);
            s.themes.clear();
            s.loose.clear();
            let mut deep = 0;
            let tags = s.include(&archives[i], "skin.xml", "", &mut deep);
            s.take(&archives[i], &tags);
            // a window that the skin does not have is the base's
            for w in base { let id = |t: &Tag| t.get("id").unwrap_or("").to_lowercase(); if !s.windows.iter().any(|h| id(h) == id(&w)) { s.windows.push(w) } }
        }
        s.archives = archives;
        s
    }

    fn include(&mut self, w: &Wal, name: &str, folder: &str, deep: &mut u32) -> Vec<Tag> {
        let near = tidy(&(folder.to_string() + "/" + name));
        let path = if w.has(&near) { near } else { tidy(name) };
        if *deep > 12 { return Vec::new() }
        let Some(b) = w.read(&path) else { return Vec::new() };
        *deep += 1;
        let folder = path.rfind('/').map_or("", |i| &path[..i]).to_string();
        let tags = self.included(w, xml::parse(&xml::text_of(&b)), &folder, deep);
        *deep -= 1;
        tags
    }
    fn included(&mut self, w: &Wal, tags: Vec<Tag>, folder: &str, deep: &mut u32) -> Vec<Tag> {
        let mut out = Vec::new();
        for mut t in tags {
            if self.tags_left == 0 { break }
            self.tags_left -= 1;
            if t.name == "include" { let f = t.get("file").unwrap_or("").to_string(); out.extend(self.include(w, &f, folder, deep)); continue }
            t.kids = self.included(w, core::mem::take(&mut t.kids), folder, deep);
            out.push(t);
        }
        out
    }

    fn take(&mut self, w: &Wal, tags: &[Tag]) {
        for t in tags {
            let id = t.get("id").unwrap_or("").to_lowercase();
            let n = |k: &str| number(t.get(k).unwrap_or("0"));
            match &t.name[..] {
                "winampabstractionlayer" | "wasabixml" | "elements" | "snappoints" | "skin" => self.take(w, &t.kids),
                "skininfo" => if let Some(k) = t.kids.iter().find(|k| k.name == "name") { self.name = k.text.clone() },
                "bitmap" => { self.pictures.insert(id, Picture { file: tidy(t.get("file").unwrap_or("")), x: n("x"), y: n("y"), w: n("w"), h: n("h"), k: n("density").clamp(1, 4), gamma: t.get("gammagroup").unwrap_or("").to_lowercase() }); }
                "color" => { self.colors.insert(id, (color(t.get("value").unwrap_or("")).unwrap_or(0xFF00_0000), t.get("gammagroup").unwrap_or("").to_lowercase())); }
                "bitmapfont" => {
                    // the file may also be the name of a picture
                    let file = t.get("file").unwrap_or("").to_string();
                    let picture = if self.pictures.contains_key(&file.to_lowercase()) { file.to_lowercase() } else {
                        let p = "font:".to_string() + &id;
                        self.pictures.insert(p.clone(), Picture { file: tidy(&file), x: 0, y: 0, w: 0, h: 0, k: 1, gamma: t.get("gammagroup").unwrap_or("").to_lowercase() });
                        p
                    };
                    self.fonts.insert(id, Letters::Bitmap { picture, w: n("charwidth").clamp(1, 200), h: n("charheight").clamp(1, 200), gap: n("hspacing").clamp(-50, 50) });
                }
                "truetypefont" => if let Some(f) = w.read(t.get("file").unwrap_or("")).and_then(|b| FontVec::try_from_vec(b).ok()) { self.fonts.insert(id, Letters::Outline(f.into())); },
                "gammaset" => { let g = t.kids.iter().map(|g| (g.get("id").unwrap_or("").to_lowercase(), Gamma::of(g))).collect(); self.themes.push((t.get("id").unwrap_or("").to_string(), g)) }
                "groupdef" => { if let Some(x) = t.get("xuitag") { self.own_tags.insert(x.to_lowercase(), id.clone()); } self.groups.insert(id, Rc::new(t.clone())); self.take_inner(w, &t.kids) }
                "container" => { self.windows.push(Rc::new(t.clone())); self.take_inner(w, &t.kids) }
                "script" | "scripts" => self.loose.push(Rc::new(t.clone())),
                _ => {}
            }
        }
    }
    /// Definitions may also stand inside of windows
    fn take_inner(&mut self, w: &Wal, tags: &[Tag]) {
        for t in tags { match &t.name[..] { "groupdef" | "elements" | "gammaset" => self.take(w, core::slice::from_ref(t)), "layout" => self.take_inner(w, &t.kids), _ => {} } }
    }

    pub fn read(&self, name: &str) -> Option<Vec<u8>> { self.archives.iter().find_map(|a| a.read(name)) }
    fn gamma(&self, group: &str) -> Option<&Gamma> { if group.is_empty() { return None } self.themes.get(self.theme).and_then(|t| t.1.get(group)).or(if group == "accent" { Some(&BLUE) } else { None }) }
    pub fn set_theme(&mut self, n: usize) { if n < self.themes.len() { self.theme = n; self.cut.clear() } }

    /// Multiplied by alpha, in the colours of the theme
    pub fn picture(&mut self, id: &str) -> Option<Rc<Image>> {
        if id.is_empty() { return None }
        let id = id.to_lowercase();
        if let Some(p) = self.cut.get(&id) { return p.clone() }
        let made = self.make(&id).map(Rc::new);
        self.cut.insert(id, made.clone());
        made
    }
    fn make(&mut self, id: &str) -> Option<Image> {
        let file = self.pictures.get(id).map_or_else(|| tidy(id), |p| p.file.clone());
        if !self.sheets.contains_key(&file) {
            // whole files are big and are needed again only when the theme changes
            if self.sheets.values().flatten().map(|s| s.px.len()).sum::<usize>() > 1 << 20 { self.sheets.clear() }
            let s = self.read(&file).and_then(|b| png::decode(&b)).map(Rc::new);
            self.sheets.insert(file.clone(), s);
        }
        let s = self.sheets.get(&file)?.clone()?;
        let (x, y, w, h, k, gamma) = self.pictures.get(id).map_or((0, 0, 0, 0, 1, None), |p| (p.x.max(0), p.y.max(0), p.w, p.h, p.k, self.gamma(&p.gamma)));
        let (sw, sh) = (s.w / k, s.h / k);
        let (w, h) = (if w > 0 { w } else { sw - x }.min(sw - x), if h > 0 { h } else { sh - y }.min(sh - y));
        if w <= 0 || h <= 0 { return None }
        let mut out = Image::dense(w, h, k);
        let (w, h) = (out.w * k, out.h * k); // it has a limit
        for r in 0..h { for c in 0..w {
            let p = s.px[((y * k + r) * s.w + x * k + c) as usize];
            out.px[(r * w + c) as usize] = faded(gamma.map_or(p, |g| g.turn(p)), p >> 24);
        } }
        Some(out)
    }

    /// "r,g,b", or the id of a colour
    pub fn color(&self, s: &str) -> Option<u32> {
        if let Some((c, g)) = self.colors.get(&s.to_lowercase()) { return Some(self.gamma(g).map_or(*c, |g| g.turn(*c))) }
        color(s)
    }

    /// VolvAmp's own look, not somebody's skin
    pub fn own(&self) -> bool { self.archives.len() == 1 }
    pub fn font_named(&self, id: &str) -> String {
        let id = id.to_lowercase();
        if self.fonts.contains_key(&id) { id } else { "default".into() }
    }
    /// size: height of a line, as Windows counts it
    pub fn glyph(&mut self, font: &str, size: i32, c: char) -> Option<Rc<Glyph>> {
        let key = (font.to_string(), size, c);
        if let Some(g) = self.glyphs.get(&key) { return Some(g.clone()) }
        let Letters::Outline(f) = self.fonts.get(font).or_else(|| if font == OWN { self.fonts.get("default") } else { None })? else { return None };
        let mut f = f;
        let mut id = f.glyph_id(c);
        // the unit's font counts its height in another way: its letters shall be as large as those of the program's own
        let mut high = size.clamp(4, 800) as f32;
        let mut base = None;
        if font == OWN {
            if id.0 == 0 { if let Some(Letters::Outline(d)) = self.fonts.get("default") { (f, id) = (d, d.glyph_id(c)) } }
            let em = f.units_per_em().unwrap_or(1000.0);
            base = Some(high * 0.81);
            high *= f.height_unscaled() / em / 1.117;
        }
        let s = f.as_scaled(high);
        let mut g = Glyph { x: 0, y: 0, w: 0, h: 0, next: s.h_advance(id), dots: Vec::new() };
        if let Some(o) = f.outline_glyph(id.with_scale_and_position(high, ab_glyph::point(0.0, base.unwrap_or(s.ascent())))) {
            let b = o.px_bounds();
            (g.x, g.y, g.w, g.h) = (b.min.x as i32, b.min.y as i32, (b.width() as i32).min(1000), (b.height() as i32).min(1000));
            g.dots = alloc::vec![0; (g.w * g.h) as usize];
            o.draw(|x, y, v| if (x as i32) < g.w && (y as i32) < g.h { g.dots[(y as i32 * g.w + x as i32) as usize] = (v * 255.0) as u8 });
        }
        if self.glyphs.len() > 3000 { self.glyphs.clear() }
        let g = Rc::new(g);
        self.glyphs.insert(key, g.clone());
        Some(g)
    }
}

pub fn color(s: &str) -> Option<u32> {
    if let Some(h) = s.trim().strip_prefix('#') { let v = u32::from_str_radix(h, 16).ok()?; return Some(0xFF00_0000 | v >> 16 & 255 | v & 0xFF00 | (v & 255) << 16) }
    let mut p = s.split(',').map(|v| v.trim().parse::<i32>().ok().map(|v| v.clamp(0, 255) as u32));
    Some(0xFF00_0000 | p.next()?? | p.next()?? << 8 | p.next()?? << 16)
}

/// All four parts times a / 255; the alpha of the colour itself is replaced
pub fn faded(c: u32, a: u32) -> u32 {
    if a >= 255 { return c | 0xFF00_0000 }
    let m = |v: u32| (v * a + 127) / 255;
    m(c & 255) | m(c >> 8 & 255) << 8 | m(c >> 16 & 255) << 16 | a << 24
}
