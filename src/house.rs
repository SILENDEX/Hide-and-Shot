// Isi rumah: perabot (lemari, rak buku, kasur, sofa), lampu gantung yang bisa pecah,
// pencahayaan nyata dari lampu, gembok pintu utama (dibuka satu per satu), dan
// perabaan tangan tuan rumah.
use super::*;
use crate::tex;

pub const LAMP_Z: f32 = 2.55; // tinggi bohlam di atas lantai
pub const LAMP_R: f32 = 9.0; // jangkauan cahaya lampu (m)
const LAMP_I: f32 = 1.0;
const AMBIENT: f32 = 0.07; // cahaya samar dari luar
pub const HOST_EYE: f32 = 1.8; // tinggi mata tuan rumah (badannya besar)
pub const REACH: f32 = 1.25; // jangkauan tangan saat meraba
/// Titik di sisi dalam pintu utama (petak 21,12).

fn col(r: f32, g: f32, b: f32) -> Color {
    Color::new(r, g, b, 1.0)
}
fn hash3(a: i32, b: i32, c: i32) -> f32 {
    let mut h = (a.wrapping_mul(73856093) ^ b.wrapping_mul(19349663) ^ c.wrapping_mul(83492791)) as u32;
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}

// ---------------------------------------------------------------- perabot

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FKind {
    Wardrobe,
    Shelf,
    Bed,
    Sofa,
    Counter,
    Fridge,
    Toilet,
    Vanity,
    Bath,
    Desk,
    Nightstand,
    Chair,
    Cabinet,
    Plant,
}

/// Karakter petak untuk semua perabot (petak dengan perabot tidak dilalui bot dan menahan barang).
pub fn is_furn_char(c: u8) -> bool {
    matches!(c, b'W' | b'K' | b'B' | b'S' | b'C' | b'R' | b'L' | b'V' | b'H' | b'E' | b'N' | b'A' | b'Y' | b'G')
}

