// Isi rumah: perabot (lemari, rak buku, kasur, sofa), lampu gantung yang bisa pecah,
// pencahayaan nyata dari lampu, gembok pintu utama (dibuka satu per satu), dan
// perabaan tangan tuan rumah.
use super::*;
use crate::tex;

pub const LOCK_T: f32 = 3.0; // detik untuk membuka satu gembok
pub const LAMP_Z: f32 = 2.55; // tinggi bohlam di atas lantai
const LAMP_R: f32 = 9.0; // jangkauan cahaya lampu (m)
const LAMP_I: f32 = 1.0;
const AMBIENT: f32 = 0.07; // cahaya samar dari luar
pub const HOST_EYE: f32 = 1.8; // tinggi mata tuan rumah (badannya besar)
pub const REACH: f32 = 1.25; // jangkauan tangan saat meraba
pub const TOUCH_LIFE: f32 = 7.0; // lama bekas rabaan terasa
/// Titik di sisi dalam pintu utama (petak 21,12).
pub const DOOR_X: f32 = 21.0 * TILE;
pub const DOOR_Y: f32 = 12.5 * TILE;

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
}

impl FKind {
    /// (lebar sepanjang dinding, kedalaman dari dinding, tinggi) dalam meter.
    pub fn dims(self) -> (f32, f32, f32) {
        match self {
            FKind::Wardrobe => (1.5, 0.65, 2.1),
            FKind::Shelf => (1.7, 0.4, 1.95),
            FKind::Bed => (1.5, 1.9, 0.55),
            FKind::Sofa => (1.9, 0.9, 0.85),
        }
    }
    pub fn tile_char(self) -> u8 {
        match self {
            FKind::Wardrobe => b'W',
            FKind::Shelf => b'K',
            FKind::Bed => b'B',
            FKind::Sofa => b'S',
        }
    }
    /// Tinggi permukaan tempat barang bisa diletakkan (kasur, dudukan sofa, papan rak); lemari tidak ada.
    pub fn surface(self) -> Option<f32> {
        match self {
            FKind::Wardrobe => None,
            FKind::Shelf => Some(1.27),
            FKind::Bed => Some(0.54),
            FKind::Sofa => Some(0.54),
        }
    }
    /// Perabot tinggi menghalangi pandangan dan peluru.
    pub fn tall(self) -> bool {
        matches!(self, FKind::Wardrobe | FKind::Shelf)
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
}

impl Furn {
    pub fn center(&self) -> Vec2 {
        let (_, d, _) = self.kind.dims();
        let c = tile_center(self.tx, self.ty);
        c + vec2(self.back.0 as f32, self.back.1 as f32) * (TILE / 2.0 - d / 2.0)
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
}

/// Letak semua perabot. Semuanya bersandar di dinding, jauh dari pintu dan jalan utama.
pub fn furniture() -> Vec<Furn> {
    use FKind::*;
    let n = (0, -1);
    let s = (0, 1);
    let w = (-1, 0);
    let e = (1, 0);
    let raw: Vec<(usize, i32, i32, FKind, (i32, i32))> = vec![
        // ---- lantai 1: ruang tamu, ruang makan, ruang kerja, gudang, ruang tangga, lorong depan
        (0, 3, 1, Sofa, n),
        (0, 1, 2, Sofa, w),
        (0, 6, 1, Shelf, n),
        (0, 7, 1, Shelf, n),
        (0, 9, 2, Shelf, e),
        (0, 11, 1, Wardrobe, n),
        (0, 12, 1, Wardrobe, n),
        (0, 18, 1, Shelf, n),
        (0, 20, 2, Shelf, e),
        (0, 1, 6, Shelf, n),
        (0, 2, 6, Shelf, n),
        (0, 6, 6, Shelf, n),
        (0, 7, 6, Shelf, n),
        (0, 11, 6, Wardrobe, n),
        (0, 12, 6, Wardrobe, n),
        (0, 18, 6, Sofa, n),
        (0, 20, 6, Shelf, e),
        (0, 14, 7, Wardrobe, w),
        (0, 1, 10, Shelf, n),
        (0, 2, 10, Shelf, n),
        (0, 8, 10, Wardrobe, n),
        (0, 9, 10, Wardrobe, n),
        (0, 9, 12, Sofa, e),
        (0, 11, 10, Wardrobe, n),
        (0, 13, 10, Wardrobe, n),
        (0, 11, 12, Shelf, s),
        (0, 15, 10, Shelf, n),
        (0, 16, 10, Shelf, n),
        (0, 15, 11, Sofa, w),
        (0, 18, 10, Shelf, n),
        // ---- lantai 2: kamar tidur
        (1, 2, 1, Bed, n),
        (1, 5, 2, Wardrobe, e),
        (1, 5, 1, Wardrobe, n),
        (1, 11, 1, Bed, n),
        (1, 8, 1, Wardrobe, n),
        (1, 7, 3, Wardrobe, w),
        (1, 13, 2, Shelf, e),
        (1, 19, 1, Bed, n),
        (1, 15, 1, Wardrobe, n),
        (1, 20, 3, Sofa, e),
        (1, 1, 6, Bed, n),
        (1, 2, 6, Shelf, n),
        (1, 6, 6, Wardrobe, n),
        (1, 7, 6, Wardrobe, n),
        (1, 8, 6, Shelf, n),
        (1, 11, 6, Bed, n),
        (1, 12, 6, Wardrobe, n),
        (1, 19, 6, Bed, n),
        (1, 17, 6, Wardrobe, n),
        (1, 18, 6, Wardrobe, n),
        (1, 14, 7, Shelf, w),
        (1, 1, 10, Wardrobe, n),
        (1, 2, 10, Shelf, n),
        (1, 8, 10, Bed, n),
        (1, 9, 10, Wardrobe, n),
        (1, 9, 12, Shelf, e),
        (1, 11, 10, Wardrobe, n),
        (1, 13, 10, Wardrobe, n),
        (1, 12, 12, Sofa, s),
        (1, 19, 12, Bed, s),
        (1, 15, 10, Wardrobe, n),
        (1, 16, 10, Wardrobe, n),
        (1, 20, 10, Wardrobe, n),
        (1, 15, 12, Shelf, s),
    ];
    raw.into_iter()
        .map(|(floor, tx, ty, kind, back)| Furn {
            kind,
            floor,
            tx,
            ty,
            back,
            style: ((tx + ty * 2 + floor as i32) % 3) as u8,
        })
        .collect()
}

impl World {
    pub fn furn_tile(&self, f: usize, x: i32, y: i32) -> bool {
        matches!(self.at(f, x, y), b'W' | b'K' | b'B' | b'S')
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
pub const DOOR_TILES: [(i32, i32); 6] = [(4, 5), (10, 5), (15, 5), (4, 9), (12, 9), (17, 9)];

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

fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

impl World {
    /// Tiang pintu (dinding di kiri-kanan celah) dan daun pintu yang bergerak menjadi penghalang badan.
    pub fn door_hit(&self, f: usize, p: Vec2, r: f32) -> bool {
        let (tx, ty) = tile_of(p);
        for dy in -1..=1 {
            for dx in -1..=1 {
                if self.at(f, tx + dx, ty + dy) != b'P' {
                    continue;
                }
                let Some(i) = self.door_idx(f, tx + dx, ty + dy) else { continue };
                let d = &self.doors[i];
                let c = tile_center(d.x, d.y);
                if (p.y - c.y).abs() < TILE / 2.0 + r {
                    let ax = (p.x - c.x).abs();
                    if ax + r > DOOR_HALF && ax - r < TILE / 2.0 {
                        return true;
                    }
                }
                if seg_dist(p, d.hinge(), d.tip()) < r + 0.05 {
                    return true;
                }
            }
        }
        false
    }
    /// Daun pintu yang berayun mendorong orang yang berdiri di jalurnya keluar (tidak terjepit).
    pub fn door_depen(&self, f: usize, p: Vec2, r: f32) -> Vec2 {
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

pub fn draw_door(d: &Door, fog: f32, tx: Option<&tex::Tex>) {
    let gr = tx.map(|t| &t.grain);
    let pl = tx.map(|t| &t.plaster);
    let base = d.floor as f32 * FLOOR_H;
    let c = tile_center(d.x, d.y);
    let sh = |col: Color| shade(col, fog);
    let wood = col(0.5, 0.32, 0.17);
    let wall = col(0.84, 0.78, 0.68);
    // tiang dinding di kiri dan kanan celah, dan dinding di atas pintu
    let jw = (TILE / 2.0 - DOOR_HALF) / 2.0;
    for sg in [-1.0f32, 1.0] {
        let jx = c.x + sg * (DOOR_HALF + jw);
        obox_t(vec3(jx, base + WALL_H / 2.0, c.y), vec3(jw, 0.0, 0.0), vec3(0.0, WALL_H / 2.0, 0.0), vec3(0.0, 0.0, TILE / 2.0), sh(wall), true, pl);
        // kusen kayu menempel di sisi celah
        obox_t(vec3(c.x + sg * (DOOR_HALF - 0.02), base + 1.05, c.y), vec3(0.03, 0.0, 0.0), vec3(0.0, 1.05, 0.0), vec3(0.0, 0.0, TILE / 2.0), sh(col(0.3, 0.19, 0.1)), true, gr);
    }
    obox_t(vec3(c.x, base + 2.1 + (WALL_H - 2.1) / 2.0, c.y), vec3(TILE / 2.0, 0.0, 0.0), vec3(0.0, (WALL_H - 2.1) / 2.0, 0.0), vec3(0.0, 0.0, TILE / 2.0), sh(wall), true, pl);
    obox_t(vec3(c.x, base + 2.08, c.y), vec3(DOOR_HALF, 0.0, 0.0), vec3(0.0, 0.03, 0.0), vec3(0.0, 0.0, TILE / 2.0), sh(col(0.3, 0.19, 0.1)), true, gr);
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
}

const LAMPS0: [(i32, i32); 17] = [
    (3, 2),
    (7, 2),
    (13, 2),
    (17, 2),
    (3, 4),
    (10, 4),
    (17, 4),
    (4, 7),
    (11, 7),
    (17, 7),
    (3, 8),
    (10, 8),
    (17, 8),
    (3, 11),
    (7, 11),
    (12, 11),
    (18, 11),
];
const LAMPS1: [(i32, i32); 16] = [
    (3, 2),
    (9, 2),
    (17, 2),
    (3, 4),
    (10, 4),
    (17, 4),
    (4, 7),
    (11, 7),
    (17, 7),
    (3, 8),
    (10, 8),
    (17, 8),
    (3, 11),
    (7, 11),
    (12, 11),
    (18, 11),
];

pub fn lamp_list() -> Vec<Lamp> {
    let mut v = Vec::new();
    for &(x, y) in LAMPS0.iter() {
        v.push(Lamp { pos: tile_center(x, y), floor: 0, on: true, spark: 0.0 });
    }
    for &(x, y) in LAMPS1.iter() {
        v.push(Lamp { pos: tile_center(x, y), floor: 1, on: true, spark: 0.0 });
    }
    v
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

/// Bekas rabaan: bertahan beberapa detik di layar tuan rumah, lalu memudar.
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
        let mut b = AMBIENT;
        let fb = f as f32 * FLOOR_H;
        for l in &self.lamps {
            if !l.on || l.floor != f {
                continue;
            }
            let lp = vec3(l.pos.x, fb + LAMP_Z, l.pos.y);
            let d = (lp - p).length();
            if d >= LAMP_R {
                continue;
            }
            if !los(&self.world, f, l.pos, vis) {
                continue;
            }
            let a = 1.0 - d / LAMP_R;
            b += LAMP_I * a * a;
        }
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
        b.clamp(0.04, 1.0)
    }

    /// Nilai "kabut" untuk `shade()` yang setara dengan terang di titik p.
    pub fn fog_at(&self, p: Vec3, f: usize, vis: Vec2, cam: Vec3) -> f32 {
        fog_of(self.light_at(p, f, vis, cam))
    }

    /// Terang dinding: dievaluasi di sisi yang menghadap kamera.
    pub fn wall_fog(&self, f: usize, ctr: Vec2, y: f32, cam: Vec3) -> f32 {
        let h = TILE / 2.0;
        let q = vec2(cam.x.clamp(ctr.x - h, ctr.x + h), cam.z.clamp(ctr.y - h, ctr.y + h));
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
            let lp = vec3(l.pos.x, l.floor as f32 * FLOOR_H + LAMP_Z, l.pos.y);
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
        let d = self.world.doors[i];
        let c = tile_center(d.x, d.y);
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
            if d.floor == floor && d.target < 0.5 && (tile_center(d.x, d.y) - pos).length() < 1.8 {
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

    // ---------- gembok pintu utama

    pub fn door_spot() -> Vec2 {
        vec2(DOOR_X, DOOR_Y)
    }

    /// Kunci yang sudah ditemukan tetapi belum dipakai.
    pub fn keys_in_hand(&self) -> usize {
        self.keys.saturating_sub(self.locks_open)
    }

    pub fn near_door(&self, pos: Vec2, floor: usize) -> bool {
        floor == 0 && (pos - Game::door_spot()).length() < 1.7
    }

    /// Gembok dibuka SATU per satu: tiap gembok butuh 1 kunci dan beberapa detik kerja di pintu,
    /// dan bunyi logam terdengar oleh tuan rumah.
    pub fn update_lock(&mut self, dt: f32) {
        if self.locks_open >= KEYS_NEEDED {
            self.lock_prog = 0.0;
            return;
        }
        let mut worker: Option<usize> = None;
        for (i, t) in self.thieves.iter().enumerate() {
            if !t.alive || !self.near_door(t.pos, t.floor) {
                continue;
            }
            let wants = if t.human { self.inputs[i + 1].feel } else { true };
            if wants {
                worker = Some(i);
                break;
            }
        }
        if self.keys_in_hand() == 0 || worker.is_none() {
            self.lock_prog = (self.lock_prog - dt * 1.5).max(0.0);
            self.lock_snd = 0.0;
            return;
        }
        self.lock_prog += dt;
        self.lock_snd -= dt;
        if self.lock_snd <= 0.0 {
            self.lock_snd = 0.8;
            // bunyi di petak di sisi dalam pintu agar bisa didekati tuan rumah
            self.emit_noise_z(Game::door_spot() - vec2(1.0, 0.0), 0, 4, 0.0, 1.2);
        }
        if self.lock_prog >= LOCK_T {
            self.lock_prog = 0.0;
            self.locks_open += 1;
            let (p, f) = (Game::door_spot() - vec2(0.6, 0.0), 0);
            self.sfx_at_z(Sfx::Pickup, p, f, 1.2);
            if self.locks_open >= KEYS_NEEDED {
                self.say("Semua gembok terbuka! Kabur lewat pintu!", 3.0);
            } else {
                let m = format!("Gembok {}/{} terbuka", self.locks_open, KEYS_NEEDED);
                self.say(&m, 2.0);
            }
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
            b'W' | b'K' | b'B' | b'S' => {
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
        let h = &self.host;
        let hz = elev(h.pos, h.floor);
        let o = vec3(h.pos.x, hz + HOST_EYE - 0.25, h.pos.y);
        let d = self.hand_dir();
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

    /// Menyimpan bekas rabaan (tampilan saja; dijalankan di perangkat tuan rumah).
    pub fn update_touch(&mut self, dt: f32) {
        for t in self.touches.iter_mut() {
            t.age += dt;
        }
        self.touches.retain(|t| t.age < TOUCH_LIFE);
        self.touch_cd = (self.touch_cd - dt).max(0.0);
        if !self.host.feel {
            return;
        }
        if let Some(h) = self.host_hand() {
            let near = self.touches.iter().position(|t| t.what == h.what && (t.p - h.p).length() < 0.2);
            match near {
                Some(i) => {
                    self.touches[i].age = 0.0;
                    self.touches[i].p = h.p;
                }
                None => {
                    self.touches.push(HandTouch { p: h.p, n: h.n, what: h.what, age: 0.0 });
                    if self.touches.len() > 90 {
                        self.touches.remove(0);
                    }
                }
            }
            if self.touch_cd <= 0.0 {
                self.touch_cd = 0.32;
                self.sfx.push((Sfx::Touch, 0.55));
            }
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

    // ---------- gambar

    pub fn draw_padlocks(&self, cam: Vec3) {
        let fog = self.fog_at(
            vec3(DOOR_X - 0.3, 1.2, DOOR_Y),
            0,
            vec2(DOOR_X - 0.2, DOOR_Y),
            cam,
        );
        let sh = |c: Color| shade(c, fog);
        let x = DOOR_X - 0.04;
        let iron = sh(col(0.2, 0.2, 0.22));
        obox(vec3(x, 1.32, DOOR_Y), vec3(0.025, 0.0, 0.0), vec3(0.0, 0.045, 0.0), vec3(0.0, 0.0, 0.98), iron, true);
        for k in 0..KEYS_NEEDED {
            let z = DOOR_Y - 0.8 + 0.4 * k as f32;
            let open = k < self.locks_open;
            let working = k == self.locks_open && self.lock_prog > 0.0;
            let jit = if working { (self.time * 55.0).sin() * 0.012 } else { 0.0 };
            if open {
                // gembok terbuka menggantung miring ke bawah
                let body = sh(col(0.25, 0.55, 0.3));
                let c = vec3(x - 0.01, 1.08, z + 0.07);
                obox(c, vec3(0.03, 0.0, 0.0), vec3(0.0, 0.06, 0.0), vec3(0.0, 0.0, 0.05), body, true);
                limb(c + vec3(0.0, 0.06, -0.03), vec3(x, 1.3, z - 0.03), 0.014, sh(col(0.6, 0.62, 0.65)), true);
            } else {
                let g = if working { 0.8 } else { 0.7 };
                let body = sh(col(0.9, g, 0.2));
                let c = vec3(x, 1.18, z + jit);
                obox(c, vec3(0.03, 0.0, 0.0), vec3(0.0, 0.065, 0.0), vec3(0.0, 0.0, 0.05), body, true);
                let steel = sh(col(0.65, 0.67, 0.7));
                limb(c + vec3(0.0, 0.06, -0.03), c + vec3(0.0, 0.16, -0.03), 0.014, steel, true);
                limb(c + vec3(0.0, 0.06, 0.03), c + vec3(0.0, 0.16, 0.03), 0.014, steel, true);
                limb(c + vec3(0.0, 0.16, -0.03), c + vec3(0.0, 0.16, 0.03), 0.014, steel, true);
                if working && (self.time * 30.0).sin() > 0.3 {
                    draw_sphere(vec3(x - 0.04, 1.12, z), 0.015, None, Color::new(1.0, 0.8, 0.3, 1.0));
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
    match fu.kind {
        FKind::Wardrobe => {
            let wood = if st == 1 { col(0.58, 0.42, 0.24) } else { col(0.36, 0.22, 0.12) };
            let panel = if st == 1 { col(0.66, 0.5, 0.3) } else { col(0.45, 0.29, 0.16) };
            let dark = col(0.12, 0.08, 0.05);
            let brass = col(0.85, 0.7, 0.25);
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
            let wood = col(0.4, 0.26, 0.13);
            let back = col(0.22, 0.14, 0.08);
            bt(-(w / 2.0 - 0.02), h / 2.0, 0.0, 0.02, h / 2.0, d / 2.0, wood, gr);
            bt(w / 2.0 - 0.02, h / 2.0, 0.0, 0.02, h / 2.0, d / 2.0, wood, gr);
            bx(0.0, h / 2.0, -d / 2.0 + 0.01, w / 2.0, h / 2.0, 0.01, back);
            bt(0.0, h - 0.015, 0.0, w / 2.0, 0.015, d / 2.0, wood, gr);
            let pal = [
                col(0.6, 0.15, 0.15),
                col(0.15, 0.3, 0.55),
                col(0.2, 0.5, 0.3),
                col(0.7, 0.55, 0.2),
                col(0.4, 0.25, 0.5),
                col(0.85, 0.8, 0.7),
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
            let wood = col(0.35, 0.21, 0.11);
            let linen = col(0.92, 0.92, 0.95);
            let blanket = match st {
                0 => col(0.2, 0.35, 0.65),
                1 => col(0.65, 0.2, 0.22),
                _ => col(0.25, 0.5, 0.35),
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
                0 => col(0.5, 0.14, 0.17),
                1 => col(0.2, 0.34, 0.52),
                _ => col(0.3, 0.45, 0.3),
            };
            let light = col((fab.r + 0.12).min(1.0), (fab.g + 0.12).min(1.0), (fab.b + 0.12).min(1.0));
            bt(0.0, 0.2, 0.0, w / 2.0, 0.2, d / 2.0, fab, wv);
            for sg in [-1.0f32, 1.0] {
                bt(sg * 0.46, 0.46, 0.1, 0.44, 0.08, 0.34, light, wv);
                bt(sg * (w / 2.0 - 0.1), 0.45, 0.0, 0.1, 0.25, d / 2.0, fab, wv);
            }
            bt(0.0, 0.62, -d / 2.0 + 0.1, w / 2.0 - 0.15, 0.25, 0.1, fab, wv);
        }
    }
}

pub fn draw_lamp(l: &Lamp, time: f32) {
    let base = l.floor as f32 * FLOOR_H;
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
                draw_sphere(bulb, 0.3, None, Color::new(1.0, 1.0, 0.8, 0.35));
            }
        }
    }
}

// ---------------------------------------------------------------- tampilan tuan rumah (gelap)

impl Game {
    /// Bekas rabaan, tampak sebagai bidang tangan yang memudar di layar tuan rumah.
    pub fn draw_touches(&self) {
        for t in &self.touches {
            let k = (1.0 - t.age / TOUCH_LIFE).clamp(0.0, 1.0);
            let a = k.powf(1.3) * 0.9;
            let fresh = if t.age < 0.25 { 1.0 } else { 0.0 };
            let (r, g, b) = match t.what {
                Touched::Wall | Touched::Stair => (0.35, 0.8, 1.0),
                Touched::Table => (0.6, 0.9, 0.5),
                Touched::Furn(_) => (1.0, 0.75, 0.35),
                Touched::Item(_) => (1.0, 0.9, 0.3),
                Touched::Frame(_) => (0.9, 0.6, 1.0),
            };
            let c = Color::new(r, g, b, a);
            let n3 = vec3(t.n.x, 0.0, t.n.y);
            let along = vec3(-t.n.y, 0.0, t.n.x);
            let up = vec3(0.0, 1.0, 0.0);
            let (hw, hh) = match t.what {
                Touched::Frame(_) => (0.3, 0.26),
                Touched::Item(_) => (0.12, 0.12),
                _ => (0.28, 0.28),
            };
            let o = t.p + n3 * 0.02;
            let (p1, p2, p3, p4) = (
                o + along * hw + up * hh,
                o - along * hw + up * hh,
                o - along * hw - up * hh,
                o + along * hw - up * hh,
            );
            draw_line_3d(p1, p2, c);
            draw_line_3d(p2, p3, c);
            draw_line_3d(p3, p4, c);
            draw_line_3d(p4, p1, c);
            draw_line_3d(p1, p3, Color::new(r, g, b, a * 0.4));
            draw_line_3d(p2, p4, Color::new(r, g, b, a * 0.4));
            draw_sphere(t.p, 0.03 + 0.03 * fresh, None, Color::new(1.0, 1.0, 1.0, (a + fresh).min(1.0)));
            // bentuk perabot yang sedang diraba terasa samar
            if let Touched::Furn(i) = t.what {
                if let Some(f) = self.world.furn.get(i) {
                    let c2 = f.center();
                    let hf = f.half();
                    let (_, _, fh) = f.kind.dims();
                    let base = f.floor as f32 * FLOOR_H;
                    draw_cube_wires(
                        vec3(c2.x, base + fh / 2.0, c2.y),
                        vec3(hf.x * 2.0, fh, hf.y * 2.0),
                        Color::new(r, g, b, a * 0.35),
                    );
                }
            }
        }
    }
}
