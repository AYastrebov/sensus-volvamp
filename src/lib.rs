// SPDX-License-Identifier: MIT
//! Between the unit and the parts of VolvAmp: the skin (gui.rs and what it uses), the player on its own thread (player.rs), the disk.
//! The moments of the app are those of the kit's crate `sensus`, all on Qt's thread; what the page tells waits there for the next beat.
#![no_std]
extern crate alloc;
mod copies; mod cover; mod disk; mod flac; #[allow(dead_code)] mod gui; #[allow(dead_code)] mod maki; mod names; mod paint; mod player; mod png; #[allow(dead_code)] mod script; #[allow(dead_code)] mod skin; mod song; mod source; mod tags; mod tone; #[allow(dead_code)] mod wal; mod wav; mod xml;

use alloc::{collections::VecDeque, format, string::{String, ToString}, vec, vec::Vec};
use core::{fmt::Write, mem::take, sync::atomic::Ordering::{Acquire, Relaxed}};
use gui::{Act, Entry, Gui, Playing, Song, Where, Wish};
use player::Order;
use sensus::{log, now, page, unit::{self, News}};

extern "C" { fn font_open(size: *mut u32) -> *const u8; fn font_good();
    fn screen_load() -> i32;
    fn screen_view(n: i32, picture: *const u32, w: i32, h: i32, part: *const i32, place: *const i32);
    fn screen_place(n: i32, place: *const i32);
}
sensus::app! { App, "amp", app_touch(what, x, y) => touched, app_key(key) => keyed }

const SONGS: usize = copies::MOST;
const SKIN: usize = 24 << 20;
const OWN: &str = "VolvAmp's own skin";

#[derive(Clone)] struct Track { path: String, title: String, known: bool }
struct App {
    gui: Option<Gui>, loading: bool, base: String, tracks: Vec<Track>, current: usize, id: u32, wanted: Playing, resume: u32, failures: usize,
    /// "" is the list of the sticks
    folder: String, files: Vec<disk::Item>, sticks: usize, listing: bool, reading: bool,
    shuffle: bool, repeat: i32, seed: u32, theme: usize, eq: tone::Setting, eq_sent: Option<tone::Setting>,
    touches: VecDeque<(i32, i32, i32)>, keys: VecDeque<i32>, at: u32, beat: u32, new_since: u32, dirty: bool,
    /// since when Qt owes a frame, or 0: the next picture waits for it, or a slow unit would never show one
    owed: u32,
    /// where the tile was when Qt was last asked to draw
    tile_at: (i32, i32),
    /// what is being read, or was, for the driver display: the song's path; and how many covers were written
    telling: bool, told: String, covers: u32,
    /// milliseconds of music since the app started. After five seconds the song is known to be harmless
    sounded: u32,
    /// it played when it was closed, as the unit does when the driver chooses the radio: the seconds left in which it goes on once its file is there
    going_on: u32,
    /// the songs that are being copied to the unit; the row whose Delete was tapped, and when; the files have changed and are to be read again
    copying: Option<unit::Task>, sure: Option<(usize, u32)>, deleting: bool, stale: bool,
}
const HARMLESS: u32 = 5000;
/// A skin is made on another thread and handed over whole: nothing of it stays behind, so its counted pointers are never shared
struct Moved(Gui);
unsafe impl Send for Moved {}

fn ends(name: &str, with: &[&str]) -> bool { let n = name.to_lowercase(); with.iter().any(|w| n.ends_with(w)) }
fn is_song(n: &str) -> bool { ends(n, &[".mp3", ".flac", ".wav"]) }
/// The song that comes with the app: the list of a first start, and always to be found beside the sticks
fn demo() -> String { String::from_utf16_lossy(&page::folder()) + "qml\\demo.mp3" }
const DEMO: &str = "Demo song";
const MUSIC: &str = "Music on the unit";
fn bare(path: &str) -> String { let n = path.rsplit('\\').next().unwrap_or(path); n.rsplit_once('.').map_or(n, |n| n.0).into() }

