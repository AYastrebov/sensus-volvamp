// SPDX-License-Identifier: MIT
//! The objects of a skin on the screen: made from its tags, placed, drawn, touched. What the player does comes in through `State` and goes out as `Wish`es.
use alloc::{collections::{BTreeMap, VecDeque}, format, rc::Rc, string::{String, ToString}, vec, vec::Vec};
use crate::{maki::{Code, Obj, Val}, paint::{self, Rect}, png::Image, script::{Program, Things}, skin::{self, number, yes, Letters, Skin}, xml::Tag};

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Kind { Layout, Group, Layer, Anim, Button, Toggle, Slider, Text, Vis, Status, Songs, Themes, Curve, Grid, Rect, Other }
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Wish { Previous, Play, Pause, Stop, Next, Eject, Seek(u32), Volume(i32), Balance(i32), Song(usize), Open(usize), Up, Full, Equaliser, Shuffle(bool), Repeat(i32), Crossfade(bool), Theme(usize), Remove(usize), Clear, AddAll, /** copy or delete what is in that row */ Act(usize), CopyAll, StopCopy }
#[derive(Clone, Copy, PartialEq, Debug, Default)] pub enum Playing { #[default] Stopped, Paused, Playing }
#[derive(Clone, Default)] pub struct Song { pub title: String, pub ms: u32 }
#[derive(Clone, Default)] pub struct Entry { pub name: String, pub folder: bool, pub act: Act }
/// What a row of the files offers at its right; Here only says that the song is on the unit
#[derive(Clone, Copy, PartialEq, Debug, Default)] pub enum Act { #[default] None, Copy, Here, Delete, Sure }
impl Act { fn text(self) -> &'static str { match self { Act::None => "", Act::Copy => "Copy", Act::Here => "On unit", Act::Delete => "Delete", Act::Sure => "Sure?" } } fn plate(self) -> bool { !matches!(self, Act::None | Act::Here) } }
#[derive(Clone, Copy, PartialEq, Debug, Default)] pub enum Where { #[default] Top, Stick, Unit }

/// What the player tells the skin
#[derive(Default)] pub struct State {
    pub playing: Playing, pub at: u32, pub length: u32, pub title: String, pub info: String, pub kbps: u32, pub khz: u32, pub channels: u32,
    /// 0 to 255; bands and preamp -127 to 127, balance too
    pub volume: i32, pub balance: i32, pub bands: [i32; 10], pub preamp: i32, pub eq_on: bool,
    pub songs: Vec<Song>, pub current: usize,
    /// the folder that is open to choose files from
    pub folder: String, pub place: Where, pub entries: Vec<Entry>, pub note: String,
    /// songs that are copied now: done, all. And how it ended, for the heading
    pub copying: Option<(u32, u32)>, pub ended: String,
    /// 0 to 255, 20 columns; loudness left and right
    pub bars: [u8; 20], pub loud: [u8; 2],
}

pub fn far(v: i64) -> i32 { v.clamp(-100_000, 100_000) as i32 }
#[derive(Clone, Copy, PartialEq, Debug, Default)] pub enum Rel { #[default] Fixed, Added, Percent }
impl Rel { fn of(s: &str) -> Rel { if s == "%" { Rel::Percent } else if yes(s) { Rel::Added } else { Rel::Fixed } } /// What a skin or its script asks for has no limit: the result does
    fn on(self, v: i32, all: i32) -> i32 { let (v, all) = (v as i64, all as i64); far(match self { Rel::Fixed => v, Rel::Added => all + v, Rel::Percent => all * v / 100 }) }  }
#[derive(Clone, Copy, Default)] pub struct Goal { pub x: Option<i32>, pub y: Option<i32>, pub w: Option<i32>, pub h: Option<i32>, pub a: Option<i32>, pub speed: f64, pub from: [i32; 5], pub since: u32, pub going: bool }

pub struct Node {
    pub kind: Kind, pub tag: Rc<str>, pub id: String, pub attrs: Vec<(String, String)>, pub parent: Option<u32>, pub kids: Vec<u32>,
    pub at: Rect, pub rel: [Rel; 4], pub visible: bool, pub ghost: bool, pub enabled: bool, pub alpha: i32,
    /// a slider's place, 0 to 1; a button that is on; one that is held
    pub pos: f64, pub on: bool, pub down: bool,
    pub text: String, pub other_text: String, pub scroll: i32,
    pub frame: i32, pub first: i32, pub last: i32, pub delay: u32, pub runs: bool, pub next: u32,
    pub goal: Goal, pub font: String, pub attr: Option<u32>, pub gone: bool,
    /// a tag of the skin's own: its script is told of each attribute
    pub own: bool,
    /// a text as it was drawn last, and whether it is wider than its place
    pub seen: String, pub wide: bool,
}
impl Node { pub fn get(&self, k: &str) -> Option<&str> { self.attrs.iter().rev().find(|a| a.0 == k).map(|a| &a.1[..]) } fn or(&self, k: &str) -> &str { self.get(k).unwrap_or("") } }

pub struct Window { pub node: u32, pub id: String, pub layouts: Vec<u32>, pub shown: usize, pub open: bool }
/// Where a window is on the screen, and how much larger
#[derive(Clone)] pub struct View { pub window: usize, pub place: Rect, /** what of its picture is shown there */ pub part: Rect, pub w: i32, pub h: i32, pub picture: Image, pub fresh: bool, /** the screen has it, perhaps an older one */ pub given: bool }

const LIST_ROW: i32 = 24;
const NODES: usize = 20_000;

#[derive(Default)] struct Touch { node: Option<u32>, view: usize, x: i32, y: i32, start: (i32, i32), grip: i32, moved: bool, top: i32 }

pub struct Gui {
    pub skin: Skin, pub nodes: Vec<Node>, pub windows: Vec<Window>, pub views: Vec<View>, pub state: State, pub wishes: VecDeque<Wish>, pub now: u32,
    pub programs: Vec<Program>, pub things: Things, pub(crate) waiting: Vec<(Rc<Code>, u32, String)>, pub(crate) codes: BTreeMap<String, Option<Rc<Code>>>, metas: Vec<(u32, Tag)>,
    pub(crate) deep: u32, pub complaints: BTreeMap<String, u32>, touch: Touch, screen: (i32, i32), pub below: String, pub browsing: bool, making: u32, pub changed: bool, tick: u32, crop: (u32, Rect), measured: u32, soiled: Vec<(usize, Rect)>, small: bool, bars: [u8; 20],
    /// how often all was drawn, and how often a part
    pub drawn: [u32; 2],
}

fn kind_of(tag: &str) -> Kind { match tag {
    "layout" => Kind::Layout, "group" | "cfggroup" | "wasabi:titlebar" => Kind::Group, "layer" | "albumart" => Kind::Layer, "animatedlayer" => Kind::Anim,
    "button" | "wasabi:button" => Kind::Button, "togglebutton" | "nstatesbutton" => Kind::Toggle, "slider" | "wasabi:hslider" | "wasabi:vslider" => Kind::Slider,
    "text" | "songticker" | "wasabi:text" => Kind::Text, "vis" => Kind::Vis, "status" => Kind::Status, "colorthemes:list" => Kind::Themes, "eqvis" => Kind::Curve, "grid" => Kind::Grid, "rect" => Kind::Rect, _ => Kind::Other,
} }
pub fn is_songs(s: &str) -> bool { let s = s.to_lowercase(); s.contains("45f3f7c1") || s == "guid:pl" || s == "pledit" || s == "playlist" }
pub fn clock(ms: u32) -> String { let s = ms / 1000; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }

impl Gui {
    pub fn new(skin: Skin, w: i32, h: i32) -> Gui {
        let mut g = Gui { skin, nodes: Vec::new(), windows: Vec::new(), views: Vec::new(), state: State { volume: 200, ..State::default() }, wishes: VecDeque::new(), now: 1, programs: Vec::new(), things: Things::default(), waiting: Vec::new(),
            codes: BTreeMap::new(), metas: Vec::new(), deep: 0, complaints: BTreeMap::new(), touch: Touch::default(), screen: (w, h), below: "pledit".into(), browsing: false, making: 0, changed: true, tick: 0, crop: (u32::MAX, Rect::default()), measured: 0, soiled: Vec::new(), small: false, bars: [0; 20], drawn: [0; 2] };
        for t in core::mem::take(&mut g.skin.windows) { g.window(&t) }
        for t in core::mem::take(&mut g.skin.loose) { if t.name == "script" { g.script(&t, None) } else { for k in &t.kids { if k.name == "script" { g.script(k, None) } } } }
        g.arrange();
        g.settle();
        // only now is everything in the windows
        g.arrange();
        g.draw();
        g.measure();
        g
    }
    pub fn complain(&mut self, s: String) { if self.complaints.len() < 200 { *self.complaints.entry(s).or_insert(0) += 1 } }

    /* ---- making ---- */

    fn window(&mut self, t: &Tag) {
        let id = t.get("id").unwrap_or("").to_lowercase();
        let Some(node) = self.node("container", t, None) else { return };
        let mut layouts = Vec::new();
        for k in t.kids.iter().filter(|k| k.name == "layout") { if let Some(n) = self.build(k, Some(node), 0) { layouts.push(n) } }
        for k in t.kids.iter().filter(|k| k.name == "script") { self.script(k, Some(node)) }
        if layouts.is_empty() { return }
        let shown = layouts.iter().position(|l| self.nodes[*l as usize].id == "normal").unwrap_or(0);
        self.windows.push(Window { node, id, layouts, shown, open: false });
    }

