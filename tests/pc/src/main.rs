// SPDX-License-Identifier: MIT
//! The skin engine on the PC: opens a .wal, plays a pretended song, does what the steps say, writes pictures.
//!   pc BASE.wal SKIN.wal|- OUT-FOLDER [tap:ID | at:X,Y | wait:MS | show:WINDOW | theme:N | play | stop | shot:NAME | tree]...
extern crate alloc;
#[path = "../../../src/wal.rs"] #[allow(dead_code)] mod wal;
#[path = "../../../src/png.rs"] mod png;
#[path = "../../../src/xml.rs"] mod xml;
#[path = "../../../src/tags.rs"] mod tags;
#[path = "../../../src/cover.rs"] mod cover;
#[path = "../../../src/names.rs"] mod names;
#[path = "../../../src/maki.rs"] #[allow(dead_code)] mod maki;
#[path = "../../../src/skin.rs"] #[allow(dead_code)] mod skin;
#[path = "../../../src/paint.rs"] mod paint;
#[path = "../../../src/script.rs"] #[allow(dead_code)] mod script;
#[path = "../../../src/gui.rs"] #[allow(dead_code)] mod gui;
#[path = "../../../src/source.rs"] mod source;
#[path = "../../../src/flac.rs"] mod flac;
#[path = "../../../src/wav.rs"] mod wav;
#[path = "../../../src/song.rs"] mod song;
mod songs;
use gui::*;

const W: i32 = 748; const H: i32 = 856;

fn shot(g: &mut Gui, to: &str) {
    g.draw();
    // as the unit's OpenGL does: smooth
    let mut out = vec![0u8; (W * H * 3) as usize];
    for v in &g.views { let (p, k) = (v.place, v.picture.k); for y in 0..p.h { for x in 0..p.w {
        let f = |q: i32, a: i32, b: i32| (((q * 2 + 1) as f32 * a as f32 / b as f32 - 1.0) / 2.0).clamp(0.0, a as f32 - 1.0);
        let (sx, sy) = (f(x, v.part.w * k, p.w) + (v.part.x * k) as f32, f(y, v.part.h * k, p.h) + (v.part.y * k) as f32);
        let (x0, y0) = (sx as i32, sy as i32);
        let (fx, fy) = (sx.fract(), sy.fract());
        let at = |x: i32, y: i32, c: i32| (v.picture.px[(y.min(v.h * k - 1) * v.w * k + x.min(v.w * k - 1)) as usize] >> (8 * c) & 255) as f32;
        for c in 0..3 { let t = at(x0, y0, c) * (1.0 - fx) + at(x0 + 1, y0, c) * fx; let b = at(x0, y0 + 1, c) * (1.0 - fx) + at(x0 + 1, y0 + 1, c) * fx; let i = ((p.y + y) * W + p.x + x) * 3 + c; if i >= 0 && (i as usize) < out.len() { out[i as usize] = (t * (1.0 - fy) + b * fy) as u8 } }
    } } }
    std::fs::write(to, [format!("P6\n{W} {H}\n255\n").as_bytes(), &out].concat()).unwrap();
}