impl sensus::App for App {
    fn start() -> App {
        unsafe { screen_load(); }
        let now = now();
        let mut a = App {
            gui: None, loading: false, base: String::from_utf16_lossy(&sensus::disk::own()), tracks: Vec::new(), current: 0, id: 0, wanted: Playing::Stopped, resume: 0, failures: 0, folder: String::new(), files: Vec::new(), sticks: 0, listing: false, reading: false,
            shuffle: false, repeat: 0, seed: now | 1, theme: 0, eq: tone::Setting { volume: 200, balance: 0, on: false, preamp: 0, bands: [0; 10] }, eq_sent: None,
            touches: VecDeque::new(), keys: VecDeque::new(), at: now, beat: 0, new_since: 0, dirty: false, owed: 0, tile_at: (0, 0), telling: false, told: String::new(), covers: 0, sounded: 0, going_on: 0,
            copying: None, sure: None, deleting: false, stale: false,
        };
        // what an end in the middle of a copy has left
        disk::delete(&a.data("copying"));
        a.restore();
        // before anything of it is played: a song that ends the app does not begin by itself again
        if a.going_on > 0 { a.keep(); unit::flush() }
        if !player::start() { log("no thread for the music") }
        // a skin that ended the app twice while it was new is not opened again
        let trying = a.data("trying-skin");
        if disk::head(&trying, 9).map_or(0, |b| b.len()) >= 2 { log("the skin has ended the app twice: back to the own one"); disk::delete(&a.data("skin.wal")); disk::delete(&trying) }
        a.wear(None);
        a
    }
    fn shown(&mut self, shown: bool) { if !shown { self.keep() } else if let Some(g) = &mut self.gui { g.changed = true } }
    fn end(&mut self) {
        self.keep();
        if let Some(t) = &self.copying { t.stop() }
        disk::delete(&self.data("trying-skin"));
        // now, for the unit may not wait until the music is silent
        unit::flush();
        player::order(Order::Quit);
        log(if sensus::wait(|| player::GONE.load(Acquire)) { "closed" } else { "closed, but the music did not end in time" });
    }
    fn beat(&mut self) {
        let now = now();
        let passed = now.wrapping_sub(take(&mut self.at));
        self.at = now;
        self.beat = self.beat.wrapping_add(1);
        for k in take(&mut self.keys) {
            // the buttons beside the knob and on the wheel, by Qt's numbers
            match k { 0x0100_0080 => self.wish(if self.wanted == Playing::Playing && !self.taken() { Wish::Pause } else { Wish::Play }), 0x0100_0085 => self.wish(Wish::Pause), 0x0100_0086 => self.wish(if self.wanted == Playing::Playing && !self.taken() { Wish::Pause } else { Wish::Play }), 0x0100_0083 => self.wish(Wish::Next), 0x0100_0082 => self.wish(Wish::Previous), 0x0100_0081 => self.wish(Wish::Stop), _ => {} }
        }
        self.follow_player(passed);
        if self.sure.is_some_and(|s| now.wrapping_sub(s.1) > 4000) { self.sure = None; self.show_files() }
        let shown = page::shown();
        let p = page::place();
        if let Some(g) = &mut self.gui {
            if shown && p.w > 0 && p.h > 0 {
                g.resize(p.w, p.h, p.state != 4);
                let moved = self.tile_at != (p.x, p.y);
                for (what, x, y) in take(&mut self.touches) { let (x, y) = (x - p.x, y - p.y); match what { 0 => g.press(x, y), 1 => g.drag(x, y), 2 => { g.drag(x, y); g.release() } _ => g.cancel() } }
                g.pass(passed);
                if self.owed == 0 || now.wrapping_sub(self.owed) > 500 { g.draw() }
                // a picture that Qt has not come for yet waits with the next one
                if (g.views.iter().any(|v| v.fresh) || moved) && (self.owed == 0 || now.wrapping_sub(self.owed) > 500) {
                    self.owed = now | 1;
                    self.tile_at = (p.x, p.y);
                    page::redraw();
                    // ten seconds on the screen without an end: the skin is good
                    if self.new_since > 0 { self.new_since += 1; if self.new_since == 100 { self.new_since = 0; disk::delete(&format!("{}trying-skin", self.base)) } }
                }
            } else { self.touches.clear() }
        }
        let wishes: Vec<Wish> = self.gui.as_mut().map_or(Vec::new(), |g| g.wishes.drain(..).collect());
        for w in wishes { self.wish(w) }
        if self.wanted != Playing::Stopped { self.tell() }
        if self.eq_sent != Some(self.eq) { self.eq_sent = Some(self.eq); player::order(Order::Tone(self.eq)) }
        if self.beat % 50 == 0 {
            let s = disk::sticks();
            let gone = !self.folder.is_empty() && !self.unit_open() && !s.iter().any(|s| s == copies::stick(&self.folder));
            if s.len() != self.sticks { self.sticks = s.len(); self.stale |= self.folder.is_empty() }
            if gone { self.look(String::new()) } else if take(&mut self.stale) { self.stale = self.listing; let f = self.folder.clone(); self.look(f) }
            self.read_tags();
            if self.going_on > 0 {
                self.going_on -= 1;
                // a stick may need some seconds after the start of the car
                if self.tracks.get(self.current).is_some_and(|t| disk::File::open(&t.path).is_some()) { log("goes on where it was closed"); self.play(self.current, self.resume, false) }
            }
            if self.dirty { self.keep() }
        }
    }
}
#[no_mangle] pub extern "C" fn on_frame() { App::try_with(|a| a.owed = 0); }
/// Qt draws: the new pictures, for this moment only. The next tap may put other windows in their place and free them
#[no_mangle] pub extern "C" fn skin_views() {
    App::try_with(|a| {
        let p = page::place();
        let Some(g) = &mut a.gui else { return };
        if !g.views.iter().any(|v| v.fresh) {
            // the unit may have moved the tile. Windows that are not drawn yet have to wait
            for (i, v) in g.views.iter().enumerate().take(2) { if v.given { unsafe { screen_place(i as i32, [v.place.x + p.x, v.place.y + p.y, v.place.w, v.place.h].as_ptr()) } } }
            return
        }
        for i in 0..2 {
            match g.views.get_mut(i) {
                Some(v) => { let (a, b, k) = (v.part, v.place, v.picture.k); (v.fresh, v.given) = (false, true); unsafe { screen_view(i as i32, v.picture.px.as_ptr(), v.w * k, v.h * k, [a.x * k, a.y * k, a.w * k, a.h * k].as_ptr(), [b.x + p.x, b.y + p.y, b.w, b.h].as_ptr()) } }
                None => unsafe { screen_view(i as i32, core::ptr::null(), 0, 0, [0; 4].as_ptr(), [0; 4].as_ptr()) },
            }
        }
    });
}