    fn node(&mut self, tag: &str, t: &Tag, parent: Option<u32>) -> Option<u32> {
        if self.nodes.len() >= NODES { self.complain("too many objects".into()); return None }
        let n = self.nodes.len() as u32;
        self.nodes.push(Node { kind: kind_of(tag), tag: tag.into(), id: String::new(), attrs: Vec::new(), parent, kids: Vec::new(), seen: String::new(), wide: false, at: Rect::default(), rel: [Rel::Fixed; 4], visible: true, ghost: false, enabled: true, alpha: 255,
            pos: 0.0, on: false, down: false, text: String::new(), other_text: String::new(), scroll: 0, frame: 0, first: 0, last: -1, delay: 100, runs: false, next: 0, goal: Goal { speed: 1.0, ..Goal::default() }, font: "default".into(), attr: None, gone: false, own: false });
        for (k, v) in &t.attrs { self.set(n, k, v) }
        if let Some(p) = parent { self.nodes[p as usize].kids.push(n) }
        Some(n)
    }

    /// One tag and all below it. Scripts wait until everything is there.
    pub fn build(&mut self, t: &Tag, parent: Option<u32>, deep: u32) -> Option<u32> {
        if deep > 24 { return None }
        match &t.name[..] {
            "script" => { self.script(t, parent); return None }
            "sendparams" | "hideobject" => { if let Some(p) = parent { self.metas.push((p, t.clone())) } return None }
            "groupdef" | "elements" | "gammaset" | "skininfo" | "accelerators" | "snappoint" => return None,
            _ => {}
        }
        let own = self.skin.own_tags.get(&t.name).cloned();
        let n = self.node(if own.is_some() { "group" } else { &t.name }, t, parent)?;
        self.nodes[n as usize].own = own.is_some();
        let def = own.or_else(|| match &t.name[..] { "group" | "cfggroup" => t.get("id").map(|i| i.to_lowercase()), _ => None });
        if let Some(d) = def { self.fill(n, &d, deep) }
        if matches!(self.nodes[n as usize].kind, Kind::Other) {
            let what = ["param", "hold", "component"].iter().find_map(|k| t.get(k)).unwrap_or("");
            if is_songs(what) || t.name == "playlisteditor" || t.name == "wasabi:playlist" { self.nodes[n as usize].kind = Kind::Songs }
        }
        for k in &t.kids { self.build(k, Some(n), deep + 1); }
        Some(n)
    }
    fn fill(&mut self, n: u32, def: &str, deep: u32) {
        let Some(d) = self.skin.groups.get(def).cloned() else { return self.complain(format!("no group {def}")) };
        // what the use of a group says counts more than its definition
        for (k, v) in &d.attrs { if !matches!(&k[..], "id" | "xuitag" | "name") && self.nodes[n as usize].get(k).is_none() { self.set(n, k, v) } }
        if self.nodes[n as usize].get("instance_id").is_some() { let i = self.nodes[n as usize].or("instance_id").to_lowercase(); self.nodes[n as usize].id = i }
        if let Some(b) = d.get("inherit_group") { let b = b.to_lowercase(); if b != def && deep < 20 && self.skin.groups.contains_key(&b) { self.fill(n, &b, deep + 1) } }
        for k in &d.kids { self.build(k, Some(n), deep + 1); }
        // our own frames have no script to put the content in
        if self.nodes[n as usize].own && !d.kids.iter().any(|k| k.name == "script") {
            if let (Some(c), Some(i)) = (self.nodes[n as usize].get("content").map(|c| c.to_lowercase()), self.find(n, "volvamp.content")) { self.fill(i, &c, deep + 1) }
        }
    }
    /// For scripts: a group that is not yet anywhere
    pub fn loose_group(&mut self, name: &str) -> Option<u32> {
        self.making += 1;
        if self.making > 500 { return None }
        let t = Tag { name: "group".into(), attrs: vec![("id".into(), name.into())], ..Tag::default() };
        self.build(&t, None, 0)
    }
    fn script(&mut self, t: &Tag, parent: Option<u32>) {
        let file = crate::wal::tidy(t.get("file").unwrap_or(""));
        if !self.codes.contains_key(&file) { let c = self.skin.read(&file).and_then(|b| crate::maki::parse(&b)).map(Rc::new); if c.is_none() { self.complain(format!("script {file} cannot be read")) } self.codes.insert(file.clone(), c); }
        if let Some(Some(c)) = self.codes.get(&file) { self.waiting.push((c.clone(), parent.unwrap_or(u32::MAX), t.get("param").unwrap_or("").into())) }
    }
    /// Starts the scripts of what was just made; they may make more
    pub fn settle(&mut self) {
        self.apply_metas();
        for _ in 0..200 {
            if self.waiting.is_empty() { break }
            let (code, group, param) = self.waiting.remove(0);
            self.start(code, group, param);
        }
        self.apply_metas();
        self.metas.clear();
        self.changed = true;
    }
    fn apply_metas(&mut self) {
        for i in 0..self.metas.len() {
            let (p, t) = self.metas[i].clone();
            let base = t.get("group").and_then(|g| self.find(p, &g.to_lowercase())).unwrap_or(p);
            for id in t.get("target").unwrap_or("").to_lowercase().split(';').filter(|i| !i.is_empty()) {
                let Some(n) = self.find(base, id) else { continue };
                if t.name == "hideobject" { self.nodes[n as usize].visible = false; continue }
                for (k, v) in &t.attrs { if k != "target" && k != "group" { self.set(n, k, v) } }
            }
        }
    }

    pub fn find(&self, from: u32, id: &str) -> Option<u32> {
        let mut queue = VecDeque::from([from]);
        while let Some(n) = queue.pop_front() { for k in &self.nodes[n as usize].kids { if self.nodes[*k as usize].id == id { return Some(*k) } queue.push_back(*k) } }
        None
    }
    pub fn window_of(&self, id: &str) -> Option<usize> {
        let id = id.to_lowercase();
        let id = if is_songs(&id) { "pledit" } else { &id[..] };
        self.windows.iter().position(|w| w.id == id).or_else(|| (id == "pledit").then(|| self.windows.iter().position(|w| is_songs(self.nodes[w.node as usize].or("component")))).flatten())
    }
    pub fn window_with(&self, n: u32) -> Option<(usize, u32)> {
        let mut n = n;
        for _ in 0..64 { if let Some(i) = self.windows.iter().position(|w| w.layouts.contains(&n)) { return Some((i, n)) } n = self.nodes[n as usize].parent? }
        None
    }

    pub fn set(&mut self, n: u32, key: &str, value: &str) {
        let key = key.to_lowercase();
        let is_text = key == "text";
        let v = number(value);
        let font = (key == "font").then(|| self.skin.font_named(value));
        let attr = (key == "cfgattrib").then(|| { let mut p = value.splitn(2, ';'); let (a, b) = (p.next().unwrap_or(""), p.next().unwrap_or("")); self.things.attr(a, b) });
        let o = &mut self.nodes[n as usize];
        match &key[..] {
            "id" => o.id = value.to_lowercase(),
            "x" | "default_x" => o.at.x = v, "y" | "default_y" => o.at.y = v,
            "w" | "default_w" => o.at.w = v, "h" | "default_h" => o.at.h = v,
            "relatx" => o.rel[0] = Rel::of(value), "relaty" => o.rel[1] = Rel::of(value), "relatw" => o.rel[2] = Rel::of(value), "relath" => o.rel[3] = Rel::of(value),
            "fitparent" => if yes(value) { o.rel = [Rel::Fixed, Rel::Fixed, Rel::Added, Rel::Added]; o.at = Rect::default() },
            "visible" => o.visible = yes(value), "ghost" => o.ghost = yes(value), "enabled" => o.enabled = yes(value), "alpha" => o.alpha = v.clamp(0, 255),
            "text" | "default" => o.text = value.into(), "activated" => o.on = yes(value),
            "font" => o.font = font.unwrap_or_default(), "cfgattrib" => o.attr = attr,
            "speed" => o.delay = v.max(10) as u32, "start" => { o.first = v; o.frame = v } "end" => o.last = v, "autoplay" => o.runs = yes(value),
            _ => {}
        }
        if let Some(a) = o.attrs.iter_mut().find(|a| a.0 == key) { a.1 = value.into() } else if o.attrs.len() < 100 { o.attrs.push((key, value.into())) }
        if !(is_text && self.nodes[n as usize].kind == Kind::Text) { self.changed = true }
    }

    /* ---- placing ---- */

    fn natural(&mut self, n: u32) -> (i32, i32) {
        let o = &self.nodes[n as usize];
        let id = match o.kind { Kind::Layer | Kind::Button | Kind::Toggle | Kind::Anim => o.or("image"), Kind::Group | Kind::Layout => o.or("background"), Kind::Status => o.or("stopbitmap"), Kind::Slider => o.or("thumb"), _ => "" }.to_string();
        if let Some(p) = self.skin.picture(&id) {
            let o = &self.nodes[n as usize];
            return if o.kind == Kind::Anim { let f = |k| o.get(k).map(number).filter(|v| *v > 0); (f("framewidth").unwrap_or(p.w), f("frameheight").unwrap_or(p.h)) } else { (p.w, p.h) }
        }
        let min = |k| o.get(k).map_or(0, number);
        if matches!(o.kind, Kind::Group | Kind::Layout) { (min("minimum_w"), min("minimum_h")) } else { (0, 0) }
    }
    /// In its parent, whose size is given
    fn placed(&mut self, n: u32, pw: i32, ph: i32) -> Rect {
        let o = &self.nodes[n as usize];
        let (at, rel, group) = (o.at, o.rel, o.kind == Kind::Group);
        let (mut w, mut h) = (rel[2].on(at.w, pw), rel[3].on(at.h, ph));
        if (at.w == 0 && rel[2] == Rel::Fixed) || (at.h == 0 && rel[3] == Rel::Fixed) {
            let (nw, nh) = self.natural(n);
            if at.w == 0 && rel[2] == Rel::Fixed { w = if nw == 0 && group { pw } else { nw } }
            if at.h == 0 && rel[3] == Rel::Fixed { h = if nh == 0 && group { ph } else { nh } }
        }
        Rect::new(rel[0].on(at.x, pw), rel[1].on(at.y, ph), w.max(0), h.max(0))
    }
    pub fn layout_size(&mut self, l: u32) -> (i32, i32) {
        if let Some(v) = self.views.iter().find(|v| self.windows[v.window].layouts[self.windows[v.window].shown] == l) { return (v.w, v.h) }
        let (nw, nh) = self.natural(l);
        let o = &self.nodes[l as usize];
        let f = |v: i32, natural: i32, low: &str, high: &str| { let v = if v > 0 { v } else { natural }; let v = v.max(o.get(low).map_or(0, number)); let m = o.get(high).map_or(0, number); if m > 0 { v.min(m) } else { v }.clamp(1, 2000) };
        (f(o.at.w, nw, "minimum_w", "maximum_w"), f(o.at.h, nh, "minimum_h", "maximum_h"))
    }
    /// In its layout
    pub fn rect(&mut self, n: u32) -> Rect {
        let mut chain = Vec::new();
        let mut at = n;
        while self.nodes[at as usize].kind != Kind::Layout { chain.push(at); match self.nodes[at as usize].parent { Some(p) if chain.len() < 64 => at = p, _ => return Rect::new(0, 0, 0, 0) } }
        let (w, h) = self.layout_size(at);
        let mut r = Rect::new(0, 0, w, h);
        for k in chain.into_iter().rev() { let p = self.placed(k, r.w, r.h); r = Rect::new(r.x + p.x, r.y + p.y, p.w, p.h) }
        r
    }
    /// In its parent
    pub fn own_rect(&mut self, n: u32) -> Rect {
        let Some(p) = self.nodes[n as usize].parent else { let a = self.nodes[n as usize].at; return a };
        if self.nodes[n as usize].kind == Kind::Layout { let (w, h) = self.layout_size(n); return Rect::new(0, 0, w, h) }
        let r = self.rect(p);
        self.placed(n, r.w, r.h)
    }

