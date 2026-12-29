// SPDX-License-Identifier: MIT
//! Runs a skin's scripts, and does what their functions ask for. A script comes from strangers: it can reach nothing but the skin's own objects and
//! the player's buttons, every run has an end, and what is not known here does nothing and is counted in `complaints`.
use alloc::{collections::BTreeMap, format, rc::Rc, string::{String, ToString}, vec::Vec};
use crate::{gui::{clock, Gui, Kind, Playing, Wish}, maki::{two, Code, Obj, Val}, skin::{number, yes}};

const STEPS: u32 = 400_000; // instructions in one run
const DEEPEST: u32 = 12;    // runs started by runs
const STACK: usize = 2000;

pub struct Program { pub code: Rc<Code>, pub vars: Vec<Val>, pub group: Option<u32>, pub param: String }
#[derive(Clone)] enum Slot { Var(u32), Val(Val) }

pub struct Timer { pub delay: u32, pub next: u32, pub runs: bool }
pub struct Attr { pub item: String, pub name: String, pub value: String }
/// What scripts make besides objects of the screen
#[derive(Default)] pub struct Things {
    pub timers: Vec<Timer>, pub lists: Vec<Vec<Val>>, pub maps: Vec<Option<Rc<crate::png::Image>>>, pub attrs: Vec<Attr>, pub items: Vec<String>,
    pub private: BTreeMap<String, String>, pub private_changed: bool, pub seed: u32, others: u32,
}
impl Things {
    pub fn attr(&mut self, item: &str, name: &str) -> u32 {
        let (item, name) = (item.trim().to_lowercase(), name.trim().to_lowercase());
        if let Some(i) = self.attrs.iter().position(|a| a.item == item && a.name == name) { return i as u32 }
        if self.attrs.len() > 2000 { return 0 }
        self.attrs.push(Attr { item, name, value: "0".into() });
        self.attrs.len() as u32 - 1
    }
    pub fn value(&self, a: u32) -> &str { self.attrs.get(a as usize).map_or("0", |a| &a.value) }
}

impl Gui {
    pub(crate) fn start(&mut self, code: Rc<Code>, group: u32, param: String) {
        if self.programs.len() > 300 { return }
        let mut vars: Vec<Val> = code.vars.iter().map(|v| v.first.clone()).collect();
        // the first variable is the system itself
        if let Some(i) = code.vars.iter().position(|v| v.class == "System") { vars[i] = Val::Obj(Obj::System) }
        // of these there is one each, and scripts have them from the start
        for (v, c) in vars.iter_mut().zip(&code.vars) { match c.class { "PlDir" | "PlEdit" => *v = Val::Obj(Obj::Playlist), "Config" | "WinampConfig" => *v = Val::Obj(Obj::Config), "Application" => *v = Val::Obj(Obj::App), _ => {} } }
        let group = (group != u32::MAX).then_some(group);
        self.programs.push(Program { code, vars, group, param });
        let p = self.programs.len() - 1;
        self.fire_in(p, Obj::System, "onscriptloaded", &[]);
        // the attributes that a tag of the skin's own was given
        if let Some(g) = group.filter(|g| self.nodes[*g as usize].own) {
            for (k, v) in self.nodes[g as usize].attrs.clone() { self.fire_in(p, Obj::System, "onsetxuiparam", &[Val::text(&k), Val::text(&v)]); }
        }
    }

    pub fn listens(&self, n: u32) -> bool {
        self.programs.iter().any(|p| p.code.bindings.iter().any(|b| matches!(&*p.code.methods[b.method as usize].name, "onleftbuttondown" | "onleftbuttonup" | "onleftclick" | "onleftbuttondblclk") && self.bound(p, b.var, Obj::Node(n))))
    }
    fn bound(&self, p: &Program, var: u32, o: Obj) -> bool {
        let is = |i: usize| matches!(p.vars[i], Val::Obj(x) if x == o);
        is(var as usize) || p.code.vars.iter().enumerate().any(|(i, v)| v.of == Some(var) && is(i))
    }
    /// Tells all scripts. The answer is that of the last one that listens
    pub fn fire(&mut self, o: Obj, event: &str, args: &[Val]) -> Option<Val> {
        let mut out = None;
        for p in 0..self.programs.len() { if let Some(v) = self.fire_in(p, o, event, args) { out = Some(v) } }
        out
    }
    fn fire_in(&mut self, p: usize, o: Obj, event: &str, args: &[Val]) -> Option<Val> {
        let q = &self.programs[p];
        let hits: Vec<(u32, u32)> = q.code.bindings.iter().filter(|b| &*q.code.methods[b.method as usize].name == event && self.bound(q, b.var, o)).map(|b| (b.var, b.at)).collect();
        let mut out = None;
        for (var, at) in hits {
            // of a class of objects: its variable is the one that this is about
            if self.programs[p].code.vars.iter().any(|v| v.of == Some(var)) { self.programs[p].vars[var as usize] = Val::Obj(o) }
            out = Some(self.run(p, at, args));
        }
        out
    }