impl App {
    fn touched(&mut self, what: i32, x: i32, y: i32) { if self.touches.len() < 200 { self.touches.push_back((what, x, y)) } }
    fn keyed(&mut self, key: i32) { self.keys.push_back(key) }
    fn data(&self, name: &str) -> String { format!("{}{name}", self.base) }

    /* ---- what is kept ---- */

    fn restore(&mut self) {
        let Some(b) = unit::load("state") else { return self.tracks.push(Track { path: demo(), title: DEMO.into(), known: false }) };
        for l in String::from_utf8_lossy(&b).lines() {
            let mut f = l.split('\t');
            let (what, v) = (f.next().unwrap_or(""), f.next().unwrap_or(""));
            let n = v.parse::<i32>().unwrap_or(0);
            match what {
                "volume" => self.eq.volume = n.clamp(0, 255), "balance" => self.eq.balance = n.clamp(-127, 127), "eq" => self.eq.on = n != 0, "preamp" => self.eq.preamp = n.clamp(-127, 127),
                "bands" => for (b, v) in self.eq.bands.iter_mut().zip(v.split(' ')) { *b = v.parse().unwrap_or(0).clamp(-127, 127) },
                "playing" => self.going_on = if n != 0 { 60 } else { 0 }, "shuffle" => self.shuffle = n != 0, "repeat" => self.repeat = n, "theme" => self.theme = n.max(0) as usize, "current" => self.current = n.max(0) as usize, "at" => self.resume = n.max(0) as u32,
                "song" if !v.is_empty() && self.tracks.len() < SONGS => { let t = f.next().unwrap_or(""); self.tracks.push(Track { path: v.into(), title: if t.is_empty() { bare(v) } else { t.into() }, known: true }) }
                _ => {}
            }
        }
        self.current = self.current.min(self.tracks.len().saturating_sub(1));
        log(&format!("{} songs from the last time", self.tracks.len()));
    }
    fn keep(&mut self) {
        let e = &self.eq;
        let mut s = format!("volume\t{}\nbalance\t{}\neq\t{}\npreamp\t{}\nbands\t", e.volume, e.balance, e.on as i32, e.preamp);
        for b in e.bands { let _ = write!(s, "{b} "); }
        let at = if self.id > 0 { player::AT.load(Relaxed) } else { self.resume };
        let playing = self.wanted == Playing::Playing && self.sounded >= HARMLESS;
        let _ = write!(s, "\nplaying\t{}", playing as i32);
        let _ = writeln!(s, "\nshuffle\t{}\nrepeat\t{}\ntheme\t{}\ncurrent\t{}\nat\t{at}", self.shuffle as i32, self.repeat, self.theme, self.current);
        for t in &self.tracks { let _ = writeln!(s, "song\t{}\t{}", t.path, t.title); }
        unit::later("state", s.into_bytes());
        self.dirty = false;
    }

    /* ---- the skin ---- */