    /// small: the open tile of the home screen, which has a window of its own with large buttons
    pub fn resize(&mut self, w: i32, h: i32, small: bool) { if (self.screen, self.small) != ((w, h), small) { (self.screen, self.small) = ((w, h), small); self.cancel(); self.arrange() } }
    /// Dots for each of the skin's: enough for the screen, so that nothing has to be made larger than it was drawn
    fn dense(w: i32, h: i32, shown: i32, of: i32) -> i32 { let k = (shown + of.max(1) - 1) / of.max(1); k.clamp(1, 4).min(2048 / w.max(h).max(1)).max(1) }
    /// The player above as wide as the screen, one other window below it
    pub fn arrange(&mut self) {
        let (sw, sh) = self.screen;
        self.views.clear();
        if sw <= 0 || sh <= 0 { return }
        if let Some(t) = self.window_of("va.tile").filter(|_| self.small) {
            // of its layouts the highest that fits as wide as the place is; by what they say, for measuring one unpacks its pictures
            let all = self.windows[t].layouts.clone();
            let mut best = (0, 0);
            for (i, l) in all.iter().enumerate() { let o = &self.nodes[*l as usize]; let (w, h) = (o.get("maximum_w").map_or(0, number).max(1), o.get("maximum_h").map_or(0, number)); if h > best.1 && (best.1 == 0 || sw * h / w <= sh + 1) { best = (i, h) } }
            self.windows[t].shown = best.0;
            let l = all[best.0];
            let (w, h) = self.layout_size(l);
            let (pw, ph) = if sw * h / w > sh { (sh * w / h, sh) } else { (sw, sw * h / w) };
            self.views.push(View { window: t, place: Rect::new((sw - pw) / 2, 0, pw, ph), part: Rect::new(0, 0, w, h), w, h, picture: Image::dense(w, h, Self::dense(w, h, pw, w)), fresh: false, given: false });
            self.changed = true;
            return
        }
        let Some(main) = self.window_of("main").or(if self.windows.is_empty() { None } else { Some(0) }) else { return };
        let below = self.window_of(&self.below.clone()).filter(|b| *b != main);
        for i in 0..self.windows.len() { self.windows[i].open = i == main || Some(i) == below }
        let l = self.windows[main].layouts[self.windows[main].shown];
        let (w, h) = self.layout_size(l);
        // most of the height for the player, never all of it if something is to be below
        let room = if below.is_some() && sh > 500 { sh * 62 / 100 } else { sh };
        let part = if self.crop.0 == l { self.crop.1.cut(&Rect::new(0, 0, w, h)) } else { Rect::new(0, 0, w, h) };
        let part = if part.empty() { Rect::new(0, 0, w, h) } else { part };
        let (mut pw, mut ph) = (sw, sw * part.h / part.w);
        if ph > room { (pw, ph) = ((room * part.w / part.h).max(1), room) }
        self.views.push(View { window: main, place: Rect::new((sw - pw) / 2, 0, pw, ph), part, w, h, picture: Image::dense(w, h, Self::dense(w, h, pw, part.w)), fresh: false, given: false });
        if let Some(b) = below {
            let l = self.windows[b].layouts[self.windows[b].shown];
            let (lw, lh) = self.layout_size(l);
            let left = sh - ph;
            let o = &self.nodes[l as usize];
            let fixed = o.get("maximum_w").map_or(0, number) == lw && lw > 0 && o.get("maximum_h").map_or(0, number) == lh || !self.has(l, Kind::Songs);
            let place;
            let (mut w, mut h) = (sw / 2, left / 2);
            if fixed { (w, h) = (lw, lh); let (pw, ph) = if sw * lh / lw > left { (left * lw / lh, left) } else { (sw, sw * lh / lw) }; place = Rect::new((sw - pw) / 2, sh - left, pw, ph) } else {
                // twice as large; a window that cannot be so small gets less
                let (mw, mh) = (o.get("minimum_w").map_or(0, number), o.get("minimum_h").map_or(0, number));
                if w < mw { w = mw; h = left * mw / sw }
                h = h.max(mh.min(left)).max(1);
                place = Rect::new(0, sh - left, sw, left);
            }
            if left >= 60 { self.views.push(View { window: b, place, part: Rect::new(0, 0, w, h), w, h, picture: Image::dense(w, h, Self::dense(w, h, place.w, w)), fresh: false, given: false }) }
        }
        self.changed = true;
        self.tell_sizes();
    }
    /// Skins leave room for drawers that are closed: only what is painted is shown, as large as it can be
    fn measure(&mut self) {
        self.measured = self.now;
        if self.small { return }
        let Some(v) = self.views.first() else { return };
        let (mut a, mut b) = ((v.w, v.h), (0, 0));
        for (y, line) in v.picture.px.chunks((v.w * v.picture.k) as usize).step_by(v.picture.k as usize).enumerate() {
            let Some(x) = line.iter().position(|p| p >> 24 > 8) else { continue };
            let z = line.iter().rposition(|p| p >> 24 > 8).unwrap_or(x);
            let (x, z) = (x / v.picture.k as usize, z / v.picture.k as usize);
            a = (a.0.min(x as i32), a.1.min(y as i32));
            b = (b.0.max(z as i32 + 1), y as i32 + 1);
        }
        let w = &self.windows[v.window];
        let new = (w.layouts[w.shown], Rect::new(a.0, a.1, b.0 - a.0, b.1 - a.1));
        if new.1.w < 20 || new.1.h < 10 || self.crop == new { return }
        self.crop = new;
        if new.1 != self.views[0].part { self.arrange() }
    }
    fn has(&self, n: u32, k: Kind) -> bool { let mut q = vec![n]; while let Some(n) = q.pop() { let o = &self.nodes[n as usize]; if o.kind == k { return true } q.extend(&o.kids) } false }

    /* ---- drawing ---- */

    /// Draws the windows anew if anything has changed
    pub fn draw(&mut self) {
        if !self.changed { return self.draw_parts() }
        self.changed = false;
        self.soiled.clear();
        self.drawn[0] += 1;
        for i in 0..self.views.len() {
            let v = &mut self.views[i];
            let mut to = core::mem::take(&mut v.picture);
            to.px.fill(0);
            let (w, h, l) = (v.w, v.h, self.windows[v.window].layouts[self.windows[v.window].shown]);
            let all = Rect::new(0, 0, w, h);
            self.paint(l, &mut to, &all, all, 255, 0);
            self.views[i].picture = to;
            self.views[i].fresh = true;
        }
    }

    /// This object looks different now: only its place is drawn again
    pub(crate) fn soil(&mut self, n: u32) {
        if self.changed { return }
        let Some(v) = self.window_with(n).and_then(|w| self.views.iter().position(|v| v.window == w.0)) else { return };
        let mut r = self.rect(n);
        // the knob may be larger than its slider
        if self.nodes[n as usize].kind == Kind::Slider { if let Some(t) = self.thumb(n) { r = Rect::new(r.x - t.w, r.y - t.h, r.w + 2 * t.w, r.h + 2 * t.h) } }
        let r = r.cut(&Rect::new(0, 0, self.views[v].w, self.views[v].h));
        if !r.empty() { self.soiled.push((v, r)) }
    }
    fn draw_parts(&mut self) {
        let mut parts: Vec<(usize, Rect)> = Vec::new();
        for (v, mut r) in core::mem::take(&mut self.soiled) {
            // what touches is drawn together
            while let Some(i) = parts.iter().position(|(w, p)| *w == v && !p.cut(&r).empty()) { let p = parts.swap_remove(i).1; let (x, y) = (r.x.min(p.x), r.y.min(p.y)); r = Rect::new(x, y, (r.x + r.w).max(p.x + p.w) - x, (r.y + r.h).max(p.y + p.h) - y) }
            parts.push((v, r));
        }
        if parts.is_empty() { return }
        self.drawn[1] += 1;
        for (i, r) in parts {
            let v = &mut self.views[i];
            let mut to = core::mem::take(&mut v.picture);
            let (w, h, l) = (v.w, v.h, self.windows[v.window].layouts[self.windows[v.window].shown]);
            paint::clear(&mut to, &r);
            self.paint(l, &mut to, &r, Rect::new(0, 0, w, h), 255, 0);
            self.views[i].picture = to;
            self.views[i].fresh = true;
        }
    }