    fn run(&mut self, p: usize, at: u32, args: &[Val]) -> Val {
        if self.deep >= DEEPEST { self.complain("scripts call each other without end".into()); return Val::Null }
        self.deep += 1;
        let code = self.programs[p].code.clone();
        let mut stack: Vec<Slot> = args.iter().rev().map(|a| Slot::Val(a.clone())).collect();
        let (mut calls, mut ip, mut left): (Vec<u32>, usize, u32) = (Vec::new(), at as usize, STEPS);
        macro_rules! read { ($s:expr) => { match $s { Some(Slot::Var(i)) => self.programs[p].vars[i as usize].clone(), Some(Slot::Val(v)) => v, None => Val::Null } } }
        macro_rules! store { ($i:expr, $v:expr) => {{ let k = code.vars[$i as usize].kind; let v = $v; self.programs[p].vars[$i as usize] = v.as_kind(k); }} }
        while let Some(op) = code.ops.get(ip) {
            left -= 1;
            if left == 0 || stack.len() > STACK { self.complain("a script was stopped: it did not end".into()); break }
            ip += 1;
            match op.code {
                1 => stack.push(Slot::Var(op.arg)),
                2 => { stack.pop(); }
                3 => { let v = read!(stack.pop()); store!(op.arg, v) }
                8..=13 | 64..=68 | 72 | 73 | 80 | 81 | 88 | 89 => { let a = read!(stack.pop()); let b = read!(stack.pop()); stack.push(Slot::Val(two(op.code, &b, &a))) }
                16 => if !read!(stack.pop()).yes() { ip = op.arg as usize },
                17 => if read!(stack.pop()).yes() { ip = op.arg as usize },
                18 => ip = op.arg as usize,
                24 | 112 => {
                    let m = &code.methods[op.arg as usize];
                    let Some(n) = m.args else { self.complain(format!("{}.{} is not known", m.class, m.name)); break };
                    let args: Vec<Val> = (0..n).map(|_| read!(stack.pop())).collect();
                    let v = match read!(stack.pop()) { Val::Obj(o) => self.call(p, o, &m.name, m.class, &args), _ => Val::Null };
                    stack.push(Slot::Val(v));
                }
                25 => { if calls.len() > 200 { break } calls.push(ip as u32); ip = op.arg as usize }
                33 => match calls.pop() { Some(i) => ip = i as usize, None => break },
                48 => { let v = read!(stack.pop()); if let Some(Slot::Var(i)) = stack.pop() { store!(i, v.clone()) } stack.push(Slot::Val(v)) }
                56..=59 => {
                    let by = if op.code % 2 == 0 { 1 } else { -1 };
                    let slot = stack.pop();
                    let was = read!(slot.clone());
                    let new = if let Val::Num(n) = was { Val::Num(n + by as f64) } else { Val::Int(was.int().wrapping_add(by)) };
                    if let Some(Slot::Var(i)) = slot { store!(i, new.clone()) }
                    stack.push(Slot::Val(if op.code < 58 { was } else { new }));
                }
                74 => { let a = read!(stack.pop()); stack.push(Slot::Val(Val::bool(!a.yes()))) }
                76 => { let a = read!(stack.pop()); stack.push(Slot::Val(if let Val::Num(n) = a { Val::Num(-n) } else { Val::Int(a.int().wrapping_neg()) })) }
                96 => { let o = self.create(code.classes[op.arg as usize]); stack.push(Slot::Val(Val::Obj(o))) }
                97 => { if let Val::Obj(Obj::Timer(t)) = read!(stack.pop()) { if let Some(t) = self.things.timers.get_mut(t as usize) { t.runs = false } } stack.push(Slot::Val(Val::Null)) }
                _ => {}
            }
        }
        self.deep -= 1;
        read!(stack.pop())
    }

    fn create(&mut self, class: &str) -> Obj {
        let t = &mut self.things;
        t.others += 1;
        match class {
            "Timer" if t.timers.len() < 1000 => { t.timers.push(Timer { delay: 1000, next: 0, runs: false }); Obj::Timer(t.timers.len() as u32 - 1) }
            "List" | "BitList" if t.lists.len() < 1000 => { t.lists.push(Vec::new()); Obj::List(t.lists.len() as u32 - 1) }
            "Map" if t.maps.len() < 1000 => { t.maps.push(None); Obj::Map(t.maps.len() as u32 - 1) }
            "PopupMenu" => Obj::Popup(t.others), "Region" => Obj::Region(t.others), _ => Obj::Other(t.others),
        }
    }