    /// Opens the kept skin, or first copies the one at `from` beside the settings: the stick may be gone the next time
    fn wear(&mut self, from: Option<String>) {
        if self.loading { return }
        self.loading = true;
        let (kept, trying, new) = (self.data("skin.wal"), self.data("trying-skin"), from.is_some());
        let place = page::place();
        let (w, h) = (if place.w > 0 { place.w } else { 748 }, if place.h > 0 { place.h } else { 856 });
        let work = move |_: &unit::Line| {
            let mut archives = Vec::new();
            let bytes = match &from { Some(p) => disk::head(p, SKIN + 1), None => disk::head(&kept, SKIN + 1) };
            let some = bytes.is_some();
            let mut trouble = "The skin cannot be read";
            if let Some(b) = bytes.filter(|b| b.len() <= SKIN) {
                let copy = new.then(|| b.clone());
                match wal::Wal::open(b) {
                    Ok(w) if w.has("skin.xml") => { if let Some(c) = copy { if !disk::write(&kept, &c) { disk::delete(&kept) } } archives.push(w) }
                    Ok(_) => trouble = "Not a Winamp3 skin: it has no skin.xml", Err(_) => trouble = "Not a Winamp3 skin",
                }
            }
            if new && archives.is_empty() { return Err(trouble) }
            if !new && some && archives.is_empty() { disk::delete(&kept) }
            if !archives.is_empty() { let n = if new { 0 } else { disk::head(&trying, 8).map_or(0, |b| b.len()) }; disk::write(&trying, &b"111111111"[..n + 1]); }
            let Ok(own) = wal::Wal::open(include_bytes!("../build/base.wal").to_vec()) else { return Err("VolvAmp's own skin is damaged") };
            archives.push(own);
            let mut s = skin::Skin::load(archives);
            if let Ok(f) = ab_glyph::FontArc::try_from_slice(include_bytes!("../fonts/LiberationSans-Regular.ttf")) { s.fonts.insert("default".into(), skin::Letters::Outline(f)); }
            let mut n = 0;
            let at = unsafe { font_open(&mut n) };
            if !at.is_null() {
                // it stays there until the app ends
                if let Ok(f) = ab_glyph::FontArc::try_from_slice(unsafe { core::slice::from_raw_parts(at, n as usize) }) { s.fonts.insert(skin::OWN.into(), skin::Letters::Outline(f)); }
                for c in "VolvAmp 0123:".chars() { s.glyph(skin::OWN, 28, c); }
                unsafe { font_good() }
            }
            Ok(Moved(Gui::new(s, w, h)))
        };
        let since = now();
        let begun = unit::background(work, move |n| if let News::Done(r) = n { App::with(|a| {
            a.loading = false;
            match r {
                Ok(Moved(g)) => {
                    log(&format!("skin: {} objects, {} scripts, {} themes, {} windows, {} functions missing, {} ms", g.nodes.len(), g.programs.len(), g.skin.themes.len(), g.windows.len(), g.complaints.len(), now().wrapping_sub(since)));
                    a.dress(g, new)
                }
                Err(e) => { log("the skin is refused"); a.say(e) }
            }
        }) });
        if begun.is_none() { self.loading = false; log("no thread for the skin") }
    }
    fn dress(&mut self, mut g: Gui, new: bool) {
        if new { self.theme = 0 }
        if self.theme < g.skin.themes.len() { g.skin.set_theme(self.theme) }
        g.state.volume = self.eq.volume; g.state.balance = self.eq.balance; g.state.eq_on = self.eq.on; g.state.preamp = self.eq.preamp; g.state.bands = self.eq.bands;
        const LIST: &str = "{45F3F7C1-A6F3-4EE6-A15E-125E92FC3F8D}";
        let (s, r) = (g.things.attr(LIST, "shuffle"), g.things.attr(LIST, "repeat"));
        g.set_attr(s, if self.shuffle { "1" } else { "0" });
        g.set_attr(r, &self.repeat.to_string());
        g.wishes.clear();
        self.gui = Some(g);
        self.new_since = 1;
        self.show_songs();
        self.show_files();
        self.name_song();
    }
    fn say(&mut self, note: &str) { if let Some(g) = &mut self.gui { g.state.note = note.into(); g.state.info = note.into(); g.changed = true } }

    /* ---- the list ---- */

