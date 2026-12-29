// SPDX-License-Identifier: MIT
//! What happens to the sound between the file and the car: ten bands, the preamp, volume and balance; and what the skin's dancing bars show.
use alloc::{vec, vec::Vec};
use core::f32::consts::PI;
use libm::{cosf, log10f, powf, sinf, sqrtf};

pub const BANDS: [f32; 10] = [60.0, 170.0, 310.0, 600.0, 1000.0, 3000.0, 6000.0, 12000.0, 14000.0, 16000.0];
#[derive(Clone, Copy, PartialEq)] pub struct Setting { pub volume: i32, pub balance: i32, pub on: bool, pub preamp: i32, pub bands: [i32; 10] }
#[derive(Clone, Copy, Default)] struct Band { b: [f32; 3], a: [f32; 2], past: [[f32; 2]; 2] }

pub struct Tone { bands: Vec<Band>, gain: [f32; 2], now: [f32; 2] }
/// 127 is 12 dB
fn times(v: i32) -> f32 { powf(10.0, v as f32 / 127.0 * 12.0 / 20.0) }
impl Tone {
    pub fn new() -> Tone { Tone { bands: Vec::new(), gain: [0.0; 2], now: [0.0; 2] } }
    pub fn set(&mut self, s: &Setting, rate: i32) {
        let v = s.volume.clamp(0, 255) as f32 / 255.0;
        let v = v * v * if s.on { times(s.preamp) } else { 1.0 };
        let side = |b: i32| 1.0 - b.clamp(0, 127) as f32 / 127.0;
        self.gain = [v * side(s.balance), v * side(-s.balance)];
        let old = core::mem::take(&mut self.bands);
        for (i, f) in BANDS.iter().enumerate() {
            if !s.on || s.bands[i] == 0 || *f > rate as f32 * 0.45 { continue }
            // a peak an octave and a half wide (R. Bristow-Johnson's cookbook)
            let (a, w) = (sqrtf(times(s.bands[i])), 2.0 * PI * f / rate as f32);
            let (c, al) = (cosf(w), sinf(w) / 1.8);
            let d = 1.0 + al / a;
            self.bands.push(Band { b: [(1.0 + al * a) / d, -2.0 * c / d, (1.0 - al * a) / d], a: [-2.0 * c / d, (1.0 - al / a) / d], past: [[0.0; 2]; 2] })
        }
        if old.len() == self.bands.len() { for (n, o) in self.bands.iter_mut().zip(old) { n.past = o.past } } // no click
    }
    /// Of a new song: nothing of the last one in it
    pub fn clear(&mut self) { for b in &mut self.bands { b.past = [[0.0; 2]; 2] } }
    pub fn turn(&mut self, s: &mut [i16]) {
        for c in 0..2 {
            for b in &mut self.bands { if !(b.past[c][0].is_finite() && b.past[c][1].is_finite()) { b.past[c] = [0.0; 2] } }
            let mut g = self.now[c];
            let step = (self.gain[c] - g) / 256.0;
            for (i, s) in s.iter_mut().skip(c).step_by(2).enumerate() {
                let mut x = *s as f32;
                for b in &mut self.bands { let p = &mut b.past[c]; let y = b.b[0] * x + p[0]; p[0] = b.b[1] * x - b.a[0] * y + p[1]; p[1] = b.b[2] * x - b.a[1] * y; x = y }
                if i < 256 { g += step }
                *s = soft(x * g);
            }
            self.now[c] = self.gain[c];
        }
    }
}
/// Loud peaks are bent, not cut
fn soft(x: f32) -> i16 {
    const KNEE: f32 = 28000.0;
    let a = x.abs();
    if a <= KNEE { return x as i16 }
    let room = 32767.0 - KNEE;
    let y = KNEE + room * (1.0 - room / (room + a - KNEE));
    (if x < 0.0 { -y } else { y }) as i16
}

const N: usize = 1024;
pub struct Ear { turn: Vec<(f32, f32)>, window: Vec<f32> }
impl Ear {
    pub fn new() -> Ear { let w = |i: usize| 2.0 * PI * i as f32 / N as f32; Ear { turn: (0..N / 2).map(|i| (cosf(w(i)), -sinf(w(i)))).collect(), window: (0..N).map(|i| 0.5 - 0.5 * cosf(w(i))).collect() } }
    /// 20 bars from low to high, then how loud left and right are: 0 to 255 each
    pub fn hear(&self, s: &[i16], rate: i32) -> [u8; 22] {
        let mut out = [0; 22];
        if s.len() < 2 * N { return out }
        let mut v = vec![(0.0f32, 0.0f32); N];
        let bits = N.trailing_zeros();
        for i in 0..N { v[i.reverse_bits() >> (usize::BITS - bits)].0 = (s[2 * i] as f32 + s[2 * i + 1] as f32) / 65536.0 * self.window[i] }
        let mut half = 1;
        while half < N {
            for from in (0..N).step_by(2 * half) { for k in 0..half {
                let (c, d) = self.turn[k * (N / 2 / half)];
                let (a, b) = (v[from + k], v[from + k + half]);
                let t = (b.0 * c - b.1 * d, b.0 * d + b.1 * c);
                v[from + k] = (a.0 + t.0, a.1 + t.1);
                v[from + k + half] = (a.0 - t.0, a.1 - t.1);
            } }
            half *= 2;
        }
        let db = |p: f32| ((log10f(p + 1e-9) * 10.0 + 60.0) / 60.0 * 255.0).clamp(0.0, 255.0) as u8;
        let edge = |i: usize| ((50.0 * powf(320.0, i as f32 / 20.0) * N as f32 / rate as f32) as usize).clamp(1, N / 2 - 1);
        for (i, o) in out[..20].iter_mut().enumerate() {
            let (a, b) = (edge(i), edge(i + 1));
            // high tones are weaker in all music
            *o = db(v[a..b.max(a + 1)].iter().map(|v| v.0 * v.0 + v.1 * v.1).fold(0.0, f32::max) * 16.0 / (N * N) as f32 * (1.0 + i as f32));
        }
        for c in 0..2 { out[20 + c] = db(s.iter().skip(c).step_by(2).map(|s| { let x = *s as f32 / 32768.0; x * x }).sum::<f32>() / (s.len() / 2) as f32 * 4.0) }
        out
    }
}
