// Sintesis suara (tanpa file): dibuat per buffer supaya bisa memakai filter, peluruhan
// berlapis dan gema ruangan sehingga lebih mirip rekaman nyata.
use super::{make_wav, RATE};
use std::f32::consts::PI;

struct Rng(u32);
impl Rng {
    fn n(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.0 >> 8) as f32 / 16777216.0) * 2.0 - 1.0
    }
}

fn buf(secs: f32) -> Vec<f32> {
    vec![0.0; (secs * RATE as f32) as usize]
}
fn tm(i: usize) -> f32 {
    i as f32 / RATE as f32
}
/// Penyaring lolos-rendah satu kutub (a kecil = lebih tumpul).
fn lowpass(v: &mut [f32], a: f32) {
    let mut y = 0.0;
    for x in v.iter_mut() {
        y += a * (*x - y);
        *x = y;
    }
}
fn highpass(v: &mut [f32], a: f32) {
    let mut lp = 0.0;
    for x in v.iter_mut() {
        lp += a * (*x - lp);
        *x -= lp;
    }
}
/// Gema ruangan: salinan tertunda yang makin redup dan tumpul.
fn room(v: &mut Vec<f32>, delays: &[(f32, f32)]) {
    let src = v.clone();
    for &(d, g) in delays {
        let off = (d * RATE as f32) as usize;
        let mut c = src.clone();
        lowpass(&mut c, 0.3);
        for i in off..v.len() {
            v[i] += c[i - off] * g;
        }
    }
}
fn finish(mut v: Vec<f32>, peak: f32) -> Vec<u8> {
    let m = v.iter().fold(0.0f32, |a, b| a.max(b.abs())).max(1e-4);
    // lembutkan puncak seperti kompresor
    for x in v.iter_mut() {
        *x = (*x / m * 1.4).tanh() * peak;
    }
    // fade-out singkat agar tidak ada klik di ujung
    let n = v.len();
    let fo = (0.01 * RATE as f32) as usize;
    for i in 0..fo.min(n) {
        v[n - 1 - i] *= i as f32 / fo as f32;
    }
    make_wav(&v)
}
/// Bunyi logam/kayu: sinus teredam pada beberapa frekuensi + letupan noise sesaat.
fn click(v: &mut [f32], t0: f32, freqs: &[f32], decay: f32, amp: f32, r: &mut Rng) {
    let s = (t0 * RATE as f32) as usize;
    for i in s..v.len() {
        let u = tm(i - s);
        let e = (-u * decay).exp();
        if e < 0.002 {
            break;
        }
        let mut x = 0.0;
        for (k, f) in freqs.iter().enumerate() {
            x += (u * 2.0 * PI * f).sin() * (0.6 / (1.0 + k as f32));
        }
        let burst = if u < 0.004 { r.n() * 0.8 } else { 0.0 };
        v[i] += (x + burst) * e * amp;
    }
}
fn thump(v: &mut [f32], t0: f32, f0: f32, f1: f32, decay: f32, amp: f32) {
    let s = (t0 * RATE as f32) as usize;
    let mut ph = 0.0f32;
    for i in s..v.len() {
        let u = tm(i - s);
        let e = (-u * decay).exp();
        if e < 0.002 {
            break;
        }
        let f = f1 + (f0 - f1) * (-u * 18.0).exp();
        ph += 2.0 * PI * f / RATE as f32;
        v[i] += ph.sin() * e * amp;
    }
}
fn noise_burst(v: &mut [f32], t0: f32, len: f32, lp: f32, decay: f32, amp: f32, r: &mut Rng) {
    let s = (t0 * RATE as f32) as usize;
    let n = ((len * RATE as f32) as usize).min(v.len().saturating_sub(s));
    let mut seg: Vec<f32> = (0..n).map(|_| r.n()).collect();
    lowpass(&mut seg, lp);
    for (i, x) in seg.iter().enumerate() {
        v[s + i] += x * (-tm(i) * decay).exp() * amp;
    }
}

pub fn shot() -> Vec<u8> {
    let mut r = Rng(7);
    let mut v = buf(1.8);
    // retakan tajam + ledakan rendah + gemuruh ekor
    let mut crack: Vec<f32> = (0..v.len()).map(|_| r.n()).collect();
    highpass(&mut crack, 0.25);
    for (i, x) in crack.iter().enumerate() {
        v[i] += x * (-tm(i) * 70.0).exp() * 1.0;
    }
    noise_burst(&mut v, 0.0, 0.5, 0.18, 14.0, 0.9, &mut r);
    noise_burst(&mut v, 0.0, 1.2, 0.04, 5.0, 1.3, &mut r);
    thump(&mut v, 0.0, 120.0, 38.0, 6.0, 1.4);
    room(&mut v, &[(0.07, 0.45), (0.16, 0.3), (0.29, 0.22), (0.47, 0.14), (0.7, 0.08)]);
    finish(v, 0.95)
}