impl FKind {
    /// (lebar sepanjang dinding, kedalaman dari dinding, tinggi) dalam meter.
    pub fn dims(self) -> (f32, f32, f32) {
        match self {
            FKind::Wardrobe => (1.5, 0.65, 2.1),
            FKind::Shelf => (1.7, 0.4, 1.95),
            FKind::Bed => (1.5, 1.9, 0.55),
            FKind::Sofa => (1.9, 0.9, 0.85),
            FKind::Counter => (1.8, 0.62, 0.9),
            FKind::Fridge => (0.85, 0.75, 1.85),
            FKind::Toilet => (0.5, 0.75, 0.78),
            FKind::Vanity => (1.2, 0.55, 0.85),
            FKind::Bath => (1.7, 0.8, 0.55),
            FKind::Desk => (1.4, 0.7, 0.76),
            FKind::Nightstand => (0.5, 0.42, 0.55),
            FKind::Chair => (0.46, 0.46, 0.9),
            FKind::Cabinet => (1.4, 0.45, 0.85),
            FKind::Plant => (0.5, 0.5, 1.0),
        }
    }
    pub fn tile_char(self) -> u8 {
        match self {
            FKind::Wardrobe => b'W',
            FKind::Shelf => b'K',
            FKind::Bed => b'B',
            FKind::Sofa => b'S',
            FKind::Counter => b'C',
            FKind::Fridge => b'R',
            FKind::Toilet => b'L',
            FKind::Vanity => b'V',
            FKind::Bath => b'H',
            FKind::Desk => b'E',
            FKind::Nightstand => b'N',
            FKind::Chair => b'A',
            FKind::Cabinet => b'Y',
            FKind::Plant => b'G',
        }
    }
    /// Tinggi permukaan tempat barang bisa diletakkan (kasur, dudukan sofa, papan rak, meja dapur); lemari tidak ada.
    pub fn surface(self) -> Option<f32> {
        match self {
            FKind::Shelf => Some(1.27),
            FKind::Bed | FKind::Sofa => Some(0.54),
            FKind::Counter => Some(0.9),
            FKind::Vanity | FKind::Cabinet => Some(0.85),
            FKind::Desk => Some(0.76),
            FKind::Nightstand => Some(0.55),
            _ => None,
        }
    }
    /// Posisi barang di permukaan, sepanjang dinding (meter dari tengah perabot).
    pub fn slots(self) -> &'static [f32] {
        match self {
            FKind::Shelf => &[-0.55, 0.0, 0.55],
            FKind::Bed | FKind::Sofa | FKind::Counter | FKind::Desk | FKind::Cabinet => &[-0.4, 0.4],
            FKind::Nightstand | FKind::Vanity => &[0.0],
            _ => &[],
        }
    }
    /// Tempat persembunyian kunci: laci, meja kerja, rak, lemari kecil (bukan meja terbuka / kasur / sofa).
    pub fn hides_key(self) -> bool {
        matches!(self, FKind::Shelf | FKind::Desk | FKind::Cabinet | FKind::Nightstand | FKind::Vanity)
    }
    /// Perabot tinggi menghalangi pandangan dan peluru.
    pub fn tall(self) -> bool {
        matches!(self, FKind::Wardrobe | FKind::Shelf | FKind::Fridge)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Furn {
    pub kind: FKind,
    pub floor: usize,
    pub tx: i32,
    pub ty: i32,
    /// arah ke dinding tempat perabot bersandar
    pub back: (i32, i32),
    pub style: u8,
    /// geser menjauhi dinding (meter), dipakai kursi dan tanaman
    pub shift: f32,
    /// geser sepanjang dinding (meter), dipakai meja samping tempat tidur
    pub side: f32,
    /// geser bebas dari titik hitung (meter), untuk kursi di sekitar meja
    pub off: Vec2,
}

impl Furn {
    pub fn new(kind: FKind, floor: usize, tx: i32, ty: i32, back: (i32, i32)) -> Furn {
        mk(floor, tx, ty, kind, back)
    }
    pub fn center(&self) -> Vec2 {
        let (_, d, _) = self.kind.dims();
        let c = tile_center(self.tx, self.ty);
        let sz = tile_size(self.tx, self.ty);
        let b = vec2(self.back.0 as f32, self.back.1 as f32);
        let along = vec2(b.y.abs(), b.x.abs());
        // dinding tipis ada di petak sebelah: sisi petak ini adalah permukaan dinding
        let half = if self.back.0 != 0 { sz.x / 2.0 } else { sz.y / 2.0 };
        c + b * (half - d / 2.0 - self.shift) + along * self.side + self.off
    }
    /// Setengah ukuran persegi di peta (x, y).
    pub fn half(&self) -> Vec2 {
        let (w, d, _) = self.kind.dims();
        if self.back.0 != 0 {
            vec2(d / 2.0, w / 2.0)
        } else {
            vec2(w / 2.0, d / 2.0)
        }
    }
    pub fn contains(&self, p: Vec2, pad: f32) -> bool {
        let c = self.center();
        let h = self.half();
        (p.x - c.x).abs() <= h.x + pad && (p.y - c.y).abs() <= h.y + pad
    }
    /// Titik di depan perabot (sisi ruangan), dipakai untuk menghitung cahaya.
    pub fn front(&self) -> Vec2 {
        let (_, d, _) = self.kind.dims();
        self.center() - vec2(self.back.0 as f32, self.back.1 as f32) * (d / 2.0 + 0.1)
    }
    /// TV di atas lemari rendah (gaya >= 10): tidak dipakai sebagai tempat barang.
    pub fn has_tv(&self) -> bool {
        self.style >= 10
    }
    fn st(mut self, s: u8) -> Furn {
        self.style = s;
        self
    }
    fn sh(mut self, v: f32) -> Furn {
        self.shift = v;
        self
    }
    fn sd(mut self, v: f32) -> Furn {
        self.side = v;
        self
    }
    fn at(mut self, x: f32, y: f32) -> Furn {
        self.off = vec2(x, y);
        self
    }
}

fn mk(floor: usize, tx: i32, ty: i32, kind: FKind, back: (i32, i32)) -> Furn {
    Furn { kind, floor, tx, ty, back, style: ((tx + ty * 2 + floor as i32) % 3) as u8, shift: 0.0, side: 0.0, off: Vec2::ZERO }
}

/// Letak semua perabot, dikelompokkan per ruangan sesuai fungsinya.
/// Semuanya bersandar di dinding (kecuali kursi, sofa tengah ruangan), jauh dari pintu dan jalan utama.
pub fn furniture() -> Vec<Furn> {
    use FKind::*;
    let n = (0, -1);
    let s = (0, 1);
    let w = (-1, 0);
    let e = (1, 0);
    let mut v: Vec<Furn> = Vec::new();
    // ================= LANTAI 1 =================
    // dapur: meja dapur berjajar di dinding, bak cuci di bawah jendela, kompor, kulkas
    v.push(mk(0, 1, 1, Fridge, n));
    v.push(mk(0, 2, 1, Counter, n).st(2));
    v.push(mk(0, 3, 1, Counter, n).st(1));
    v.push(mk(0, 4, 1, Counter, n).st(0));
    v.push(mk(0, 1, 2, Counter, w).st(0));
    v.push(mk(0, 1, 3, Counter, w).st(0));
    // ruang makan: meja (petak T di 8,2) dikelilingi empat kursi, bufet dan lemari pajang
    v.push(mk(0, 7, 2, Chair, w).sh(-0.5));
    v.push(mk(0, 9, 2, Chair, e).sh(1.3));
    v.push(mk(0, 8, 1, Chair, n).sh(1.3));
    v.push(mk(0, 6, 1, Cabinet, n));
    v.push(mk(0, 10, 1, Plant, n));
    v.push(mk(0, 10, 2, Shelf, e));
    v.push(mk(0, 6, 4, Plant, w));
    v.push(mk(0, 10, 4, Plant, e));
    // ruang tamu: TV, meja kopi (petak T di 14,2), sofa menghadap TV, rak buku
    v.push(mk(0, 14, 1, Cabinet, n).st(10));
    v.push(mk(0, 14, 3, Sofa, s));
    v.push(mk(0, 12, 2, Sofa, w));
    v.push(mk(0, 16, 1, Shelf, n));
    v.push(mk(0, 16, 2, Shelf, e));
    v.push(mk(0, 12, 1, Plant, n));
    v.push(mk(0, 12, 4, Plant, w));
    v.push(mk(0, 16, 4, Plant, e));
    // ruang kerja: meja tulis + kursi, rak buku, sofa baca di bawah jendela
    v.push(mk(0, 19, 1, Desk, n));
    v.push(mk(0, 19, 1, Chair, s).sh(0.65));
    v.push(mk(0, 18, 1, Plant, n));
    v.push(mk(0, 20, 1, Plant, n));
    v.push(mk(0, 18, 2, Shelf, w));
    v.push(mk(0, 20, 2, Shelf, e));
    v.push(mk(0, 20, 3, Sofa, e));
    // lorong tengah (2 petak lebar): perabot utara dan selatan dipisah >= 2 kolom agar lorong tidak tersumbat
    v.push(mk(0, 1, 6, Cabinet, n));
    v.push(mk(0, 6, 6, Cabinet, n));
    v.push(mk(0, 10, 6, Cabinet, n));
    v.push(mk(0, 12, 6, Plant, n));
    v.push(mk(0, 16, 6, Cabinet, n));
    v.push(mk(0, 20, 6, Plant, n));
    v.push(mk(0, 3, 7, Cabinet, s));
    v.push(mk(0, 18, 7, Plant, s));
    // ruang tangga: rak, konsol, bangku
    v.push(mk(0, 1, 9, Shelf, n));
    v.push(mk(0, 3, 9, Cabinet, n));
    v.push(mk(0, 4, 9, Plant, n));
    v.push(mk(0, 1, 10, Cabinet, w));
    v.push(mk(0, 6, 11, Sofa, e));
    v.push(mk(0, 6, 12, Plant, s));
    // kamar mandi: lemari handuk, bak mandi, toilet, wastafel
    v.push(mk(0, 8, 9, Shelf, n));
    v.push(mk(0, 10, 10, Bath, e));
    v.push(mk(0, 8, 12, Toilet, w));
    v.push(mk(0, 9, 12, Vanity, s));
    // ruang keluarga: TV di dinding selatan, sofa menghadap TV, meja kopi (petak T di 14,11)
    v.push(mk(0, 14, 12, Cabinet, s).st(10));
    v.push(mk(0, 14, 10, Sofa, n));
    v.push(mk(0, 12, 9, Shelf, n));
    v.push(mk(0, 12, 10, Shelf, w));
    v.push(mk(0, 12, 11, Sofa, w));
    v.push(mk(0, 12, 12, Plant, w));
    v.push(mk(0, 16, 12, Shelf, e));
    // ruang depan: rak sepatu, lemari mantel, tanaman (petak dekat pintu utama dibiarkan kosong)
    v.push(mk(0, 18, 9, Cabinet, n));
    v.push(mk(0, 20, 9, Plant, n));
    v.push(mk(0, 18, 10, Wardrobe, w));
    // ================= LANTAI 2 =================
    // kamar utama: ranjang besar + dua meja samping, lemari pakaian, meja rias
    v.push(mk(1, 3, 1, Bed, n));
    v.push(mk(1, 2, 1, Nightstand, n).sd(0.75));
    v.push(mk(1, 4, 1, Nightstand, n).sd(-0.75));
    v.push(mk(1, 6, 1, Wardrobe, n));
    v.push(mk(1, 6, 2, Wardrobe, e));
    v.push(mk(1, 1, 2, Cabinet, w));
    v.push(mk(1, 1, 3, Cabinet, w));
    v.push(mk(1, 1, 4, Plant, w));
    v.push(mk(1, 4, 4, Plant, s));
    // kamar mandi dalam
    v.push(mk(1, 10, 2, Bath, e));
    v.push(mk(1, 10, 4, Toilet, e));
    v.push(mk(1, 9, 1, Vanity, n));
    // kamar anak: dua ranjang, meja belajar + kursi, lemari, rak
    v.push(mk(1, 13, 1, Bed, n));
    v.push(mk(1, 15, 1, Bed, n));
    v.push(mk(1, 16, 1, Wardrobe, n));
    v.push(mk(1, 16, 2, Wardrobe, e));
    v.push(mk(1, 12, 2, Desk, w));
    v.push(mk(1, 12, 2, Chair, e).sh(0.65));
    v.push(mk(1, 12, 3, Shelf, w));
    v.push(mk(1, 12, 4, Plant, w));
    // kamar tamu
    v.push(mk(1, 19, 1, Bed, n));
    v.push(mk(1, 18, 1, Nightstand, n).sd(0.75));
    v.push(mk(1, 20, 1, Nightstand, n).sd(-0.75));
    v.push(mk(1, 20, 4, Wardrobe, e));
    v.push(mk(1, 18, 4, Plant, w));
    // lorong atas
    v.push(mk(1, 1, 6, Cabinet, n));
    v.push(mk(1, 6, 6, Shelf, n));
    v.push(mk(1, 10, 6, Cabinet, n));
    v.push(mk(1, 12, 6, Plant, n));
    v.push(mk(1, 16, 6, Cabinet, n));
    v.push(mk(1, 20, 6, Plant, n));
    v.push(mk(1, 3, 7, Plant, s));
    v.push(mk(1, 18, 7, Cabinet, s));
    // ruang santai di atas tangga (lubang tangga dipagari)
    v.push(mk(1, 1, 9, Shelf, n));
    v.push(mk(1, 2, 9, Shelf, n));
    v.push(mk(1, 4, 9, Cabinet, n));
    v.push(mk(1, 6, 10, Sofa, e));
    v.push(mk(1, 6, 12, Plant, s));
    // ruang kerja kecil
    v.push(mk(1, 10, 10, Desk, e));
    v.push(mk(1, 10, 10, Chair, w).sh(0.65));
    v.push(mk(1, 8, 9, Shelf, n));
    v.push(mk(1, 10, 9, Shelf, n));
    v.push(mk(1, 8, 11, Shelf, w));
    v.push(mk(1, 8, 12, Shelf, w));
    v.push(mk(1, 10, 12, Plant, s));
    // kamar tidur ketiga
    v.push(mk(1, 14, 12, Bed, s));
    v.push(mk(1, 13, 12, Nightstand, s).sd(0.75));
    v.push(mk(1, 15, 12, Nightstand, s).sd(-0.75));
    v.push(mk(1, 12, 9, Wardrobe, n));
    v.push(mk(1, 15, 9, Wardrobe, n));
    v.push(mk(1, 12, 10, Shelf, w));
    v.push(mk(1, 12, 11, Cabinet, w));
    v.push(mk(1, 16, 10, Plant, e));
    // ruang baca
    v.push(mk(1, 18, 10, Shelf, w));
    v.push(mk(1, 18, 9, Shelf, n));
    v.push(mk(1, 20, 9, Shelf, n));
    v.push(mk(1, 20, 10, Sofa, e));
    v.push(mk(1, 20, 12, Plant, s));
    v.push(mk(1, 18, 12, Plant, s));
    v
}

// ---------------------------------------------------------------- ruangan dan gaya

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum RoomKind {
    Hall,
    Living,
    Dining,
    Kitchen,
    Bath,
    Study,
    Bedroom,
    Foyer,
    Stairs,
}

#[derive(Clone, Copy, Debug)]
pub struct RoomRect {
    pub floor: usize,
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
    pub kind: RoomKind,
    /// variasi warna halus antar ruangan sejenis
    pub tone: u8,
}

const fn rr(floor: usize, x0: i32, y0: i32, x1: i32, y1: i32, kind: RoomKind, tone: u8) -> RoomRect {
    RoomRect { floor, x0, y0, x1, y1, kind, tone }
}

pub static ROOMS: [RoomRect; 18] = [
    rr(0, 1, 1, 4, 4, RoomKind::Kitchen, 0),
    rr(0, 6, 1, 10, 4, RoomKind::Dining, 0),
    rr(0, 12, 1, 16, 4, RoomKind::Living, 0),
    rr(0, 18, 1, 20, 4, RoomKind::Study, 0),
    rr(0, 1, 6, 20, 7, RoomKind::Hall, 0),
    rr(0, 1, 9, 6, 12, RoomKind::Stairs, 0),
    rr(0, 8, 9, 10, 12, RoomKind::Bath, 0),
    rr(0, 12, 9, 16, 12, RoomKind::Living, 1),
    rr(0, 18, 9, 20, 12, RoomKind::Foyer, 0),
    rr(1, 1, 1, 6, 4, RoomKind::Bedroom, 0),
    rr(1, 8, 1, 10, 4, RoomKind::Bath, 0),
    rr(1, 12, 1, 16, 4, RoomKind::Bedroom, 1),
    rr(1, 18, 1, 20, 4, RoomKind::Bedroom, 2),
    rr(1, 1, 6, 20, 7, RoomKind::Hall, 0),
    rr(1, 1, 9, 6, 12, RoomKind::Stairs, 0),
    rr(1, 8, 9, 10, 12, RoomKind::Study, 0),
    rr(1, 12, 9, 16, 12, RoomKind::Bedroom, 2),
    rr(1, 18, 9, 20, 12, RoomKind::Study, 1),
];

pub fn room_at(f: usize, x: i32, y: i32) -> Option<RoomRect> {
    with_plan(|p| p.rooms.iter().copied().find(|r| r.floor == f && x >= r.x0 && x <= r.x1 && y >= r.y0 && y <= r.y1))
}

/// Gaya visual satu ruangan: warna dinding, panel bawah (kayu / keramik), plint, dan lantai.
#[derive(Clone, Copy)]
pub struct RoomStyle {
    pub wall: Color,
    /// (warna, tinggi, keramik?)
    pub wain: Option<(Color, f32, bool)>,
    pub base: Color,
    pub floor_a: Color,
    pub floor_b: Color,
    pub tiled: bool,
}

pub fn room_style(kind: RoomKind, tone: u8) -> RoomStyle {
    let c = |r: f32, g: f32, b: f32| Color::new(r, g, b, 1.0);
    match kind {
        RoomKind::Hall => RoomStyle {
            wall: c(0.74, 0.70, 0.64),
            wain: Some((c(0.27, 0.19, 0.13), 1.0, false)),
            base: c(0.18, 0.12, 0.08),
            floor_a: c(0.52, 0.40, 0.30),
            floor_b: c(0.46, 0.35, 0.26),
            tiled: false,
        },
        RoomKind::Living => RoomStyle {
            wall: if tone == 0 { c(0.77, 0.73, 0.67) } else { c(0.72, 0.70, 0.66) },
            wain: None,
            base: c(0.88, 0.85, 0.80),
            floor_a: c(0.63, 0.52, 0.40),
            floor_b: c(0.58, 0.47, 0.36),
            tiled: false,
        },
        RoomKind::Dining => RoomStyle {
            wall: c(0.60, 0.62, 0.57),
            wain: Some((c(0.84, 0.81, 0.75), 1.0, false)),
            base: c(0.84, 0.81, 0.75),
            floor_a: c(0.45, 0.34, 0.25),
            floor_b: c(0.40, 0.30, 0.22),
            tiled: false,
        },
        RoomKind::Kitchen => RoomStyle {
            wall: c(0.80, 0.80, 0.77),
            wain: Some((c(0.90, 0.91, 0.90), 1.25, true)),
            base: c(0.55, 0.55, 0.55),
            floor_a: c(0.74, 0.74, 0.72),
            floor_b: c(0.44, 0.45, 0.47),
            tiled: true,
        },
        RoomKind::Bath => RoomStyle {
            wall: c(0.74, 0.78, 0.78),
            wain: Some((c(0.90, 0.93, 0.93), 1.6, true)),
            base: c(0.80, 0.82, 0.82),
            floor_a: c(0.58, 0.62, 0.64),
            floor_b: c(0.50, 0.54, 0.56),
            tiled: true,
        },
        RoomKind::Study => RoomStyle {
            wall: if tone == 0 { c(0.45, 0.48, 0.47) } else { c(0.52, 0.50, 0.46) },
            wain: Some((c(0.28, 0.20, 0.14), 1.0, false)),
            base: c(0.15, 0.10, 0.07),
            floor_a: c(0.36, 0.27, 0.20),
            floor_b: c(0.32, 0.24, 0.18),
            tiled: false,
        },
        RoomKind::Bedroom => RoomStyle {
            wall: match tone {
                0 => c(0.78, 0.74, 0.70),
                1 => c(0.70, 0.72, 0.74),
                _ => c(0.75, 0.72, 0.66),
            },
            wain: None,
            base: c(0.90, 0.88, 0.84),
            floor_a: c(0.66, 0.55, 0.44),
            floor_b: c(0.61, 0.51, 0.40),
            tiled: false,
        },
        RoomKind::Foyer => RoomStyle {
            wall: c(0.72, 0.70, 0.66),
            wain: Some((c(0.38, 0.38, 0.40), 1.1, true)),
            base: c(0.20, 0.20, 0.20),
            floor_a: c(0.36, 0.36, 0.38),
            floor_b: c(0.30, 0.30, 0.32),
            tiled: true,
        },
        RoomKind::Stairs => RoomStyle {
            wall: c(0.76, 0.72, 0.66),
            wain: Some((c(0.30, 0.21, 0.14), 1.0, false)),
            base: c(0.16, 0.11, 0.08),
            floor_a: c(0.50, 0.39, 0.30),
            floor_b: c(0.45, 0.35, 0.27),
            tiled: false,
        },
    }
}

/// Gaya di petak (f, x, y). Petak tanpa ruangan (pintu, lengkung) memakai gaya lorong.
pub fn style_at(f: usize, x: i32, y: i32) -> RoomStyle {
    match room_at(f, x, y) {
        Some(r) => room_style(r.kind, r.tone),
        None => room_style(RoomKind::Hall, 0),
    }
}

/// Karpet: (lantai, petak x, petak y, setengah lebar x, setengah lebar y, warna). Semua warna kalem.
pub static RUGS: [(usize, i32, i32, f32, f32, [f32; 3]); 12] = [
    (0, 14, 2, 2.6, 2.2, [0.30, 0.30, 0.33]),
    (0, 8, 2, 2.4, 2.0, [0.38, 0.28, 0.24]),
    (0, 14, 11, 2.4, 1.8, [0.34, 0.30, 0.26]),
    (0, 19, 2, 1.6, 1.4, [0.26, 0.30, 0.30]),
    (0, 3, 10, 2.0, 1.2, [0.38, 0.32, 0.28]),
    (0, 19, 11, 1.5, 0.9, [0.20, 0.20, 0.21]),
    (1, 3, 2, 2.6, 2.0, [0.30, 0.33, 0.38]),
    (1, 14, 3, 2.4, 1.6, [0.40, 0.36, 0.30]),
    (1, 19, 2, 1.4, 1.2, [0.36, 0.32, 0.28]),
    (1, 14, 11, 2.0, 1.6, [0.33, 0.35, 0.34]),
    (1, 19, 11, 1.7, 1.4, [0.38, 0.30, 0.26]),
    (1, 3, 10, 2.0, 1.2, [0.34, 0.32, 0.36]),
];

// ---------------------------------------------------------------- jendela

/// Jendela di dinding luar (lantai, petak x, petak y). Petaknya tetap dinding (tidak bisa dilewati).
pub const WINDOWS: [(usize, i32, i32); 30] = [
    (0, 2, 0),
    (0, 8, 0),
    (0, 13, 0),
    (0, 15, 0),
    (0, 19, 0),
    (0, 0, 2),
    (0, 0, 7),
    (0, 0, 10),
    (0, 21, 3),
    (0, 21, 6),
    (0, 21, 10),
    (0, 10, 13),
    (0, 6, 13),
    (0, 13, 13),
    (0, 18, 13),
    (1, 1, 0),
    (1, 4, 0),
    (1, 10, 0),
    (1, 14, 0),
    (1, 19, 0),
    (1, 0, 2),
    (1, 0, 7),
    (1, 0, 10),
    (1, 21, 3),
    (1, 21, 6),
    (1, 21, 10),
    (1, 6, 13),
    (1, 10, 13),
    (1, 13, 13),
    (1, 19, 13),
];

pub fn is_window(f: usize, x: i32, y: i32) -> bool {
    with_plan(|p| p.windows.iter().any(|w| w.0 == f && w.1 == x && w.2 == y))
}

/// Arah ke dalam rumah dari petak dinding luar.
pub fn window_inward(x: i32, y: i32) -> Vec2 {
    if y == 0 {
        vec2(0.0, 1.0)
    } else if y == MH as i32 - 1 {
        vec2(0.0, -1.0)
    } else if x == 0 {
        vec2(1.0, 0.0)
    } else {
        vec2(-1.0, 0.0)
    }
}

impl World {
    pub fn furn_tile(&self, f: usize, x: i32, y: i32) -> bool {
        is_furn_char(self.at(f, x, y))
    }
    /// Apakah kotak badan (setengah sisi r) di p menabrak perabot?
    pub fn furn_hit(&self, f: usize, p: Vec2, r: f32) -> bool {
        self.furn.iter().any(|fu| fu.floor == f && fu.contains(p, r))
    }
    /// Apakah titik p berada di dalam perabot?
    pub fn furn_point(&self, f: usize, p: Vec2) -> bool {
        self.furn.iter().any(|fu| fu.floor == f && fu.contains(p, 0.0))
    }
    /// Tinggi permukaan perabot di bawah titik p (barang bisa bertumpu), jika ada.
    pub fn furn_surface(&self, f: usize, p: Vec2) -> Option<f32> {
        self.furn
            .iter()
            .find(|fu| fu.floor == f && fu.contains(p, 0.0))
            .and_then(|fu| fu.kind.surface())
    }
    /// Titik p terhalang perabot tinggi (lemari, rak buku)?
    pub fn furn_sight(&self, f: usize, p: Vec2) -> bool {
        self.furn.iter().any(|fu| fu.floor == f && fu.kind.tall() && fu.contains(p, 0.0))
    }
}

// ---------------------------------------------------------------- pintu interior

/// Petak celah dinding yang diberi daun pintu (di kedua lantai).
pub const DOOR_TILES: [(i32, i32); 8] = [(3, 5), (8, 5), (14, 5), (19, 5), (6, 8), (9, 8), (13, 8), (19, 8)];

/// Cara tuan rumah (buta) merasakan pencuri.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sense {
    Near,
    Front,
    Step,
}