    fn show_songs(&mut self) {
        let Some(g) = &mut self.gui else { return };
        g.state.songs = self.tracks.iter().map(|t| Song { title: t.title.clone(), ms: 0 }).collect();
        g.state.current = self.current;
        g.changed = true;
    }
    fn name_song(&mut self) {
        let t = self.tracks.get(self.current).map_or("VolvAmp".into(), |t| t.title.clone());
        if let Some(g) = &mut self.gui { g.state.current = self.current; g.titled(&t) }
    }
    /// -> the first new one
    fn add(&mut self, paths: Vec<String>) -> usize {
        // the demo makes room for the user's own music
        let demo = demo();
        if self.tracks.len() == 1 && self.tracks[0].path == demo && paths.iter().any(|p| *p != demo) { self.stop(); self.tracks.clear(); (self.current, self.resume) = (0, 0) }
        let first = self.tracks.len();
        for p in paths { if self.tracks.len() < SONGS && !self.tracks.iter().any(|t| t.path == p) { self.tracks.push(Track { title: bare(&p), path: p, known: false }) } }
        self.show_songs();
        self.dirty = true;
        first
    }
    /// The names in the files, a few at a time
    fn read_tags(&mut self) {
        if self.reading { return }
        let some: Vec<String> = self.tracks.iter().filter(|t| !t.known).take(12).map(|t| t.path.clone()).collect();
        if some.is_empty() { return }
        self.reading = true;
        let begun = unit::background(move |_| some.into_iter().map(|p| { let t = disk::File::open(&p).and_then(|mut f| tags::tag(&mut |at, to| f.read(at, to)).name()); (p, t) }).collect::<Vec<_>>(), |n| if let News::Done(r) = n { App::with(|a| {
            a.reading = false;
            for (p, title) in r { if let Some(t) = a.tracks.iter_mut().find(|t| t.path == p) { t.known = true; if let Some(n) = title { t.title = n } } }
            a.show_songs();
            a.name_song();
            a.dirty = true;
        }) });
        if begun.is_none() { self.reading = false }
    }

    /// The song on the driver display, with its cover. What the file says is read on another thread, one song at a time
    fn tell(&mut self) {
        if self.telling || self.id == 0 { return }
        let Some(t) = self.tracks.get(self.current) else { return };
        if t.path == self.told { return }
        let (path, name) = (t.path.clone(), bare(&t.path));
        // another name each time: the display may keep a picture by its name
        let file = self.data(if self.covers % 2 == 0 { "cover0.bmp" } else { "cover1.bmp" });
        (self.telling, self.told) = (true, path.clone());
        let begun = unit::background(move |_| {
            let (mut t, mut picture) = (tags::Tag::default(), String::new());
            if let Some(mut f) = disk::File::open(&path) {
                let mut read = |at: u64, to: &mut [u8]| f.read(at, to);
                t = tags::tag(&mut read);
                if let Some(b) = tags::cover(&mut read, &t).and_then(|b| cover::small(&b)) { if disk::write(&file, &b) { picture = file } }
            }
            let title = if t.title.is_empty() { name } else { t.title };
            player::Shown { lines: ["VolvAmp".into(), t.artist, t.album, title], picture }
        }, |n| if let News::Done(s) = n { App::with(|a| {
            a.telling = false;
            if !s.picture.is_empty() { a.covers += 1 }
            // another song may have been chosen meanwhile: that one is next
            if a.tracks.get(a.current).is_some_and(|t| t.path == a.told) { player::order(Order::Show(s)) }
        }) });
        if begun.is_none() { self.telling = false }
    }

    /* ---- the files ---- */

