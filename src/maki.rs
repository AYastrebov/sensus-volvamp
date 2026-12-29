// SPDX-License-Identifier: MIT
//! A skin's compiled script: the file format and the arithmetic. What the functions do is in script.rs.
//! The format as described in Webamp Modern's maki-bytecode.md (MIT, Jordan Eldredge; THIRD-PARTY.md); written anew. The bytes come from strangers.
use alloc::{format, rc::Rc, string::{String, ToString}, vec::Vec};
use crate::names;

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Obj { System, Node(u32), Timer(u32), List(u32), Map(u32), Popup(u32), Item(u32), Attr(u32), Region(u32), Playlist, Config, App, Other(u32) }
#[derive(Clone, Debug)] pub enum Val { Null, Int(i32), Num(f64), Str(Rc<str>), Obj(Obj) }
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Kind { Int, Num, Bool, Str, Obj }

impl Val {
    pub fn text(s: &str) -> Val { Val::Str(s.into()) }
    pub fn bool(b: bool) -> Val { Val::Int(b as i32) }
    pub fn int(&self) -> i32 { match self { Val::Int(i) => *i, Val::Num(n) => *n as i32, Val::Str(s) => s.trim().parse().unwrap_or(0), Val::Null => 0, Val::Obj(_) => 1 } }
    pub fn num(&self) -> f64 { match self { Val::Num(n) => *n, Val::Str(s) => s.trim().parse().unwrap_or(0.0), v => v.int() as f64 } }
    pub fn yes(&self) -> bool { match self { Val::Null => false, Val::Int(i) => *i != 0, Val::Num(n) => *n != 0.0, Val::Str(s) => !s.is_empty(), Val::Obj(_) => true } }
    pub fn str(&self) -> String { match self { Val::Str(s) => s.to_string(), Val::Int(i) => format!("{i}"), Val::Num(n) => format!("{n}"), _ => String::new() } }
    pub fn as_kind(self, k: Kind) -> Val { match (k, &self) {
        (Kind::Int, Val::Int(_)) | (Kind::Num, Val::Num(_)) | (Kind::Str, Val::Str(_)) | (Kind::Obj, Val::Obj(_)) => self,
        (Kind::Int, _) => Val::Int(self.int()), (Kind::Bool, _) => Val::Int(self.yes() as i32), (Kind::Num, _) => Val::Num(self.num()),
        (Kind::Str, _) => Val::Str(self.str().into()), (Kind::Obj, _) => Val::Null,
    } }
    pub fn same(&self, o: &Val) -> bool { match (self, o) {
        (Val::Str(a), Val::Str(b)) => a.eq_ignore_ascii_case(b),
        (Val::Obj(a), Val::Obj(b)) => a == b,
        (Val::Null, Val::Null) => true,
        // NULL is the number 0 in scripts
        (Val::Obj(_), _) | (_, Val::Obj(_)) => false,
        (Val::Str(s), Val::Null) | (Val::Null, Val::Str(s)) => s.is_empty(),
        _ => self.num() == o.num(),
    } }
}