pub fn reload() -> Vec<u8> {
    let mut r = Rng(11);
    let mut v = buf(1.3);
    // dua peluru masuk (klik logam + tumpul plastik), lalu pompa: klak-klik
    for t0 in [0.0f32, 0.32] {
        click(&mut v, t0, &[2600.0, 4100.0], 120.0, 0.35, &mut r);
        thump(&mut v, t0 + 0.02, 220.0, 130.0, 55.0, 0.5);
    }
    click(&mut v, 0.7, &[900.0, 1700.0, 3200.0], 55.0, 0.6, &mut r);
    thump(&mut v, 0.7, 150.0, 90.0, 40.0, 0.5);
    click(&mut v, 0.83, &[1300.0, 2400.0], 70.0, 0.55, &mut r);
    room(&mut v, &[(0.05, 0.25), (0.13, 0.12)]);
    finish(v, 0.7)
}

pub fn pickup() -> Vec<u8> {
    let mut v = buf(0.7);
    for (t0, f) in [(0.0f32, 880.0f32), (0.09, 1318.5)] {
        let s = (t0 * RATE as f32) as usize;
        for i in s..v.len() {
            let u = tm(i - s);
            let e = (-u * 7.0).exp();
            v[i] += ((u * 2.0 * PI * f).sin() + 0.4 * (u * 2.0 * PI * f * 2.76).sin() * (-u * 18.0).exp()) * e * 0.5;
        }
    }
    room(&mut v, &[(0.1, 0.2)]);
    finish(v, 0.6)
}

/// Langkah di lantai kayu; 3 variasi supaya tidak terdengar berulang.
pub fn step(k: u32) -> Vec<u8> {
    let mut r = Rng(100 + k * 37);
    let mut v = buf(0.22);
    let f = [92.0, 108.0, 80.0][(k % 3) as usize];
    thump(&mut v, 0.0, f * 1.6, f, 38.0, 1.0);
    noise_burst(&mut v, 0.0, 0.1, 0.12 + 0.05 * k as f32, 48.0, 0.6, &mut r);
    click(&mut v, 0.0, &[[620.0, 540.0, 700.0][(k % 3) as usize]], 140.0, 0.15, &mut r);
    // sol sepatu bergesek sedikit
    noise_burst(&mut v, 0.03, 0.08, 0.3, 40.0, 0.12, &mut r);
    finish(v, 0.7)
}

pub fn crash() -> Vec<u8> {
    let mut r = Rng(21);
    let mut v = buf(1.0);
    noise_burst(&mut v, 0.0, 0.5, 0.1, 12.0, 1.0, &mut r);
    thump(&mut v, 0.0, 190.0, 80.0, 14.0, 1.1);
    // barang berguling / memantul
    for (i, t0) in [0.09f32, 0.19, 0.29, 0.38, 0.45].iter().enumerate() {
        click(&mut v, *t0, &[420.0 + 90.0 * i as f32, 1100.0], 45.0, 0.3 / (1.0 + i as f32 * 0.4), &mut r);
        thump(&mut v, *t0, 160.0, 90.0, 40.0, 0.35 / (1.0 + i as f32 * 0.5));
    }
    room(&mut v, &[(0.08, 0.3), (0.19, 0.18)]);
    finish(v, 0.85)
}

pub fn shatter() -> Vec<u8> {
    let mut r = Rng(33);
    let mut v = buf(1.4);
    let mut hiss: Vec<f32> = (0..v.len()).map(|_| r.n()).collect();
    highpass(&mut hiss, 0.45);
    for (i, x) in hiss.iter().enumerate() {
        v[i] += x * (-tm(i) * 11.0).exp() * 0.7;
    }
    thump(&mut v, 0.0, 260.0, 120.0, 30.0, 0.5);
    // serpihan jatuh berdenting satu per satu
    for k in 0..16 {
        let t0 = 0.04 + 0.06 * k as f32 + 0.03 * r.n().abs();
        let f = 2200.0 + 4200.0 * r.n().abs();
        click(&mut v, t0, &[f, f * 1.51], 45.0 + 50.0 * r.n().abs(), 0.28 * (-(k as f32) * 0.12).exp(), &mut r);
    }
    room(&mut v, &[(0.06, 0.25), (0.15, 0.15), (0.3, 0.08)]);
    finish(v, 0.85)
}

