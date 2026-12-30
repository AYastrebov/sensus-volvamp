// SPDX-License-Identifier: MIT
//! Plays one song at a time on a thread of its own: reading a stick and decoding must not hold up the screen, nor the screen the sound.
//! Orders go in through a queue; what is played comes back as plain numbers.
use alloc::{boxed::Box, string::String, vec, vec::Vec};
use core::{cell::UnsafeCell, ffi::c_void, ptr::null_mut, sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU8, Ordering::{Acquire, Relaxed, Release}}};
use crate::{disk::File, song::Song, tone::{Ear, Setting, Tone}};

extern "C" {
    fn host_thread(work: unsafe extern "C" fn(*mut c_void) -> u32, arg: *mut c_void) -> i32;
    #[link_name = "ihu_x_Sleep"] fn Sleep(ms: u32);
    fn sound_open(rate: i32) -> i32;
    fn sound_put(s: *const i16, number: i32) -> i32;
    fn sound_waiting(playing: *mut i32) -> i32;
    fn sound_close();
    fn sound_idle();
    fn sound_whose() -> i32;
    fn sound_ask();
    fn dim_say(lines: *const *const u8, picture: *const u8) -> i32;
    #[link_name = "ihu_x_GetTickCount"] fn GetTickCount() -> u32;
}
const FRAMES: usize = 2048; // SOUND_FRAMES in host/app.h

struct Lock<T> { taken: AtomicBool, it: UnsafeCell<T> }
unsafe impl<T: Send> Sync for Lock<T> {}
impl<T> Lock<T> {
    const fn new(it: T) -> Self { Lock { taken: AtomicBool::new(false), it: UnsafeCell::new(it) } }
    /// Both sides hold it for a few instructions only
    fn with<R>(&self, f: impl FnOnce(&mut T) -> R) -> R {
        while self.taken.swap(true, Acquire) { unsafe { Sleep(1) } }
        let r = f(unsafe { &mut *self.it.get() });
        self.taken.store(false, Release);
        r
    }
}

pub enum Order { Play { path: String, id: u32, at: u32, paused: bool }, Pause, Resume, Stop, Seek(u32), Tone(Setting), Show(Shown), Quit }
/// For the driver display, each with a 0 at its end
pub struct Shown { pub lines: [Vec<u8>; 4], pub picture: Vec<u8> }
static ORDERS: Lock<Vec<Order>> = Lock::new(Vec::new());
pub fn order(o: Order) { ORDERS.with(|q| q.push(o)) }

pub const STOPPED: u32 = 0; pub const PAUSED: u32 = 1; pub const PLAYING: u32 = 2; /** paused, for the car has given the sound to another */ pub const TAKEN: u32 = 3;
/// Of the song `ID`; ENDED and FAILED hold the number of the song that did
pub static STATE: AtomicU32 = AtomicU32::new(STOPPED); pub static AT: AtomicU32 = AtomicU32::new(0); pub static LENGTH: AtomicU32 = AtomicU32::new(0); pub static ID: AtomicU32 = AtomicU32::new(0);
pub static KBPS: AtomicU32 = AtomicU32::new(0); pub static RATE: AtomicU32 = AtomicU32::new(0); pub static CHANNELS: AtomicU32 = AtomicU32::new(0);
pub static ENDED: AtomicU32 = AtomicU32::new(0); pub static FAILED: AtomicU32 = AtomicU32::new(0); pub static GONE: AtomicBool = AtomicBool::new(true);
static HEARD: [[AtomicU8; 22]; 32] = [const { [const { AtomicU8::new(0) }; 22] }; 32];
static NUMBER: AtomicI32 = AtomicI32::new(0);
/// The bars of what is just sounding
pub fn bars() -> [u8; 22] { let h = &HEARD[NUMBER.load(Relaxed) as usize % 32]; core::array::from_fn(|i| h[i].load(Relaxed)) }

pub fn start() -> bool { GONE.store(false, Relaxed); let ok = unsafe { host_thread(work, null_mut()) } != 0; if !ok { GONE.store(true, Relaxed) } ok }