    fn picture_of(&self, n: u32) -> String {
        let o = &self.nodes[n as usize];
        let first = |keys: &[&str]| keys.iter().filter_map(|k| o.get(k)).find(|v| !v.is_empty()).unwrap_or("").to_string();
        let on = o.on || (o.or("action") == "PLAYPAUSE" && self.state.playing == Playing::Playing) || (o.kind == Kind::Button && self.stands_for_open(n));
        match (o.down, on) { (true, true) => first(&["activedownimage", "downimage", "activeimage", "image"]), (true, false) => first(&["downimage", "image"]), (false, true) => first(&["activeimage", "image"]), _ => first(&["image"]) }
    }
    /// A button that opens a window looks pressed while that is open
    fn stands_for_open(&self, n: u32) -> bool {
        let o = &self.nodes[n as usize];
        match o.or("action") { "SONGS" => return !self.browsing && self.below == "pledit", "FILES" => return self.browsing && self.below == "pledit", _ => {} }
        o.or("action").eq_ignore_ascii_case("toggle") && self.window_of(o.or("param")).is_some_and(|w| self.windows[w].open)
    }

    fn paint(&mut self, n: u32, to: &mut Image, clip: &Rect, r: Rect, alpha: i32, deep: u32) {
        let o = &self.nodes[n as usize];
        // all windows are active ones
        let mine = o.get("activealpha").map_or(255, number).clamp(0, 255);
        let alpha = alpha * o.alpha / 255 * mine / 255;
        if deep > 40 || alpha <= 0 { return }
        let kind = o.kind;
        // nothing of it is in the part that is drawn
        let away = !matches!(kind, Kind::Slider | Kind::Status) && r.cut(clip).empty();
        if !away { match kind {
            Kind::Group | Kind::Layout => {
                let id = o.or("background").to_string();
                if o.or("drawbackground") != "0" { if let Some(p) = self.skin.picture(&id) { paint::whole(to, clip, &p, &r, alpha) } }
            }
            Kind::Layer | Kind::Button | Kind::Toggle => {
                let tile = yes(o.or("tile"));
                let id = self.picture_of(n);
                if let Some(p) = self.skin.picture(&id) { if tile { paint::tile(to, clip, &p, &r, alpha) } else { paint::whole(to, clip, &p, &r, alpha) } }
                else if kind == Kind::Button && !self.nodes[n as usize].or("text").is_empty() { self.plain_button(n, to, clip, r, alpha) }
            }
            Kind::Anim => { let (id, f) = (o.or("image").to_string(), o.frame.max(0)); if let Some(p) = self.skin.picture(&id) {
                let (w, h) = self.natural(n);
                if w > 0 && h > 0 { let across = p.w > w; let from = if across { Rect::new(f * w, 0, w, h) } else { Rect::new(0, f * h, w, h) }; paint::put(to, clip, &p, &from, &r, alpha) }
            } }
            Kind::Status => { let id = match self.state.playing { Playing::Playing => o.or("playbitmap"), Playing::Paused => o.or("pausebitmap"), _ => o.or("stopbitmap") }.to_string(); if let Some(p) = self.skin.picture(&id) { paint::whole(to, clip, &p, &Rect::new(r.x, r.y, p.w, p.h), alpha) } }
            Kind::Slider => self.paint_slider(n, to, clip, r, alpha),
            Kind::Text => self.paint_text(n, to, clip, r, alpha),
            Kind::Vis => self.paint_vis(n, to, clip, r, alpha),
            Kind::Rect => { let c = self.skin.color(o.or("color")).unwrap_or(0xFF00_0000); if o.get("filled").is_none_or(yes) { paint::fill(to, clip, &r, skin::faded(c, alpha as u32)) } else { for e in [Rect { h: 1, ..r }, Rect { w: 1, ..r }, Rect { y: r.y + r.h - 1, h: 1, ..r }, Rect { x: r.x + r.w - 1, w: 1, ..r }] { paint::fill(to, clip, &e, skin::faded(c, alpha as u32)) } } }
            Kind::Grid => self.paint_grid(n, to, clip, r, alpha),
            Kind::Songs | Kind::Themes if self.skin.own() => self.paint_own_list(to, clip, r, n, kind),
            Kind::Songs => self.paint_songs(to, clip, r, n),
            Kind::Themes => self.paint_themes(to, clip, r, n),
            Kind::Curve => { let c = self.skin.color(o.or("colormiddle")).or_else(|| self.skin.color(o.or("colortop"))).unwrap_or(0xFF80_FF80); for x in 0..r.w { let b = x * 9 * 16 / r.w.max(1); let (i, f) = ((b / 16) as usize, b % 16); let v = (self.state.bands[i] * (16 - f) + self.state.bands[(i + 1).min(9)] * f) / 16; paint::fill(to, clip, &Rect::new(r.x + x, r.y + (127 - v) * (r.h - 1).max(0) / 254, 1, 1), c) } }
            Kind::Other => {}
        } }
        if self.nodes[n as usize].kids.is_empty() { return }
        // a group without a size of its own does not cut what is in it
        let o = &self.nodes[n as usize];
        let sized = kind == Kind::Layout || o.at.w != 0 || o.at.h != 0 || o.rel[2] != Rel::Fixed || o.get("background").is_some();
        let clip = if sized && !r.empty() { clip.cut(&r) } else { *clip };
        if clip.empty() { return }
        for i in 0..self.nodes[n as usize].kids.len() {
            let k = self.nodes[n as usize].kids[i];
            if !self.nodes[k as usize].visible { continue }
            let p = self.placed(k, r.w, r.h);
            self.paint(k, to, &clip, Rect::new(r.x + p.x, r.y + p.y, p.w, p.h), alpha, deep + 1);
        }
    }

    fn paint_grid(&mut self, n: u32, to: &mut Image, clip: &Rect, r: Rect, alpha: i32) {
        const NAMES: [[&str; 3]; 3] = [["topleft", "top", "topright"], ["left", "middle", "right"], ["bottomleft", "bottom", "bottomright"]];
        let mut p: [[Option<Rc<Image>>; 3]; 3] = Default::default();
        for y in 0..3 { for x in 0..3 { let id = self.nodes[n as usize].or(NAMES[y][x]).to_string(); p[y][x] = self.skin.picture(&id) } }
        let edge = |x: usize, y: usize| p[y][x].as_ref().map_or((0, 0), |p| (p.w, p.h));
        let (l, rt) = ((0..3).map(|y| edge(0, y).0).max().unwrap_or(0), (0..3).map(|y| edge(2, y).0).max().unwrap_or(0));
        let (t, b) = ((0..3).map(|x| edge(x, 0).1).max().unwrap_or(0), (0..3).map(|x| edge(x, 2).1).max().unwrap_or(0));
        let (xs, ws) = ([r.x, r.x + l, r.x + r.w - rt], [l, r.w - l - rt, rt]);
        let (ys, hs) = ([r.y, r.y + t, r.y + r.h - b], [t, r.h - t - b, b]);
        for y in 0..3 { for x in 0..3 { if let Some(p) = &p[y][x] { paint::whole(to, clip, p, &Rect::new(xs[x], ys[y], ws[x], hs[y]), alpha) } } }
    }

    fn thumb(&mut self, n: u32) -> Option<Rc<Image>> {
        let o = &self.nodes[n as usize];
        let id = if o.down { o.get("downthumb").or(o.get("thumb")) } else { o.get("thumb") }.unwrap_or("").to_string();
        self.skin.picture(&id)
    }
    fn upright(&self, n: u32) -> bool { let o = &self.nodes[n as usize]; &*o.tag == "wasabi:vslider" || o.or("orientation").to_lowercase().starts_with('v') }
    fn paint_slider(&mut self, n: u32, to: &mut Image, clip: &Rect, r: Rect, alpha: i32) {
        let up = self.upright(n);
        let mut bar = [None, None, None];
        for (b, k) in bar.iter_mut().zip(["barleft", "barmiddle", "barright"]) { let id = self.nodes[n as usize].or(k).to_string(); *b = self.skin.picture(&id) }
        let size = |b: &Option<Rc<Image>>| b.as_ref().map_or(0, |b| if up { b.h } else { b.w });
        let (a, z) = (size(&bar[0]), size(&bar[2]));
        let part = |from: i32, n: i32| if up { Rect::new(r.x, r.y + from, r.w, n) } else { Rect::new(r.x + from, r.y, n, r.h) };
        let all = if up { r.h } else { r.w };
        for (b, p) in bar.iter().zip([part(0, a), part(a, all - a - z), part(all - z, z)]) { if let Some(b) = b { paint::whole(to, clip, b, &p, alpha) } }
        let pos = self.nodes[n as usize].pos.clamp(0.0, 1.0);
        let idle = self.nodes[n as usize].or("action").eq_ignore_ascii_case("seek") && self.state.playing == Playing::Stopped;
        // of ours only: the part up to the knob has a colour
        let id = self.nodes[n as usize].or("barfill").to_string();
        if let Some(f) = self.skin.picture(&id).filter(|_| !idle) { let n = (all as f64 * pos) as i32; paint::whole(to, clip, &f, &if up { part(all - n, n) } else { part(0, n) }, alpha) }
        if let Some(t) = self.thumb(n) {
            let at = if up { Rect::new(r.x + (r.w - t.w) / 2, r.y + ((r.h - t.h) as f64 * (1.0 - pos)) as i32, t.w, t.h) } else { Rect::new(r.x + ((r.w - t.w) as f64 * pos) as i32, r.y + (r.h - t.h) / 2, t.w, t.h) };
            // nothing to seek in, nothing to hold
            if idle { return }
            paint::whole(to, clip, &t, &at, alpha);
        }
    }

