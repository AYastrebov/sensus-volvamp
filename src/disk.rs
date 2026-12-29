// SPDX-License-Identifier: MIT
//! The unit's disk and the USB sticks. Qt cannot open files on a stick, so everything there is read here. Paths are texts such as \UH1\Music\a.mp3
use alloc::{format, string::String, vec, vec::Vec};
use core::{ffi::c_void, ptr::null_mut};

type Handle = *mut c_void;
const BAD: usize = usize::MAX;
#[repr(C)] struct Found { marks: u32, times: [u32; 6], high: u32, low: u32, id: u32, name: [u16; 260] }
extern "C" {
    #[link_name = "ihu_x_FindFirstFileW"] fn FindFirstFileW(pattern: *const u16, to: *mut Found) -> Handle;
    #[link_name = "ihu_x_FindNextFileW"] fn FindNextFileW(h: Handle, to: *mut Found) -> i32;
    #[link_name = "ihu_x_FindClose"] fn FindClose(h: Handle) -> i32;
    #[link_name = "ihu_x_CreateFileW"] fn CreateFileW(name: *const u16, access: u32, share: u32, sa: Handle, how: u32, flags: u32, like: Handle) -> Handle;
    #[link_name = "ihu_x_ReadFile"] fn ReadFile(h: Handle, to: *mut u8, n: u32, got: *mut u32, o: Handle) -> i32;
    #[link_name = "ihu_x_GetFileSize"] fn GetFileSize(h: Handle, high: *mut u32) -> u32;
    #[link_name = "ihu_x_SetFilePointer"] fn SetFilePointer(h: Handle, to: i32, high: *mut i32, from: u32) -> u32;
    #[link_name = "ihu_x_WriteFile"] fn WriteFile(h: Handle, from: *const u8, n: u32, put: *mut u32, o: Handle) -> i32;
    #[link_name = "ihu_x_FlushFileBuffers"] fn FlushFileBuffers(h: Handle) -> i32;
    #[link_name = "ihu_x_CloseHandle"] fn CloseHandle(h: Handle) -> i32;
    #[link_name = "ihu_x_DeleteFileW"] fn DeleteFileW(name: *const u16) -> i32;
}
pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

pub struct Item { pub name: String, pub folder: bool, pub size: u64 }
/// What matches the pattern, folders first, by name. Hidden files are left out: a Mac puts one beside each song
pub fn list(pattern: &str) -> Vec<Item> {
    let mut f = Found { marks: 0, times: [0; 6], high: 0, low: 0, id: 0, name: [0; 260] };
    let mut all = Vec::new();
    let h = unsafe { FindFirstFileW(wide(pattern).as_ptr(), &mut f) };
    if h as usize == BAD { return all }
    loop {
        let n = f.name.iter().position(|c| *c == 0).unwrap_or(260);
        if let Ok(name) = String::from_utf16(&f.name[..n]) {
            if !name.starts_with('.') && f.marks & 2 == 0 { all.push(Item { name, folder: f.marks & 0x10 != 0, size: (f.high as u64) << 32 | f.low as u64 }) }
        }
        if all.len() >= 5000 || unsafe { FindNextFileW(h, &mut f) } == 0 { break }
    }
    unsafe { FindClose(h); }
    all.sort_by_cached_key(|i| (!i.folder, i.name.to_lowercase()));
    all
}
pub fn sticks() -> Vec<String> { list("\\UH*").into_iter().filter(|i| i.folder).map(|i| format!("\\{}", i.name)).collect() }

/// A file that stays open, to be read at any place
pub struct File { h: Handle, pub size: u64 }
impl File {
    pub fn open(path: &str) -> Option<File> {
        let h = unsafe { CreateFileW(wide(path).as_ptr(), 0x8000_0000, 1, null_mut(), 3, 0x80, null_mut()) };
        if h as usize == BAD { return None }
        let mut high = 0;
        let low = unsafe { GetFileSize(h, &mut high) };
        Some(File { h, size: (high as u64) << 32 | low as u64 })
    }
    /// How many bytes came; 0 at the end or if the stick is gone
    pub fn read(&mut self, place: u64, to: &mut [u8]) -> usize {
        let (mut high, mut got) = ((place >> 32) as i32, 0);
        unsafe {
            // a failure and the last place of 4 GB look the same: no song ends there
            if SetFilePointer(self.h, place as u32 as i32, &mut high, 0) == u32::MAX { return 0 }
            if ReadFile(self.h, to.as_mut_ptr(), to.len() as u32, &mut got, null_mut()) == 0 { return 0 }
        }
        (got as usize).min(to.len())
    }
}
impl Drop for File { fn drop(&mut self) { unsafe { CloseHandle(self.h); } } }

/// The first bytes of a file, `most` at the most. None: it cannot be read
pub fn head(path: &str, most: usize) -> Option<Vec<u8>> {
    let h = unsafe { CreateFileW(wide(path).as_ptr(), 0x8000_0000, 1, null_mut(), 3, 0x80, null_mut()) };
    if h as usize == BAD { return None }
    let (mut all, mut piece, mut good) = (Vec::new(), vec![0u8; 65536], true);
    while all.len() < most {
        let mut got = 0;
        good = unsafe { ReadFile(h, piece.as_mut_ptr(), piece.len().min(most - all.len()) as u32, &mut got, null_mut()) } != 0;
        if !good || got == 0 { break }
        all.extend_from_slice(&piece[..got as usize]);
    }
    unsafe { CloseHandle(h); }
    good.then_some(all)
}
pub fn write(path: &str, bytes: &[u8]) -> bool {
    let h = unsafe { CreateFileW(wide(path).as_ptr(), 0x4000_0000, 0, null_mut(), 2, 0x80, null_mut()) };
    if h as usize == BAD { return false }
    let mut good = true;
    for p in bytes.chunks(65536) { let mut put = 0; good = good && unsafe { WriteFile(h, p.as_ptr(), p.len() as u32, &mut put, null_mut()) } != 0 && put as usize == p.len() }
    unsafe { good = FlushFileBuffers(h) != 0 && good; CloseHandle(h); }
    good
}
pub fn delete(path: &str) { unsafe { DeleteFileW(wide(path).as_ptr()); } }