    pub(crate) fn run_timers(&mut self) {
        for i in 0..self.things.timers.len() {
            let t = &mut self.things.timers[i];
            if !t.runs || (self.now.wrapping_sub(t.next) as i32) < 0 { continue }
            t.next = self.now.wrapping_add(t.delay);
            self.fire(Obj::Timer(i as u32), "ontimer", &[]);
        }
    }
    pub(crate) fn tell_sizes(&mut self) {
        let mut all: Vec<u32> = Vec::new();
        for p in &self.programs { for b in &p.code.bindings { if &*p.code.methods[b.method as usize].name == "onresize" {
            for (i, v) in p.vars.iter().enumerate() { if let Val::Obj(Obj::Node(n)) = v { if (i as u32 == b.var || p.code.vars[i].of == Some(b.var)) && !all.contains(n) { all.push(*n) } } }
        } } }
        for n in all { let r = self.own_rect(n); self.fire(Obj::Node(n), "onresize", &[Val::Int(r.x), Val::Int(r.y), Val::Int(r.w), Val::Int(r.h)]); }
    }

    /// A setting that skins share with the player
    pub fn set_attr(&mut self, a: u32, v: &str) {
        let Some(t) = self.things.attrs.get_mut(a as usize) else { return };
        if t.value == v { return }
        t.value = v.into();
        let name = t.name.clone();
        match &name[..] { "shuffle" => self.wishes.push_back(Wish::Shuffle(yes(v))), "repeat" => self.wishes.push_back(Wish::Repeat(number(v))), "enable crossfading" => self.wishes.push_back(Wish::Crossfade(yes(v))), _ => {} }
        self.changed = true;
        self.fire(Obj::Attr(a), "ondatachanged", &[]);
    }

    /// As a script asks an object; for the tests
    pub fn ask(&mut self, n: u32, m: &str, a: &[Val]) { self.call(0, Obj::Node(n), m, "", a); }
    fn call(&mut self, p: usize, o: Obj, m: &str, class: &str, a: &[Val]) -> Val {
        let i = |k: usize| a.get(k).map_or(0, |v| v.int());
        let f = |k: usize| a.get(k).map_or(0.0, |v| v.num());
        let s = |k: usize| a.get(k).map_or(String::new(), |v| v.str());
        let out = match o {
            Obj::System => self.system(p, m, &i, &f, &s, a),
            Obj::Node(n) => self.object(n, m, &i, &f, &s, a),
            Obj::Timer(t) => { let now = self.now; self.things.timers.get_mut(t as usize).and_then(|t| Some(match m {
                "setdelay" => { t.delay = i(0).clamp(10, 1 << 30) as u32; Val::Null } "getdelay" => Val::Int(t.delay as i32),
                "start" => { t.runs = true; t.next = now.wrapping_add(t.delay); Val::Null } "stop" => { t.runs = false; Val::Null } "isrunning" => Val::bool(t.runs), "getskipped" => Val::Int(0), _ => return None,
            })) }
            Obj::List(l) => self.things.lists.get_mut(l as usize).and_then(|l| { let at = i(0).max(0) as usize; Some(match m {
                "additem" => { if l.len() < 10_000 { l.push(a[0].clone()) } Val::Int(l.len() as i32 - 1) } "removeitem" => { if at < l.len() { l.remove(at); } Val::Null } "enumitem" | "getitem" => l.get(at).cloned().unwrap_or(Val::Null),
                "finditem" => l.iter().position(|v| v.same(&a[0])).map_or(Val::Int(-1), |i| Val::Int(i as i32)), "getnumitems" | "getsize" => Val::Int(l.len() as i32), "removeall" => { l.clear(); Val::Null }
                "setitem" => { if at < l.len() { l[at] = a[1].clone() } Val::Null } "setsize" => { l.resize(at.min(10_000), Val::Int(0)); Val::Null } _ => return None,
            }) }),
            Obj::Map(k) => {
                if m == "loadmap" { let pic = self.skin.picture(&s(0)); if let Some(t) = self.things.maps.get_mut(k as usize) { *t = pic } return Val::Null }
                let map = self.things.maps.get(k as usize).cloned().flatten();
                let dot = map.as_ref().filter(|q| i(0) >= 0 && i(1) >= 0 && i(0) < q.w && i(1) < q.h).map(|q| q.dot(i(0), i(1)));
                match m { "getvalue" => Some(Val::Int(dot.map_or(0, |d| (d & 255).max(d >> 8 & 255).max(d >> 16 & 255) as i32))), "getargbvalue" => Some(Val::Int(dot.map_or(0, |d| (match i(2) { 0 => d >> 24, 1 => d, 2 => d >> 8, _ => d >> 16 } & 255) as i32))),
                    "inregion" => Some(Val::bool(dot.is_some_and(|d| d >> 24 > 0))), "getwidth" => Some(Val::Int(map.map_or(0, |q| q.w))), "getheight" => Some(Val::Int(map.map_or(0, |q| q.h))), _ => None }
            }
            Obj::Item(c) => match m { "getattribute" | "newattribute" => {
                let item = self.things.items.get(c as usize).cloned().unwrap_or_default();
                let new = self.things.attrs.len();
                let k = self.things.attr(&item, &s(0));
                if m == "newattribute" && k as usize >= new { self.things.attrs[k as usize].value = s(1) }
                Some(Val::Obj(Obj::Attr(k)))
            } "getname" | "getguid" => Some(Val::text(self.things.items.get(c as usize).map_or("", |c| c))), "getnumattributes" => Some(Val::Int(0)), _ => None },
            Obj::Attr(k) => match m { "getdata" => Some(Val::text(self.things.value(k))), "setdata" => { self.set_attr(k, &s(0)); Some(Val::Null) } "getattributename" => Some(Val::text(self.things.attrs.get(k as usize).map_or("", |a| &a.name))), _ => None },
            // menus have no place on this screen: nothing is chosen
            Obj::Popup(_) => Some(match m { "popatmouse" | "popatxy" => Val::Int(-1), _ => Val::Int(0) }),
            Obj::Playlist => match m { "getnumtracks" => Some(Val::Int(self.state.songs.len() as i32)), "getcurrentindex" => Some(Val::Int(self.state.current as i32)), "showcurrentlyplayingentry" | "showtrack" | "refresh" => Some(Val::Null), "gettitle" => Some(Val::text(self.state.songs.get(i(0).max(0) as usize).map_or("", |s| &s.title))), "playtrack" => { self.wishes.push_back(Wish::Song(i(0).max(0) as usize)); Some(Val::Null) } _ => None },
            Obj::Config => match m { "getitem" | "getitembyguid" | "newitem" | "getgroup" => { let n = if m == "newitem" { s(1) } else { s(0) }; Some(Val::Obj(self.config_item(&n))) } "getnumitems" => Some(Val::Int(0)), _ => None },
            Obj::Region(_) | Obj::App | Obj::Other(_) => None,
        };
        out.unwrap_or_else(|| { self.complain(format!("{class}.{m} does nothing")); Val::Null })
    }