pub fn frame() -> Vec<u8> {
    let mut r = Rng(44);
    let mut v = buf(1.0);
    thump(&mut v, 0.0, 130.0, 70.0, 16.0, 1.0);
    noise_burst(&mut v, 0.0, 0.2, 0.2, 35.0, 0.7, &mut r);
    click(&mut v, 0.11, &[700.0, 1300.0], 60.0, 0.35, &mut r);
    click(&mut v, 0.2, &[900.0, 1900.0], 70.0, 0.25, &mut r);
    for k in 0..5 {
        click(&mut v, 0.04 + 0.05 * k as f32, &[3000.0 + 700.0 * k as f32], 60.0, 0.12, &mut r);
    }
    room(&mut v, &[(0.07, 0.2), (0.17, 0.1)]);
    finish(v, 0.8)
}

pub fn lock() -> Vec<u8> {
    let mut r = Rng(55);
    let mut v = buf(0.7);
    click(&mut v, 0.0, &[2300.0, 3700.0, 5200.0], 75.0, 0.5, &mut r);
    click(&mut v, 0.16, &[1500.0, 2900.0], 65.0, 0.6, &mut r);
    thump(&mut v, 0.16, 240.0, 140.0, 50.0, 0.3);
    room(&mut v, &[(0.04, 0.2)]);
    finish(v, 0.7)
}

pub fn touch() -> Vec<u8> {
    let mut r = Rng(66);
    let mut v = buf(0.2);
    noise_burst(&mut v, 0.0, 0.15, 0.08, 30.0, 0.9, &mut r);
    thump(&mut v, 0.0, 160.0, 100.0, 40.0, 0.4);
    finish(v, 0.45)
}

/// Pintu terbuka: engsel berderit (gigi gergaji tersaring, frekuensi naik turun).
pub fn door_open() -> Vec<u8> {
    let mut r = Rng(77);
    let mut v = buf(1.1);
    let mut ph = 0.0f32;
    for i in 0..v.len() {
        let t = tm(i);
        let f = 150.0 + 70.0 * (t * 5.0).sin() + 120.0 * t;
        ph = (ph + f / RATE as f32).fract();
        let saw = ph * 2.0 - 1.0;
        let tri = 1.0 - ((t - 0.5) / 0.55).abs().min(1.0);
        let stick = 0.55 + 0.45 * (t * 2.0 * PI * 11.0).sin().abs();
        v[i] = saw * tri * stick * 0.5 + r.n() * 0.02 * tri;
    }
    lowpass(&mut v, 0.16);
    click(&mut v, 0.0, &[1400.0, 2600.0], 90.0, 0.35, &mut r);
    room(&mut v, &[(0.06, 0.2), (0.14, 0.1)]);
    finish(v, 0.55)
}

pub fn door_shut() -> Vec<u8> {
    let mut r = Rng(88);
    let mut v = buf(0.7);
    thump(&mut v, 0.0, 130.0, 58.0, 13.0, 1.3);
    noise_burst(&mut v, 0.0, 0.2, 0.12, 30.0, 0.7, &mut r);
    click(&mut v, 0.07, &[1800.0, 3100.0], 85.0, 0.4, &mut r);
    room(&mut v, &[(0.08, 0.3), (0.19, 0.16)]);
    finish(v, 0.85)
}

/// Suasana rumah malam hari: dengung rendah, angin, derak kayu; disambung mulus untuk diulang.
pub fn ambience() -> Vec<u8> {
    let mut r = Rng(99);
    let secs = 8.0;
    let cf = 0.5;
    let mut v = buf(secs + cf);
    let mut wind: Vec<f32> = (0..v.len()).map(|_| r.n()).collect();
    lowpass(&mut wind, 0.02);
    lowpass(&mut wind, 0.06);
    for (i, x) in v.iter_mut().enumerate() {
        let t = tm(i);
        let gust = 0.55 + 0.45 * (t * 2.0 * PI / secs * 2.0).sin();
        *x = wind[i] * 7.0 * gust + (t * 2.0 * PI * 50.0).sin() * 0.05 + (t * 2.0 * PI * 100.0).sin() * 0.02;
    }
    for t0 in [1.7f32, 4.9, 6.3] {
        click(&mut v, t0, &[310.0, 470.0], 18.0, 0.05, &mut r);
    }
    // sambung ujung dengan awal
    let n = (secs * RATE as f32) as usize;
    let c = (cf * RATE as f32) as usize;
    let mut out = v[..n].to_vec();
    for i in 0..c {
        let w = i as f32 / c as f32;
        out[i] = out[i] * w + v[n + i] * (1.0 - w);
    }
    finish(out, 0.5)
}