#[derive(Clone, Copy, Debug)]
pub struct Door {
    pub floor: usize,
    pub x: i32,
    pub y: i32,
    /// 0 = tertutup, 1 = terbuka penuh (bergerak halus menuju `target`)
    pub open: f32,
    pub target: f32,
    /// arah ayun daun pintu: +1 ke selatan, -1 ke utara (menjauhi orang yang membukanya)
    pub swing: f32,
    /// dikunci warga (tidak bisa dibuka pencuri)
    pub locked: bool,
    /// didobrak Bob: daun pintu terlempar, kusen tetap terbuka
    pub broken: bool,
    pub fly_t: f32,
    pub fly: Vec2,
}

impl World {
    pub fn door_idx(&self, f: usize, x: i32, y: i32) -> Option<usize> {
        self.doors.iter().position(|d| d.floor == f && d.x == x && d.y == y)
    }
    /// Pintu yang masih menutup lubang (menghalangi badan, pandangan, cahaya).
    pub fn door_closed(&self, f: usize, x: i32, y: i32) -> bool {
        self.at(f, x, y) == b'P' && self.door_idx(f, x, y).map_or(false, |i| self.doors[i].open < 0.5)
    }
}

/// Lebar bukaan pintu dan panjang daun pintu (celah 1,1 m di petak 2 m, daun 1,0 m berengsel di sisi barat).
pub const DOOR_HALF: f32 = 0.6;
pub const DOOR_LEAF: f32 = 1.15;
pub const DOOR_MAX: f32 = 1.45;

impl Door {
    pub fn angle(&self) -> f32 {
        self.open * DOOR_MAX
    }
    pub fn hinge(&self) -> Vec2 {
        let c = tile_center(self.x, self.y);
        vec2(c.x - DOOR_HALF, c.y)
    }
    /// Ujung bebas daun pintu pada sudut saat ini.
    pub fn tip(&self) -> Vec2 {
        let a = self.angle();
        self.hinge() + vec2(a.cos(), self.swing * a.sin()) * DOOR_LEAF
    }
}

pub fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