    fn show_files(&mut self) {
        let Some(g) = &mut self.gui else { return };
        let music = self.base.clone() + "music";
        let place = if self.folder.is_empty() { Where::Top } else if self.folder.starts_with(&music) { Where::Unit } else { Where::Stick };
        g.state.place = place;
        // the heading is the last part of it
        g.state.folder = if self.folder == music { "\\\\On the unit".into() } else { self.folder.clone() };
        let act = |i: usize, f: &disk::Item| match place { Where::Unit => if self.sure.is_some_and(|s| s.0 == i) { Act::Sure } else { Act::Delete }, Where::Stick if f.here => Act::Here, Where::Stick if f.folder || is_song(&f.name) => Act::Copy, _ => Act::None };
        let mut e: Vec<Entry> = self.files.iter().enumerate().map(|(i, f)| Entry { name: f.name.clone(), folder: f.folder, act: act(i, f) }).collect();
        if place == Where::Top { e.extend([OWN, DEMO].map(|n| Entry { name: n.into(), ..Entry::default() })) }
        g.state.note = if !e.is_empty() { String::new() } else if self.folder == music { "No music yet: open a USB stick, then Copy".into() } else { "No music and no skins here".into() };
        g.state.entries = e;
        g.changed = true;
    }
    fn look(&mut self, folder: String) {
        if self.listing { return }
        self.listing = true;
        let (f, music) = (folder.clone(), self.data("music"));
        let begun = unit::background(move |_| {
            let row = |name: String, path: String| disk::Item { name, path, folder: true, size: 0, here: false };
            if f.is_empty() { let s = disk::sticks(); let many = s.len() > 1; return s.into_iter().enumerate().map(|(i, s)| row(if many { format!("USB stick {}", i + 1) } else { "USB stick".into() }, s)).chain([row(MUSIC.into(), music.clone())]).collect() }
            let mut l = disk::list(&f);
            l.retain(|i| i.folder || is_song(&i.name) || ends(&i.name, &[".wal"]));
            if !f.starts_with(&music) { for i in l.iter_mut().filter(|i| !i.folder && is_song(&i.name)) { i.here = matches!(copies::place(&music, &i.path, i.size), Some(copies::Place::Here)) } }
            l
        }, move |n| if let News::Done(l) = n { App::with(|a| { a.listing = false; if a.folder != folder { if let Some(g) = &mut a.gui { g.state.ended.clear() } } a.folder = folder.clone(); a.files = l; a.sure = None; a.show_files() }) });
        if begun.is_none() { self.listing = false }
    }
    fn open(&mut self, i: usize) {
        if self.folder.is_empty() {
            if i == self.files.len() { disk::delete(&self.data("skin.wal")); self.theme = 0; self.wear(None); return }
            if i > self.files.len() { return self.play_file(demo()) }
        }
        let Some(f) = self.files.get(i) else { return };
        let (path, folder, name) = (f.path.clone(), f.folder, f.name.clone());
        if folder { return self.look(path) }
        if ends(&name, &[".wal"]) { self.say("Opening the skin"); return self.wear(Some(path)) }
        self.play_file(path)
    }
    fn play_file(&mut self, path: String) {
        self.add(vec![path.clone()]);
        if let Some(n) = self.tracks.iter().position(|t| t.path == path) { self.play(n, 0, false) }
    }
    /// All songs in the open folder and the folders in it
    fn add_all(&mut self) {
        if self.folder.is_empty() || self.listing { return }
        self.listing = true;
        let from = self.folder.clone();
        let begun = unit::background(move |line| copies::songs(from, line).into_iter().map(|i| i.path).collect::<Vec<_>>(), |n| if let News::Done(l) = n { App::with(|a| {
            a.listing = false;
            log(&format!("{} songs found", l.len()));
            let first = a.add(l);
            if let Some(g) = &mut a.gui { g.browsing = false }
            if a.wanted == Playing::Stopped && a.tracks.len() > first { a.play(first, 0, false) }
        }) });
        if begun.is_none() { self.listing = false }
    }

    /* ---- the unit's own disk ---- */

    fn unit_open(&self) -> bool { self.folder.starts_with(&self.data("music")) }
    fn ended(&mut self, short: String, long: &str) { self.say(long); if let Some(g) = &mut self.gui { g.state.ended = short; g.state.note.clear() } }
    fn act(&mut self, i: usize) {
        let Some(f) = self.files.get(i).cloned() else { return };
        if self.folder.is_empty() { return }
        if !self.unit_open() { return self.copy(f) }
        // a second tap on the same row deletes
        if self.sure.take().is_none_or(|s| s.0 != i) { self.sure = Some((i, now())); return self.show_files() }
        self.delete(f)
    }
    fn copy_all(&mut self) {
        if self.folder.is_empty() || self.unit_open() { return }
        self.copy(disk::Item { name: String::new(), path: self.folder.clone(), folder: true, size: 0, here: false })
    }
    fn copy(&mut self, from: disk::Item) {
        if self.copying.is_some() || self.deleting { return }
        let (music, part, since) = (self.data("music"), self.data("copying"), now());
        self.copying = unit::background(move |line| copies::copy(from, &music, &part, line), move |n| { App::with(|a| match n {
            News::Progress(n) => if let Some(g) = &mut a.gui { let p = Some((n >> 16, n & 0xFFFF)); if g.state.copying != p { g.state.copying = p; g.changed = true } },
            News::Done(r) => {
                a.copying = None;
                if let Some(g) = &mut a.gui { g.state.copying = None }
                log(&format!("copied {} songs to the unit, {} were there, {} failed, error {}, {} ms{}{}{}", r.copied, r.here, r.failed, r.error, now().wrapping_sub(since), if r.full { ", the disk is full" } else { "" }, if r.gone { ", the stick is gone" } else { "" }, if r.stopped { ", stopped" } else { "" }));
                let n = r.copied;
                let songs = format!("{n} {} copied to the unit", if n == 1 { "song" } else { "songs" });
                if r.full { a.ended("Disk full".into(), &format!("The unit's disk is full: {songs}")) }
                else if r.gone { a.ended("Stick gone".into(), &format!("The stick is gone: {songs}")) }
                else if r.stopped { a.ended("Stopped".into(), &format!("Stopped: {songs}")) }
                else if r.failed > 0 { a.ended(format!("{} failed", r.failed), &format!("{songs}, {} could not be copied", r.failed)) }
                else if n == 0 && r.here > 0 { a.ended("All here".into(), "These songs are on the unit already") }
                else if n == 0 { a.ended("No songs".into(), "There are no songs in it") }
                else { a.ended(format!("{n} copied"), &songs) }
                a.stale = true;
            }
        }); });
        if self.copying.is_none() { return log("no thread to copy") }
        if let Some(g) = &mut self.gui { g.state.copying = Some((0, 1)); g.state.ended.clear(); g.changed = true }
    }
    fn delete(&mut self, f: disk::Item) {
        if self.deleting || self.copying.is_some() { return self.show_files() }
        let below = format!("{}\\", f.path);
        let hit = |p: &str| p == f.path || p.starts_with(&below);
        // its songs leave the list, and one that plays ends
        if self.tracks.get(self.current).is_some_and(|t| hit(&t.path)) { self.stop(); self.resume = 0 }
        let before = self.tracks.iter().take(self.current).filter(|t| hit(&t.path)).count();
        self.tracks.retain(|t| !hit(&t.path));
        self.current = (self.current - before).min(self.tracks.len().saturating_sub(1));
        self.dirty = true;
        self.show_songs();
        self.name_song();
        self.deleting = true;
        let music = self.data("music");
        let begun = unit::background(move |_| copies::delete(&f.path, f.folder, &music, 0), |n| if let News::Done(good) = n { App::with(|a| {
            a.deleting = false;
            a.stale = true;
            log(if good { "deleted from the unit" } else { "not all of it could be deleted" });
            if !good { a.ended("Not deleted".into(), "Not all of it could be deleted") }
        }) });
        if begun.is_none() { self.deleting = false; log("no thread to delete") }
        self.show_files();
    }