    fn paint_vis(&mut self, n: u32, to: &mut Image, clip: &Rect, r: Rect, alpha: i32) {
        if self.state.playing == Playing::Stopped { return }
        let columns = (r.w / 4).clamp(1, 20);
        for i in 0..columns {
            let v = self.state.bars[(i * 20 / columns) as usize] as i32 * r.h / 255;
            for y in 0..v {
                let band = y * 16 / r.h.max(1) + 1;
                let c = { let o = &self.nodes[n as usize]; o.get(&format!("colorband{band}")).or(o.get("colorallbands")).and_then(|c| self.skin.color(c)) }.unwrap_or_else(|| { let g = 255 - band as u32 * 9; 0xFF00_0000 | (band as u32 * 15).min(255) | g << 8 | 0x20_0000 });
                paint::fill(to, clip, &Rect::new(r.x + i * r.w / columns, r.y + r.h - 1 - y, (r.w / columns - 1).max(1), 1), skin::faded(c, alpha as u32));
            }
        }
    }

    pub fn text_shown(&self, n: u32) -> String {
        let o = &self.nodes[n as usize];
        let s = &self.state;
        if !o.other_text.is_empty() { return o.other_text.clone() }
        let ticker = &*o.tag == "songticker";
        let shown = match &o.or("display").to_lowercase()[..] {
            // Winamp shows a colon while nothing plays; VolvAmp's own look shows nothing
            "time" if s.playing == Playing::Stopped && self.skin.own() => String::new(), "songlength" if s.length == 0 && self.skin.own() => String::new(),
            "time" | "timeelapsed" => if s.playing == Playing::Stopped { "  :  ".into() } else { clock(s.at) }, "timeremaining" => format!("-{}", clock(s.length.saturating_sub(s.at))),
            "songlength" => clock(s.length), "songbitrate" => format!("{}", s.kbps), "songsamplerate" => format!("{}", s.khz), "songinfo" | "songinfo_localise" => s.info.clone(),
            "pe_info" => format!("{} / {}", s.songs.len(), clock(s.songs.iter().map(|s| s.ms).sum())),
            "songname" | "songtitle" => s.title.clone(), "" if ticker => s.title.clone(), _ => String::new(),
        };
        let timed = yes(o.or("showlen")) && s.length > 0 && !shown.is_empty();
        let own = if o.text.eq_ignore_ascii_case(":componentname") { self.window_with(n).map_or("", |w| self.nodes[self.windows[w.0].node as usize].or("name")).to_string() } else { o.text.clone() };
        let mut t = if shown.is_empty() { own } else if timed { format!("{shown} ({})", clock(s.length)) } else { shown };
        if yes(o.or("forceupcase")) || yes(o.or("forceuppercase")) { t = t.to_uppercase() }
        if yes(o.or("forcelocase")) || yes(o.or("forcelowercase")) { t = t.to_lowercase() }
        t
    }
    pub fn text_width(&mut self, font: &str, size: i32, colon: i32, s: &str) -> i32 {
        if let Some(Letters::Bitmap { w, gap, .. }) = self.skin.fonts.get(font) { let (w, gap) = (*w, *gap); return s.chars().map(|c| if c == ':' && colon > 0 { colon } else { w + gap }).sum() }
        let mut x = 0.0;
        for c in s.chars() { x += self.skin.glyph(font, size, c).map_or(0.0, |g| g.next) }
        x as i32 + 1
    }
    #[allow(clippy::too_many_arguments)]
    pub fn write(&mut self, to: &mut Image, clip: &Rect, font: &str, size: i32, colon: i32, s: &str, x: i32, y: i32, color: u32, alpha: i32) {
        if let Some(Letters::Bitmap { picture, w, h, gap }) = self.skin.fonts.get(font) {
            let (picture, w, h, gap) = (picture.clone(), *w, *h, *gap);
            let Some(p) = self.skin.picture(&picture) else { return };
            let mut x = x;
            for c in s.chars() {
                let (cx, cy) = cell(c);
                let wide = if c == ':' && colon > 0 { colon } else { w + gap };
                let shift = if c == ':' && colon > 0 { (colon - w) / 2 } else { 0 };
                paint::put(to, clip, &p, &Rect::new(cx * w, cy * h, w, h), &Rect::new(x + shift, y, w, h), alpha);
                x += wide;
            }
            return
        }
        // in dots: the letters are as sharp as the screen
        let k = to.k;
        let mut at = (x * k) as f32;
        for c in s.chars() {
            let Some(g) = self.skin.glyph(font, size * k, c) else { continue };
            if at as i32 > (clip.x + clip.w) * k { break }
            paint::dots(to, clip, g.w, g.h, &g.dots, at as i32 + g.x, y * k + g.y, color, alpha);
            at += g.next;
        }
    }
    fn paint_text(&mut self, n: u32, to: &mut Image, clip: &Rect, r: Rect, alpha: i32) {
        let s = self.text_shown(n);
        let o = &self.nodes[n as usize];
        let (font, size, colon) = (o.font.clone(), o.get("fontsize").map_or(14, number).clamp(5, 200), o.get("timecolonwidth").map_or(0, number));
        let (align, ticks, color) = (o.or("align").to_lowercase(), (yes(o.or("ticker")) || &*o.tag == "songticker") && o.other_text.is_empty(), self.skin.color(o.or("color")).unwrap_or(0xFFFF_FFFF));
        let scroll = o.scroll;
        let high = match self.skin.fonts.get(&font) { Some(Letters::Bitmap { h, .. }) => *h, _ => size };
        let y = match o.or("valign") { "top" => r.y, "bottom" => r.y + r.h - high, _ => r.y + (r.h - high) / 2 };
        let wide = self.text_width(&font, size, colon, &s);
        let clip = clip.cut(&r);
        if ticks && wide > r.w && r.w > 0 {
            let turn = wide + 24;
            self.nodes[n as usize].scroll = scroll % turn;
            let x = r.x - scroll % turn;
            for x in [x, x + turn] { self.write(to, &clip, &font, size, colon, &s, x, y, color, alpha) }
            return
        }
        let x = match &align[..] { "center" => r.x + (r.w - wide) / 2, "right" => r.x + r.w - wide, _ => r.x + (font == "default") as i32 };
        self.write(to, &clip, &font, size, colon, &s, x.max(if align == "right" { i32::MIN } else { r.x }), y, color, alpha);
    }
    fn plain_button(&mut self, n: u32, to: &mut Image, clip: &Rect, r: Rect, alpha: i32) {
        let (down, s) = (self.nodes[n as usize].down, self.nodes[n as usize].or("text").to_string());
        paint::fill(to, clip, &r, skin::faded(if down { 0xFF60_6060 } else { 0xFF40_4040 }, alpha as u32));
        let w = self.text_width("default", 13, 0, &s);
        self.write(to, &clip.cut(&r), "default", 13, 0, &s, r.x + (r.w - w) / 2, r.y + (r.h - 13) / 2, 0xFFFF_FFFF, alpha);
    }

    /* ---- the lists ---- */