impl World {
    /// Tiang pintu (dinding di kiri-kanan celah) dan daun pintu yang bergerak menjadi penghalang badan.
    pub fn door_hit(&self, f: usize, p: Vec2, r: f32) -> bool {
        let (tx, ty) = tile_of(p);
        for dy in -2..=2 {
            for dx in -2..=2 {
                if self.at(f, tx + dx, ty + dy) != b'P' {
                    continue;
                }
                let Some(i) = self.door_idx(f, tx + dx, ty + dy) else { continue };
                let d = &self.doors[i];
                let c = tile_center(d.x, d.y);
                let ts = tile_size(d.x, d.y);
                if (p.y - c.y).abs() < ts.y / 2.0 + r {
                    let ax = (p.x - c.x).abs();
                    if ax + r > DOOR_HALF && ax - r < ts.x / 2.0 {
                        return true;
                    }
                }
                // bot menembus daun pintu yang terbuka (tidak ada penghindar rintangan); orang tetap terhalang
                if !d.broken && !BOT_GHOST.with(|g| g.get()) && seg_dist(p, d.hinge(), d.tip()) < r + 0.05 {
                    return true;
                }
            }
        }
        false
    }
    /// Daun pintu yang berayun mendorong orang yang berdiri di jalurnya keluar (tidak terjepit).
    pub fn door_depen(&self, f: usize, p: Vec2, r: f32) -> Vec2 {
        if BOT_GHOST.with(|g| g.get()) {
            return p;
        }
        let (tx, ty) = tile_of(p);
        let mut q = p;
        for dy in -1..=1 {
            for dx in -1..=1 {
                if self.at(f, tx + dx, ty + dy) != b'P' {
                    continue;
                }
                let Some(i) = self.door_idx(f, tx + dx, ty + dy) else { continue };
                let d = &self.doors[i];
                if d.open < 0.02 || d.open > 0.98 && d.target > 0.5 && d.open == d.target {
                    // pintu diam: tidak mendorong
                    if d.open < 0.02 {
                        continue;
                    }
                }
                let (a, b) = (d.hinge(), d.tip());
                let ab = b - a;
                let t = ((q - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
                let c = a + ab * t;
                let off = q - c;
                let dist = off.length();
                let need = r + 0.06;
                if dist < need {
                    let n = if dist > 1e-4 { off / dist } else { vec2(-ab.y, ab.x).normalize_or_zero() };
                    q = c + n * need;
                }
            }
        }
        q
    }
    /// Tiang pintu menghalangi pandangan dan cahaya.
    pub fn door_sight(&self, f: usize, p: Vec2) -> bool {
        let (tx, ty) = tile_of(p);
        self.at(f, tx, ty) == b'P' && (p.x - tile_center(tx, ty).x).abs() > DOOR_HALF
    }
}

thread_local! {
    /// Saat true, daun pintu tidak menghalangi gerak (dipakai bot).
    pub static BOT_GHOST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn draw_door(d: &Door, fog: f32, tx: Option<&tex::Tex>) {
    let gr = tx.map(|t| &t.grain);
    let base = d.floor as f32 * FLOOR_H;
    let c = tile_center(d.x, d.y);
    let ts = tile_size(d.x, d.y);
    let hd = ts.y / 2.0;
    let sh = |col: Color| shade(col, fog);
    let wood = col(0.5, 0.32, 0.17);
    // tiang dinding di kiri dan kanan celah, dan dinding di atas pintu
    for sg in [-1.0f32, 1.0] {
        // kusen kayu menempel di sisi celah
        obox_t(vec3(c.x + sg * (DOOR_HALF - 0.02), base + 1.05, c.y), vec3(0.03, 0.0, 0.0), vec3(0.0, 1.05, 0.0), vec3(0.0, 0.0, hd), sh(col(0.3, 0.19, 0.1)), true, gr);
    }
    obox_t(vec3(c.x, base + 2.08, c.y), vec3(DOOR_HALF, 0.0, 0.0), vec3(0.0, 0.03, 0.0), vec3(0.0, 0.0, hd), sh(col(0.3, 0.19, 0.1)), true, gr);
    // pintu didobrak: daun pintu terlempar menjauh, hanya kusen yang tersisa
    if d.broken {
        if d.fly_t < 1.8 {
            let t = d.fly_t;
            let y = (base + 1.05 + 2.2 * t - 4.9 * t * t).max(base + 0.06);
            let p = vec3(c.x + d.fly.x * t * 6.5, y, c.y + d.fly.y * t * 6.5);
            let a = (t * 5.0).min(1.4);
            obox(p, vec3(a.cos() * 0.55, a.sin() * 0.55, 0.0), vec3(-a.sin() * 1.0, a.cos() * 1.0, 0.0), vec3(0.0, 0.0, 0.03), sh(wood), true);
        }
        return;
    }
    // daun pintu: tipis, berengsel di tiang barat, berayun ke selatan
    let hinge = d.hinge();
    let a = d.angle();
    let dir = vec3(a.cos(), 0.0, d.swing * a.sin());
    let side = vec3(-d.swing * a.sin(), 0.0, a.cos());
    let hp = vec3(hinge.x, base, hinge.y);
    let ctr = hp + dir * (DOOR_LEAF / 2.0) + vec3(0.0, 1.03, 0.0);
    obox_t(ctr, dir * (DOOR_LEAF / 2.0), vec3(0.0, 1.03, 0.0), side * 0.04, sh(wood), true, gr);
    let panel = col(0.58, 0.4, 0.22);
    for sg in [-1.0f32, 1.0] {
        let pc = ctr + side * (0.042 * sg);
        obox_t(pc + vec3(0.0, 0.5, 0.0), dir * 0.32, vec3(0.0, 0.34, 0.0), side * 0.006, sh(panel), true, gr);
        obox_t(pc - vec3(0.0, 0.5, 0.0), dir * 0.32, vec3(0.0, 0.46, 0.0), side * 0.006, sh(panel), true, gr);
        let kn = hp + dir * (DOOR_LEAF - 0.1) + vec3(0.0, 1.0, 0.0) + side * (0.07 * sg);
        draw_sphere(kn, 0.03, None, sh(col(0.85, 0.7, 0.25)));
    }
    // engsel logam
    for hy in [0.25f32, 1.0, 1.8] {
        limb(hp + vec3(0.0, hy - 0.07, 0.0), hp + vec3(0.0, hy + 0.07, 0.0), 0.04, sh(col(0.35, 0.35, 0.38)), true);
    }
}

// ---------------------------------------------------------------- lampu

#[derive(Clone, Copy)]
pub struct Lamp {
    pub pos: Vec2,
    pub floor: usize,
    pub on: bool,
    /// sisa waktu percikan listrik setelah pecah
    pub spark: f32,
    /// 0 = lampu gantung (ruang tamu, makan, kamar), 1 = lampu plafon datar (lorong, dapur, kamar mandi)
    pub kind: u8,
}

impl Lamp {
    /// Tinggi bohlam di atas lantai.
    pub fn z(&self) -> f32 {
        if self.kind == 1 {
            LAMP_Z + 0.33
        } else {
            LAMP_Z
        }
    }
}

/// Letak lampu: (lantai, petak x, petak y, jenis). Satu lampu per ruangan, lorong tiap ~6 m.
pub const LAMPS: [(usize, i32, i32, u8); 32] = [
    (0, 3, 2, 1),
    (0, 8, 2, 0),
    (0, 13, 2, 0),
    (0, 15, 3, 0),
    (0, 19, 3, 0),
    (0, 2, 6, 1),
    (0, 5, 7, 1),
    (0, 10, 6, 1),
    (0, 12, 7, 1),
    (0, 17, 6, 1),
    (0, 20, 7, 1),
    (0, 3, 10, 1),
    (0, 5, 11, 0),
    (0, 9, 10, 1),
    (0, 13, 11, 0),
    (0, 19, 10, 1),
    (1, 3, 2, 0),
    (1, 5, 3, 0),
    (1, 9, 2, 1),
    (1, 14, 3, 0),
    (1, 19, 3, 0),
    (1, 2, 6, 1),
    (1, 5, 7, 1),
    (1, 10, 6, 1),
    (1, 12, 7, 1),
    (1, 17, 6, 1),
    (1, 20, 7, 1),
    (1, 3, 10, 1),
    (1, 5, 11, 0),
    (1, 9, 10, 0),
    (1, 14, 10, 0),
    (1, 19, 10, 0),
];

pub fn lamp_list() -> Vec<Lamp> {
    with_plan(|p| p.lamps.clone())
        .iter()
        .map(|&(f, x, y, k)| Lamp { pos: tile_center(x, y), floor: f, on: true, spark: 0.0, kind: k })
        .collect()
}

pub fn fog_of(b: f32) -> f32 {
    15.0 * (1.0 - b.clamp(0.04, 1.0))
}

// ---------------------------------------------------------------- perabaan

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Touched {
    Wall,
    Table,
    Stair,
    Furn(usize),
    Item(usize),
    Frame(usize),
}

#[derive(Clone, Copy)]
pub struct HandHit {
    pub p: Vec3,
    pub n: Vec2,
    pub what: Touched,
    pub t: f32,
}

/// Bekas rabaan: titik kecil yang tidak pernah hilang, supaya tuan rumah ingat letak dinding dan perabot.
#[derive(Clone, Copy)]
pub struct HandTouch {
    pub p: Vec3,
    pub n: Vec2,
    pub what: Touched,
    pub age: f32,
}

fn snap(v: Vec2) -> Vec2 {
    if v.x.abs() >= v.y.abs() {
        vec2(if v.x >= 0.0 { 1.0 } else { -1.0 }, 0.0)
    } else {
        vec2(0.0, if v.y >= 0.0 { 1.0 } else { -1.0 })
    }
}

// ---------------------------------------------------------------- perilaku

impl Game {
    // ---------- pencahayaan

    /// Terang (0..1) di titik p pada lantai f. `vis` = titik di bidang peta yang dipakai untuk
    /// menguji apakah lampu terlihat (untuk dinding: titik di sisi yang menghadap kamera).
    pub fn light_at(&self, p: Vec3, f: usize, vis: Vec2, cam: Vec3) -> f32 {
        let mut b = self.static_light(p, f, vis);
        // kilatan moncong shotgun menerangi sekitarnya sesaat
        if self.host.flash > 0.0 && self.host.floor == f {
            let d = (self.host.pos - vec2(p.x, p.z)).length();
            if d < 11.0 && los(&self.world, f, self.host.pos, vis) {
                let a = 1.0 - d / 11.0;
                b += 1.2 * (self.host.flash / 0.15).min(1.0) * a * a;
            }
        }
        // pencuri membawa cahaya layar ponsel yang samar
        if self.role == Role::Thief {
            let d = (p - cam).length();
            if d < 2.4 {
                let a = 1.0 - d / 2.4;
                b += 0.13 * a * a;
            }
        }
        // tuan rumah selain Pemburu bisa melihat: cukup terang di sekitarnya
        if self.role == Role::Host && self.host.kind != HostKind::Hunter {
            b += 0.45 * (1.0 - (p - cam).length() / 12.0).max(0.0);
        }
        b.clamp(0.04, 1.0)
    }

    /// Cahaya lampu + bulan. Menghitungnya mahal (menelusuri garis pandang), jadi disimpan per titik
    /// dan baru dihitung ulang bila lampu pecah atau pintu dibuka / ditutup.
    fn static_light(&self, p: Vec3, f: usize, vis: Vec2) -> f32 {
        #[cfg(test)]
        self.refresh_lights();
        let q = |v: f32| (v * 8.0).round() as i32;
        let key = (f as u8, q(p.x), q(p.y), q(p.z), q(vis.x), q(vis.y));
        if let Some(&v) = self.light_cache.borrow().pts.get(&key) {
            return v;
        }
        let b = self.compute_light(p, f, vis);
        self.light_cache.borrow_mut().pts.insert(key, b);
        b
    }

    /// Hitung cahaya diam di satu titik (tanpa cache).
    pub fn compute_light(&self, p: Vec3, f: usize, vis: Vec2) -> f32 {
        if self.blackout() {
            return 0.04;
        }
        let mut b = AMBIENT;
        let fb = f as f32 * FLOOR_H;
        for l in &self.lamps {
            if !l.on || l.floor != f {
                continue;
            }
            let lp = vec3(l.pos.x, fb + l.z(), l.pos.y);
            let d = (lp - p).length();
            if d >= LAMP_R {
                continue;
            }
            let seen = self.lamp_visibility(f, l.pos, vis);
            let a = 1.0 - d / LAMP_R;
            b += LAMP_I * a * a * seen;
        }
        // cahaya bulan samar lewat jendela
        with_plan(|pl| {
            for &(wf, wx, wy) in pl.windows.iter() {
                if wf != f {
                    continue;
                }
                let wc = tile_center(wx, wy) + window_inward(wx, wy) * 1.3;
                let d = (vec2(p.x, p.z) - wc).length();
                if d < 4.5 && los(&self.world, f, wc, vis) {
                    let a = 1.0 - d / 4.5;
                    b += 0.09 * a * a;
                }
            }
        });
        b
    }

    /// Nilai "kabut" untuk `shade()` yang setara dengan terang di titik p.
    pub fn fog_at(&self, p: Vec3, f: usize, vis: Vec2, cam: Vec3) -> f32 {
        fog_of(self.light_at(p, f, vis, cam)).max(self.torch(p, cam))
    }

    /// Terang dinding: dievaluasi di sisi yang menghadap kamera.
    pub fn wall_fog(&self, f: usize, ctr: Vec2, y: f32, cam: Vec3) -> f32 {
        let (tx, ty) = tile_of(ctr);
        let h = tile_size(tx, ty) / 2.0;
        let q = vec2(cam.x.clamp(ctr.x - h.x, ctr.x + h.x), cam.z.clamp(ctr.y - h.y, ctr.y + h.y));
        let out = (vec2(cam.x, cam.z) - q).normalize_or_zero() * 0.03;
        let v = q + out;
        self.fog_at(vec3(v.x, f as f32 * FLOOR_H + y, v.y), f, v, cam)
    }

    pub fn host_pitch(&self) -> f32 {
        if self.local == 0 {
            self.pitch
        } else {
            self.host.pitch
        }
    }

    /// Tembakan shotgun (arah bidik + kemiringan pandang tuan rumah) mengenai lampu gantung.
    pub fn shoot_lamps(&mut self, origin: Vec2, dir: Vec2, hz: f32) {
        let p = self.host_pitch();
        let o3 = vec3(origin.x, hz + HOST_EYE, origin.y);
        let d3 = vec3(dir.x * p.cos(), p.sin(), dir.y * p.cos());
        let mut broke: Vec<usize> = Vec::new();
        for (i, l) in self.lamps.iter().enumerate() {
            if !l.on {
                continue;
            }
            let lp = vec3(l.pos.x, l.floor as f32 * FLOOR_H + l.z(), l.pos.y);
            let rel = lp - o3;
            let t = rel.dot(d3);
            if t < 0.3 || t > 18.0 {
                continue;
            }
            if (rel - d3 * t).length() > 0.3 + t * 0.07 {
                continue;
            }
            if !los(&self.world, l.floor, origin, l.pos) {
                continue;
            }
            broke.push(i);
        }
        for i in broke {
            self.break_lamp(i);
        }
    }

    pub fn break_lamp(&mut self, i: usize) {
        let (pos, fl) = (self.lamps[i].pos, self.lamps[i].floor);
        self.lamps[i].on = false;
        self.lamps[i].spark = 0.9;
        self.emit_noise_z(pos, fl, 2, 0.0, LAMP_Z);
        if self.role == Role::Thief {
            self.say("Lampu pecah! Ruangan jadi gelap.", 2.5);
        }
    }

    // ---------- indra tuan rumah

    /// Pencuri yang dirasakan tuan rumah: menempel di badan, tepat di depannya, atau langkah kaki di dekatnya.
    pub fn host_senses(&self) -> Vec<(usize, Sense)> {
        let hp = self.host.pos;
        let hz = elev(hp, self.host.floor);
        let fwd = vec2(self.host.yaw.cos(), self.host.yaw.sin());
        let mut v = Vec::new();
        for (i, t) in self.thieves.iter().enumerate() {
            if !t.alive || (elev(t.pos, t.floor) - hz).abs() > 1.5 {
                continue;
            }
            let to = t.pos - hp;
            let d = to.length();
            if d < 0.01 {
                continue;
            }
            let clear = los(&self.world, self.host.floor, hp, t.pos);
            if clear && d < 1.1 {
                v.push((i, Sense::Near));
            } else if clear && d < 3.3 && to.dot(fwd) / d > 0.82 {
                v.push((i, Sense::Front));
            } else if t.gait > 0.3 && t.gait < 1.6 && d < if clear { 4.5 } else { 2.5 } {
                v.push((i, Sense::Step));
            }
        }
        v
    }

    // ---------- pintu interior

    /// Buka / tutup pintu terdekat yang ada di depan pemain.
    pub fn use_door(&mut self, pos: Vec2, floor: usize, yaw: f32) {
        let fwd = vec2(yaw.cos(), yaw.sin());
        let mut best: Option<(f32, usize)> = None;
        for (i, d) in self.world.doors.iter().enumerate() {
            if d.floor != floor {
                continue;
            }
            let to = tile_center(d.x, d.y) - pos;
            let dist = to.length();
            if dist > 2.1 || (dist > 1.0 && to.normalize_or_zero().dot(fwd) < 0.3) {
                continue;
            }
            if best.map_or(true, |b| dist < b.0) {
                best = Some((dist, i));
            }
        }
        let Some((_, i)) = best else { return };
        self.toggle_door(i, pos);
    }

    /// Buka atau tutup pintu nomor `i` (dari posisi `pos`: daun berayun menjauhi orang yang membukanya).
    pub fn toggle_door(&mut self, i: usize, pos: Vec2) {
        let d = self.world.doors[i];
        let floor = d.floor;
        let c = tile_center(d.x, d.y);
        if d.broken {
            return;
        }
        if d.locked {
            let ti = self.view_thief();
            if self.role == Role::Thief && (self.thieves[ti].pos - pos).length() < 0.1 && self.start_pick(i) {
                return;
            }
            self.emit_noise_z(c, floor, 4, 0.0, 1.0);
            self.sfx_at(Sfx::Lock, c, floor);
            self.say("Pintu terkunci! Butuh lockpick", 2.0);
            return;
        }
        if d.target > 0.5 {
            // tidak menutup pintu bila ada orang di ambangnya
            let near = |p: Vec2| (p.x - c.x).abs() < 0.9 && (p.y - c.y).abs() < 1.3;
            let blocked = self.thieves.iter().any(|t| t.alive && t.floor == floor && near(t.pos))
                || (self.host.floor == floor && near(self.host.pos));
            if blocked {
                return;
            }
            self.world.doors[i].target = 0.0;
            self.emit_noise_z(c, floor, 6, 0.0, 1.0);
        } else {
            if self.world.doors[i].open < 0.05 {
                self.world.doors[i].swing = if pos.y > c.y { -1.0 } else { 1.0 };
            }
            self.world.doors[i].target = 1.0;
            self.emit_noise_z(c, floor, 5, 0.0, 1.0);
        }
    }

    /// Bot membuka pintu tertutup yang akan dilewatinya.
    pub fn auto_open(&mut self, pos: Vec2, floor: usize) {
        let mut hit: Option<usize> = None;
        for (i, d) in self.world.doors.iter().enumerate() {
            if d.floor == floor && d.target < 0.5 && !d.locked && !d.broken && (tile_center(d.x, d.y) - pos).length() < 1.8 {
                hit = Some(i);
                break;
            }
        }
        if let Some(i) = hit {
            let (c, f) = (tile_center(self.world.doors[i].x, self.world.doors[i].y), floor);
            if self.world.doors[i].open < 0.05 {
                self.world.doors[i].swing = if pos.y > c.y { -1.0 } else { 1.0 };
            }
            self.world.doors[i].target = 1.0;
            self.emit_noise_z(c, f, 5, 0.0, 1.0);
        }
    }

    // ---------- perabaan tangan

    /// Arah tangan: menyapu kiri-kanan di sekitar arah pandang, setinggi kemiringan pandang.
    pub fn hand_dir(&self) -> Vec3 {
        let a = self.host.yaw + (self.time * 2.6).sin() * 0.8;
        let p = self.host_pitch();
        vec3(a.cos() * p.cos(), p.sin(), a.sin() * p.cos())
    }

    fn touch_at(&self, fl: usize, p: Vec3) -> Option<Touched> {
        let base = fl as f32 * FLOOR_H;
        let y = p.y - base;
        let q = vec2(p.x, p.z);
        let (tx, ty) = tile_of(q);
        if is_stair(tx, ty) {
            return if p.y < stair_h(p.x) + 0.05 { Some(Touched::Stair) } else { None };
        }
        match self.world.at(fl, tx, ty) {
            b'#' | b'X' => {
                if y < WALL_H {
                    return Some(Touched::Wall);
                }
            }
            b'P' => {
                let cx = tile_center(tx, ty).x;
                if (q.x - cx).abs() > DOOR_HALF && y < WALL_H {
                    return Some(Touched::Wall);
                }
                if self.world.door_closed(fl, tx, ty) && y < 2.1 {
                    return Some(Touched::Wall);
                }
            }
            b'T' => {
                let c = tile_center(tx, ty);
                if (q.x - c.x).abs() < 0.75 && (q.y - c.y).abs() < 0.75 && y < TABLE_H {
                    return Some(Touched::Table);
                }
            }
            c if is_furn_char(c) => {
                for (i, f) in self.world.furn.iter().enumerate() {
                    if f.floor == fl && f.tx == tx && f.ty == ty && f.contains(q, 0.0) && y < f.kind.dims().2 {
                        return Some(Touched::Furn(i));
                    }
                }
            }
            _ => {}
        }
        for (i, it) in self.items.iter().enumerate() {
            if it.taken || it.broken || it.floor != fl {
                continue;
            }
            let c = vec3(it.pos.x, base + it.z + 0.12, it.pos.y);
            if (c - p).length() < it.kind.radius() + 0.1 {
                return Some(Touched::Item(i));
            }
        }
        for (i, fr) in self.frames.iter().enumerate() {
            if fr.floor == fl && fr.hanging() && (fr.pos - q).length() < 0.3 && (y - 1.65).abs() < 0.25 {
                return Some(Touched::Frame(i));
            }
        }
        None
    }

    /// Benda pertama yang tersentuh tangan tuan rumah (jangkauan terbatas).
    pub fn host_hand(&self) -> Option<HandHit> {
        self.hand_ray(self.hand_dir())
    }

    /// Tiga sinar tangan sekaligus (bawah, tengah, atas) supaya satu sapuan membentuk pita titik di dinding.
    pub fn host_hand_sweep(&self) -> Vec<HandHit> {
        let base = self.hand_dir();
        let yaw = base.z.atan2(base.x);
        let pitch = base.y.clamp(-1.0, 1.0).asin();
        let mut v = Vec::new();
        for dp in [-0.4f32, 0.0, 0.4] {
            let p = (pitch + dp).clamp(-1.4, 1.4);
            let d = vec3(yaw.cos() * p.cos(), p.sin(), yaw.sin() * p.cos());
            if let Some(h) = self.hand_ray(d) {
                v.push(h);
            }
        }
        v
    }

    fn hand_ray(&self, d: Vec3) -> Option<HandHit> {
        let h = &self.host;
        let hz = elev(h.pos, h.floor);
        let o = vec3(h.pos.x, hz + HOST_EYE - 0.25, h.pos.y);
        let d2 = vec2(d.x, d.z);
        let mut prev = o;
        let mut t = 0.2;
        while t <= REACH {
            let p = o + d * t;
            if let Some(what) = self.touch_at(h.floor, p) {
                let (pt, ct) = (tile_of(vec2(prev.x, prev.z)), tile_of(vec2(p.x, p.z)));
                let n = match what {
                    Touched::Frame(i) => self.frames[i].n,
                    _ if pt != ct => {
                        let (dx, dy) = ((pt.0 - ct.0) as f32, (pt.1 - ct.1) as f32);
                        if dx != 0.0 && dy == 0.0 {
                            vec2(dx, 0.0)
                        } else if dy != 0.0 && dx == 0.0 {
                            vec2(0.0, dy)
                        } else {
                            snap(-d2)
                        }
                    }
                    _ => snap(-d2),
                };
                return Some(HandHit { p, n, what, t });
            }
            prev = p;
            t += 0.07;
        }
        None
    }

    /// Menyimpan bekas rabaan sebagai titik kecil PERMANEN (tampilan saja; dijalankan di perangkat tuan rumah).
    /// Tiap titik unik per kotak 12 cm, jadi sapuan berulang tidak menumpuk titik.
    pub fn update_touch(&mut self, dt: f32) {
        for t in self.touches.iter_mut() {
            t.age = (t.age + dt).min(100.0);
        }
        self.touch_cd = (self.touch_cd - dt).max(0.0);
        if !self.host.feel {
            return;
        }
        let hits = self.host_hand_sweep();
        if hits.is_empty() {
            return;
        }
        for h in hits {
            let key = ((h.p.x / 0.12).floor() as i32, (h.p.y / 0.12).floor() as i32, (h.p.z / 0.12).floor() as i32);
            if self.touches.len() < 30000 && self.touch_set.insert(key) {
                self.touches.push(HandTouch { p: h.p, n: h.n, what: h.what, age: 0.0 });
            }
        }
        if self.touch_cd <= 0.0 {
            self.touch_cd = 0.32;
            self.sfx.push(Cue { s: Sfx::Touch, vol: 0.55, pan: 0.0, muf: false });
        }
    }

    /// Meraba barang di meja: sentuhan ringan bisa menggeser (atau menjatuhkan) barangnya.
    pub fn hand_nudge(&mut self, dt: f32) {
        if let Some(h) = self.host_hand() {
            if let Touched::Item(i) = h.what {
                let d = self.hand_dir();
                let dir = vec2(d.x, d.z).normalize_or_zero();
                let it = &mut self.items[i];
                if it.knock_cd <= 0.0 && rand::gen_range(0.0f32, 1.0) < dt * 0.9 {
                    it.knock(dir, 0.9, 0.3);
                }
            }
        }
    }

}

// ---------------------------------------------------------------- gambar perabot & lampu

pub fn draw_furn(fu: &Furn, fog: f32, tx: Option<&tex::Tex>) {
    let gr = tx.map(|t| &t.grain);
    let wv = tx.map(|t| &t.weave);
    let base = fu.floor as f32 * FLOOR_H;
    let c2 = fu.center();
    let (w, d, h) = fu.kind.dims();
    // sumbu lokal: s = sepanjang dinding, o = keluar dari dinding ke ruangan, u = atas
    let o = vec3(-(fu.back.0 as f32), 0.0, -(fu.back.1 as f32));
    let s = vec3(-o.z, 0.0, o.x);
    let u = vec3(0.0, 1.0, 0.0);
    let origin = vec3(c2.x, base, c2.y);
    // bx(x, y, z, setengah-x, setengah-y, setengah-z, warna): z positif = ke arah ruangan
    let bt = |x: f32, y: f32, z: f32, hx: f32, hy: f32, hz: f32, c: Color, t: Option<&Texture2D>| {
        let ctr = origin + s * x + u * y + o * z;
        obox_t(ctr, s * hx, u * hy, o * hz, shade(c, fog), true, t);
    };
    let bx = |x: f32, y: f32, z: f32, hx: f32, hy: f32, hz: f32, c: Color| bt(x, y, z, hx, hy, hz, c, None);
    let st = fu.style;
    let white = col(0.9, 0.91, 0.9);
    let steel = col(0.62, 0.64, 0.67);
    match fu.kind {
        FKind::Wardrobe => {
            let wood = if st == 1 { col(0.46, 0.34, 0.22) } else { col(0.30, 0.20, 0.13) };
            let panel = if st == 1 { col(0.54, 0.41, 0.27) } else { col(0.38, 0.26, 0.17) };
            let dark = col(0.10, 0.07, 0.05);
            let brass = col(0.70, 0.58, 0.28);
            bt(0.0, h / 2.0, 0.0, w / 2.0, h / 2.0, d / 2.0, wood, gr);
            bx(0.0, 0.05, 0.02, w / 2.0 - 0.02, 0.05, d / 2.0 - 0.01, dark);
            bt(0.0, h - 0.03, 0.02, w / 2.0 + 0.03, 0.04, d / 2.0 + 0.03, panel, gr);
            for sg in [-1.0f32, 1.0] {
                bt(sg * w / 4.0, h / 2.0, d / 2.0 + 0.004, w / 4.0 - 0.04, h / 2.0 - 0.2, 0.012, panel, gr);
                bx(sg * 0.09, 1.0, d / 2.0 + 0.03, 0.012, 0.08, 0.012, brass);
            }
            bx(0.0, h / 2.0, d / 2.0 + 0.012, 0.008, h / 2.0 - 0.2, 0.006, dark);
        }
        FKind::Shelf => {
            let wood = col(0.34, 0.24, 0.15);
            let back = col(0.20, 0.14, 0.09);
            bt(-(w / 2.0 - 0.02), h / 2.0, 0.0, 0.02, h / 2.0, d / 2.0, wood, gr);
            bt(w / 2.0 - 0.02, h / 2.0, 0.0, 0.02, h / 2.0, d / 2.0, wood, gr);
            bx(0.0, h / 2.0, -d / 2.0 + 0.01, w / 2.0, h / 2.0, 0.01, back);
            bt(0.0, h - 0.015, 0.0, w / 2.0, 0.015, d / 2.0, wood, gr);
            // buku berwarna kalem (cokelat, abu, hijau lumut, krem)
            let pal = [
                col(0.40, 0.30, 0.25),
                col(0.30, 0.33, 0.36),
                col(0.36, 0.40, 0.34),
                col(0.55, 0.48, 0.38),
                col(0.28, 0.26, 0.28),
                col(0.62, 0.58, 0.50),
            ];
            for row in 0..5 {
                let yb = 0.05 + row as f32 * 0.4;
                bt(0.0, yb, 0.0, w / 2.0 - 0.02, 0.015, d / 2.0, wood, gr);
                let mut x = -w / 2.0 + 0.07;
                let mut g = 0;
                while x < w / 2.0 - 0.2 {
                    let h1 = hash3(fu.tx * 5 + row, fu.ty * 3 + g, fu.floor as i32);
                    let h2 = hash3(fu.tx + g, fu.ty * 7 + row, 3 + fu.floor as i32);
                    let bw = 0.1 + h1 * 0.2;
                    let maxh = if row == 4 { 0.24 } else { 0.3 };
                    let bh = (0.17 + h2 * 0.14).min(maxh);
                    if h2 > 0.15 {
                        bx(x + bw / 2.0, yb + 0.015 + bh / 2.0, 0.0, bw / 2.0, bh / 2.0, d / 2.0 - 0.05, pal[(g as usize + row as usize) % pal.len()]);
                    }
                    x += bw + 0.03 + h1 * 0.1;
                    g += 1;
                }
            }
        }
        FKind::Bed => {
            let wood = col(0.30, 0.20, 0.12);
            let linen = col(0.88, 0.87, 0.84);
            let blanket = match st {
                0 => col(0.33, 0.38, 0.46),
                1 => col(0.50, 0.38, 0.36),
                _ => col(0.42, 0.48, 0.42),
            };
            bt(0.0, 0.2, 0.0, w / 2.0, 0.12, d / 2.0, wood, gr);
            bt(0.0, 0.38, 0.0, w / 2.0 - 0.04, 0.1, d / 2.0 - 0.05, linen, wv);
            bt(0.0, 0.55, -d / 2.0 + 0.04, w / 2.0, 0.5, 0.04, wood, gr);
            bx(0.0, 0.35, d / 2.0 - 0.03, w / 2.0, 0.2, 0.03, wood);
            for sg in [-1.0f32, 1.0] {
                bt(sg * 0.33, 0.5, -d / 2.0 + 0.3, 0.26, 0.07, 0.17, linen, wv);
            }
            bt(0.0, 0.49, 0.28, w / 2.0 - 0.02, 0.045, 0.5, blanket, wv);
        }
        FKind::Sofa => {
            let fab = match st {
                0 => col(0.36, 0.34, 0.32),
                1 => col(0.45, 0.42, 0.36),
                _ => col(0.30, 0.34, 0.38),
            };
            let light = col((fab.r + 0.08).min(1.0), (fab.g + 0.08).min(1.0), (fab.b + 0.08).min(1.0));
            bt(0.0, 0.2, 0.0, w / 2.0, 0.2, d / 2.0, fab, wv);
            for sg in [-1.0f32, 1.0] {
                bt(sg * 0.46, 0.46, 0.1, 0.44, 0.08, 0.34, light, wv);
                bt(sg * (w / 2.0 - 0.1), 0.45, 0.0, 0.1, 0.25, d / 2.0, fab, wv);
            }
            bt(0.0, 0.62, -d / 2.0 + 0.1, w / 2.0 - 0.15, 0.25, 0.1, fab, wv);
        }
        FKind::Counter => {
            let body = col(0.52, 0.48, 0.43);
            let door = col(0.58, 0.54, 0.49);
            let top = if st == 1 { col(0.14, 0.14, 0.15) } else { col(0.42, 0.33, 0.24) };
            let dark = col(0.10, 0.10, 0.11);
            bx(0.0, 0.43, 0.0, w / 2.0, 0.43, d / 2.0, body);
            bx(0.0, 0.88, 0.0, w / 2.0 + 0.01, 0.02, d / 2.0 + 0.02, top);
            for k in [-1.0f32, 0.0, 1.0] {
                bx(k * w / 3.0, 0.42, d / 2.0 + 0.005, w / 6.0 - 0.02, 0.36, 0.006, door);
                bx(k * w / 3.0 + 0.1, 0.7, d / 2.0 + 0.02, 0.1, 0.012, 0.012, steel);
            }
            if st == 1 {
                // kompor: empat tungku dan kenop
                for (bxp, bzp) in [(-0.4f32, -0.12f32), (0.4, -0.12), (-0.4, 0.14), (0.4, 0.14)] {
                    bx(bxp, 0.905, bzp, 0.1, 0.006, 0.1, dark);
                }
                for k in 0..4 {
                    bx(-0.45 + k as f32 * 0.3, 0.8, d / 2.0 + 0.02, 0.03, 0.03, 0.02, dark);
                }
            } else if st == 2 {
                // bak cuci dan keran
                bx(0.0, 0.895, 0.0, 0.38, 0.008, 0.2, steel);
                bx(0.0, 0.88, 0.0, 0.33, 0.01, 0.16, dark);
                bx(0.0, 1.0, -d / 2.0 + 0.08, 0.015, 0.1, 0.015, steel);
                bx(0.0, 1.09, -d / 2.0 + 0.16, 0.012, 0.012, 0.09, steel);
            }
        }
        FKind::Fridge => {
            let body = col(0.80, 0.82, 0.84);
            let dark = col(0.2, 0.2, 0.22);
            bx(0.0, h / 2.0, 0.0, w / 2.0, h / 2.0, d / 2.0, body);
            bx(0.0, 1.18, d / 2.0 + 0.004, w / 2.0 - 0.01, 0.006, 0.004, dark);
            bx(0.3, 1.45, d / 2.0 + 0.02, 0.012, 0.22, 0.012, dark);
            bx(0.3, 0.75, d / 2.0 + 0.02, 0.012, 0.22, 0.012, dark);
        }
        FKind::Toilet => {
            bx(0.0, 0.2, 0.08, 0.19, 0.2, 0.3, white);
            bx(0.0, 0.43, 0.1, 0.18, 0.015, 0.26, col(0.84, 0.85, 0.84));
            bx(0.0, 0.58, -d / 2.0 + 0.1, 0.2, 0.2, 0.1, white);
            bx(0.0, 0.8, -d / 2.0 + 0.1, 0.03, 0.015, 0.03, steel);
        }
        FKind::Vanity => {
            bx(0.0, 0.4, 0.0, w / 2.0, 0.4, d / 2.0, col(0.62, 0.58, 0.52));
            bx(0.0, 0.82, 0.0, w / 2.0 + 0.01, 0.02, d / 2.0 + 0.01, white);
            bx(0.0, 0.835, 0.03, 0.2, 0.01, 0.15, col(0.8, 0.82, 0.82));
            bx(0.0, 0.95, -d / 2.0 + 0.08, 0.012, 0.1, 0.012, steel);
            bx(0.0, 1.0, -d / 2.0 + 0.14, 0.01, 0.01, 0.07, steel);
            // cermin di dinding
            bx(0.0, 1.55, -d / 2.0 + 0.01, w / 2.0 - 0.1, 0.4, 0.01, col(0.62, 0.7, 0.74));
        }
        FKind::Bath => {
            bx(0.0, 0.27, 0.0, w / 2.0, 0.27, d / 2.0, white);
            bx(0.0, 0.545, 0.0, w / 2.0 - 0.07, 0.008, d / 2.0 - 0.07, col(0.74, 0.77, 0.79));
            bx(-w / 2.0 + 0.12, 0.7, -d / 2.0 + 0.05, 0.02, 0.1, 0.02, steel);
        }
        FKind::Desk => {
            let wood = col(0.36, 0.26, 0.18);
            bt(0.0, 0.74, 0.0, w / 2.0, 0.02, d / 2.0, wood, gr);
            for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                bx(sx * (w / 2.0 - 0.04), 0.36, sz * (d / 2.0 - 0.04), 0.03, 0.36, 0.03, wood);
            }
            bt(w / 2.0 - 0.28, 0.55, 0.0, 0.24, 0.18, d / 2.0 - 0.04, col(0.30, 0.21, 0.14), gr);
            bx(w / 2.0 - 0.28, 0.58, d / 2.0 - 0.03, 0.04, 0.012, 0.012, steel);
        }
        FKind::Nightstand => {
            let wood = col(0.34, 0.24, 0.16);
            bt(0.0, 0.27, 0.0, w / 2.0, 0.27, d / 2.0, wood, gr);
            bx(0.0, 0.36, d / 2.0 + 0.004, w / 2.0 - 0.04, 0.08, 0.006, col(0.24, 0.17, 0.11));
            bx(0.0, 0.36, d / 2.0 + 0.02, 0.025, 0.012, 0.012, col(0.7, 0.58, 0.28));
        }
        FKind::Chair => {
            let wood = col(0.33, 0.24, 0.17);
            bx(0.0, 0.45, 0.0, 0.22, 0.03, 0.22, wood);
            for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                bx(sx * 0.19, 0.22, sz * 0.19, 0.02, 0.22, 0.02, wood);
            }
            bx(0.0, 0.7, -0.2, 0.22, 0.2, 0.02, wood);
        }
        FKind::Cabinet => {
            let wood = if st == 1 { col(0.42, 0.32, 0.22) } else { col(0.32, 0.22, 0.15) };
            bt(0.0, 0.4, 0.0, w / 2.0, 0.4, d / 2.0, wood, gr);
            bt(0.0, 0.82, 0.0, w / 2.0 + 0.01, 0.02, d / 2.0 + 0.01, col(0.24, 0.17, 0.11), gr);
            for k in [-1.0f32, 1.0] {
                bx(k * w / 4.0, 0.4, d / 2.0 + 0.004, w / 4.0 - 0.03, 0.33, 0.006, col(0.38, 0.28, 0.19));
                bx(k * 0.06, 0.45, d / 2.0 + 0.02, 0.01, 0.05, 0.01, steel);
            }
            if fu.has_tv() {
                bx(0.0, 0.89, 0.0, 0.14, 0.04, 0.1, col(0.08, 0.08, 0.09));
                bx(0.0, 1.2, 0.0, 0.55, 0.3, 0.02, col(0.05, 0.05, 0.06));
                bx(0.0, 1.2, 0.022, 0.52, 0.27, 0.002, col(0.09, 0.1, 0.12));
            }
        }
        FKind::Plant => {
            bx(0.0, 0.15, 0.0, 0.15, 0.15, 0.15, col(0.42, 0.30, 0.23));
            let leaf = col(0.15, 0.27, 0.17);
            let leaf2 = col(0.2, 0.32, 0.2);
            draw_sphere(origin + u * 0.58, 0.2, None, shade(leaf, fog));
            draw_sphere(origin + u * 0.8 + s * 0.08, 0.17, None, shade(leaf2, fog));
            draw_sphere(origin + u * 0.45 - s * 0.1 + o * 0.06, 0.15, None, shade(leaf2, fog));
        }
    }
}

pub fn draw_lamp(l: &Lamp, time: f32) {
    let base = l.floor as f32 * FLOOR_H;
    if l.kind == 1 {
        // lampu plafon datar
        let cc = vec3(l.pos.x, base + WALL_H - 0.04, l.pos.y);
        let dome = if l.on { col(0.95, 0.92, 0.82) } else { col(0.3, 0.28, 0.26) };
        cube(cc, vec3(0.55, 0.08, 0.55), None, dome);
        if l.on {
            let flick = 0.9 + 0.1 * (time * 17.0 + l.pos.x).sin();
            let bulb = cc - vec3(0.0, 0.08, 0.0);
            draw_sphere(bulb, 0.2, None, Color::new(1.0, 0.95, 0.75, 0.12 * flick));
        } else if l.spark > 0.0 {
            let bulb = cc - vec3(0.0, 0.08, 0.0);
            for i in 0..7 {
                let a = i as f32 * 0.9 + l.spark * 13.0;
                let e = bulb + vec3(a.cos() * 0.3, -0.3 - 0.1 * (i % 3) as f32, a.sin() * 0.3);
                draw_line_3d(bulb, e, Color::new(1.0, 0.8, 0.3, l.spark.min(1.0)));
            }
        }
        return;
    }
    let top = vec3(l.pos.x, base + WALL_H, l.pos.y);
    let y0 = base + LAMP_Z - 0.1;
    draw_line_3d(top, vec3(top.x, y0 + 0.21, top.z), col(0.08, 0.08, 0.08));
    let shade_c = if l.on { col(0.95, 0.9, 0.75) } else { col(0.3, 0.28, 0.26) };
    let prof = [(0.21, 0.0), (0.18, 0.04), (0.1, 0.13), (0.05, 0.18), (0.03, 0.21)];
    lathe(vec3(top.x, y0, top.z), vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), &prof, &[shade_c], 12);
    let bulb = vec3(top.x, y0 - 0.02, top.z);
    if l.on {
        let flick = 0.9 + 0.1 * (time * 17.0 + l.pos.x).sin();
        draw_sphere(bulb, 0.07, None, Color::new(1.0, 0.96, 0.75, 1.0));
        draw_sphere(bulb, 0.22, None, Color::new(1.0, 0.92, 0.6, 0.10 * flick));
    } else {
        draw_sphere(bulb + vec3(0.0, 0.04, 0.0), 0.03, None, col(0.1, 0.1, 0.1));
        if l.spark > 0.0 {
            let k = 1.0 - l.spark / 0.9;
            for i in 0..7 {
                let a = i as f32 * 0.9 + l.spark * 13.0;
                let len = 0.12 + 0.4 * k;
                let e = bulb + vec3(a.cos() * len, -0.05 - 0.5 * k * k - 0.1 * (i % 3) as f32, a.sin() * len);
                draw_line_3d(bulb, e, Color::new(1.0, 0.8, 0.3, l.spark.min(1.0)));
            }
            if l.spark > 0.7 {
                glow(bulb, 0.3, Color::new(1.0, 1.0, 0.8, 0.35));
            }
        }
    }
}