    /* ---- playing ---- */

    fn play(&mut self, n: usize, at: u32, paused: bool) {
        self.going_on = 0;
        let Some(t) = self.tracks.get(n) else { return };
        self.id += 1;
        player::order(Order::Play { path: t.path.clone(), id: self.id, at, paused });
        self.current = n;
        self.resume = 0;
        self.wanted = if paused { Playing::Paused } else { Playing::Playing };
        self.name_song();
        self.dirty = true;
    }
    fn stop(&mut self) { player::order(Order::Stop); self.wanted = Playing::Stopped; self.going_on = 0; self.dirty = true }
    /// by: 1 or -1; own: the song has ended by itself
    fn step(&mut self, by: i32, own: bool) {
        let all = self.tracks.len();
        if all == 0 { return }
        if own && self.repeat == -1 { return self.play(self.current, 0, false) }
        let next = if self.shuffle && by > 0 && all > 1 {
            self.seed ^= self.seed << 13; self.seed ^= self.seed >> 17; self.seed ^= self.seed << 5;
            (self.current + 1 + self.seed as usize % (all - 1)) % all
        } else {
            let n = self.current as i32 + by;
            if own && n as usize >= all && self.repeat == 0 { return self.stop() }
            n.rem_euclid(all as i32) as usize
        };
        self.play(next, 0, self.wanted == Playing::Paused)
    }
    /// The song waits, for the car has given the sound to another
    fn taken(&self) -> bool { self.id > 0 && self.wanted == Playing::Playing && player::ID.load(Relaxed) == self.id && player::STATE.load(Acquire) == player::TAKEN }
    fn wish(&mut self, w: Wish) {
        if !matches!(w, Wish::Volume(_) | Wish::Balance(_) | Wish::Full | Wish::Equaliser) { self.going_on = 0; self.dirty = true }
        match w {
            Wish::Play => match self.wanted { Playing::Playing if self.taken() => player::order(Order::Resume), Playing::Paused if self.id > 0 => { player::order(Order::Resume); self.wanted = Playing::Playing } _ if self.tracks.is_empty() => { if page::place().state != 4 { page::full_screen() } if let Some(g) = &mut self.gui { g.act("EJECT", "", 0) } } _ => { self.failures = 0; self.play(self.current, self.resume, false) } },
            Wish::Pause => match self.wanted { Playing::Playing => { player::order(Order::Pause); self.wanted = Playing::Paused } Playing::Paused => self.wish(Wish::Play), _ => {} },
            Wish::Full => page::full_screen(),
            Wish::Stop => self.stop(),
            Wish::Next => { self.failures = 0; if self.wanted == Playing::Stopped { self.choose(1) } else { self.step(1, false) } }
            Wish::Previous => { self.failures = 0; if self.wanted == Playing::Stopped { self.choose(-1) } else if player::AT.load(Relaxed) > 4000 { player::order(Order::Seek(0)) } else { self.step(-1, false) } }
            Wish::Eject => { let f = take(&mut self.folder); self.look(f) }
            Wish::Seek(ms) => if self.wanted != Playing::Stopped { player::order(Order::Seek(ms)) },
            Wish::Volume(v) => { self.eq.volume = v; self.dirty = true } Wish::Balance(v) => { self.eq.balance = v; self.dirty = true }
            Wish::Equaliser => { if let Some(g) = &self.gui { self.eq.on = g.state.eq_on; self.eq.preamp = g.state.preamp; self.eq.bands = g.state.bands } self.dirty = true }
            Wish::Song(n) => { self.failures = 0; self.play(n, 0, false) }
            Wish::Open(n) => { self.failures = 0; self.open(n) }
            Wish::Up => { let up = if self.folder != self.data("music") && self.folder.matches('\\').count() > 1 { self.folder.rsplit_once('\\').map_or("", |f| f.0).into() } else { String::new() }; self.look(up) }
            Wish::Shuffle(on) => { self.shuffle = on; self.dirty = true } Wish::Repeat(n) => { self.repeat = n; self.dirty = true } Wish::Theme(n) => { self.theme = n; self.dirty = true }
            Wish::Remove(n) => if n < self.tracks.len() { self.tracks.remove(n); if n < self.current { self.current -= 1 } self.current = self.current.min(self.tracks.len().saturating_sub(1)); self.show_songs(); self.dirty = true },
            Wish::Clear => { self.stop(); self.tracks.clear(); self.current = 0; self.resume = 0; self.show_songs(); self.name_song(); self.dirty = true }
            Wish::AddAll => { self.failures = 0; self.add_all() }
            Wish::Act(n) => self.act(n), Wish::CopyAll => self.copy_all(), Wish::StopCopy => if let Some(t) = &self.copying { t.stop() },
            Wish::Crossfade(_) => {}
        }
    }
    /// Another song while nothing plays: it is only chosen
    fn choose(&mut self, by: i32) { let all = self.tracks.len() as i32; if all > 0 { self.current = (self.current as i32 + by).rem_euclid(all) as usize; self.resume = 0; self.name_song(); self.dirty = true } }