    fn node_or_null(&self, n: Option<u32>) -> Option<Val> { Some(n.map_or(Val::Null, |n| Val::Obj(Obj::Node(n)))) }
    fn window_object(&self, id: &str) -> Option<Val> { self.node_or_null(self.window_of(id).map(|w| self.windows[w].node)) }

    fn system(&mut self, p: usize, m: &str, i: &dyn Fn(usize) -> i32, f: &dyn Fn(usize) -> f64, s: &dyn Fn(usize) -> String, a: &[Val]) -> Option<Val> {
        let st = &self.state;
        let text = |t: String| Some(Val::Str(t.into()));
        let int = |v: i32| Some(Val::Int(v));
        let done = Some(Val::Null);
        let cut = |t: &str, from: i32, n: i32| t.chars().skip(from.max(0) as usize).take(n.max(0) as usize).collect::<String>();
        match m {
            "getscriptgroup" => { let g = self.programs[p].group; self.node_or_null(g) }
            "getparam" => text(self.programs[p].param.clone()),
            "getcontainer" => self.window_object(&s(0)),
            "newdynamiccontainer" => self.window_object(&s(0)),
            "newgroup" => { let g = self.loose_group(&s(0)); self.node_or_null(g) }
            "getskinname" => text(self.skin.name.clone()), "getruntimeversion" => Some(Val::Num(5.66)), "getbuildnumber" => int(3516),
            "getplayitemlength" => int(st.length as i32), "getposition" => int(st.at as i32), "seekto" => { self.wishes.push_back(Wish::Seek(i(0).max(0) as u32)); done }
            "getstatus" => int(match st.playing { Playing::Stopped => 0, Playing::Playing => 1, Playing::Paused => -1 }),
            "play" => { self.wishes.push_back(Wish::Play); done } "pause" => { self.wishes.push_back(Wish::Pause); done } "stop" => { self.wishes.push_back(Wish::Stop); done }
            "next" => { self.wishes.push_back(Wish::Next); done } "previous" => { self.wishes.push_back(Wish::Previous); done } "eject" => { self.act("EJECT", "", 0); done }
            "getvolume" => int(st.volume),
            "setvolume" => { self.state.volume = i(0).clamp(0, 255); self.wishes.push_back(Wish::Volume(self.state.volume)); let v = Val::Int(self.state.volume); self.fire(Obj::System, "onvolumechanged", &[v]); done }
            "getleftvumeter" => int(st.loud[0] as i32), "getrightvumeter" => int(st.loud[1] as i32), "getvisband" => int(st.bars[(i(1).clamp(0, 74) * 20 / 75) as usize] as i32),
            "geteq" => int(st.eq_on as i32), "geteqband" => int(st.bands[i(0).clamp(0, 9) as usize]), "geteqpreamp" => int(st.preamp),
            "seteq" => { self.state.eq_on = i(0) != 0; self.wishes.push_back(Wish::Equaliser); self.fire(Obj::System, "oneqchanged", &[Val::Int(i(0))]); done }
            "seteqband" => { self.state.bands[i(0).clamp(0, 9) as usize] = i(1).clamp(-127, 127); self.wishes.push_back(Wish::Equaliser); self.fire(Obj::System, "oneqbandchanged", &[Val::Int(i(0)), Val::Int(i(1))]); done }
            "seteqpreamp" => { self.state.preamp = i(0).clamp(-127, 127); self.wishes.push_back(Wish::Equaliser); self.fire(Obj::System, "oneqpreampchanged", &[Val::Int(i(0))]); done }
            "getplayitemstring" | "getplayitemdisplaytitle" => text(st.title.clone()), "getsonginfotext" | "getdecodername" => text(st.info.clone()),
            "getplayitemmetadatastring" => text(match &s(0).to_lowercase()[..] { "title" => st.title.clone(), "length" => format!("{}", st.length), "bitrate" => format!("{}", st.kbps), "srate" => format!("{}", st.khz), _ => String::new() }),
            "getmetadatastring" | "getextfamily" | "getattribute" => text(String::new()),
            "getplaylistindex" => int(st.current as i32), "getplaylistlength" => int(st.songs.len() as i32),
            "integertostring" => text(format!("{}", i(0))), "stringtointeger" => int(number(&s(0))), "stringtofloat" => Some(Val::Num(s(0).trim().parse().unwrap_or(0.0))),
            "floattostring" => text(format!("{:.*}", i(1).clamp(0, 9) as usize, f(0))),
            "integertotime" => text(clock(i(0).max(0) as u32)), "integertolongtime" => { let t = i(0).max(0) / 1000; text(format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)) }
            "integer" => int(i(0)), "frac" => Some(Val::Num(f(0) - f(0) as i64 as f64)),
            "strlen" => int(s(0).chars().count() as i32), "strleft" => text(cut(&s(0), 0, i(1))), "strright" => { let t = s(0); let n = t.chars().count() as i32; text(cut(&t, n - i(1), i(1))) }
            "strmid" => text(cut(&s(0), i(1), i(2))), "strlower" => text(s(0).to_lowercase()), "strupper" => text(s(0).to_uppercase()),
            "strsearch" => { let (t, q) = (s(0), s(1)); int(t.to_lowercase().find(&q.to_lowercase()).map_or(-1, |b| t.to_lowercase()[..b].chars().count() as i32)) }
            "gettoken" => text(s(0).split(|c| s(1).contains(c)).nth(i(2).max(0) as usize).unwrap_or("").into()),
            "getpath" => text(s(0).rsplit_once(['/', '\\']).map_or("", |p| p.0).into()), "removepath" => text(s(0).rsplit(['/', '\\']).next().unwrap_or("").into()), "getextension" => text(s(0).rsplit_once('.').map_or("", |p| p.1).into()),
            "translate" | "urlencode" | "urldecode" => text(s(0)),
            "random" => { let t = &mut self.things; t.seed = t.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); int(if i(0) > 0 { ((t.seed >> 8) % i(0) as u32) as i32 } else { 0 }) }
            "sin" => Some(Val::Num(libm::sin(f(0)))), "cos" => Some(Val::Num(libm::cos(f(0)))), "tan" => Some(Val::Num(libm::tan(f(0)))), "asin" => Some(Val::Num(libm::asin(f(0)))), "acos" => Some(Val::Num(libm::acos(f(0)))), "atan" => Some(Val::Num(libm::atan(f(0)))), "atan2" => Some(Val::Num(libm::atan2(f(0), f(1)))),
            "sqrt" => Some(Val::Num(libm::sqrt(f(0)))), "sqr" => Some(Val::Num(f(0) * f(0))), "pow" => Some(Val::Num(libm::pow(f(0), f(1)))), "log10" => Some(Val::Num(libm::log10(f(0)))), "ln" => Some(Val::Num(libm::log(f(0)))),
            "gettimeofday" => int(self.now as i32), "gettickcount" => int(self.now as i32), "getdate" => int(0), "getdatehour" | "getdatemin" | "getdatesec" | "getdateday" | "getdatemonth" | "getdateyear" | "getdatedow" | "getdatedoy" | "getdatedst" => int(0),
            "getprivatestring" => { let k = self.private_key(&s(0), &s(1)); text(self.things.private.get(&k).cloned().unwrap_or(s(2))) }
            "getprivateint" => { let k = self.private_key(&s(0), &s(1)); int(self.things.private.get(&k).map_or(i(2), |v| number(v))) }
            "getpublicstring" => { let k = "public/".to_string() + &s(0); text(self.things.private.get(&k).cloned().unwrap_or(s(1))) } "getpublicint" => { let k = "public/".to_string() + &s(0); int(self.things.private.get(&k).map_or(i(1), |v| number(v))) }
            "setprivatestring" | "setprivateint" => { let k = self.private_key(&s(0), &s(1)); self.keep(k, s(2)); done }
            "setpublicstring" | "setpublicint" => { self.keep("public/".to_string() + &s(0), s(1)); done }
            "getviewportwidth" | "getviewportwidthfromguiobject" | "getmonitorwidth" | "getviewportwidthfrompoint" => int(768), "getviewportheight" | "getviewportheightfromguiobject" | "getmonitorheight" | "getviewportheightfrompoint" => int(1024),
            "getviewportleft" | "getviewporttop" | "getviewportleftfromguiobject" | "getviewporttopfromguiobject" | "getmonitorleft" | "getmonitortop" | "getcurappleft" | "getcurapptop" | "getmouseposx" | "getmouseposy" | "getcurappwidth" | "getcurappheight" => int(0),
            "isdesktopalphaavailable" | "istransparencyavailable" => int(1), "isminimized" | "isvideo" | "isvideofullscreen" | "iskeydown" | "isloading" | "isnamedwindowvisible" | "isappactive" | "hasvideosupport" | "isproversion" | "getcurrenttrackrating" => int(0),
            "windowmenu" | "systemmenu" | "messagebox" | "debugstring" | "navigateurl" | "navigateurlbrowser" | "showwindow" | "hidenamedwindow" | "hidewindow" | "activateapplication" | "restoreapplication" | "minimizeapplication" | "lockui" | "unlockui" | "setmenutransparency" | "setclipboardtext" => int(0),
            "triggeraction" => { if let Some(Val::Obj(Obj::Node(n))) = a.first() { let n = *n; self.act(&s(1).to_uppercase(), &s(2), n) } done }
            _ => None,
        }
    }
    fn private_key(&self, section: &str, item: &str) -> String { format!("{}/{}/{}", self.skin.name, section, item).to_lowercase() }
    fn keep(&mut self, k: String, v: String) { if self.things.private.len() < 1000 && v.len() < 1000 && k.len() < 300 { self.things.private.insert(k, v); self.things.private_changed = true } }

    fn object(&mut self, n: u32, m: &str, i: &dyn Fn(usize) -> i32, f: &dyn Fn(usize) -> f64, s: &dyn Fn(usize) -> String, a: &[Val]) -> Option<Val> {
        let int = |v: i32| Some(Val::Int(v));
        let done = Some(Val::Null);
        let long = |k: usize| crate::gui::far(i(k) as i64);
        let u = n as usize;
        let window = self.windows.iter().position(|w| w.node == n);
        let kind = self.nodes[u].kind;
        match m {
            "getid" => return Some(Val::text(&self.nodes[u].id)),
            "getlayout" => return Some(window.and_then(|w| self.windows[w].layouts.iter().find(|l| self.nodes[**l as usize].id == s(0).to_lowercase())).map_or(Val::Null, |l| Val::Obj(Obj::Node(*l)))),
            "getcurlayout" => return Some(window.map_or(Val::Null, |w| Val::Obj(Obj::Node(self.windows[w].layouts[self.windows[w].shown])))), "getnumlayouts" => return int(window.map_or(0, |w| self.windows[w].layouts.len() as i32)),
            "switchtolayout" => { if let Some(w) = window { self.switch(w, &s(0)) } return done }
            "getcontainer" => return Some(self.window_with(n).map_or(Val::Null, |w| Val::Obj(Obj::Node(self.windows[w.0].node)))),
            "getparentlayout" | "getlayoutparent" => return Some(self.window_with(n).map_or(Val::Null, |w| Val::Obj(Obj::Node(w.1)))),
            "findobject" | "getobject" => { let id = s(0).to_lowercase(); return Some(if self.nodes[u].id == id { Some(n) } else { self.find(n, &id) }.map_or(Val::Null, |n| Val::Obj(Obj::Node(n)))) }
            "getparent" => return Some(self.nodes[u].parent.map_or(Val::Null, |p| Val::Obj(Obj::Node(p)))), "gettopparent" => return Some(self.window_with(n).map_or(Val::Null, |w| Val::Obj(Obj::Node(w.1)))),
            "getnumchildren" | "getnumobjects" => return int(self.nodes[u].kids.len() as i32), "enumchildren" | "enumobject" => return Some(self.nodes[u].kids.get(i(0).max(0) as usize).map_or(Val::Null, |k| Val::Obj(Obj::Node(*k)))),
            "setxmlparam" => { self.set(n, &s(0), &s(1)); return done } "getxmlparam" => return Some(Val::text(self.nodes[u].get(&s(0).to_lowercase()).unwrap_or(""))),
            "init" => { if let Some(Val::Obj(Obj::Node(p))) = a.first() { if self.nodes[u].parent.is_none() && !self.inside(*p, n) { self.nodes[u].parent = Some(*p); self.nodes[*p as usize].kids.push(n); if self.deep < 8 { self.settle() } } } return done }
            "show" | "hide" => {
                let on = m == "show";
                // of a window: another one below the player, or the usual one again
                if let Some(w) = window { if self.windows[w].open != on && Some(w) != self.window_of("main") { let id = if on { self.windows[w].id.clone() } else { "pledit".into() }; self.show(&id) } return done }
                if self.nodes[u].visible != on { self.nodes[u].visible = on; self.changed = true; self.fire(Obj::Node(n), "onsetvisible", &[Val::bool(on)]); }
                return done
            }
            "close" => { if let Some(w) = window { if Some(w) != self.window_of("main") { self.show("pledit") } } return done }
            "toggle" => { return if window.is_some_and(|w| self.windows[w].open) { self.object(n, "hide", i, f, s, a) } else { self.object(n, "show", i, f, s, a) } }
            "isvisible" => return int(window.map_or(self.nodes[u].visible, |w| self.windows[w].open) as i32),
            "setalpha" => { let a = i(0).clamp(0, 255); if self.nodes[u].alpha != a { self.nodes[u].alpha = a; self.changed = true } return done } "getalpha" => return int(self.nodes[u].alpha),
            "setenabled" => { self.nodes[u].enabled = i(0) != 0; return done } "isenabled" => return int(self.nodes[u].enabled as i32),
            "getleft" | "getguix" if window.is_none() && kind != Kind::Layout => return if m == "getguix" { int(self.nodes[u].at.x) } else { int(self.own_rect(n).x) },
            "gettop" | "getguiy" if window.is_none() && kind != Kind::Layout => return if m == "getguiy" { int(self.nodes[u].at.y) } else { int(self.own_rect(n).y) },
            "getleft" | "gettop" | "getguix" | "getguiy" => return int(0),
            "getguiw" => return int(self.nodes[u].at.w), "getguih" => return int(self.nodes[u].at.h),
            "getwidth" => return int(self.own_rect(n).w), "getheight" => return int(self.own_rect(n).h),
            "getguirelatx" => return int((self.nodes[u].rel[0] != crate::gui::Rel::Fixed) as i32), "getguirelaty" => return int((self.nodes[u].rel[1] != crate::gui::Rel::Fixed) as i32), "getguirelatw" => return int((self.nodes[u].rel[2] != crate::gui::Rel::Fixed) as i32), "getguirelath" => return int((self.nodes[u].rel[3] != crate::gui::Rel::Fixed) as i32),
            "getautowidth" => return if kind == Kind::Text { let (t, font, size) = (self.text_shown(n), self.nodes[u].font.clone(), self.nodes[u].get("fontsize").map_or(14, number)); int(self.text_width(&font, size.clamp(5, 200), 0, &t)) } else { int(self.own_rect(n).w) }, "getautoheight" => return int(self.own_rect(n).h),
            // windows stay where the screen has room for them
            "resize" => { if kind != Kind::Layout && window.is_none() { let o = &mut self.nodes[u]; (o.at.x, o.at.y, o.at.w, o.at.h) = (long(0), long(1), long(2), long(3)); self.changed = true } return done }
            "clienttoscreenx" | "screentoclientx" | "clienttoscreeny" | "screentoclienty" | "clienttoscreenw" | "clienttoscreenh" | "screentoclientw" | "screentoclienth" => return int(i(0)),
            "settargetx" => { self.nodes[u].goal.x = Some(long(0)); return done } "settargety" => { self.nodes[u].goal.y = Some(long(0)); return done } "settargetw" => { self.nodes[u].goal.w = Some(long(0)); return done } "settargeth" => { self.nodes[u].goal.h = Some(long(0)); return done }
            "settargeta" => { self.nodes[u].goal.a = Some(i(0).clamp(0, 255)); return done } "settargetspeed" => { self.nodes[u].goal.speed = f(0).clamp(0.0, 60.0); return done }
            "gototarget" => { let now = self.now; let o = &mut self.nodes[u]; o.goal.from = [o.at.x, o.at.y, o.at.w, o.at.h, o.alpha]; o.goal.since = now; o.goal.going = true; return done }
            "canceltarget" => { self.nodes[u].goal.going = false; return done } "isgoingtotarget" => return int(self.nodes[u].goal.going as i32),
            "reversetarget" => return done,
            "leftclick" => { self.click(n); return done } "rightclick" => return done,
            "ismouseoverrect" | "ismouseover" => return int(0), "isactive" => return int(1),
            "bringtofront" | "bringtoback" => { if let Some(q) = self.nodes[u].parent { let k = &mut self.nodes[q as usize].kids; k.retain(|k| *k != n); if m == "bringtofront" { k.push(n) } else { k.insert(0, n) } self.changed = true } return done }
            "sendaction" | "triggeraction" => return int(self.fire(Obj::Node(n), "onaction", a).map_or(0, |v| v.int())),
            "onleftbuttondown" | "onleftbuttonup" | "onleftclick" | "onmousemove" | "onsetvisible" | "onresize" | "ontoggle" | "onaction" | "ontextchanged" => { self.fire(Obj::Node(n), m, a); return done }
            "setfocus" | "invalidate" | "refresh" | "snapadjust" | "setregionfrommap" | "setregion" | "beforeredock" | "redock" | "setdesktopalpha" | "init_" | "setmousewheel" | "lock" | "unlock" | "setredraw" | "enumsnap" | "setminimumsize" | "setmaximumsize" | "bringabove" | "bringbelow" => return done,
            "islayoutanimationsafe" | "istransparencysafe" => return int(1), "getscale" => return Some(Val::Num(1.0)), "setscale" | "getsnapadjustbottom" | "getsnapadjusttop" | "getsnapadjustleft" | "getsnapadjustright" | "isdynamic" => return int(0),
            _ => {}
        }
        match (kind, m) {
            (Kind::Text, "settext") => { let was = self.text_shown(n); let t = s(0); self.nodes[u].other_text.clear(); self.set(n, "text", &t); if was != t { self.fire(Obj::Node(n), "ontextchanged", &[Val::text(&t)]); } done }
            (Kind::Text, "gettext") => Some(Val::Str(self.text_shown(n).into())), (Kind::Text, "getdisplayedtext") => Some(Val::Str(self.text_shown(n).into())),
            (Kind::Text, "setalternatetext") => { self.nodes[u].other_text = s(0); done } (Kind::Text, "gettextwidth") => { let t = self.text_shown(n); let (font, size) = (self.nodes[u].font.clone(), self.nodes[u].get("fontsize").map_or(14, number)); int(self.text_width(&font, size.clamp(5, 200), 0, &t)) }
            (Kind::Slider, "getposition") => int((self.nodes[u].pos * self.high(n) + 0.5) as i32), (Kind::Slider, "setposition") => { let p = (i(0) as f64 / self.high(n)).clamp(0.0, 1.0); self.move_slider(n, p, false); done }
            (Kind::Toggle | Kind::Button, "getactivated") => int(self.nodes[u].on as i32), (Kind::Toggle, "getcurcfgval") => { let v = self.nodes[u].attr.map_or(0, |a| number(self.things.value(a))); int(v) }
            (Kind::Toggle | Kind::Button, "setactivated" | "setactivatednocallback") => { let on = i(0) != 0; if self.nodes[u].on != on { self.nodes[u].on = on; self.changed = true; if m == "setactivated" { self.fire(Obj::Node(n), "onactivate", &[Val::bool(on)]); } } done }
            (Kind::Anim | Kind::Layer, _) => match m {
                "gotoframe" => { let last = self.frames(n) - 1; let f = i(0).clamp(0, last); if self.nodes[u].frame != f { self.nodes[u].frame = f; self.soil(n) } done } "getcurframe" => int(self.nodes[u].frame), "getlength" => int(self.frames(n)),
                "setspeed" => { self.nodes[u].delay = i(0).clamp(10, 60_000) as u32; done } "setstartframe" => { self.nodes[u].first = i(0).max(0); done } "setendframe" => { self.nodes[u].last = i(0); done }
                "setautoreplay" => { self.set(n, "autoreplay", &s(0)); done } "play" => { let now = self.now; let o = &mut self.nodes[u]; o.frame = o.first; o.runs = true; o.next = now.wrapping_add(o.delay); done }
                "pause" => { self.nodes[u].runs = false; done } "stop" => { let o = &mut self.nodes[u]; let was = o.runs; o.runs = false; if was { self.fire(Obj::Node(n), "onstop", &[]); } done }
                "isplaying" => int(self.nodes[u].runs as i32), "isstopped" | "ispaused" => int(!self.nodes[u].runs as i32), "getstartframe" => int(self.nodes[u].first), "getendframe" => int(self.nodes[u].last), "isinvalid" => { let id = self.nodes[u].get("image").unwrap_or("").to_string(); int(self.skin.picture(&id).is_none() as i32) }
                _ if m.starts_with("fx_") => done, _ => None,
            },
            (Kind::Vis, "setmode" | "nextmode") => done, (Kind::Vis, "getmode") => int(1),
            (_, "newgroup") => { let g = self.loose_group(&s(0)); self.node_or_null(g) }
            _ => None,
        }
    }
    fn inside(&self, mut n: u32, of: u32) -> bool { for _ in 0..100 { if n == of { return true } match self.nodes[n as usize].parent { Some(p) => n = p, None => return false } } true }

    fn config_item(&mut self, name: &str) -> Obj {
        let (n, t) = (name.trim().to_lowercase(), &mut self.things);
        let i = t.items.iter().position(|x| *x == n).unwrap_or_else(|| { if t.items.len() < 1000 { t.items.push(n) } t.items.len() - 1 });
        Obj::Item(i as u32)
    }
}
