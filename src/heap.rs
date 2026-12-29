// SPDX-License-Identifier: MIT
//! Memory. A skin is tens of thousands of small pieces: those come out of 64 KB blocks, by size, and go back to a list of their size.
//! Larger ones are the unit's own. Blocks are kept until the app ends.
use core::{alloc::{GlobalAlloc, Layout}, cell::UnsafeCell, ptr::null_mut, sync::atomic::{AtomicBool, Ordering::{Acquire, Release}}};
extern "C" {
    fn ihu_alloc(n: usize) -> *mut u8;
    fn ihu_free(p: *mut u8);
    #[link_name = "ihu_x_Sleep"] fn Sleep(ms: u32);
}
const SIZES: [usize; 10] = [16, 32, 48, 64, 96, 128, 192, 256, 384, 512];
const BLOCK: usize = 65536;
struct Lists { free: [*mut u8; 10], at: *mut u8, left: usize }
pub struct Heap { busy: AtomicBool, lists: UnsafeCell<Lists> }
unsafe impl Sync for Heap {}
fn class(l: &Layout) -> Option<usize> { if l.align() > 8 { None } else { SIZES.iter().position(|s| *s >= l.size()) } }
impl Heap {
    pub const fn new() -> Heap { Heap { busy: AtomicBool::new(false), lists: UnsafeCell::new(Lists { free: [null_mut(); 10], at: null_mut(), left: 0 }) } }
    fn with<R>(&self, f: impl FnOnce(&mut Lists) -> R) -> R {
        while self.busy.swap(true, Acquire) { unsafe { Sleep(1) } } // a thread of lower rank may hold it: give way
        let r = f(unsafe { &mut *self.lists.get() });
        self.busy.store(false, Release);
        r
    }
}
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let Some(c) = class(&l) else {
            let a = l.align().max(8);
            let Some(n) = l.size().checked_add(a) else { return null_mut() };
            let raw = ihu_alloc(n);
            if raw.is_null() { return raw }
            let p = raw.add(a - raw as usize % a);
            *(p as *mut usize).sub(1) = raw as usize;
            return p;
        };
        self.with(|s| {
            let p = s.free[c];
            if !p.is_null() { s.free[c] = *(p as *mut *mut u8); return p }
            if s.left < SIZES[c] {
                let raw = ihu_alloc(BLOCK + 8);
                if raw.is_null() { return raw }
                s.at = raw.add(8 - raw as usize % 8);
                s.left = BLOCK;
            }
            let p = s.at;
            s.at = p.add(SIZES[c]);
            s.left -= SIZES[c];
            p
        })
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        match class(&l) {
            Some(c) => self.with(|s| { *(p as *mut *mut u8) = s.free[c]; s.free[c] = p }),
            None => ihu_free(*(p as *mut usize).sub(1) as *mut u8),
        }
    }
}