    fn follow_player(&mut self, passed: u32) {
        if self.wanted != Playing::Stopped && player::ID.load(Relaxed) == self.id {
            if player::ENDED.swap(0, Acquire) == self.id { self.failures = 0; self.step(1, true) }
            else if player::FAILED.swap(0, Acquire) == self.id {
                self.failures += 1;
                log("a song cannot be played");
                if self.failures < self.tracks.len().min(20) && self.repeat != -1 { self.step(1, true) } else { self.stop(); }
                self.say("This song cannot be played");
            }
        }
        let mine = player::ID.load(Relaxed) == self.id && self.id > 0 && self.wanted != Playing::Stopped;
        if mine && player::STATE.load(Acquire) == player::PLAYING {
            let was = self.sounded;
            self.sounded = was.saturating_add(passed.min(500));
            // and where it is, now and then: the car may be switched off without a word
            if (was < HARMLESS && self.sounded >= HARMLESS) || was / 30_000 != self.sounded / 30_000 { self.dirty = true }
        }
        let Some(g) = &mut self.gui else { return };
        let taken = mine && player::STATE.load(Acquire) == player::TAKEN;
        let show = if taken { Playing::Paused } else { self.wanted };
        if show != g.state.playing { g.played(show) }
        let get = |v: &core::sync::atomic::AtomicU32| if mine { v.load(Relaxed) } else { 0 };
        let (at, length, kbps, khz, channels) = (if mine { get(&player::AT) } else { self.resume }, get(&player::LENGTH), get(&player::KBPS), get(&player::RATE) / 1000, get(&player::CHANNELS));
        g.state.at = at;
        if (length, kbps, khz, channels) != (g.state.length, g.state.kbps, g.state.khz, g.state.channels) {
            (g.state.length, g.state.kbps, g.state.khz, g.state.channels) = (length, kbps, khz, channels);
            g.state.info = if mine { format!("{kbps} kbps {khz} kHz {}", if channels > 1 { "stereo" } else { "mono" }) } else { String::new() };
        }
        let b = if show == Playing::Playing { player::bars() } else { [0; 22] };
        g.state.bars.copy_from_slice(&b[..20]);
        g.state.loud.copy_from_slice(&b[20..]);
    }
}