#[derive(Clone)] pub struct Method { pub name: Rc<str>, pub class: &'static str, pub args: Option<u8> }
#[derive(Clone)] pub struct Var { pub kind: Kind, pub class: &'static str, pub first: Val, /** the variable that is its class, if the script has classes of its own */ pub of: Option<u32> }
pub struct Binding { pub var: u32, pub method: u32, pub at: u32 }
pub struct Op { pub code: u8, pub arg: u32 }
pub struct Code { pub classes: Vec<&'static str>, pub methods: Vec<Method>, pub vars: Vec<Var>, pub bindings: Vec<Binding>, pub ops: Vec<Op> }

/// The first number of a class's identifier is enough to tell them apart
const CLASSES: [(u32, &str); 54] = [
    (0x51654971, "Object"), (0xD6F50F64, "System"), (0xE90DC47B, "Container"), (0x00C074A0, "Wac"), (0xB2023AB5, "List"), (0x87C65778, "BitList"), (0x38603665, "Map"),
    (0xF4787AF4, "PopupMenu"), (0x3A370C02, "Region"), (0x5D0C5BB6, "Timer"), (0xA5376FA1, "FeedWatcher"), (0x4EE3E199, "GuiObject"), (0x45BE95E5, "Group"),
    (0x60906D4E, "Layout"), (0x403ABCC0, "WindowHolder"), (0x97AA3E4D, "ComponentBucket"), (0x64E4BBFA, "Edit"), (0x62B65E3F, "Slider"), (0xCE4F97BE, "Vis"),
    (0xA8C2200D, "Browser"), (0x8D1EBA38, "EqVis"), (0x0F08C940, "Status"), (0xEFAA8672, "Text"), (0x7DFD3244, "Title"), (0x5AB9FA15, "Layer"), (0x698EDDCD, "Button"),
    (0x6B64CD27, "AnimatedLayer"), (0x6DCB05E4, "AlbumArtLayer"), (0xB4DCCFFF, "ToggleButton"), (0x01E28CE1, "GroupList"), (0x80F0F8BD, "CfgGroup"), (0xCDCB785D, "QueryList"),
    (0x9B2E341B, "MouseRedir"), (0x36D59B71, "DropDownList"), (0x7FD5F210, "LayoutStatus"), (0xB5BAA535, "TabSheet"), (0x6129FEC1, "GuiList"), (0xD59514F7, "GuiTree"),
    (0x9B3B4B82, "TreeItem"), (0x1D8631C8, "MenuButton"), (0xC7ED3199, "CheckBox"), (0x2D2D1376, "Form"), (0xE2BBC14D, "Frame"), (0x73C00594, "Menu"), (0x345BEEBC, "PlEdit"),
    (0x61A7ABAD, "PlDir"), (0x593DBA22, "Config"), (0xD4030282, "ConfigItem"), (0x24DEC283, "ConfigAttribute"), (0xB8E867B0, "Application"), (0xB2AD3F2B, "WinampConfig"),
    (0xFC17844E, "WinampConfigGroup"), (0x836F8B2E, "File"), (0x417FFB69, "XmlDoc"),
];

struct Reader<'a>(&'a [u8], usize);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> { let b = self.0.get(self.1..self.1.checked_add(n)?)?; self.1 += n; Some(b) }
    fn u8(&mut self) -> Option<u8> { Some(self.take(1)?[0]) }
    fn u16(&mut self) -> Option<u16> { Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?)) }
    fn u32(&mut self) -> Option<u32> { Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?)) }
    /// How many follow: never more than there are bytes for
    fn count(&mut self, each: usize) -> Option<usize> { let n = self.u32()? as usize; (n <= (self.0.len() - self.1) / each).then_some(n) }
    fn text(&mut self) -> Option<String> { let n = self.u16()? as usize; Some(crate::xml::text_of(self.take(n)?)) }
}

/// 0 nothing follows, 1 a place in the code, 2 a number of a table
fn follows(code: u8) -> Option<u8> { Some(match code { 1 | 3 | 24 | 96 | 112 => 2, 16 | 17 | 18 | 25 => 1, 0 | 2 | 8..=13 | 33 | 40 | 48 | 56..=59 | 64..=68 | 72..=74 | 76 | 80 | 81 | 88 | 89 | 97 => 0, _ => return None }) }

pub fn args_of(name: &str, class: &str) -> Option<u8> {
    if let Ok(i) = names::ARGS.binary_search_by(|e| e.0.cmp(name)) { return Some(names::ARGS[i].1) }
    let mut all = names::BY_CLASS.iter().filter(|e| e.0 == name);
    all.clone().find(|e| e.1 == class).or_else(|| all.next()).map(|e| e.2)
}