/// Damages a skin's bytes in N ways: whatever is in a file, it must neither stop the program nor take long
fn fuzz(base: &str, skin: &str, many: u64) {
    let (base, good) = (std::fs::read(base).unwrap(), std::fs::read(skin).unwrap());
    let font = std::fs::read(FONT).unwrap();
    std::panic::set_hook(Box::new(|i| println!("panicked at {i}")));
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() as u64 / 2).max(1));
    let (bad, opened) = (std::sync::atomic::AtomicU32::new(0), std::sync::atomic::AtomicU32::new(0));
    std::thread::scope(|s| for t in 0..threads { let (base, good, font, bad, opened) = (&base, &good, &font, &bad, &opened); s.spawn(move || for n in (t..many).step_by(threads as usize) {
        let mut x = n.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut next = |below: usize| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 11) as usize % below.max(1) };
        let mut b = good.clone();
        for _ in 0..1 + next(12) { let i = next(b.len()); b[i] = match next(5) { 0 => 0, 1 => 255, 2 => b'-', 3 => b[i].wrapping_add(1), _ => next(256) as u8 } }
        if next(8) == 0 { b.truncate(next(good.len())) }
        let since = std::time::Instant::now();
        let r = std::panic::catch_unwind(|| {
            let Ok(w) = wal::Wal::open(b.clone()) else { return };
            opened.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let mut s = skin::Skin::load(vec![w, wal::Wal::open(base.clone()).unwrap()]);
            s.fonts.insert("default".into(), skin::Letters::Outline(ab_glyph::FontArc::try_from_vec(font.clone()).unwrap()));
            let mut g = Gui::new(s, 748, 856);
            g.titled("A song"); g.played(Playing::Playing);
            for i in 0..12 { g.pass(20); g.draw(); let (x, y) = (i * 211 % 748, i * 97 % 856); g.press(x, y); g.drag(x + 40, y); g.release() }
            g.resize(748, 397, true); g.press(300, 300); g.release(); g.pass(800); g.draw();
        });
        if r.is_err() || since.elapsed().as_secs() > 4 { println!("damage {n}: {} after {:?}", if r.is_err() { "a panic" } else { "slow" }, since.elapsed()); bad.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
    }); });
    println!("{many} damaged skins, {} opened, {} bad", opened.into_inner(), bad.into_inner());
}
fn reader(b: &[u8]) -> impl FnMut(u64, &mut [u8]) -> usize + '_ { move |at, to| { let b = b.get(at as usize..).unwrap_or(&[]); let n = b.len().min(to.len()); to[..n].copy_from_slice(&b[..n]); n } }
/// What the driver display would get, with the colours of the cover at five places: left above, right above, left below, right below, middle of the upper edge
fn show_tag(file: &str) {
    let b = std::fs::read(file).unwrap();
    let mut read = reader(&b);
    let t = tags::tag(&mut read);
    let c = tags::cover(&mut read, &t).and_then(|c| cover::small(&c));
    let dot = |c: &[u8], x: usize, y: usize| { let i = 54 + ((cover::SIDE - 1 - y) * cover::SIDE + x) * 3; format!("{:x}{:x}{:x}", c[i + 2] >> 4, c[i + 1] >> 4, c[i] >> 4) };
    println!("{} | {} | {} | {}", t.artist, t.album, t.title, c.map_or("no cover".into(), |c| [(25, 30), (75, 30), (25, 70), (75, 70), (50, 3)].map(|(x, y)| dot(&c, x, y)).join(" ")));
}
/// The same for the names and covers in songs' files
fn fuzz_tags(many: u64, files: &[String]) {
    let good: Vec<Vec<u8>> = files.iter().map(|f| { let mut b = std::fs::read(f).unwrap(); b.truncate(1 << 20); b }).collect();
    std::panic::set_hook(Box::new(|i| println!("panicked at {i}")));
    let (mut bad, mut named) = (0, 0);
    let drawn = std::sync::atomic::AtomicU32::new(0);
    for n in 0..many {
        let mut x = n.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut next = |below: usize| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 11) as usize % below.max(1) };
        let mut b = good[next(good.len())].clone();
        if next(4) == 0 { b.truncate(next(300)) }
        // the names are near the start
        for _ in 0..next(8) { if !b.is_empty() { let i = next(b.len().min(400)); b[i] = match next(5) { 0 => 0, 1 => 255, 2 => 0x40, 3 => b[i] ^ 1 << next(8), _ => next(256) as u8 } } }
        // and anywhere, for the cover
        for _ in 0..next(6) { if !b.is_empty() { let i = next(b.len()); b[i] = if next(2) == 0 { 255 } else { next(256) as u8 } } }
        let since = std::time::Instant::now();
        let r = std::panic::catch_unwind(|| { let mut read = reader(&b); let t = tags::tag(&mut read); if tags::cover(&mut read, &t).and_then(|c| cover::small(&c)).is_some() { drawn.fetch_add(1, std::sync::atomic::Ordering::Relaxed); } t.name() });
        named += matches!(r, Ok(Some(_))) as u32;
        if r.is_err() || since.elapsed().as_secs() > 1 { println!("damage {n}: {}", if r.is_err() { "a panic" } else { "slow" }); bad += 1 }
    }
    println!("{many} damaged names, {named} read, {} covers drawn, {bad} bad", drawn.into_inner());
}
const FONT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fonts/LiberationSans-Regular.ttf");

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a[1] == "fuzz" { return fuzz(&a[2], &a[3], a[4].parse().unwrap()) }
    if a[1] == "songs" { return songs::main(&a[2..]) }
    if a[1] == "tag" { return a[2..].iter().for_each(|f| show_tag(f)) }
    if a[1] == "tags" { return fuzz_tags(a[2].parse().unwrap(), &a[3..]) }
    let read = |p: &str| wal::Wal::open(std::fs::read(p).unwrap());
    let mut archives = Vec::new();
    if a[2] != "-" { match read(&a[2]) { Ok(w) => archives.push(w), Err(e) => { println!("refused: {e}"); return } } }
    archives.push(read(&a[1]).unwrap());
    let t = std::time::Instant::now();
    let mut s = skin::Skin::load(archives);
    s.fonts.insert("default".into(), skin::Letters::Outline(ab_glyph::FontArc::try_from_vec(std::fs::read(FONT).unwrap()).unwrap()));
    // the unit's own font, for somebody who has a copy of it
    if let Ok(f) = std::env::var("VA_SANS") { s.fonts.insert(skin::OWN.into(), skin::Letters::Outline(ab_glyph::FontArc::try_from_vec(std::fs::read(f).unwrap()).unwrap())); }
    let mut g = Gui::new(s, W, H);
    println!("loaded {:?} in {:?}: {} objects, {} scripts, {} themes, windows {:?}", g.skin.name, t.elapsed(), g.nodes.len(), g.programs.len(), g.skin.themes.len(), g.windows.iter().map(|w| &w.id[..]).collect::<Vec<_>>());
    g.state.songs = (1..=30).map(|i| Song { title: format!("Example Artist - Song number {i}"), ms: 180_000 + i * 7_000 }).collect();
    g.state.entries = (1..=5).map(|i| Entry { name: format!("Album {i}"), folder: true, act: Act::Copy }).collect(); g.state.place = Where::Stick;
    g.state.info = "320 kbps 44 kHz stereo".into(); (g.state.kbps, g.state.khz, g.state.channels) = (320, 44, 2);
    g.state.current = 2; g.state.length = 215_000; g.state.at = 83_000;
    g.titled("Example Artist - Song number 3");
    let mut steps: Vec<&str> = a[4..].iter().map(|s| &s[..]).collect();
    if steps.is_empty() { steps = vec!["play", "wait:1500", "shot:out"] }
    for s in steps {
        let (what, v) = s.split_once(':').unwrap_or((s, ""));
        match what {
            "play" => { g.state.bars = std::array::from_fn(|i| (220 - i * 8) as u8); g.state.loud = [160, 140]; g.played(Playing::Playing) }
            "stop" => g.played(Playing::Stopped), "pause" => g.played(Playing::Paused),
            "wait" => { let (t, was) = (std::time::Instant::now(), g.drawn); for i in 0..v.parse::<u32>().unwrap() / 20 { g.pass(20); if g.state.playing == Playing::Playing { g.state.at += 20; g.state.bars[0] = i as u8 } g.draw() } println!("waited {v} ms in {:?}, {} whole drawings and {} of parts", t.elapsed(), g.drawn[0] - was[0], g.drawn[1] - was[1]) }
            // what was drawn in parts must be what is drawn as a whole
            "same" => { g.pass(20); g.pass(20); g.draw(); let a: Vec<_> = g.views.iter().map(|v| v.picture.px.clone()).collect(); g.changed = true; g.draw(); for (i, a) in a.iter().enumerate() { let b = &g.views[i]; let n: Vec<_> = (0..a.len()).filter(|k| a[*k] != b.picture.px[*k]).collect(); println!("view {i}: {} dots differ{}", n.len(), n.first().map_or(String::new(), |k| format!(", the first at {},{}", *k as i32 % (b.w * b.picture.k), *k as i32 / (b.w * b.picture.k)))) } }
            "show" => g.show(v), "tile" => g.resize(W, 397, true), "theme" => { g.skin.set_theme(v.parse().unwrap()); g.changed = true }
            "tap" | "at" => {
                let (x, y) = if what == "at" { let p = v.split_once(',').unwrap(); (p.0.parse().unwrap(), p.1.parse().unwrap()) } else {
                    let hit = (0..g.views.len()).find_map(|i| { let w = &g.windows[g.views[i].window]; g.find(w.layouts[w.shown], &v.to_lowercase()).map(|n| (i, n)) });
                    let Some((i, n)) = hit else { println!("no {v} to tap"); continue };
                    let (r, v) = (g.rect(n), g.views[i].clone());
                    (v.place.x + ((r.x - v.part.x) * 2 + r.w) * v.place.w / v.part.w / 2, v.place.y + ((r.y - v.part.y) * 2 + r.h) * v.place.h / v.part.h / 2)
                };
                g.press(x, y); g.release(); g.pass(20);
                println!("tap {v} at {x},{y}: {:?}", g.wishes.drain(..).collect::<Vec<_>>());
            }
            "shot" => { let t = std::time::Instant::now(); g.changed = true; g.draw(); let d = t.elapsed(); shot(&mut g, &format!("{}/{v}.ppm", a[3])); println!("drawn in {d:?}, views {:?}", g.views.iter().map(|v| (&g.windows[v.window].id[..], v.w, v.h, v.part, v.place)).collect::<Vec<_>>()) }
            // what a script can do: ID,x,y,w,h
            "resize" | "glide" => {
                let mut v = v.split(','); let id = v.next().unwrap().to_lowercase();
                let to: Vec<maki::Val> = v.map(|n| maki::Val::Int(n.parse().unwrap())).collect();
                let Some(n) = g.windows.iter().flat_map(|w| w.layouts.clone()).find_map(|l| g.find(l, &id)) else { println!("no {id}"); continue };
                if what == "resize" { g.ask(n, "resize", &to) } else { for (m, v) in ["settargetx", "settargety", "settargetw", "settargeth"].iter().zip(&to) { g.ask(n, m, std::slice::from_ref(v)) } g.ask(n, "settargetspeed", &[maki::Val::Num(1.0)]); g.ask(n, "gototarget", &[]) }
            }
            "text" => { let n = g.windows.iter().flat_map(|w| w.layouts.clone()).find_map(|l| g.find(l, v)); println!("text {v}: {}", n.map_or("no such object".into(), |n| g.text_shown(n))) }
            "tree" => for n in 0..g.nodes.len() { let r = g.rect(n as u32); let o = &g.nodes[n]; println!("{n} {:?} {} #{} parent {:?} {:?} visible {} alpha {}", o.kind, o.tag, o.id, o.parent, r, o.visible, o.alpha) },
            _ => println!("? {s}"),
        }
    }
    let mut c: Vec<_> = g.complaints.iter().collect(); c.sort_by_key(|c| std::cmp::Reverse(*c.1));
    for (s, n) in c { println!("  {n} x {s}") }
}
