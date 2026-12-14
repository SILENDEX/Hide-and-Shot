// Tekstur prosedural (dibuat saat game mulai, tanpa file gambar). Semuanya hampir netral
// (abu-abu terang) dan dikalikan warna objek, serta dapat disambung tanpa garis batas.
use macroquad::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Clone)]
pub struct Tex {
    pub plaster: Texture2D,
    pub planks: [Texture2D; 3],
    pub grain: Texture2D,
    pub weave: Texture2D,
    /// ubin keramik 4x4 per petak (dapur, kamar mandi, ruang depan)
    pub tiles: Texture2D,
}

thread_local! {
    static TEX: RefCell<Option<Rc<Tex>>> = RefCell::new(None);
}

pub fn textures() -> Option<Rc<Tex>> {
    TEX.with(|t| t.borrow().clone())
}

pub fn init() {
    let t = Tex {
        plaster: plaster(1),
        planks: [planks(11), planks(12), planks(13)],
        grain: grain(5),
        weave: weave(),
        tiles: tiles(),
    };
    TEX.with(|c| *c.borrow_mut() = Some(Rc::new(t)));
}

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263)) as u32 ^ seed.wrapping_mul(2246822519);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

/// Derau nilai periodik: x, y dalam [0,1) dikalikan perx / pery sel; menyambung di tepi.
fn vnoise(x: f32, y: f32, perx: i32, pery: i32, seed: u32) -> f32 {
    let (fx, fy) = (x * perx as f32, y * pery as f32);
    let (x0, y0) = (fx.floor() as i32, fy.floor() as i32);
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let h = |ix: i32, iy: i32| hash(ix.rem_euclid(perx), iy.rem_euclid(pery), seed);
    let a = h(x0, y0) + (h(x0 + 1, y0) - h(x0, y0)) * sx;
    let b = h(x0, y0 + 1) + (h(x0 + 1, y0 + 1) - h(x0, y0 + 1)) * sx;
    a + (b - a) * sy
}

fn fbm(x: f32, y: f32, per: i32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut p = per;
    for o in 0..4 {
        sum += vnoise(x, y, p, p, seed + o) * amp;
        amp *= 0.5;
        p *= 2;
    }
    sum / 0.9375
}

fn build(size: u16, f: impl Fn(f32, f32, u32, u32) -> f32) -> Texture2D {
    let mut img = Image::gen_image_color(size, size, WHITE);
    for y in 0..size as u32 {
        for x in 0..size as u32 {
            let v = f(x as f32 / size as f32, y as f32 / size as f32, x, y).clamp(0.0, 1.0);
            img.set_pixel(x, y, Color::new(v, v * 0.985, v * 0.96, 1.0));
        }
    }
    let t = Texture2D::from_image(&img);
    t.set_filter(FilterMode::Linear);
    t
}

/// Plester dinding / langit-langit: bercak lembut, butiran halus, noda sesekali.
fn plaster(seed: u32) -> Texture2D {
    build(128, move |u, v, x, y| {
        let blotch = fbm(u, v, 3, seed);
        let fine = fbm(u, v, 16, seed + 7);
        let speck = hash(x as i32, y as i32, seed) * 0.05;
        let stain = (fbm(u, v, 2, seed + 40) - 0.62).max(0.0) * 0.6;
        0.86 + blotch * 0.1 + fine * 0.05 - speck - stain
    })
}

/// Papan lantai kayu: 8 papan sejajar sumbu x, tiap papan beda warna dan serat, ada sambungan ujung.
fn planks(seed: u32) -> Texture2D {
    build(128, move |u, v, x, y| {
        let row = (v * 8.0).floor() as i32;
        let ry = (v * 8.0).fract();
        let tone = 0.72 + 0.28 * hash(row, 3, seed);
        let off = hash(row, 9, seed);
        let ux = (u + off).fract();
        // serat memanjang searah papan
        let grain = vnoise(ux, v, 4, 64, seed + row as u32) * 0.6 + vnoise(ux, v, 12, 128, seed + 90) * 0.4;
        let mut val = tone * (0.82 + 0.18 * grain);
        // celah antar papan dan sambungan ujung
        if ry < 0.06 || ry > 0.96 {
            val *= 0.45;
        }
        let jx = (u + off + 0.5).fract();
        if jx < 0.01 {
            val *= 0.5;
        }
        // gores halus
        val -= hash(x as i32, y as i32, seed + 5) * 0.03;
        val
    })
}

/// Serat kayu perabot: pita memanjang dengan cincin tahun bergelombang.
fn grain(seed: u32) -> Texture2D {
    build(128, move |u, v, _x, _y| {
        let warp = vnoise(u, v, 3, 3, seed) * 0.35;
        let ring = ((v * 14.0 + warp * 6.0 + vnoise(u, v, 2, 8, seed + 3) * 3.0) * std::f32::consts::PI).sin() * 0.5 + 0.5;
        let streak = vnoise(u, v, 2, 96, seed + 9);
        0.78 + 0.1 * ring + 0.12 * streak
    })
}

/// Kain anyaman untuk sofa, kasur, dan bantal.
fn weave() -> Texture2D {
    build(64, |_u, _v, x, y| {
        let cell = ((x / 2 + y / 2) % 2) as f32;
        let thread = hash((x / 2) as i32, (y / 2) as i32, 77) * 0.08;
        0.82 + 0.1 * cell + thread - 0.04 * ((x % 2) as f32 + (y % 2) as f32) * 0.5
    })
}

/// Ubin keramik: 4x4 ubin per tekstur, nat gelap di tepi, tiap ubin sedikit beda nada.
fn tiles() -> Texture2D {
    build(128, |u, v, x, y| {
        let (cu, cv) = ((u * 4.0).floor() as i32, (v * 4.0).floor() as i32);
        let (fu, fv) = ((u * 4.0).fract(), (v * 4.0).fract());
        let tone = 0.9 + 0.1 * hash(cu, cv, 21);
        let mut val = tone - hash(x as i32, y as i32, 3) * 0.03;
        let edge = fu.min(1.0 - fu).min(fv.min(1.0 - fv));
        if edge < 0.025 {
            val *= 0.5;
        }
        val
    })
}