pub fn parse(b: &[u8]) -> Option<Code> {
    let mut r = Reader(b, 0);
    if r.take(2)? != b"FG" { return None }
    r.u16()?;
    let version = r.u32()?;
    let mut classes = Vec::new();
    for _ in 0..r.count(16)? { let id = r.u32()?; r.take(12)?; classes.push(CLASSES.iter().find(|c| c.0 == id).map_or("?", |c| c.1)) }
    let mut methods = Vec::new();
    for _ in 0..r.count(6)? {
        let class = *classes.get((r.u16()? & 0xff) as usize)?;
        r.u16()?;
        let name = r.text()?.to_lowercase();
        let args = args_of(&name, class);
        methods.push(Method { name: name.into(), class, args });
    }
    let mut vars: Vec<Var> = Vec::new();
    for _ in 0..r.count(13)? {
        let (kind, object, sub, low, high) = (r.u8()?, r.u8()?, r.u16()?, r.u16()?, r.u16()?);
        r.take(5)?;
        if version > 22 { r.u8()?; }
        let bits = (high as u32) << 16 | low as u32;
        vars.push(if sub != 0 { Var { kind: Kind::Obj, class: vars.get(kind as usize)?.class, first: Val::Null, of: Some(kind as u32) } }
            else if object != 0 { Var { kind: Kind::Obj, class: classes.get(kind as usize)?, first: Val::Null, of: None } }
            else { let (kind, first) = match kind {
                2 => (Kind::Int, Val::Int(bits as i32)), 3 | 4 => (Kind::Num, Val::Num(f32::from_bits(bits) as f64)), 5 => (Kind::Bool, Val::Int((low != 0) as i32)), 6 => (Kind::Str, Val::Str("".into())), _ => return None,
            }; Var { kind, class: "", first, of: None } });
    }
    for _ in 0..r.count(6)? { let i = r.u32()? as usize; let t = r.text()?; let v = vars.get_mut(i)?; v.first = Val::Str(t.into()); v.kind = Kind::Str }
    let mut bindings = Vec::new();
    for _ in 0..r.count(12)? { let b = Binding { var: r.u32()?, method: r.u32()?, at: r.u32()? }; if b.var as usize >= vars.len() || b.method as usize >= methods.len() { return None } bindings.push(b) }
    let n = r.count(1)?;
    let start = r.1;
    let (mut ops, mut places): (Vec<Op>, Vec<u32>) = (Vec::new(), Vec::new());
    while r.1 < start + n {
        let at = (r.1 - start) as u32;
        let code = r.u8()?;
        let what = follows(code)?;
        let mut arg = 0;
        if what > 0 {
            arg = r.u32()?;
            if what == 1 { arg = arg.wrapping_add(5).wrapping_add(at) }
            if r.0.get(r.1..r.1 + 4).is_some_and(|b| r.1 + 4 <= start + n && b[1..] == [0, 255, 255] && b[0] < 16) { r.u32()?; }
            if code == 112 { r.u8()?; }
        }
        let limit = match code { 1 | 3 => vars.len(), 24 | 112 => methods.len(), 96 => classes.len(), _ => usize::MAX };
        if arg as usize >= limit { return None }
        places.push(at);
        ops.push(Op { code, arg });
    }
    // places in bytes become numbers of instructions; one that is none ends the function
    let end = ops.len() as u32;
    let find = |b: u32| places.binary_search(&b).map_or(end, |i| i as u32);
    for o in &mut ops { if follows(o.code) == Some(1) { o.arg = find(o.arg) } }
    for b in &mut bindings { b.at = find(b.at) }
    Some(Code { classes, methods, vars, bindings, ops })
}

/// The instructions that take two values: b came first
pub fn two(code: u8, b: &Val, a: &Val) -> Val {
    let whole = matches!((a, b), (Val::Int(_) | Val::Null, Val::Int(_) | Val::Null));
    let order = || match (a, b) { (Val::Str(a), Val::Str(b)) => b.cmp(a), _ => b.num().partial_cmp(&a.num()).unwrap_or(core::cmp::Ordering::Equal) };
    match code {
        8 => Val::bool(a.same(b)), 9 => Val::bool(!a.same(b)),
        10 => Val::bool(order().is_gt()), 11 => Val::bool(order().is_ge()), 12 => Val::bool(order().is_lt()), 13 => Val::bool(order().is_le()),
        64 if matches!(a, Val::Str(_)) || matches!(b, Val::Str(_)) => { let s = b.str() + &a.str(); if s.len() > 65536 { Val::Null } else { Val::Str(s.into()) } }
        64 if whole => Val::Int(b.int().wrapping_add(a.int())), 64 => Val::Num(b.num() + a.num()),
        65 if whole => Val::Int(b.int().wrapping_sub(a.int())), 65 => Val::Num(b.num() - a.num()),
        66 if whole => Val::Int(b.int().wrapping_mul(a.int())), 66 => Val::Num(b.num() * a.num()),
        67 => Val::Num(if a.num() == 0.0 { 0.0 } else { b.num() / a.num() }),
        68 => Val::Int(b.int().checked_rem(a.int()).unwrap_or(0)),
        72 => Val::Int(b.int() & a.int()), 73 => Val::Int(b.int() | a.int()),
        80 => Val::bool(b.yes() && a.yes()), 81 => Val::bool(b.yes() || a.yes()),
        88 => Val::Int(b.int().wrapping_shl(a.int() as u32)), _ => Val::Int(b.int().wrapping_shr(a.int() as u32)),
    }
}