    fn list_colors(&self) -> [u32; 4] {
        let c = |ids: &[&str], or: u32| ids.iter().find_map(|i| self.skin.color(i)).unwrap_or(or);
        [c(&["wasabi.list.background", "studio.list.background"], 0xFF1C_1410), c(&["wasabi.list.text", "studio.list.text"], 0xFF60_E060), c(&["wasabi.list.text.current", "studio.list.current", "wasabi.list.item.current"], 0xFFFF_FFFF),
            c(&["wasabi.list.text.selected.background", "studio.list.item.selected", "wasabi.list.item.selected"], 0xFF80_4828)]
    }
    fn rows(&self, kind: Kind) -> usize { if kind == Kind::Themes { self.skin.themes.len() } else if self.browsing { self.state.entries.len() } else { self.state.songs.len() } }
    fn paint_row(&mut self, to: &mut Image, clip: &Rect, r: Rect, left: &str, right: &str, c: u32) {
        let w = if right.is_empty() { 0 } else { self.text_width("default", 15, 0, right) + 8 };
        let inner = Rect::new(r.x + 6, r.y, (r.w - w - 12).max(0), r.h);
        self.write(to, &clip.cut(&inner), "default", 15, 0, left, inner.x, r.y + (r.h - 15) / 2, c, 255);
        if w > 0 { self.write(to, &clip.cut(&r), "default", 15, 0, right, r.x + r.w - w, r.y + (r.h - 15) / 2, c, 255) }
    }
    /// The heights of a row and of what is above the rows. VolvAmp's own look has rows as high as the unit's
    fn heights(&self, k: Kind) -> (i32, i32) { if self.skin.own() { (40, 34) } else { (LIST_ROW, if k == Kind::Songs { LIST_ROW } else { 0 }) } }
    fn small_plate(&mut self, to: &mut Image, clip: &Rect, r: Rect, s: &str, down: bool) {
        if let Some(p) = self.skin.picture(if down { "va.small.down" } else { "va.small" }) { paint::whole(to, clip, &p, &r, 255) }
        let w = self.text_width(skin::OWN, 13, 0, s);
        self.write(to, clip, skin::OWN, 13, 0, s, r.x + (r.w - w) / 2, r.y + (r.h - 13) / 2, 0xFFF0_F0F0, 255);
    }
    /// What the plates above the list say, from the right, and their places
    fn plates(&self, k: Kind, r: Rect) -> Vec<(&'static str, Rect)> {
        let all: &[&str] = if k == Kind::Themes { &[] } else if self.browsing { match (self.state.copying, self.state.place) { (None, Where::Top) => &[], (None, Where::Unit) => &["Add all", "Up"], (None, Where::Stick) => &["Add all", "Up", "Copy all"], (_, Where::Top) => &["Stop"], _ => &["Add all", "Up", "Stop"] } } else if self.state.songs.is_empty() { &[] } else { &["Clear"] };
        all.iter().enumerate().map(|(i, s)| (*s, Rect::new(r.x + r.w - 4 - 88 * (i as i32 + 1) + 2, r.y + 3, 86, 28))).collect()
    }
    /// A list as the unit draws its own: a heading, high rows with fine lines, a mark at the right, a narrow bar that shows the place
    fn paint_own_list(&mut self, to: &mut Image, clip: &Rect, r: Rect, n: u32, k: Kind) {
        const F: &str = skin::OWN;
        let (high, head) = self.heights(k);
        let clip = clip.cut(&r);
        if let Some(p) = self.skin.picture("va.page") { paint::whole(to, &clip, &p, &Rect::new(r.x, r.y, p.w.max(r.w), p.h), 255) }
        let accent = self.skin.color("va.accent").unwrap_or(0xFFFF_FFFF);
        let title = if k == Kind::Themes { "Colours".into() } else if !self.browsing { "Songs".into() } else if let Some((n, all)) = self.state.copying { format!("{} of {all}", (n + 1).min(all)) } else if !self.state.ended.is_empty() { self.state.ended.clone() } else { self.state.folder.rsplit('\\').next().filter(|f| !f.is_empty() && self.state.folder.matches('\\').count() > 1).unwrap_or("Files").to_string() };
        let plates = self.plates(k, r);
        let room = plates.last().map_or(r.w, |p| p.1.x - r.x);
        self.write(to, &clip.cut(&Rect::new(r.x, r.y, room - 6, head)), F, 17, 0, &title, r.x + 16, r.y + (head - 17) / 2, accent, 255);
        let held = self.nodes[n as usize].down && !self.touch.moved;
        let (tx, ty) = (self.touch.x, self.touch.y);
        for (s, p) in plates { self.small_plate(to, &clip, p, s, held && p.has(tx, ty)) }
        let list = Rect::new(r.x, r.y + head, r.w, r.h - head);
        let clip = clip.cut(&list);
        let rows = self.rows(k);
        if rows == 0 {
            let s = if self.state.note.is_empty() { "Nothing here: choose Files".to_string() } else { self.state.note.clone() };
            self.write(to, &clip, F, 15, 0, &s, list.x + 16, list.y + (high - 15) / 2, 0xFF95_9595, 255);
            return
        }
        let top = self.nodes[n as usize].scroll;
        for i in (top / high) as usize..rows {
            let row = Rect::new(list.x, list.y + i as i32 * high - top, list.w, high);
            if row.y >= list.y + list.h { break }
            let left;
            let (mut mark, mut right, mut on) = ("", String::new(), false);
            if k == Kind::Themes { left = self.skin.themes[i].0.clone(); on = i == self.skin.theme }
            else if self.browsing {
                let e = &self.state.entries[i];
                left = e.name.clone();
                mark = if e.folder { "va.l.files" } else if e.name.to_lowercase().ends_with(".wal") || e.name.contains("skin") { "va.l.skin" } else { "va.l.songs" };
            } else { let s = &self.state.songs[i]; left = s.title.clone(); on = i == self.state.current; if s.ms > 0 { right = clock(s.ms) } }
            let look = if held && row.cut(&list).has(tx, ty) { "va.row.down" } else if on { "va.row.on" } else { "va.row" };
            if let Some(p) = self.skin.picture(look) { paint::whole(to, &clip, &p, &row, 255) }
            let mut from = row.x + 16;
            if let Some(p) = self.skin.picture(mark) { paint::whole(to, &clip, &p, &Rect::new(row.x + 10, row.y + (high - p.h) / 2, p.w, p.h), 255); from = row.x + 46 }
            let mut end = row.x + row.w - 12;
            let act = if k == Kind::Songs && self.browsing { self.state.entries[i].act } else { Act::None };
            if act.plate() { let p = Self::act_place(row); self.small_plate(to, &clip, p, act.text(), held && p.has(tx, ty)); end = p.x - 4 } else if act == Act::Here { right = act.text().into() }
            let last = if on { "va.l.speaker" } else if mark == "va.l.files" && !act.plate() { "va.l.open" } else { "" };
            if let Some(p) = self.skin.picture(if k == Kind::Themes { "" } else { last }) { end -= p.w; paint::whole(to, &clip, &p, &Rect::new(end, row.y + (high - p.h) / 2, p.w, p.h), 255); end -= 4 }
            if !right.is_empty() { let w = self.text_width(F, 14, 0, &right); end -= w; self.write(to, &clip, F, 14, 0, &right, end, row.y + (high - 14) / 2, 0xFF95_9595, 255); end -= 6 }
            self.write(to, &clip.cut(&Rect::new(from, row.y, (end - from).max(0), high)), F, 16, 0, &left, from, row.y + (high - 16) / 2, 0xFFF0_F0F0, 255);
        }
        let all = rows as i32 * high;
        if all > list.h {
            let bar = Rect::new(list.x + list.w - 3, list.y, 2, list.h);
            let part = (list.h * list.h / all).max(16);
            paint::fill(to, &clip, &bar, 0xFF1D_1D1D);
            paint::fill(to, &clip, &Rect { y: bar.y + (list.h - part) * top.clamp(0, all - list.h) / (all - list.h), h: part, ..bar }, 0xFF95_9595);
        }
    }
    /// The plate at the right of a row of VolvAmp's own look
    fn act_place(row: Rect) -> Rect { Rect::new(row.x + row.w - 72, row.y + 6, 66, 28) }
    /// The same in a row of another skin
    const ACT: i32 = 62;
    /// What is above the list in another skin
    fn bar(&self) -> Vec<String> {
        let mut b: Vec<String> = if !self.browsing { ["Songs", "Files", "Clear"] } else { ["Songs", "Up", "Add all"] }.map(String::from).into();
        if self.browsing { match (self.state.copying, self.state.place) { (Some((n, all)), _) => b.push(format!("Stop {}/{all}", (n + 1).min(all))), (_, Where::Stick) => b.push("Copy all".into()), _ => {} } }
        b
    }
    fn paint_songs(&mut self, to: &mut Image, clip: &Rect, r: Rect, n: u32) {
        let [back, text, current, picked] = self.list_colors();
        let clip = clip.cut(&r);
        paint::fill(to, &clip, &r, back);
        let bar = self.bar();
        let many = bar.len() as i32;
        for i in 0..many {
            let b = Rect::new(r.x + r.w * i / many, r.y, r.w / many - 1, LIST_ROW);
            paint::fill(to, &clip, &b, if (i == 0 && !self.browsing) || (i == 1 && self.browsing) { picked } else { skin::faded(picked, 90) });
            let s = &bar[i as usize];
            // some skins have a text and a mark of nearly one brightness
            let light = |c: u32| (c & 255) * 2 + (c >> 8 & 255) * 5 + (c >> 16 & 255);
            let behind = if (i == 1) == self.browsing && i < 2 { light(picked) } else { light(picked) / 3 };
            let text = if light(text).abs_diff(behind) > 700 { text } else if behind > 1100 { 0xFF00_0000 } else { 0xFFFF_FFFF };
            let w = self.text_width("default", 15, 0, s);
            self.write(to, &clip, "default", 15, 0, s, b.x + (b.w - w) / 2, b.y + (LIST_ROW - 15) / 2, text, 255);
        }
        let list = Rect::new(r.x, r.y + LIST_ROW, r.w, r.h - LIST_ROW);
        let rows = self.rows(Kind::Songs);
        if rows == 0 { let s = if self.state.note.is_empty() { "Nothing here: choose Files".to_string() } else { self.state.note.clone() }; self.paint_row(to, &clip.cut(&list), Rect { h: LIST_ROW, ..list }, &s, "", text) }
        let top = self.nodes[n as usize].scroll;
        for i in (top / LIST_ROW) as usize..rows {
            let row = Rect::new(list.x, list.y + i as i32 * LIST_ROW - top, list.w, LIST_ROW);
            if row.y >= list.y + list.h { break }
            let clip = clip.cut(&list);
            let (left, right, c) = if self.browsing { let e = &self.state.entries[i]; (if e.folder { format!("[{}]", e.name) } else { e.name.clone() }, e.act.text().to_string(), if e.folder { current } else { text }) }
                else { let s = &self.state.songs[i]; (format!("{}. {}", i + 1, s.title), if s.ms > 0 { clock(s.ms) } else { String::new() }, if i == self.state.current { current } else { text }) };
            if !self.browsing && i == self.state.current { paint::fill(to, &clip, &row, skin::faded(picked, 140)) }
            self.paint_row(to, &clip, row, &left, &right, c);
        }
    }
    fn paint_themes(&mut self, to: &mut Image, clip: &Rect, r: Rect, n: u32) {
        let [back, text, current, picked] = self.list_colors();
        let clip = clip.cut(&r);
        paint::fill(to, &clip, &r, back);
        let top = self.nodes[n as usize].scroll;
        for i in (top / LIST_ROW) as usize..self.skin.themes.len() {
            let row = Rect::new(r.x, r.y + i as i32 * LIST_ROW - top, r.w, LIST_ROW);
            if row.y >= r.y + r.h { break }
            let on = i == self.skin.theme;
            if on { paint::fill(to, &clip, &row, picked) }
            let s = self.skin.themes[i].0.clone();
            self.paint_row(to, &clip, row, &s, "", if on { current } else { text });
        }
    }

    /* ---- touching ---- */

    /// The object there that takes touches. `grow`: how far beside a control a finger may be, in the skin's own dots
    fn hit(&mut self, n: u32, r: Rect, x: i32, y: i32, grow: i32, deep: u32) -> Option<u32> {
        if deep > 40 { return None }
        for i in (0..self.nodes[n as usize].kids.len()).rev() {
            let k = self.nodes[n as usize].kids[i];
            if !self.nodes[k as usize].visible { continue }
            let p = self.placed(k, r.w, r.h);
            let p = Rect::new(r.x + p.x, r.y + p.y, p.w, p.h);
            if let Some(h) = self.hit(k, p, x, y, grow, deep + 1) { return Some(h) }
            let o = &self.nodes[k as usize];
            if o.ghost || o.or("activealpha") == "0" { continue }
            let control = matches!(o.kind, Kind::Button | Kind::Toggle | Kind::Slider | Kind::Songs | Kind::Themes);
            if control && o.enabled && Rect::new(p.x - grow, p.y - grow, p.w + 2 * grow, p.h + 2 * grow).has(x, y) { return Some(k) }
            if grow == 0 && matches!(o.kind, Kind::Layer | Kind::Text | Kind::Anim) && p.has(x, y) {
                let id = self.picture_of(k);
                let solid = match self.skin.picture(&id) { Some(s) if p.w > 0 && p.h > 0 => s.dot((x - p.x) * s.w / p.w, (y - p.y) * s.h / p.h) >> 24 > 0, _ => true };
                if solid { return Some(k) }
            }
        }
        None
    }
    fn local(&self, v: usize, x: i32, y: i32) -> (i32, i32) { let v = &self.views[v]; (v.part.x + (x - v.place.x) * v.part.w / v.place.w.max(1), v.part.y + (y - v.place.y) * v.part.h / v.place.h.max(1)) }
    fn tell(&mut self, n: u32, what: &str, x: i32, y: i32) {
        // scripts count from the corner of the object's parent
        let (a, b) = (self.rect(n), self.own_rect(n));
        self.fire(Obj::Node(n), what, &[Val::Int(x - a.x + b.x), Val::Int(y - a.y + b.y)]);
    }

