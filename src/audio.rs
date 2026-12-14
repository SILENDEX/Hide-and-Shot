// Sintesis suara (tanpa file): dibuat per buffer supaya bisa memakai filter, resonansi bahan,
// peluruhan berlapis dan gema ruangan (reverb) sehingga lebih mirip rekaman nyata.
// Semua fungsi mengembalikan sampel mono (f32); `main.rs` membuat varian kiri-kanan dan teredam.
use super::RATE;
use std::f32::consts::PI;

struct Rng(u32);
impl Rng {
    fn n(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.0 >> 8) as f32 / 16777216.0) * 2.0 - 1.0
    }
    /// 0..1
    fn u(&mut self) -> f32 {
        self.n() * 0.5 + 0.5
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

/// Reverb ala Schroeder: empat penyaring sisir paralel (dengan peredaman nada tinggi) dan dua allpass.
/// `size` memperbesar ruangan, `wet` banyaknya gema. Ekor gema memperpanjang buffer.
fn reverb(v: &mut Vec<f32>, size: f32, wet: f32) {
    let rate = RATE as f32;
    let tail = ((0.35 + 0.9 * size) * rate) as usize;
    let n = v.len();
    v.resize(n + tail, 0.0);
    let src = v.clone();
    let mut out = vec![0.0f32; v.len()];
    for (d, g) in [(0.0297f32, 0.80f32), (0.0371, 0.78), (0.0411, 0.76), (0.0437, 0.74)] {
        let dl = ((d * size * rate) as usize).max(2);
        let mut line = vec![0.0f32; dl];
        let mut idx = 0usize;
        let mut lp = 0.0f32;
        for i in 0..src.len() {
            let y = line[idx];
            lp += 0.32 * (y - lp);
            line[idx] = src[i] + lp * g;
            idx = (idx + 1) % dl;
            out[i] += y;
        }
    }
    for (d, g) in [(0.0050f32, 0.7f32), (0.0017, 0.7)] {
        let dl = ((d * rate) as usize).max(2);
        let mut line = vec![0.0f32; dl];
        let mut idx = 0usize;
        for x in out.iter_mut() {
            let delayed = line[idx];
            let y = -g * *x + delayed;
            line[idx] = *x + g * y;
            idx = (idx + 1) % dl;
            *x = y;
        }
    }
    for i in 0..v.len() {
        v[i] += out[i] * wet * 0.3;
    }
}

/// Gema pantul awal (dinding terdekat): salinan tertunda yang makin redup dan tumpul.
fn early(v: &mut Vec<f32>, delays: &[(f32, f32)]) {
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

fn finish(mut v: Vec<f32>, peak: f32) -> Vec<f32> {
    let m = v.iter().fold(0.0f32, |a, b| a.max(b.abs())).max(1e-4);
    // lembutkan puncak seperti kompresor
    for x in v.iter_mut() {
        *x = (*x / m * 1.4).tanh() * peak;
    }
    // fade-out singkat agar tidak ada klik di ujung
    let n = v.len();
    let fo = (0.02 * RATE as f32) as usize;
    for i in 0..fo.min(n) {
        v[n - 1 - i] *= i as f32 / fo as f32;
    }
    v
}

/// Resonansi bahan: jumlah sinus teredam, tiap bagian (frekuensi, peluruhan, amplitudo relatif).
fn modal(v: &mut [f32], t0: f32, parts: &[(f32, f32, f32)], amp: f32, r: &mut Rng) {
    let s = (t0 * RATE as f32) as usize;
    let ph: Vec<f32> = parts.iter().map(|_| r.u() * 2.0 * PI).collect();
    for i in s..v.len() {
        let u = tm(i - s);
        let mut x = 0.0;
        let mut alive = false;
        for (k, &(f, dec, a)) in parts.iter().enumerate() {
            let e = (-u * dec).exp();
            if e > 0.002 {
                alive = true;
                x += (u * 2.0 * PI * f + ph[k]).sin() * e * a;
            }
        }
        if !alive {
            break;
        }
        v[i] += x * amp;
    }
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
/// Gesekan kain / kulit: noise pita menengah dengan selubung naik-turun.
fn rustle(v: &mut [f32], t0: f32, len: f32, amp: f32, r: &mut Rng) {
    let s = (t0 * RATE as f32) as usize;
    let n = ((len * RATE as f32) as usize).min(v.len().saturating_sub(s));
    let mut seg: Vec<f32> = (0..n).map(|_| r.n()).collect();
    highpass(&mut seg, 0.25);
    lowpass(&mut seg, 0.55);
    for (i, x) in seg.iter().enumerate() {
        let u = i as f32 / n.max(1) as f32;
        let env = (u * PI).sin().powf(0.7) * (0.6 + 0.4 * (u * 40.0 + r.u()).sin().abs());
        v[s + i] += x * env * amp;
    }
}

// ---------------------------------------------------------------- senjata

pub fn shot() -> Vec<f32> {
    let mut r = Rng(7);
    let mut v = buf(1.2);
    // retakan tajam + ledakan rendah + gemuruh ekor
    let mut crack: Vec<f32> = (0..v.len()).map(|_| r.n()).collect();
    highpass(&mut crack, 0.25);
    for (i, x) in crack.iter().enumerate() {
        v[i] += x * (-tm(i) * 70.0).exp() * 1.0;
    }
    noise_burst(&mut v, 0.0, 0.5, 0.18, 14.0, 0.9, &mut r);
    noise_burst(&mut v, 0.0, 0.6, 0.2, 9.0, 0.9, &mut r);
    thump(&mut v, 0.0, 170.0, 75.0, 16.0, 0.7);
    early(&mut v, &[(0.05, 0.4), (0.11, 0.28)]);
    reverb(&mut v, 1.6, 1.0);
    finish(v, 0.95)
}

pub fn reload() -> Vec<f32> {
    let mut r = Rng(11);
    let mut v = buf(1.1);
    // dua peluru masuk (klik logam + tumpul plastik), lalu pompa: klak-klik
    for t0 in [0.0f32, 0.32] {
        click(&mut v, t0, &[2600.0, 4100.0], 120.0, 0.35, &mut r);
        thump(&mut v, t0 + 0.02, 220.0, 130.0, 55.0, 0.5);
        rustle(&mut v, t0 - 0.0, 0.05, 0.15, &mut r);
    }
    click(&mut v, 0.7, &[900.0, 1700.0, 3200.0], 55.0, 0.6, &mut r);
    thump(&mut v, 0.7, 150.0, 90.0, 40.0, 0.5);
    click(&mut v, 0.83, &[1300.0, 2400.0], 70.0, 0.55, &mut r);
    early(&mut v, &[(0.05, 0.25)]);
    reverb(&mut v, 0.9, 0.6);
    finish(v, 0.7)
}

// ---------------------------------------------------------------- tangan

/// Menggenggam barang: gesekan kulit sarung tangan + ketukan tumpul.
pub fn grab() -> Vec<f32> {
    let mut r = Rng(12);
    let mut v = buf(0.3);
    rustle(&mut v, 0.0, 0.16, 0.5, &mut r);
    thump(&mut v, 0.1, 150.0, 95.0, 45.0, 0.45);
    noise_burst(&mut v, 0.1, 0.05, 0.2, 60.0, 0.25, &mut r);
    reverb(&mut v, 0.5, 0.3);
    finish(v, 0.55)
}

/// Kunci: gemerincing logam kecil bertalu-talu.
fn key_jingle_syn(variant: u32) -> Vec<f32> {
    let mut r = Rng(120 + variant * 13);
    let mut v = buf(0.5);
    let n = 5 + variant as usize;
    for k in 0..n {
        let t0 = 0.0 + 0.045 * k as f32 + 0.02 * r.u();
        let f = 3000.0 + 2400.0 * r.u();
        modal(
            &mut v,
            t0,
            &[(f, 38.0, 1.0), (f * 1.58, 55.0, 0.6), (f * 2.4, 80.0, 0.35), (f * 3.7, 120.0, 0.2)],
            0.35 / (1.0 + k as f32 * 0.25),
            &mut r,
        );
    }
    rustle(&mut v, 0.0, 0.08, 0.08, &mut r);
    reverb(&mut v, 0.6, 0.35);
    finish(v, 0.55)
}

/// Gembok terbuka: klik pegas, jeruji logam terlepas, rantai bergemerincing.
fn unlatch_syn() -> Vec<f32> {
    let mut r = Rng(56);
    let mut v = buf(0.9);
    click(&mut v, 0.0, &[2300.0, 3700.0, 5200.0], 75.0, 0.5, &mut r);
    modal(&mut v, 0.14, &[(1900.0, 30.0, 1.0), (3100.0, 45.0, 0.5)], 0.45, &mut r);
    thump(&mut v, 0.14, 240.0, 120.0, 40.0, 0.45);
    for k in 0..6 {
        let f = 1500.0 + 2500.0 * r.u();
        modal(&mut v, 0.3 + 0.05 * k as f32, &[(f, 50.0, 1.0), (f * 1.9, 80.0, 0.4)], 0.22 / (1.0 + k as f32 * 0.4), &mut r);
    }
    reverb(&mut v, 0.9, 0.5);
    finish(v, 0.75)
}

// ---------------------------------------------------------------- langkah kaki

/// Langkah di lantai kayu: tumit, papan berderak, ujung sepatu; 4 variasi.
fn step_syn(k: u32) -> Vec<f32> {
    let mut r = Rng(100 + k * 37);
    let mut v = buf(0.24);
    let f = [92.0, 108.0, 80.0, 99.0][(k % 4) as usize];
    // tumit
    thump(&mut v, 0.0, f * 1.7, f, 36.0, 1.0);
    noise_burst(&mut v, 0.0, 0.08, 0.12 + 0.04 * (k % 3) as f32, 55.0, 0.6, &mut r);
    // papan kayu bergetar
    modal(
        &mut v,
        0.0,
        &[(180.0 + 25.0 * k as f32, 32.0, 0.5), (340.0 + 40.0 * k as f32, 45.0, 0.3), (620.0, 70.0, 0.15)],
        0.35,
        &mut r,
    );
    // ujung sepatu menapak sesaat kemudian
    thump(&mut v, 0.07, f * 1.3, f * 0.9, 50.0, 0.3);
    noise_burst(&mut v, 0.07, 0.06, 0.3, 50.0, 0.18, &mut r);
    // derak papan sesekali
    if k == 3 {
        let s = (0.04 * RATE as f32) as usize;
        for i in s..v.len() {
            let u = tm(i - s);
            let fr = 260.0 + 90.0 * u * 4.0;
            v[i] += (u * 2.0 * PI * fr).sin() * (-u * 18.0).exp() * 0.12 * (0.5 + 0.5 * (u * 200.0).sin());
        }
    }
    reverb(&mut v, 0.5, 0.25);
    finish(v, 0.7)
}

/// Langkah di keramik (dapur, kamar mandi, ruang depan): klik tumit tajam dan gema berongga.
fn step_tile_syn(k: u32) -> Vec<f32> {
    let mut r = Rng(300 + k * 41);
    let mut v = buf(0.26);
    thump(&mut v, 0.0, 170.0, 110.0, 50.0, 0.7);
    click(&mut v, 0.0, &[1700.0 + 160.0 * k as f32, 3300.0, 5200.0], 140.0, 0.45, &mut r);
    modal(&mut v, 0.0, &[(760.0 + 70.0 * k as f32, 60.0, 0.4), (1480.0, 90.0, 0.2)], 0.3, &mut r);
    noise_burst(&mut v, 0.0, 0.03, 0.4, 150.0, 0.3, &mut r);
    thump(&mut v, 0.075, 150.0, 100.0, 60.0, 0.25);
    click(&mut v, 0.075, &[1400.0, 2800.0], 160.0, 0.18, &mut r);
    reverb(&mut v, 0.8, 0.6);
    finish(v, 0.68)
}

// ---------------------------------------------------------------- benda jatuh (menurut bahan)

fn crash_syn() -> Vec<f32> {
    let mut r = Rng(21);
    let mut v = buf(0.9);
    noise_burst(&mut v, 0.0, 0.5, 0.1, 12.0, 1.0, &mut r);
    thump(&mut v, 0.0, 190.0, 80.0, 14.0, 1.1);
    // barang berguling / memantul
    for (i, t0) in [0.09f32, 0.19, 0.29, 0.38, 0.45].iter().enumerate() {
        click(&mut v, *t0, &[420.0 + 90.0 * i as f32, 1100.0], 45.0, 0.3 / (1.0 + i as f32 * 0.4), &mut r);
        thump(&mut v, *t0, 160.0, 90.0, 40.0, 0.35 / (1.0 + i as f32 * 0.5));
    }
    early(&mut v, &[(0.08, 0.3)]);
    reverb(&mut v, 1.0, 0.6);
    finish(v, 0.85)
}

/// Logam (emas, piala): denting nyaring dengan nada tak harmonis, lalu bergetar pelan.
fn hit_metal_syn(variant: u32) -> Vec<f32> {
    let mut r = Rng(400 + variant * 29);
    let mut v = buf(0.9);
    let s = 1.0 + 0.12 * variant as f32;
    // benturan awal + dua pantulan kecil
    for (k, t0) in [0.0f32, 0.11, 0.19].iter().enumerate() {
        let a = 1.0 / (1.0 + k as f32 * 1.1);
        modal(
            &mut v,
            *t0,
            &[
                (540.0 * s, 9.0, 1.0),
                (1330.0 * s, 14.0, 0.7),
                (2410.0 * s, 20.0, 0.5),
                (3870.0 * s, 32.0, 0.35),
                (5650.0 * s, 48.0, 0.2),
            ],
            0.5 * a,
            &mut r,
        );
        thump(&mut v, *t0, 210.0, 95.0, 34.0, 0.45 * a);
        noise_burst(&mut v, *t0, 0.02, 0.4, 150.0, 0.3 * a, &mut r);
    }
    reverb(&mut v, 0.9, 0.55);
    finish(v, 0.8)
}

/// Kayu / plastik keras (laptop, kotak perhiasan, jam): ketukan berongga.
fn hit_hard_syn(variant: u32) -> Vec<f32> {
    let mut r = Rng(500 + variant * 31);
    let mut v = buf(0.6);
    let s = 1.0 + 0.1 * variant as f32;
    for (k, t0) in [0.0f32, 0.09, 0.15].iter().enumerate() {
        let a = 1.0 / (1.0 + k as f32 * 1.4);
        modal(&mut v, *t0, &[(330.0 * s, 38.0, 1.0), (790.0 * s, 52.0, 0.6), (1510.0 * s, 85.0, 0.3)], 0.6 * a, &mut r);
        thump(&mut v, *t0, 170.0, 80.0, 36.0, 0.7 * a);
        noise_burst(&mut v, *t0, 0.03, 0.25, 90.0, 0.35 * a, &mut r);
    }
    reverb(&mut v, 0.7, 0.45);
    finish(v, 0.8)
}

/// Kain / karung koin: gedebuk tumpul, koin bergemerincing di dalam.
fn hit_soft_syn(variant: u32) -> Vec<f32> {
    let mut r = Rng(600 + variant * 17);
    let mut v = buf(0.7);
    thump(&mut v, 0.0, 120.0, 62.0, 22.0, 1.0);
    noise_burst(&mut v, 0.0, 0.12, 0.07, 28.0, 0.7, &mut r);
    rustle(&mut v, 0.02, 0.18, 0.25, &mut r);
    for k in 0..7 {
        let f = 2600.0 + 2800.0 * r.u();
        modal(&mut v, 0.04 + 0.04 * k as f32 + 0.02 * r.u(), &[(f, 55.0, 1.0), (f * 1.5, 80.0, 0.4)], 0.16 * (-(k as f32) * 0.2).exp(), &mut r);
    }
    reverb(&mut v, 0.6, 0.3);
    finish(v, 0.75)
}

/// Keramik / kaca tebal yang belum pecah: denting tinggi dan getar singkat.
fn hit_ceramic_syn(variant: u32) -> Vec<f32> {
    let mut r = Rng(700 + variant * 23);
    let mut v = buf(0.7);
    let s = 1.0 + 0.08 * variant as f32;
    modal(
        &mut v,
        0.0,
        &[(960.0 * s, 20.0, 1.0), (2250.0 * s, 28.0, 0.7), (3820.0 * s, 40.0, 0.45), (5900.0 * s, 60.0, 0.25)],
        0.6,
        &mut r,
    );
    thump(&mut v, 0.0, 190.0, 90.0, 30.0, 0.7);
    noise_burst(&mut v, 0.0, 0.02, 0.45, 160.0, 0.4, &mut r);
    modal(&mut v, 0.12, &[(1150.0 * s, 26.0, 1.0), (2700.0 * s, 38.0, 0.5)], 0.25, &mut r);
    reverb(&mut v, 0.8, 0.5);
    finish(v, 0.8)
}

fn shatter_syn() -> Vec<f32> {
    let mut r = Rng(33);
    let mut v = buf(1.2);
    let mut hiss: Vec<f32> = (0..v.len()).map(|_| r.n()).collect();
    highpass(&mut hiss, 0.45);
    for (i, x) in hiss.iter().enumerate() {
        v[i] += x * (-tm(i) * 11.0).exp() * 0.7;
    }
    thump(&mut v, 0.0, 260.0, 120.0, 30.0, 0.5);
    // serpihan jatuh berdenting satu per satu
    for k in 0..18 {
        let t0 = 0.04 + 0.055 * k as f32 + 0.03 * r.n().abs();
        let f = 2200.0 + 4200.0 * r.n().abs();
        modal(
            &mut v,
            t0,
            &[(f, 45.0 + 50.0 * r.n().abs(), 1.0), (f * 1.51, 70.0, 0.5), (f * 2.3, 110.0, 0.25)],
            0.28 * (-(k as f32) * 0.12).exp(),
            &mut r,
        );
    }
    reverb(&mut v, 1.1, 0.7);
    finish(v, 0.85)
}

fn frame_syn() -> Vec<f32> {
    let mut r = Rng(44);
    let mut v = buf(0.9);
    thump(&mut v, 0.0, 130.0, 70.0, 16.0, 1.0);
    noise_burst(&mut v, 0.0, 0.2, 0.2, 35.0, 0.7, &mut r);
    click(&mut v, 0.11, &[700.0, 1300.0], 60.0, 0.35, &mut r);
    click(&mut v, 0.2, &[900.0, 1900.0], 70.0, 0.25, &mut r);
    for k in 0..5 {
        click(&mut v, 0.04 + 0.05 * k as f32, &[3000.0 + 700.0 * k as f32], 60.0, 0.12, &mut r);
    }
    early(&mut v, &[(0.07, 0.2)]);
    reverb(&mut v, 0.9, 0.5);
    finish(v, 0.8)
}

fn lock_syn() -> Vec<f32> {
    let mut r = Rng(55);
    let mut v = buf(0.6);
    modal(&mut v, 0.0, &[(2300.0, 40.0, 1.0), (3700.0, 60.0, 0.6), (5200.0, 90.0, 0.35)], 0.5, &mut r);
    click(&mut v, 0.0, &[2300.0], 120.0, 0.25, &mut r);
    modal(&mut v, 0.16, &[(1500.0, 32.0, 1.0), (2900.0, 55.0, 0.5)], 0.55, &mut r);
    thump(&mut v, 0.16, 240.0, 140.0, 50.0, 0.3);
    reverb(&mut v, 0.7, 0.4);
    finish(v, 0.7)
}

pub fn touch() -> Vec<f32> {
    let mut r = Rng(66);
    let mut v = buf(0.2);
    noise_burst(&mut v, 0.0, 0.12, 0.22, 35.0, 0.9, &mut r);
    finish(v, 0.45)
}

// ---------------------------------------------------------------- pintu

/// Pintu terbuka: klik gerendel, engsel berderit (gigi gergaji tersaring, frekuensi naik turun), kayu bergerak.
pub fn door_open(variant: u32) -> Vec<f32> {
    let mut r = Rng(77 + variant * 19);
    let mut v = buf(1.2);
    let base = 140.0 + 35.0 * variant as f32;
    let mut ph = 0.0f32;
    let mut slip = 0.0f32;
    for i in 0..v.len() {
        let t = tm(i);
        let f = base + 60.0 * (t * 4.0 + variant as f32).sin() + 110.0 * t;
        ph = (ph + f / RATE as f32).fract();
        let saw = ph * 2.0 - 1.0;
        let tri = 1.0 - ((t - 0.55) / 0.6).abs().min(1.0);
        // gesekan melekat-lepas (stick-slip) yang tidak beraturan
        if i % 220 == 0 {
            slip = 0.45 + 0.55 * r.u();
        }
        v[i] = saw * tri * slip * 0.5 + r.n() * 0.025 * tri;
    }
    lowpass(&mut v, 0.17);
    // resonansi engsel logam
    modal(&mut v, 0.1, &[(980.0 + 120.0 * variant as f32, 6.0, 0.25), (1760.0, 8.0, 0.12)], 0.4, &mut r);
    // gerendel
    click(&mut v, 0.0, &[1100.0, 2300.0, 3900.0], 110.0, 0.4, &mut r);
    thump(&mut v, 0.0, 150.0, 80.0, 40.0, 0.35);
    rustle(&mut v, 0.0, 0.06, 0.12, &mut r);
    early(&mut v, &[(0.06, 0.2)]);
    reverb(&mut v, 1.0, 0.5);
    finish(v, 0.55)
}

fn door_shut_syn(variant: u32) -> Vec<f32> {
    let mut r = Rng(88 + variant * 23);
    let mut v = buf(0.8);
    thump(&mut v, 0.0, 130.0 - 10.0 * variant as f32, 58.0, 13.0, 1.3);
    noise_burst(&mut v, 0.0, 0.2, 0.12, 30.0, 0.7, &mut r);
    modal(&mut v, 0.0, &[(210.0, 14.0, 0.5), (430.0, 22.0, 0.3), (880.0, 36.0, 0.15)], 0.5, &mut r);
    // gerendel masuk
    click(&mut v, 0.07, &[1800.0, 3100.0], 85.0, 0.4, &mut r);
    reverb(&mut v, 1.1, 0.6);
    finish(v, 0.85)
}

// ---------------------------------------------------------------- suasana

/// Suasana rumah malam hari: dengung kulkas, angin, jangkrik di luar, derak kayu; disambung mulus untuk diulang.
pub fn ambience() -> Vec<f32> {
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
        // dengung kulkas / listrik rumah
        let hum = (t * 2.0 * PI * 50.0).sin() * 0.05 + (t * 2.0 * PI * 100.0).sin() * 0.03 + (t * 2.0 * PI * 150.0).sin() * 0.008;
        *x = wind[i] * 7.0 * gust + hum;
    }
    // jangkrik: rentetan denyut nada tinggi, beberapa kelompok bergantian
    for (k, (start, len, f)) in [(0.3f32, 2.4f32, 4300.0f32), (3.0, 2.0, 4650.0), (5.6, 2.6, 4300.0), (1.4, 1.8, 5100.0)].iter().enumerate() {
        let s = (*start * RATE as f32) as usize;
        let n = (*len * RATE as f32) as usize;
        for j in 0..n {
            let i = s + j;
            if i >= v.len() {
                break;
            }
            let t = j as f32 / RATE as f32;
            let pulse = ((t * 2.0 * PI * (28.0 + 2.0 * k as f32)).sin().max(0.0)).powf(2.0);
            let train = ((t * 2.0 * PI * 3.2).sin() * 0.5 + 0.5).powf(0.6);
            let env = (j as f32 / n as f32 * PI).sin();
            v[i] += (t * 2.0 * PI * f).sin() * pulse * train * env * 0.012;
        }
    }
    for t0 in [1.7f32, 4.9, 6.3] {
        modal(&mut v, t0, &[(310.0, 18.0, 1.0), (470.0, 22.0, 0.6), (690.0, 30.0, 0.3)], 0.05, &mut r);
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

// ---------------------------------------------------------------- pengolahan akhir

/// Versi teredam (jauh / terhalang dinding / beda lantai): nada tinggi hilang, sedikit lebih pelan.
pub fn muffle(v: &[f32]) -> Vec<f32> {
    let mut o = v.to_vec();
    lowpass(&mut o, 0.1);
    lowpass(&mut o, 0.16);
    for x in o.iter_mut() {
        *x *= 1.5;
    }
    o
}

/// WAV stereo 16-bit dengan panning (-1 kiri .. 1 kanan): selisih volume antar telinga dan sedikit
/// selisih waktu (telinga yang jauh mendengar belakangan) supaya arah suara terasa.
pub fn stereo_wav(v: &[f32], pan: f32) -> Vec<u8> {
    let gl = 1.0 - 0.82 * pan.max(0.0);
    let gr = 1.0 - 0.82 * (-pan).max(0.0);
    let dly = (pan.abs() * 10.0).round() as usize;
    let n = v.len() + dly;
    let mut data = Vec::with_capacity(n * 4);
    for i in 0..n {
        let near = if i < v.len() { v[i] } else { 0.0 };
        let far = if i >= dly && i - dly < v.len() { v[i - dly] } else { 0.0 };
        let (l, r) = if pan > 0.0 { (far * gl, near * gr) } else if pan < 0.0 { (near * gl, far * gr) } else { (near, near) };
        for x in [l, r] {
            data.extend_from_slice(&((x.clamp(-1.0, 1.0) * 30000.0) as i16).to_le_bytes());
        }
    }
    wav_header(&data, 2)
}

/// WAV mono 16-bit (dipakai untuk suasana yang diputar berulang).
pub fn mono_wav(v: &[f32]) -> Vec<u8> {
    let mut data = Vec::with_capacity(v.len() * 2);
    for x in v {
        data.extend_from_slice(&((x.clamp(-1.0, 1.0) * 30000.0) as i16).to_le_bytes());
    }
    wav_header(&data, 1)
}

fn wav_header(data: &[u8], channels: u16) -> Vec<u8> {
    let mut out = Vec::with_capacity(44 + data.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2 * channels as u32).to_le_bytes());
    out.extend_from_slice(&(2 * channels).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    out
}

// ---------------------------------------------------------------- rekaman asli + lapisan sintesis

/// Rekaman asli dinormalkan ke puncak `peak`.
fn real(name: &str, peak: f32) -> Vec<f32> {
    let mut v = crate::samples::get(name);
    let m = v.iter().fold(0.0f32, |a, b| a.max(b.abs())).max(1e-4);
    for x in v.iter_mut() {
        *x *= peak / m;
    }
    v
}
/// Campurkan `src` ke `dst` mulai detik `t0` dengan penguatan `g` (dst diperpanjang bila perlu).
fn mix(dst: &mut Vec<f32>, src: &[f32], t0: f32, g: f32) {
    let off = (t0 * RATE as f32) as usize;
    if dst.len() < off + src.len() {
        dst.resize(off + src.len(), 0.0);
    }
    for (i, x) in src.iter().enumerate() {
        dst[off + i] += x * g;
    }
}
/// Rekaman utama + sedikit gema ruangan + lapisan sintesis tipis, lalu dibatasi puncaknya.
fn layered(name: &str, peak: f32, size: f32, wet: f32, synth: Option<(Vec<f32>, f32)>) -> Vec<f32> {
    let mut v = real(name, 0.9);
    if let Some((s, g)) = synth {
        mix(&mut v, &s, 0.0, g);
    }
    if wet > 0.0 {
        reverb(&mut v, size, wet);
    }
    let m = v.iter().fold(0.0f32, |a, b| a.max(b.abs())).max(1e-4);
    for x in v.iter_mut() {
        *x *= peak / m;
    }
    v
}

pub fn step(k: u32) -> Vec<f32> {
    layered(&format!("step_wood_{}", k % 5), 0.75, 0.5, 0.18, None)
}
pub fn step_tile(k: u32) -> Vec<f32> {
    // keramik: rekaman beton + gema berongga
    layered(&format!("step_tile_{}", k % 5), 0.8, 0.8, 0.5, None)
}
pub fn hit_metal(v: u32) -> Vec<f32> {
    layered(&format!("metal_{}", v % 3), 0.85, 0.8, 0.35, Some((hit_metal_syn(v), 0.2)))
}
pub fn hit_hard(v: u32) -> Vec<f32> {
    layered(&format!("hard_{}", v % 3), 0.85, 0.7, 0.3, Some((hit_hard_syn(v), 0.15)))
}
pub fn hit_soft(v: u32) -> Vec<f32> {
    layered(&format!("soft_{}", v % 3), 0.85, 0.6, 0.2, Some((hit_soft_syn(v), 0.3)))
}
pub fn hit_ceramic(v: u32) -> Vec<f32> {
    layered(&format!("ceramic_{}", v % 3), 0.85, 0.8, 0.35, Some((hit_ceramic_syn(v), 0.15)))
}
pub fn shatter() -> Vec<f32> {
    let mut v = layered("glass_1", 0.9, 1.0, 0.5, None);
    mix(&mut v, &shatter_syn(), 0.0, 0.55);
    finish(v, 0.9)
}
pub fn crash() -> Vec<f32> {
    layered("wood_heavy_0", 0.9, 1.0, 0.45, Some((crash_syn(), 0.25)))
}
pub fn frame() -> Vec<f32> {
    layered("wood_heavy_1", 0.85, 0.9, 0.4, Some((frame_syn(), 0.35)))
}
pub fn key_jingle(v: u32) -> Vec<f32> {
    layered(&format!("metal_light_{}", v % 3), 0.7, 0.6, 0.3, Some((key_jingle_syn(v), 0.9)))
}
pub fn lock() -> Vec<f32> {
    layered("metal_light_1", 0.75, 0.7, 0.35, Some((lock_syn(), 0.5)))
}
pub fn unlatch() -> Vec<f32> {
    layered("metal_heavy_0", 0.8, 0.9, 0.4, Some((unlatch_syn(), 0.7)))
}
pub fn door_shut(v: u32) -> Vec<f32> {
    let mut s = real(&format!("wood_heavy_{}", v % 2), 0.9);
    lowpass(&mut s, 0.45);
    mix(&mut s, &door_shut_syn(v), 0.0, 0.3);
    reverb(&mut s, 1.1, 0.55);
    finish(s, 0.85)
}

// ---------------------------------------------------------------- mobil, polisi, telepon, sapu, pintu dobrak

/// Filter lolos-pita sederhana (highpass lalu lowpass) pada salinan.
fn band(v: &[f32], hp: f32, lp: f32) -> Vec<f32> {
    let mut o = v.to_vec();
    highpass(&mut o, hp);
    lowpass(&mut o, lp);
    o
}

/// Mesin mobil: starter berderak, lalu menyala dan idle (harmonik pembakaran, bukan noise rendah).
pub fn engine() -> Vec<f32> {
    let mut r = Rng(901);
    let mut v = buf(3.2);
    // starter: motor berputar dengan dengkul kompresi
    for i in 0..(0.85 * RATE as f32) as usize {
        let t = tm(i);
        let f = 70.0 + 45.0 * (t * 2.0 * PI * 5.5).sin().abs();
        let pulse = 0.55 + 0.45 * (t * 2.0 * PI * 9.0).sin();
        v[i] += (t * 2.0 * PI * f).sin() * pulse * 0.55 + (t * 2.0 * PI * 480.0).sin() * 0.08 * pulse;
        if i % 600 < 50 {
            v[i] += r.n() * 0.04;
        }
    }
    // mesin hidup: frekuensi pembakaran naik dari 14 Hz ke 27 Hz, banyak harmonik, ketidakteraturan kecil
    let start = (0.8 * RATE as f32) as usize;
    let mut ph = 0.0f32;
    let mut rough = 1.0f32;
    for i in start..v.len() {
        let t = tm(i - start);
        let rpm = 27.0 - 13.0 * (-t * 5.0).exp();
        ph += 2.0 * PI * rpm / RATE as f32;
        if (i - start) % 1100 == 0 {
            rough = 0.85 + 0.3 * r.u();
        }
        let mut x = 0.0;
        for k in 1..=18 {
            let a = 1.0 / (k as f32).powf(0.75);
            x += (ph * k as f32).sin() * a * if k % 2 == 0 { 0.7 } else { 1.0 };
        }
        let env = (t * 12.0).min(1.0) * if i + 4000 > v.len() { (v.len() - i) as f32 / 4000.0 } else { 1.0 };
        v[i] += x * 0.09 * rough * env;
    }
    let mut hiss: Vec<f32> = (0..v.len()).map(|_| r.n()).collect();
    lowpass(&mut hiss, 0.12);
    for i in start..v.len() {
        v[i] += hiss[i] * 0.12;
    }
    reverb(&mut v, 0.7, 0.25);
    finish(v, 0.8)
}

/// Sirene polisi yang terdengar dari jauh (yelp berulang), dibuat tumpul seperti melewati jendela.
pub fn siren() -> Vec<f32> {
    let mut v = buf(4.0);
    let mut ph = 0.0f32;
    for i in 0..v.len() {
        let t = tm(i);
        let cyc = (t / 0.55).fract();
        let f = 650.0 + 800.0 * (cyc * PI).sin();
        ph += 2.0 * PI * f / RATE as f32;
        let tone = ph.sin() + 0.45 * (ph * 2.0).sin() + 0.25 * (ph * 3.0).sin();
        let env = (t * 6.0).min(1.0) * (1.0 - (t - 3.6).max(0.0) / 0.4);
        v[i] = tone * env * 0.4;
    }
    lowpass(&mut v, 0.35);
    reverb(&mut v, 1.4, 0.5);
    finish(v, 0.55)
}

/// Menelepon: tiga nada tekan (1-1-0) lalu nada sambung.
pub fn dial() -> Vec<f32> {
    let mut v = buf(2.2);
    let keys = [(697.0f32, 1209.0f32), (697.0, 1209.0), (941.0, 1336.0)];
    for (k, &(a, b)) in keys.iter().enumerate() {
        let s = (0.05 + 0.2 * k as f32 * RATE as f32 / RATE as f32) * RATE as f32;
        let n = (0.12 * RATE as f32) as usize;
        for j in 0..n {
            let t = j as f32 / RATE as f32;
            let env = (1.0 - j as f32 / n as f32).powf(0.3) * (t * 400.0).min(1.0);
            let i = s as usize + j;
            if i < v.len() {
                v[i] += ((t * 2.0 * PI * a).sin() + (t * 2.0 * PI * b).sin()) * 0.25 * env;
            }
        }
    }
    // nada sambung 425 Hz: 0.4 s nyala, 0.2 s jeda
    for i in (0.85 * RATE as f32) as usize..v.len() {
        let t = tm(i) - 0.85;
        if (t % 0.6) < 0.4 {
            v[i] += (tm(i) * 2.0 * PI * 425.0).sin() * 0.2;
        }
    }
    lowpass(&mut v, 0.6);
    finish(v, 0.5)
}

/// Sapu diayun: desir sapuan ijuk (noise bergeser) dan batang yang membelah udara.
pub fn whoosh() -> Vec<f32> {
    let mut r = Rng(902);
    let mut v = buf(0.45);
    let noise: Vec<f32> = (0..v.len()).map(|_| r.n()).collect();
    let mut lo = noise.clone();
    lowpass(&mut lo, 0.08);
    let mut hi = band(&noise, 0.3, 0.7);
    for i in 0..v.len() {
        let t = tm(i);
        let env = (t / 0.22).min(1.0).powf(1.5) * (1.0 - ((t - 0.22) / 0.23).clamp(0.0, 1.0)).powf(1.2);
        let sweep = ((t / 0.3).min(1.0) * 0.8 + 0.2).clamp(0.0, 1.0);
        v[i] = (lo[i] * 4.0 * (1.0 - sweep * 0.5) + hi[i] * 0.9 * sweep) * env;
    }
    let _ = &mut hi;
    finish(v, 0.6)
}

/// Pintu didobrak: papan retak, engsel patah, serpihan kayu jatuh.
pub fn smash() -> Vec<f32> {
    let mut v = layered("wood_heavy_0", 0.9, 1.1, 0.5, None);
    let mut r = Rng(903);
    v.resize(v.len().max((1.3 * RATE as f32) as usize), 0.0);
    mix(&mut v, &real("hard_0", 0.8), 0.02, 0.9);
    // retakan kayu dan engsel logam
    for (k, t0) in [0.0f32, 0.04, 0.09, 0.15].iter().enumerate() {
        modal(&mut v, *t0, &[(260.0 + 90.0 * k as f32, 22.0, 1.0), (910.0, 40.0, 0.5), (2300.0, 70.0, 0.3)], 0.5, &mut r);
    }
    modal(&mut v, 0.1, &[(1700.0, 16.0, 1.0), (3300.0, 24.0, 0.6)], 0.3, &mut r);
    // serpihan jatuh
    for k in 0..9 {
        let f = 500.0 + 1800.0 * r.u();
        modal(&mut v, 0.3 + 0.07 * k as f32, &[(f, 60.0, 1.0)], 0.18 * (-(k as f32) * 0.2).exp(), &mut r);
    }
    reverb(&mut v, 1.1, 0.5);
    finish(v, 0.95)
}

/// Dengkur: tarikan napas bergetar pelan lalu hembusan, lembut dan dalam.
pub fn snore() -> Vec<f32> {
    let mut r = Rng(904);
    let mut v = buf(3.0);
    let noise: Vec<f32> = (0..v.len()).map(|_| r.n()).collect();
    let mut body = band(&noise, 0.02, 0.09);
    for i in 0..v.len() {
        let t = tm(i);
        let cyc = (t / 3.0).fract();
        // tarik napas (0..1.1 s) dengan getaran langit-langit mulut, hembus (1.5..2.6 s) lebih halus
        let (env, flutter) = if cyc < 0.37 {
            ((cyc / 0.37 * PI).sin().powf(0.8), 0.55 + 0.45 * (t * 2.0 * PI * 24.0).sin())
        } else if cyc > 0.5 && cyc < 0.87 {
            (((cyc - 0.5) / 0.37 * PI).sin().powf(1.2) * 0.7, 0.8 + 0.2 * (t * 2.0 * PI * 19.0).sin())
        } else {
            (0.0, 1.0)
        };
        let tone = (t * 2.0 * PI * 105.0).sin() * 0.35 + (t * 2.0 * PI * 210.0).sin() * 0.15;
        v[i] = (body[i] * 9.0 + tone) * env * flutter;
    }
    lowpass(&mut v, 0.2);
    reverb(&mut v, 0.8, 0.3);
    finish(v, 0.45)
}

/// Gonggongan anjing: dua "guk" pendek, serak dan menurun.
pub fn bark() -> Vec<f32> {
    let mut r = Rng(906);
    let mut v = buf(0.55);
    let mut ph = 0.0f32;
    for i in 0..v.len() {
        let t = tm(i);
        let u = if t < 0.25 { t } else { t - 0.25 };
        let f = 420.0 - 900.0 * u.min(0.14);
        ph += 2.0 * PI * f / RATE as f32;
        let env = if u < 0.14 { (u * 90.0).min(1.0) * (1.0 - u / 0.14).powf(0.7) } else { 0.0 };
        let x = ph.sin() + 0.6 * (2.0 * ph).sin() + 0.4 * (3.0 * ph).sin() + r.n() * 0.5;
        v[i] = x * env;
    }
    lowpass(&mut v, 0.45);
    reverb(&mut v, 0.6, 0.2);
    finish(v, 0.8)
}

/// Bob terbangun: raungan marah (harmonik dengan getar suara dan noise napas), menanjak.
pub fn scream() -> Vec<f32> {
    let mut r = Rng(905);
    let mut v = buf(1.4);
    let mut ph = 0.0f32;
    for i in 0..v.len() {
        let t = tm(i);
        let f = 95.0 + 55.0 * (t / 0.5).min(1.0) + 6.0 * (t * 2.0 * PI * 6.0).sin();
        ph += 2.0 * PI * f / RATE as f32;
        let mut x = 0.0;
        for k in 1..=24 {
            // dua formant: sekitar 700 Hz dan 1200 Hz
            let hz = f * k as f32;
            let g = (-((hz - 700.0) / 350.0).powi(2)).exp() + 0.7 * (-((hz - 1250.0) / 400.0).powi(2)).exp() + 0.08;
            x += (ph * k as f32).sin() * g / (k as f32).sqrt();
        }
        let env = (t * 20.0).min(1.0) * (1.0 - ((t - 1.0) / 0.4).clamp(0.0, 1.0));
        v[i] = (x * 0.25 + r.n() * 0.05) * env;
    }
    reverb(&mut v, 0.9, 0.3);
    finish(v, 0.85)
}