// ---------------------------------------------------------------- tampilan tuan rumah (gelap)

impl Game {
    /// Bekas rabaan, tampak sebagai bidang tangan yang memudar di layar tuan rumah.
    pub fn draw_touches(&self) {
        let hp = vec3(self.host.pos.x, self.host.floor as f32 * FLOOR_H + 1.0, self.host.pos.y);
        let mut drawn = 0;
        for t in &self.touches {
            if drawn >= 2500 {
                break;
            }
            if (t.p.y / FLOOR_H).floor() as i32 != self.host.floor as i32 {
                continue;
            }
            if (t.p.x - hp.x).abs() > 9.0 || (t.p.z - hp.z).abs() > 9.0 {
                continue;
            }
            let (r, g, b) = match t.what {
                Touched::Wall | Touched::Stair => (0.35, 0.8, 1.0),
                Touched::Table => (0.6, 0.9, 0.5),
                Touched::Furn(_) => (1.0, 0.75, 0.35),
                Touched::Item(_) => (1.0, 0.9, 0.3),
                Touched::Frame(_) => (0.9, 0.6, 1.0),
            };
            let fresh = t.age < 0.25;
            let sz = if fresh { 0.07 } else { 0.035 };
            let c = if fresh { Color::new(1.0, 1.0, 1.0, 1.0) } else { Color::new(r, g, b, 0.95) };
            let o = t.p + vec3(t.n.x, 0.0, t.n.y) * 0.015;
            cube(o, vec3(sz, sz, sz), None, c);
            drawn += 1;
        }
    }
}