    pub fn press(&mut self, x: i32, y: i32) {
        let Some(v) = self.views.iter().rposition(|v| v.place.has(x, y)) else { return };
        let (lx, ly) = self.local(v, x, y);
        let w = &self.windows[self.views[v].window];
        let l = w.layouts[w.shown];
        let all = Rect::new(0, 0, self.views[v].w, self.views[v].h);
        // exactly there, else the nearest control within a finger's width (about 5 mm: 28 dots of the screen)
        let exact = self.hit(l, all, lx, ly, 0, 0);
        let control = |g: &Gui, n: Option<u32>| n.is_some_and(|n| !matches!(g.nodes[n as usize].kind, Kind::Layer | Kind::Text | Kind::Anim) || g.listens(n));
        let reach = 28 * self.views[v].part.w / self.views[v].place.w.max(1);
        let mut n = exact;
        if !control(self, exact) { for g in 1..=reach { if let Some(k) = self.hit(l, all, lx, ly, g, 0) { if !matches!(self.nodes[k as usize].kind, Kind::Songs | Kind::Themes) { n = Some(k); break } } } }
        self.touch = Touch { node: n, view: v, x: lx, y: ly, start: (x, y), top: n.map_or(0, |n| self.nodes[n as usize].scroll), ..Touch::default() };
        let Some(n) = n else { return };
        self.nodes[n as usize].down = true;
        self.changed = true;
        self.fire(Obj::Node(n), "onenterarea", &[]);
        self.tell(n, "onleftbuttondown", lx, ly);
        if self.nodes[n as usize].kind == Kind::Slider { self.grip(n, lx, ly); self.drag_slider(n, lx, ly) }
    }
    /// A finger on the thumb holds it where it is
    fn grip(&mut self, n: u32, x: i32, y: i32) {
        let (r, up, pos) = (self.rect(n), self.upright(n), self.nodes[n as usize].pos);
        let Some(t) = self.thumb(n) else { return };
        let off = if up { y - r.y - ((r.h - t.h) as f64 * (1.0 - pos)) as i32 - t.h / 2 } else { x - r.x - ((r.w - t.w) as f64 * pos) as i32 - t.w / 2 };
        if off.abs() <= if up { t.h } else { t.w } / 2 + 2 { self.touch.grip = off }
    }
    fn drag_slider(&mut self, n: u32, x: i32, y: i32) {
        let (r, up, grip) = (self.rect(n), self.upright(n), self.touch.grip);
        let t = self.thumb(n).map_or((0, 0), |t| (t.w, t.h));
        let pos = if up { 1.0 - (y - grip - r.y - t.1 / 2) as f64 / (r.h - t.1).max(1) as f64 } else { (x - grip - r.x - t.0 / 2) as f64 / (r.w - t.0).max(1) as f64 }.clamp(0.0, 1.0);
        self.move_slider(n, pos, true);
    }
    pub fn high(&self, n: u32) -> f64 { self.nodes[n as usize].get("high").map_or(255, number).max(1) as f64 }
    pub fn move_slider(&mut self, n: u32, pos: f64, by_hand: bool) {
        if self.nodes[n as usize].pos == pos && !by_hand { return }
        self.nodes[n as usize].pos = pos;
        self.soil(n);
        let p = Val::Int((pos * self.high(n) + 0.5) as i32);
        self.fire(Obj::Node(n), "onsetposition", &[p.clone()]);
        if !by_hand { self.fire(Obj::Node(n), "onpostedposition", &[p.clone()]); }
        let action = self.nodes[n as usize].or("action").to_lowercase();
        let v = (pos * 254.0 + 0.5) as i32 - 127;
        match &action[..] {
            "volume" => { self.state.volume = (pos * 255.0 + 0.5) as i32; self.wishes.push_back(Wish::Volume(self.state.volume)); self.fire(Obj::System, "onvolumechanged", &[Val::Int(self.state.volume)]); }
            "pan" => { self.state.balance = v; self.wishes.push_back(Wish::Balance(v)) }
            "eq_band" | "eq_preamp" => {
                let which = self.nodes[n as usize].or("param").to_lowercase();
                if action == "eq_preamp" || which == "preamp" { self.state.preamp = v; self.fire(Obj::System, "oneqpreampchanged", &[Val::Int(v)]); }
                else { let b = (number(&which) - 1).clamp(0, 9); self.state.bands[b as usize] = v; self.fire(Obj::System, "oneqbandchanged", &[Val::Int(b), Val::Int(v)]); }
                self.wishes.push_back(Wish::Equaliser);
            }
            "" => if let Some(a) = self.nodes[n as usize].attr { self.set_attr(a, &p.str()) },
            _ => {}
        }
    }
    pub fn drag(&mut self, x: i32, y: i32) {
        let Some(n) = self.touch.node else { return };
        if self.touch.view >= self.views.len() { self.touch.node = None; return }
        let (lx, ly) = self.local(self.touch.view, x, y);
        (self.touch.x, self.touch.y) = (lx, ly);
        let far = (x - self.touch.start.0).abs().max((y - self.touch.start.1).abs()) > 16;
        self.touch.moved |= far;
        match self.nodes[n as usize].kind {
            Kind::Slider => self.drag_slider(n, lx, ly),
            k @ (Kind::Songs | Kind::Themes) => if self.touch.moved {
                let start = self.local(self.touch.view, x, self.touch.start.1).1;
                let (high, head) = self.heights(k);
                let most = (self.rows(k) as i32 * high - self.rect(n).h + head).max(0);
                self.nodes[n as usize].scroll = (self.touch.top + start - ly).clamp(0, most);
            },
            Kind::Button | Kind::Toggle => { let r = self.rect(n); self.nodes[n as usize].down = Rect::new(r.x - 12, r.y - 12, r.w + 24, r.h + 24).has(lx, ly) }
            _ => {}
        }
        self.changed = true;
        self.tell(n, "onmousemove", lx, ly);
    }
    /// The unit has taken the touch away: nothing is done
    pub fn cancel(&mut self) { if let Some(n) = self.touch.node.take() { self.nodes[n as usize].down = false; self.changed = true } }
    pub fn release(&mut self) {
        let Some(n) = self.touch.node.take() else { return };
        let (x, y, was) = (self.touch.x, self.touch.y, self.nodes[n as usize].down);
        self.nodes[n as usize].down = false;
        self.changed = true;
        self.tell(n, "onleftbuttonup", x, y);
        match self.nodes[n as usize].kind {
            Kind::Slider => {
                let pos = self.nodes[n as usize].pos;
                let p = Val::Int((pos * self.high(n) + 0.5) as i32);
                self.fire(Obj::Node(n), "onsetfinalposition", &[p.clone()]);
                self.fire(Obj::Node(n), "onpostedposition", &[p]);
                if self.nodes[n as usize].or("action").eq_ignore_ascii_case("seek") { self.wishes.push_back(Wish::Seek((pos * self.state.length as f64) as u32)) }
            }
            k @ (Kind::Songs | Kind::Themes) if !self.touch.moved => self.pick(n, k, x, y),
            Kind::Button | Kind::Toggle if was => self.click(n),
            _ => {}
        }
        self.fire(Obj::Node(n), "onleavearea", &[]);
    }
    fn pick(&mut self, n: u32, k: Kind, x: i32, y: i32) {
        let r = self.rect(n);
        let mut y = y - r.y;
        let (high, head) = self.heights(k);
        if self.skin.own() {
            if y < head {
                let Some(what) = self.plates(k, r).iter().find(|p| x >= p.1.x && x < p.1.x + p.1.w).map(|p| p.0) else { return };
                if !matches!(what, "Copy all" | "Stop") { self.nodes[n as usize].scroll = 0 }
                self.wishes.push_back(match what { "Clear" => Wish::Clear, "Up" => Wish::Up, "Copy all" => Wish::CopyAll, "Stop" => Wish::StopCopy, _ => Wish::AddAll });
                return
            }
            y -= head;
        } else if k == Kind::Songs {
            if y < LIST_ROW {
                let many = self.bar().len() as i32;
                if (x - r.x) * many / r.w.max(1) != 3 { self.nodes[n as usize].scroll = 0 }
                match ((x - r.x) * many / r.w.max(1), self.browsing) { (3, _) => self.wishes.push_back(if self.state.copying.is_some() { Wish::StopCopy } else { Wish::CopyAll }), (0, _) => self.browsing = false, (1, false) => { self.browsing = true; self.wishes.push_back(Wish::Eject) } (1, true) => self.wishes.push_back(Wish::Up), (_, false) => self.wishes.push_back(Wish::Clear), _ => self.wishes.push_back(Wish::AddAll) }
                return
            }
            y -= LIST_ROW;
        }
        let i = ((y + self.nodes[n as usize].scroll) / high) as usize;
        if y < 0 || i >= self.rows(k) { return }
        if k == Kind::Themes { self.skin.set_theme(i); self.wishes.push_back(Wish::Theme(i)); return }
        if self.browsing && self.state.entries[i].act.plate() && x >= r.x + r.w - if self.skin.own() { 76 } else { Self::ACT } { return self.wishes.push_back(Wish::Act(i)) }
        self.wishes.push_back(if self.browsing { Wish::Open(i) } else { Wish::Song(i) });
        if self.browsing && self.state.entries[i].folder { self.nodes[n as usize].scroll = 0 }
    }
    pub fn click(&mut self, n: u32) {
        if self.nodes[n as usize].kind == Kind::Toggle {
            let o = &self.nodes[n as usize];
            let (on, value) = (!o.on, o.get("cfgval").unwrap_or("1").to_string());
            self.nodes[n as usize].on = on;
            if let Some(a) = self.nodes[n as usize].attr { self.set_attr(a, if on { &value } else { "0" }) }
            self.fire(Obj::Node(n), "ontoggle", &[Val::bool(on)]);
        }
        self.fire(Obj::Node(n), "onleftclick", &[]);
        let o = &self.nodes[n as usize];
        let (action, param) = (o.or("action").to_uppercase(), o.or("param").to_string());
        self.act(&action, &param, n);
    }
    pub fn act(&mut self, action: &str, param: &str, n: u32) {
        let w = match action {
            "PREV" => Wish::Previous, "PLAY" => Wish::Play, "PAUSE" => Wish::Pause, "STOP" => Wish::Stop, "PLAYPAUSE" => if self.state.playing == Playing::Playing { Wish::Pause } else { Wish::Play }, "FULLSCREEN" => Wish::Full, "NEXT" => Wish::Next,
            "SONGS" => { self.browsing = false; if self.below != "pledit" { self.show("pledit") } self.changed = true; return }
            "EJECT" | "FILES" => { self.browsing = true; if self.below != "pledit" || self.views.len() < 2 { self.show("pledit") } Wish::Eject }
            "TOGGLE" => { let (now, main) = (self.window_of(&self.below.clone()), self.window_of("main")); match self.window_of(param) { Some(w) if Some(w) == main => {} Some(w) if Some(w) == now => self.show("pledit"), Some(w) => { let id = self.windows[w].id.clone(); self.show(&id) } None => self.complain(format!("no window {param}")) } return }
            "SWITCH" => { if let Some((w, _)) = self.window_with(n) { self.switch(w, param) } return }
            // the unit has one screen: nothing is closed or made small
            "CLOSE" => { if let Some((w, _)) = self.window_with(n) { if Some(w) != self.window_of("main") { self.show("pledit") } } return }
            "EQ_TOGGLE" => { self.state.eq_on = !self.state.eq_on; self.nodes[n as usize].on = self.state.eq_on; let v = Val::bool(self.state.eq_on); self.fire(Obj::System, "oneqchanged", &[v]); Wish::Equaliser }
            "COLORTHEMES_NEXT" | "COLORTHEMES_PREVIOUS" => { let all = self.skin.themes.len(); if all == 0 { return } let t = (self.skin.theme + if action.ends_with("NEXT") { 1 } else { all - 1 }) % all; self.skin.set_theme(t); self.changed = true; Wish::Theme(t) }
            _ => return,
        };
        self.wishes.push_back(w);
    }
    pub fn show(&mut self, id: &str) { self.below = id.into(); self.arrange() }
    pub fn switch(&mut self, w: usize, layout: &str) {
        let Some(i) = self.windows[w].layouts.iter().position(|l| self.nodes[*l as usize].id == layout.to_lowercase()) else { return };
        if self.windows[w].shown == i { return }
        self.cancel();
        self.windows[w].shown = i;
        self.arrange();
        let c = Obj::Node(self.windows[w].node);
        self.fire(c, "onswitchtolayout", &[Val::Obj(Obj::Node(self.windows[w].layouts[i]))]);
    }