struct Deck { song: Option<Song>, id: u32, rate: i32, length: u32, base: u32, first: i32, number: i32, open: bool, over: bool, state: u32, tone: Tone, setting: Setting, shown: Option<Shown>, /** the display has it */ told: bool, said: u32, wait: u32 }
impl Deck {
    /// The car takes it only from the app that has its music output, and shows another's when that one had it meanwhile
    fn tell(&mut self) {
        let whose = unsafe { sound_whose() };
        if whose == 0 { self.told = false }
        if self.told || whose != 1 { return }
        let Some(s) = &self.shown else { return };
        let now = unsafe { GetTickCount() };
        if now.wrapping_sub(self.said) < self.wait { return }
        let good = unsafe { dim_say(s.lines.each_ref().map(|l| l.as_ptr()).as_ptr(), s.picture.as_ptr()) };
        (self.told, self.said, self.wait) = (good != 0, now, if good != 0 { 700 } else { 5000 });
    }
    fn state(&mut self, s: u32) { self.state = s; STATE.store(s, Release) }
    fn hush(&mut self) { if self.open { unsafe { sound_close() } self.open = false } }
    /// Where the listener is, not where the file is read
    fn place(&mut self) -> u32 {
        if self.open && self.rate > 0 {
            let mut n = 0;
            unsafe { sound_waiting(&mut n) };
            let done = (n - self.first).max(0) as u64;
            if n >= self.first { NUMBER.store(n, Relaxed) }
            let at = self.base as u64 + done * FRAMES as u64 * 1000 / self.rate as u64;
            let at = if self.length > 0 { at.min(self.length as u64) } else { at } as u32;
            AT.store(at, Relaxed);
        }
        AT.load(Relaxed)
    }
    fn go_to(&mut self, ms: u32) {
        self.hush();
        let ms = if self.length > 0 { ms.min(self.length) } else { ms };
        let good = ms == 0 && self.number + 1 == self.first && !self.over || self.song.as_mut().is_some_and(|s| s.seek(ms));
        self.base = if good { ms } else { 0 };
        self.over = false;
        self.first = self.number + 1;
        self.tone.clear();
        AT.store(self.base, Relaxed);
    }
    fn obey(&mut self, o: Order) -> bool {
        match o {
            Order::Play { path, id, at, paused } => {
                // the end of the last song may still sound: only a song that is stopped in its middle is cut off
                self.hush();
                self.song = None;
                self.id = id;
                ID.store(id, Relaxed);
                let song = File::open(&path).ok_or("cannot be opened").and_then(|mut f| Song::open(f.size, Box::new(move |place, to| f.read(place, to))));
                let song = match song { Ok(s) => s, Err(e) => { crate::log(e); self.state(STOPPED); FAILED.store(id, Release); return true } };
                let (rate, channels, ms, kbps) = (song.rate as i32, song.channels, song.ms, song.kbps);
                self.song = Some(song);
                (self.rate, self.length, self.over, self.base) = (rate, ms, false, 0);
                self.first = self.number + 1;
                for (to, v) in [(&LENGTH, ms), (&KBPS, kbps), (&RATE, rate as u32), (&CHANNELS, channels), (&AT, 0)] { to.store(v, Relaxed) }
                self.tone.clear();
                self.tone.set(&self.setting, rate);
                if at > 0 { self.go_to(at) }
                self.state(if paused { PAUSED } else { PLAYING });
            }
            Order::Pause => if self.state == PLAYING || self.state == TAKEN { let at = self.place(); if self.open { self.go_to(at) } self.state(PAUSED) },
            Order::Resume => if self.song.is_some() { self.state(PLAYING) },
            Order::Stop => { self.hush(); self.song = None; AT.store(0, Relaxed); self.state(STOPPED); unsafe { sound_idle() } }
            Order::Seek(ms) => if self.song.is_some() { self.go_to(ms) },
            Order::Tone(s) => { self.setting = s; if self.rate > 0 { self.tone.set(&s, self.rate) } }
            Order::Show(s) => { self.shown = Some(s); self.told = false }
            Order::Quit => { self.hush(); self.song = None; unsafe { sound_idle() } return false }
        }
        true
    }
    fn lost(&mut self) {
        let at = self.place();
        self.go_to(at);
        if unsafe { sound_whose() } == 0 { self.state(TAKEN) } else { self.state(STOPPED); FAILED.store(self.id, Release) }
    }
}

unsafe extern "C" fn work(_: *mut c_void) -> u32 {
    let quiet = Setting { volume: 0, balance: 0, on: false, preamp: 0, bands: [0; 10] };
    let mut d = Deck { song: None, id: 0, rate: 0, length: 0, base: 0, first: 1, number: 0, open: false, over: false, state: STOPPED, tone: Tone::new(), setting: quiet, shown: None, told: false, said: 0, wait: 0 };
    let ear = Ear::new();
    let mut s = vec![0i16; FRAMES * 2];
    loop {
        for o in ORDERS.with(core::mem::take) { if !d.obey(o) { GONE.store(true, Release); return 0 } }
        d.place();
        d.tell();
        // the radio, the phone: when they are done the music goes on
        if d.state == TAKEN { sound_ask(); if sound_whose() == 1 { d.state(PLAYING) } }
        if d.state != PLAYING { Sleep(15); continue }
        if !d.open {
            match sound_open(d.rate) { 1 => d.open = true, 0 => { d.state(STOPPED); FAILED.store(d.id, Release); continue } _ => { d.state(TAKEN); continue } }
        }
        if d.over {
            let mut n = 0;
            if sound_whose() == 0 { d.lost(); continue }
            if sound_waiting(&mut n) == 0 { d.hush(); d.state(STOPPED); ENDED.store(d.id, Release) } else { Sleep(10) }
            continue;
        }
        let got = d.song.as_mut().map_or(0, |song| song.read(&mut s));
        if got < FRAMES { d.over = true; s[got * 2..].fill(0); if got == 0 { continue } }
        // the bars show the music, whatever the volume is
        for (to, v) in HEARD[(d.number + 1) as usize % 32].iter().zip(ear.hear(&s, d.rate)) { to.store(v, Relaxed) }
        d.tone.turn(&mut s);
        d.number = if d.number > 1 << 30 { d.number } else { d.number + 1 };
        if sound_put(s.as_ptr(), d.number) == 0 { d.lost() }
    }
}