// ---------------------------------------------------------------- jendela, lis dinding, karpet, pemandangan malam

/// Pohon dan semak di halaman: (x, z, skala).
pub const TREES: [(f32, f32, f32); 14] = [
    (-6.0, -5.0, 1.2),
    (-8.0, 7.0, 1.0),
    (-5.0, 17.0, 1.3),
    (-9.0, 25.0, 1.1),
    (7.0, -7.0, 1.2),
    (22.0, -9.0, 1.4),
    (38.0, -6.0, 1.0),
    (51.0, 3.0, 1.2),
    (50.0, 13.0, 1.0),
    (53.0, 23.0, 1.3),
    (10.0, 36.0, 1.1),
    (26.0, 37.0, 1.3),
    (42.0, 35.0, 1.0),
    (-4.0, 33.0, 1.2),
];

impl Game {
    /// Petak dinding: hanya sisi yang terbuka dan menghadap kamera, masing-masing diterangi ruangannya sendiri.
    pub fn draw_wall(&self, vf: usize, x: i32, y: i32, cam: Vec3, tx: Option<&tex::Tex>) {
        let base = vf as f32 * FLOOR_H;
        let tp = tx.map(|t| &t.plaster);
        let c = tile_center(x, y);
        let ts = tile_size(x, y);
        if is_window(vf, x, y) {
            let n = window_inward(x, y);
            let (nx, ny) = (x + n.x as i32, y + n.y as i32);
            let st = style_at(vf, nx, ny);
            let fg = self.wall_fog(vf, c, 1.5, cam);
            self.draw_window(vf, x, y, fg, &st, tp, cam);
        } else {
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                let inside = nx >= 0 && ny >= 0 && nx < MW as i32 && ny < MH as i32;
                if inside && self.world.at(vf, nx, ny) == b'#' {
                    continue;
                }
                let n = vec2(dx as f32, dy as f32);
                let n3 = vec3(n.x, 0.0, n.y);
                let a3 = vec3(-n.y, 0.0, n.x);
                let (hn, ha) = if dx != 0 { (ts.x / 2.0, ts.y / 2.0) } else { (ts.y / 2.0, ts.x / 2.0) };
                let face = vec3(c.x, base, c.y) + n3 * hn;
                if (cam - face).dot(n3) <= 0.0 {
                    continue;
                }
                let col = if inside { style_at(vf, nx, ny).wall } else { style_at(vf, x, y).wall };
                // bayangan lembut di pertemuan dinding dengan lantai dan plafon
                let ao = |_: f32, b: f32| {
                    let h = b * FLOOR_H;
                    (1.0 - 0.26 * (-h / 0.35).exp()) * (1.0 - 0.18 * (-(WALL_H - h).max(0.0) / 0.3).exp())
                };
                self.lit_face(vf, face - a3 * ha, a3 * (2.0 * ha), vec3(0.0, FLOOR_H, 0.0), n, col, tp, cam, &ao);
            }
        }
        if (c - vec2(cam.x, cam.z)).length() < 14.0 {
            self.draw_wall_trim(vf, x, y, tx, cam);
        }
    }

    /// Tembok di kiri, kanan, dan atas celah pintu.
    pub fn draw_door_wall(&self, vf: usize, x: i32, y: i32, cam: Vec3, tp: Option<&Texture2D>) {
        let base = vf as f32 * FLOOR_H;
        let c = tile_center(x, y);
        let ts = tile_size(x, y);
        let (hw, hd) = (ts.x / 2.0, ts.y / 2.0);
        let wall = col(0.74, 0.70, 0.64);
        let jw = hw - DOOR_HALF;
        for sg in [-1.0f32, 1.0] {
            let z = c.y + sg * hd;
            if (cam.z - z) * sg <= 0.0 {
                continue;
            }
            let st = style_at(vf, x, y + sg as i32);
            let col = if room_at(vf, x, y + sg as i32).is_some() { st.wall } else { wall };
            let n = vec2(0.0, sg);
            let du = vec3(-sg, 0.0, 0.0);
            for x0 in [-hw, DOOR_HALF] {
                let o = vec3(c.x + if sg > 0.0 { x0 + jw } else { x0 }, base, z);
                self.lit_face(vf, o, du * jw, vec3(0.0, FLOOR_H, 0.0), n, col, tp, cam, &|_, b| 1.0 - 0.26 * (-b * FLOOR_H / 0.35).exp());
            }
            let o = vec3(c.x + sg * DOOR_HALF, base + 2.1, z);
            self.lit_face(vf, o, du * (2.0 * DOOR_HALF), vec3(0.0, FLOOR_H - 2.1, 0.0), n, col, tp, cam, &|_, _| 1.0);
        }
    }

    /// Dinding dengan lubang jendela: bagian bawah, atas, dua tiang, bingkai, ambang, dan tirai.
    pub fn draw_window(&self, vf: usize, x: i32, y: i32, fg: f32, st: &RoomStyle, tp: Option<&Texture2D>, cam: Vec3) {
        let base = vf as f32 * FLOOR_H;
        let c = tile_center(x, y);
        let n = window_inward(x, y);
        let n3 = vec3(n.x, 0.0, n.y);
        let a3 = vec3(-n.y, 0.0, n.x);
        let ctr = vec3(c.x, base, c.y);
        let wall = shade(st.wall, fg);
        let (sill, head) = (0.95f32, 2.2f32);
        let ts = tile_size(x, y);
        // hn = setengah tebal dinding (searah n), ha = setengah panjang petak sepanjang dinding
        let (hn, ha) = if n.x != 0.0 { (ts.x / 2.0, ts.y / 2.0) } else { (ts.y / 2.0, ts.x / 2.0) };
        let half = hn;
        let ph = (head - sill) / 2.0;
        let up = |h: f32| vec3(0.0, h, 0.0);
        // inti tembok (sedikit lebih tipis) lalu permukaan bercahaya halus di kedua sisinya
        let core = hn * 0.96;
        obox_t(ctr + up(sill / 2.0), a3 * ha, up(sill / 2.0), n3 * core, wall, false, tp);
        obox_t(ctr + up((head + FLOOR_H) / 2.0), a3 * ha, up((FLOOR_H - head) / 2.0), n3 * core, wall, false, tp);
        for sg in [-1.0f32, 1.0] {
            obox_t(ctr + a3 * (sg * 0.8) + up(sill + ph), a3 * 0.2, up(ph), n3 * core, wall, false, tp);
        }
        let mut pieces = vec![(-ha, 2.0 * ha, 0.0, sill), (-ha, 2.0 * ha, head, FLOOR_H - head)];
        pieces.push((-1.0, 0.4, sill, head - sill));
        pieces.push((0.6, 0.4, sill, head - sill));
        for sg in [-1.0f32, 1.0] {
            let face = ctr + n3 * (sg * hn);
            if (cam - face).dot(n3 * sg) <= 0.0 {
                continue;
            }
            for &(u0, w, y0, hh) in &pieces {
                self.lit_face(vf, face + a3 * u0 + up(y0), a3 * w, up(hh), n * sg, st.wall, tp, cam, &|_, _| 1.0);
            }
        }
        // bingkai kayu putih di sisi dalam
        let frame = shade(col(0.80, 0.78, 0.74), fg);
        let fi = ctr + n3 * (half - 0.05);
        obox_t(fi + up(sill + 0.03), a3 * 0.62, up(0.03), n3 * 0.05, frame, false, None);
        obox_t(fi + up(head - 0.03), a3 * 0.62, up(0.03), n3 * 0.05, frame, false, None);
        for sg in [-1.0f32, 1.0] {
            obox_t(fi + a3 * (sg * 0.6) + up(sill + ph), a3 * 0.03, up(ph), n3 * 0.05, frame, false, None);
        }
        // palang tengah
        obox_t(fi + up(sill + ph), a3 * 0.02, up(ph), n3 * 0.02, frame, false, None);
        obox_t(fi + up(sill + ph), a3 * 0.6, up(0.02), n3 * 0.02, frame, false, None);
        // ambang jendela menonjol ke dalam ruangan
        obox_t(ctr + n3 * (half + 0.04) + up(sill), a3 * 0.75, up(0.025), n3 * 0.1, frame, false, None);
        // tirai kain kalem di kiri-kanan dan batang gorden
        let curtain = shade(col(0.38, 0.34, 0.31), fg);
        for sg in [-1.0f32, 1.0] {
            obox_t(ctr + n3 * (half + 0.03) + a3 * (sg * 0.8) + up(1.5), a3 * 0.14, up(0.85), n3 * 0.03, curtain, true, None);
        }
        obox_t(ctr + n3 * (half + 0.03) + up(2.38), a3 * 0.98, up(0.015), n3 * 0.015, shade(col(0.2, 0.17, 0.14), fg), false, None);
    }

    /// Panel bawah (kayu / keramik) dan plint pada sisi dinding yang menghadap ruangan.
    pub fn draw_wall_trim(&self, vf: usize, x: i32, y: i32, tx: Option<&tex::Tex>, cam: Vec3) {
        let base = vf as f32 * FLOOR_H;
        let c = tile_center(x, y);
        let gr = tx.map(|t| &t.grain);
        let tl = tx.map(|t| &t.tiles);
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= MW as i32 || ny >= MH as i32 {
                continue;
            }
            if matches!(self.world.at(vf, nx, ny), b'#' | b'X' | b'P') {
                continue;
            }
            let st = style_at(vf, nx, ny);
            let n3 = vec3(dx as f32, 0.0, dy as f32);
            let a3 = vec3(-(dy as f32), 0.0, dx as f32);
            let ts = tile_size(x, y);
            let (hn, ha) = if dx != 0 { (ts.x / 2.0, ts.y / 2.0) } else { (ts.y / 2.0, ts.x / 2.0) };
            let face = vec3(c.x, base, c.y) + n3 * hn;
            let up = |h: f32| vec3(0.0, h, 0.0);
            let nn = vec2(dx as f32, dy as f32);
            if let Some((wc, wh, tiled)) = st.wain {
                let t = if tiled { tl } else { gr };
                let fo = face + n3 * 0.02 - a3 * ha;
                self.lit_face(vf, fo, a3 * (2.0 * ha), up(wh), nn, wc, t, cam, &|_, b| 1.0 - 0.2 * (-b * wh / 0.3).exp());
                self.lit_face(vf, fo + n3 * 0.02 + up(wh - 0.025), a3 * (2.0 * ha), up(0.05), nn, st.base, None, cam, &|_, _| 1.0);
            }
            self.lit_face(vf, face + n3 * 0.045 - a3 * ha, a3 * (2.0 * ha), up(0.14), nn, st.base, None, cam, &|_, _| 0.9);
        }
    }

    /// Karpet ruangan dan karpet panjang di lorong (semua warna kalem).
    pub fn draw_rugs(&self, vf: usize, cam: Vec3) {
        let base = vf as f32 * FLOOR_H;
        let wv = tex::textures();
        let wv = wv.as_ref().map(|t| &t.weave);
        for &(f, tx, ty, hx, hz, c) in with_plan(|p| p.rugs.clone()).iter() {
            if f != vf {
                continue;
            }
            let ctr = tile_center(tx, ty);
            if (ctr - vec2(cam.x, cam.z)).length() > 22.0 {
                continue;
            }
            let o = vec3(ctr.x - hx, base + 0.02, ctr.y - hz);
            self.lit_face(vf, o, vec3(hx * 2.0, 0.0, 0.0), vec3(0.0, 0.0, hz * 2.0), Vec2::ZERO, Color::new(c[0], c[1], c[2], 1.0), wv, cam, &|_, _| 1.0);
        }
        // karpet panjang di tengah lorong, mengikuti lorong denah yang sedang dipakai
        for rc in with_plan(|p| p.rooms.clone()).iter().filter(|r| r.floor == vf && r.kind == RoomKind::Hall) {
            let zc = (ys(rc.y0 as usize) + ys(rc.y1 as usize + 1)) / 2.0;
            for x in rc.x0..=rc.x1 {
                if tile_size(x, rc.y0).x < 1.0 {
                    continue;
                }
                let p = vec2(tile_center(x, rc.y0).x, zc);
                if (p - vec2(cam.x, cam.z)).length() > 22.0 {
                    continue;
                }
                let w = tile_size(x, rc.y0).x;
                let o = vec3(p.x - w / 2.0, base + 0.02, p.y - 0.6);
                self.lit_face(vf, o, vec3(w, 0.0, 0.0), vec3(0.0, 0.0, 1.2), Vec2::ZERO, Color::new(0.33, 0.20, 0.20, 1.0), wv, cam, &|_, _| 1.0);
            }
        }
    }

    /// Halaman di luar rumah pada malam hari: tanah, pagar, pohon, lampu jalan, bulan, dan bintang.
    pub fn draw_exterior(&self, cam: Vec3, view: View) {
        let w = map_w();
        let d = map_d();
        cube(vec3(w / 2.0, -0.6, d / 2.0), vec3(w + 200.0, 1.0, d + 200.0), None, Color::new(0.04, 0.07, 0.055, 1.0));
        // jalan setapak ke pintu depan
        cube(vec3(w + 6.0, -0.09, door_y()), vec3(12.0, 0.02, 3.0), None, Color::new(0.16, 0.16, 0.17, 1.0));
        // pagar rendah mengelilingi halaman
        let fence = Color::new(0.09, 0.09, 0.10, 1.0);
        cube(vec3(w / 2.0, 0.5, -11.0), vec3(w + 24.0, 1.0, 0.3), None, fence);
        cube(vec3(w / 2.0, 0.5, d + 11.0), vec3(w + 24.0, 1.0, 0.3), None, fence);
        cube(vec3(-12.0, 0.5, d / 2.0), vec3(0.3, 1.0, d + 22.0), None, fence);
        cube(vec3(w + 12.0, 0.5, d / 2.0 - 8.0), vec3(0.3, 1.0, d - 14.0), None, fence);
        // pohon
        let trunk = Color::new(0.06, 0.045, 0.035, 1.0);
        let leaf = Color::new(0.03, 0.08, 0.05, 1.0);
        let leaf2 = Color::new(0.04, 0.10, 0.06, 1.0);
        for &(tx, tz, s) in TREES.iter() {
            if !view.sees(vec3(tx, 3.0 * s, tz), 3.6 * s) {
                continue;
            }
            cube(vec3(tx, 1.6 * s, tz), vec3(0.45 * s, 3.2 * s, 0.45 * s), None, trunk);
            draw_sphere(vec3(tx, 4.4 * s, tz), 1.9 * s, None, leaf);
            draw_sphere(vec3(tx + 0.9 * s, 3.5 * s, tz + 0.4 * s), 1.4 * s, None, leaf2);
            draw_sphere(vec3(tx - 0.8 * s, 3.7 * s, tz - 0.5 * s), 1.5 * s, None, leaf);
        }
        // lampu jalan di dekat pintu depan
        let lamp = vec3(w + 5.0, 0.0, door_y() - 5.0);
        cube(lamp + vec3(0.0, 1.9, 0.0), vec3(0.14, 3.8, 0.14), None, Color::new(0.08, 0.08, 0.09, 1.0));
        draw_sphere(lamp + vec3(0.0, 3.9, 0.0), 0.28, None, Color::new(1.0, 0.93, 0.7, 1.0));
        glow(lamp + vec3(0.0, 3.9, 0.0), 1.1, Color::new(1.0, 0.9, 0.6, 0.10));
        // bulan dan bintang (jauh, tidak ikut bergeser saat berjalan)
        draw_sphere(vec3(-90.0, 70.0, -60.0), 7.0, None, Color::new(0.94, 0.95, 1.0, 1.0));
        glow(vec3(-90.0, 70.0, -60.0), 11.0, Color::new(0.8, 0.85, 1.0, 0.07));
        for i in 0..70 {
            let a = hash3(i, 1, 77) * 2.0 * PI;
            let e = 0.12 + hash3(i, 2, 77) * 1.3;
            let dir = vec3(a.cos() * e.cos(), e.sin(), a.sin() * e.cos());
            let tw = 0.6 + 0.4 * (self.time * (0.8 + hash3(i, 3, 77)) + i as f32).sin();
            let sz = 0.5 + hash3(i, 4, 77) * 0.7;
            cube(cam + dir * 300.0, vec3(sz, sz, sz), None, Color::new(0.85 * tw, 0.88 * tw, 1.0 * tw, 1.0));
        }
    }
}