    /* ---- time ---- */

    /// ms since the last call
    pub fn pass(&mut self, ms: u32) {
        self.now = self.now.wrapping_add(ms.min(1000));
        self.run_timers();
        self.move_goals();
        if self.touch.node.is_none() && self.now.wrapping_sub(self.measured) > 700 { self.measure() }
        let slow = self.now / 40 != self.tick;
        if !slow { return }
        self.tick = self.now / 40;
        let busy = self.state.playing == Playing::Playing;
        let dance = core::mem::replace(&mut self.bars, self.state.bars) != self.state.bars;
        for v in 0..self.views.len() {
            let w = &self.windows[self.views[v].window];
            let mut q = vec![w.layouts[w.shown]];
            while let Some(n) = q.pop() {
                let o = &self.nodes[n as usize];
                if !o.visible { continue }
                q.extend(&o.kids);
                match o.kind {
                    Kind::Vis if busy && dance => self.soil(n),
                    Kind::Text => {
                        let ticks = (yes(o.or("ticker")) || &*o.tag == "songticker") && o.other_text.is_empty();
                        let t = self.text_shown(n);
                        if t != o.seen {
                            let (font, size, colon) = (o.font.clone(), o.get("fontsize").map_or(14, number).clamp(5, 200), o.get("timecolonwidth").map_or(0, number));
                            let wide = ticks && self.text_width(&font, size, colon, &t) > self.rect(n).w;
                            let o = &mut self.nodes[n as usize];
                            (o.seen, o.wide, o.scroll) = (t, wide, 0);
                            self.soil(n)
                        } else if ticks && o.wide { self.nodes[n as usize].scroll += 1; self.soil(n) }
                    }
                    Kind::Slider => self.follow(n),
                    Kind::Toggle => if let Some(a) = o.attr { let on = { let v = self.things.value(a); if o.get("cfgval").is_some() { v == o.or("cfgval") } else { yes(v) } }; if on != o.on { self.nodes[n as usize].on = on; self.changed = true } }
                    Kind::Anim if o.runs && self.now.wrapping_sub(o.next) as i32 >= 0 => self.step(n),
                    _ => {}
                }
            }
        }
    }
    fn follow(&mut self, n: u32) {
        let o = &self.nodes[n as usize];
        if o.down { return }
        let s = &self.state;
        let pos = match &o.or("action").to_lowercase()[..] {
            "seek" => if s.length > 0 { s.at as f64 / s.length as f64 } else { 0.0 }, "volume" => s.volume as f64 / 255.0, "pan" => (s.balance + 127) as f64 / 254.0, "eq_preamp" => (s.preamp + 127) as f64 / 254.0,
            "eq_band" => (if o.or("param").eq_ignore_ascii_case("preamp") { s.preamp } else { s.bands[(number(o.or("param")) - 1).clamp(0, 9) as usize] } + 127) as f64 / 254.0,
            "" => match o.attr { Some(a) => number(self.things.value(a)) as f64 / self.high(n), None => return }, _ => return,
        }.clamp(0.0, 1.0);
        if (pos - o.pos).abs() * 400.0 < 1.0 { return }
        self.nodes[n as usize].pos = pos;
        self.soil(n);
        let p = Val::Int((pos * self.high(n) + 0.5) as i32);
        self.fire(Obj::Node(n), "onpostedposition", &[p]);
    }
    pub fn frames(&mut self, n: u32) -> i32 {
        let id = self.nodes[n as usize].or("image").to_string();
        let Some(p) = self.skin.picture(&id) else { return 1 };
        let (w, h) = self.natural(n);
        (if p.w > w { p.w / w.max(1) } else { p.h / h.max(1) }).max(1)
    }
    fn step(&mut self, n: u32) {
        let all = self.frames(n);
        let o = &mut self.nodes[n as usize];
        let last = if o.last < 0 { all - 1 } else { o.last.min(all - 1) };
        o.next = self.now.wrapping_add(o.delay);
        if o.frame == last {
            if yes(o.get("autoreplay").unwrap_or("1")) && yes(o.or("autoplay")) { o.frame = o.first } else { o.runs = false; self.fire(Obj::Node(n), "onstop", &[]); return }
        } else { o.frame += if last > o.frame { 1 } else { -1 } }
        self.soil(n);
        let f = Val::Int(self.nodes[n as usize].frame);
        self.fire(Obj::Node(n), "onframe", &[f]);
    }
    fn move_goals(&mut self) {
        for n in 0..self.nodes.len() {
            let g = self.nodes[n].goal;
            if !g.going { continue }
            // the speed is in seconds
            let t = (self.now.wrapping_sub(g.since) as f64 / (g.speed * 1000.0).max(1.0)).min(1.0);
            let mid = |from: i32, to: Option<i32>| to.map(|to| from + ((to - from) as f64 * t) as i32);
            let o = &mut self.nodes[n];
            if let Some(v) = mid(g.from[0], g.x) { o.at.x = v } if let Some(v) = mid(g.from[1], g.y) { o.at.y = v }
            if let Some(v) = mid(g.from[2], g.w) { o.at.w = v } if let Some(v) = mid(g.from[3], g.h) { o.at.h = v }
            if let Some(v) = mid(g.from[4], g.a) { o.alpha = v }
            self.changed = true;
            if t >= 1.0 { self.nodes[n].goal = Goal { speed: g.speed, ..Goal::default() }; self.fire(Obj::Node(n as u32), "ontargetreached", &[]); }
        }
    }
    /// The player has changed: scripts hear of it
    pub fn played(&mut self, what: Playing) {
        let was = core::mem::replace(&mut self.state.playing, what);
        self.changed = true;
        let e = match (was, what) { (a, b) if a == b => return, (Playing::Paused, Playing::Playing) => "onresume", (_, Playing::Playing) => "onplay", (_, Playing::Paused) => "onpause", _ => "onstop" };
        self.fire(Obj::System, e, &[]);
    }
    pub fn titled(&mut self, title: &str) { self.state.title = title.into(); self.changed = true; self.fire(Obj::System, "ontitlechange", &[Val::text(title)]); }
}

/// The place of a letter in a picture font: three lines
fn cell(c: char) -> (i32, i32) {
    let c = c.to_lowercase().next().unwrap_or(' ');
    let find = |s: &str| s.chars().position(|x| x == c).map(|i| i as i32);
    if let Some(i) = find("abcdefghijklmnopqrstuvwxyz\"@") { return (i, 0) }
    if let Some(i) = find("0123456789\u{2026}.:()-'!_+\\/[]^&%,=$#") { return (i, 1) }
    if let Some(i) = find("âöä?*") { return (i, 2) }
    (30, 0)
}
