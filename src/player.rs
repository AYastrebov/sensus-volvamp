// SPDX-License-Identifier: MIT
//! Plays one song at a time on a thread of its own: reading a stick and decoding must not hold up the screen, nor the screen the sound.
//! Orders go in through a queue; what is played comes back as plain numbers.
use alloc::{string::String, vec, vec::Vec};
use core::{cell::UnsafeCell, ffi::c_void, ptr::null_mut, sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU8, Ordering::{Acquire, Relaxed, Release}}};
use crate::{disk::wide, tone::{Ear, Setting, Tone}};

extern "C" {
    fn host_thread(work: unsafe extern "C" fn(*mut c_void) -> u32, arg: *mut c_void) -> i32;
    #[link_name = "ihu_x_Sleep"] fn Sleep(ms: u32);
    fn song_open(path: *const u16, rate: *mut i32, channels: *mut i32, ms: *mut u32, kbps: *mut u32) -> *mut c_void;
    fn song_read(song: *mut c_void, to: *mut i16, frames: i32) -> i32;
    fn song_seek(song: *mut c_void, ms: u32) -> i32;
    fn song_close(song: *mut c_void);
    fn sound_open(rate: i32) -> i32;
    fn sound_put(s: *const i16, number: i32) -> i32;
    fn sound_waiting(playing: *mut i32) -> i32;
    fn sound_close();
    fn sound_idle();
    fn sound_whose() -> i32;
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

pub enum Order { Play { path: String, id: u32, at: u32, paused: bool }, Pause, Resume, Stop, Seek(u32), Tone(Setting), Quit }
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

struct Deck { song: *mut c_void, id: u32, rate: i32, length: u32, base: u32, first: i32, number: i32, open: bool, over: bool, state: u32, tone: Tone, setting: Setting }
impl Deck {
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
        let good = ms == 0 && self.number + 1 == self.first && !self.over || unsafe { song_seek(self.song, ms) } != 0;
        self.base = if good { ms } else { 0 };
        self.over = false;
        self.first = self.number + 1;
        self.tone.clear();
        AT.store(self.base, Relaxed);
    }
    fn close(&mut self) { if !self.song.is_null() { unsafe { song_close(self.song) } self.song = null_mut() } }
    fn obey(&mut self, o: Order) -> bool {
        match o {
            Order::Play { path, id, at, paused } => {
                // the end of the last song may still sound: only a song that is stopped in its middle is cut off
                self.hush();
                self.close();
                self.id = id;
                ID.store(id, Relaxed);
                let (mut rate, mut channels, mut ms, mut kbps) = (0, 0, 0, 0);
                self.song = unsafe { song_open(wide(&path).as_ptr(), &mut rate, &mut channels, &mut ms, &mut kbps) };
                if self.song.is_null() { self.state(STOPPED); FAILED.store(id, Release); return true }
                (self.rate, self.length, self.over, self.base) = (rate, ms, false, 0);
                self.first = self.number + 1;
                for (to, v) in [(&LENGTH, ms), (&KBPS, kbps), (&RATE, rate as u32), (&CHANNELS, channels as u32), (&AT, 0)] { to.store(v, Relaxed) }
                self.tone.clear();
                self.tone.set(&self.setting, rate);
                if at > 0 { self.go_to(at) }
                self.state(if paused { PAUSED } else { PLAYING });
            }
            Order::Pause => if self.state == PLAYING || self.state == TAKEN { let at = self.place(); if self.open { self.go_to(at) } self.state(PAUSED) },
            Order::Resume => if !self.song.is_null() { self.state(PLAYING) },
            Order::Stop => { self.hush(); self.close(); AT.store(0, Relaxed); self.state(STOPPED); unsafe { sound_idle() } }
            Order::Seek(ms) => if !self.song.is_null() { self.go_to(ms) },
            Order::Tone(s) => { self.setting = s; if self.rate > 0 { self.tone.set(&s, self.rate) } }
            Order::Quit => { self.hush(); self.close(); unsafe { sound_idle() } return false }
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
    let mut d = Deck { song: null_mut(), id: 0, rate: 0, length: 0, base: 0, first: 1, number: 0, open: false, over: false, state: STOPPED, tone: Tone::new(), setting: quiet };
    let ear = Ear::new();
    let mut s = vec![0i16; FRAMES * 2];
    loop {
        for o in ORDERS.with(core::mem::take) { if !d.obey(o) { GONE.store(true, Release); return 0 } }
        d.place();
        // the radio, the phone: when they are done the music goes on
        if d.state == TAKEN && sound_whose() == 1 { d.state(PLAYING) }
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
        let got = song_read(d.song, s.as_mut_ptr(), FRAMES as i32).max(0) as usize;
        if got < FRAMES { d.over = true; s[got * 2..].fill(0); if got == 0 { continue } }
        // the bars show the music, whatever the volume is
        for (to, v) in HEARD[(d.number + 1) as usize % 32].iter().zip(ear.hear(&s, d.rate)) { to.store(v, Relaxed) }
        d.tone.turn(&mut s);
        d.number = if d.number > 1 << 30 { d.number } else { d.number + 1 };
        if sound_put(s.as_ptr(), d.number) == 0 { d.lost() }
    }
}
