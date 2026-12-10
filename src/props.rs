// Barang (harta, kunci), bingkai foto dan serpihan pecahan: bentuk 3D, fisika sederhana,
// barang mudah pecah, serta cara semuanya bereaksi pada senggolan dan tembakan.
use super::*;

pub const FRAME_FALL_T: f32 = 0.55;
const HANG_Y: f32 = 1.65;
const FRAME_HALF_H: f32 = 0.21;

// ---------------------------------------------------------------- jenis barang

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Key,
    Vase,
    Crystal,
    Gold,
    Laptop,
    Jewel,
    Trophy,
    Clock,
    Sack,
}

/// Urutan 14 harta. 8 pertama diletakkan di atas meja (4 per lantai), sisanya di lantai.
pub const LOOT: [Kind; 14] = [
    Kind::Vase,
    Kind::Gold,
    Kind::Laptop,
    Kind::Jewel,
    Kind::Trophy,
    Kind::Clock,
    Kind::Crystal,
    Kind::Vase,
    Kind::Gold,
    Kind::Laptop,
    Kind::Jewel,
    Kind::Trophy,
    Kind::Clock,
    Kind::Sack,
];

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Key => "Kunci",
            Kind::Vase => "Vas porselen",
            Kind::Crystal => "Bola kristal",
            Kind::Gold => "Emas batangan",
            Kind::Laptop => "Laptop",
            Kind::Jewel => "Kotak perhiasan",
            Kind::Trophy => "Piala emas",
            Kind::Clock => "Jam meja",
            Kind::Sack => "Karung koin",
        }
    }
    pub fn value(self) -> u32 {
        match self {
            Kind::Key => 0,
            Kind::Vase => 2500,
            Kind::Crystal => 1800,
            Kind::Gold => 800,
            Kind::Laptop => 600,
            Kind::Jewel => 500,
            Kind::Trophy => 700,
            Kind::Clock => 300,
            Kind::Sack => 200,
        }
    }
    /// Mudah pecah (mahal): pecah bila tertembak, jatuh dari meja, atau terlempar ke dinding.
    pub fn fragile(self) -> bool {
        matches!(self, Kind::Vase | Kind::Crystal)
    }
    /// Barang tinggi yang bisa terguling.
    pub fn tall(self) -> bool {
        matches!(self, Kind::Vase | Kind::Crystal | Kind::Trophy)
    }
    /// Barang besar/berat: memakai KEDUA tangan (tidak bisa ganti slot, tidak bisa memegang barang lain, tidak bisa lari).
    pub fn two_handed(self) -> bool {
        matches!(self, Kind::Vase | Kind::Gold | Kind::Sack)
    }
    /// Tinggi bentuk barang (untuk bidikan crosshair dan posisi tangan).
    pub fn height(self) -> f32 {
        match self {
            Kind::Key => 0.07,
            Kind::Vase => 0.51,
            Kind::Crystal => 0.38,
            Kind::Gold => 0.1,
            Kind::Laptop => 0.05,
            Kind::Jewel => 0.17,
            Kind::Trophy => 0.34,
            Kind::Clock => 0.22,
            Kind::Sack => 0.42,
        }
    }
    /// Bahan barang: menentukan bunyi saat jatuh. 0 logam, 1 kayu/plastik keras, 2 kain/lunak, 3 keramik/kaca.
    pub fn material(self) -> u8 {
        match self {
            Kind::Key | Kind::Gold | Kind::Trophy => 0,
            Kind::Laptop | Kind::Jewel | Kind::Clock => 1,
            Kind::Sack => 2,
            Kind::Vase | Kind::Crystal => 3,
        }
    }
    pub fn radius(self) -> f32 {
        match self {
            Kind::Key => 0.1,
            Kind::Vase => 0.2,
            Kind::Crystal => 0.16,
            Kind::Gold => 0.14,
            Kind::Laptop => 0.2,
            Kind::Jewel => 0.15,
            Kind::Trophy => 0.13,
            Kind::Clock => 0.12,
            Kind::Sack => 0.22,
        }
    }
    pub fn mass(self) -> f32 {
        match self {
            Kind::Key => 0.1,
            Kind::Vase => 2.0,
            Kind::Crystal => 3.0,
            Kind::Gold => 12.0,
            Kind::Laptop => 1.5,
            Kind::Jewel => 1.0,
            Kind::Trophy => 3.0,
            Kind::Clock => 0.8,
            Kind::Sack => 4.0,
        }
    }
    /// Koefisien gesek (makin besar makin cepat berhenti).
    fn grip(self) -> f32 {
        match self {
            Kind::Key => 0.6,
            Kind::Vase | Kind::Crystal => 0.55,
            Kind::Gold => 1.2,
            Kind::Laptop => 0.7,
            Kind::Jewel => 0.7,
            Kind::Trophy => 0.6,
            Kind::Clock => 0.65,
            Kind::Sack => 1.1,
        }
    }
    fn bounce(self) -> f32 {
        match self {
            Kind::Key => 0.3,
            Kind::Vase | Kind::Crystal => 0.12,
            Kind::Gold => 0.02,
            Kind::Laptop => 0.1,
            Kind::Jewel => 0.2,
            Kind::Trophy => 0.25,
            Kind::Clock => 0.3,
            Kind::Sack => 0.05,
        }
    }
}

pub struct Item {
    pub kind: Kind,
    pub pos: Vec2,
    pub floor: usize,
    /// tinggi dasar barang di atas lantai (0 = di lantai, TABLE_H = di atas meja)
    pub z: f32,
    pub vel: Vec2,
    pub vz: f32,
    pub yaw: f32,
    pub tilt: f32,
    pub taken: bool,
    /// kunci yang sudah dipakai membuka gembok (hilang selamanya)
    pub used: bool,
    pub broken: bool,
    pub moving: bool,
    pub phase: f32,
    pub knock_cd: f32,
    pub snd_cd: f32,
    /// putaran barang (rad/detik) saat terlempar atau dijatuhkan
    pub spin: f32,
}

impl Item {
    pub fn new(kind: Kind, pos: Vec2, floor: usize, z: f32, yaw: f32) -> Item {
        Item {
            kind,
            pos,
            floor,
            z,
            vel: Vec2::ZERO,
            vz: 0.0,
            yaw,
            tilt: 0.0,
            taken: false,
            used: false,
            broken: false,
            moving: false,
            phase: 0.0,
            knock_cd: 0.0,
            snd_cd: 0.0,
            spin: 0.0,
        }
    }
    pub fn world_z(&self) -> f32 {
        elev(self.pos, self.floor) + self.z
    }
    /// Dorong barang: impuls horizontal `mag` ke arah `dir`, dan lontaran ke atas `up`.
    pub fn knock(&mut self, dir: Vec2, mag: f32, up: f32) {
        let m = self.kind.mass();
        self.vel += dir * (mag / (0.4 + m * 0.5));
        let sp = self.vel.length();
        if sp > 7.0 {
            self.vel *= 7.0 / sp;
        }
        self.vz += up / (0.5 + m * 0.15);
        self.spin += (rand::gen_range(-1.0f32, 1.0)) * (mag / (1.0 + m * 0.4)).min(7.0);
        self.moving = true;
        self.knock_cd = 0.5;
    }
}

/// Cara barang dilepas dari tangan.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Release {
    /// diturunkan pelan
    Place,
    /// dijatuhkan dari ketinggian tangan dengan kecepatan pencuri
    Drop,
    /// terlempar saat pencuri tertembak
    Spill,
}

// ---------------------------------------------------------------- inventori pencuri

/// Dua tangan = dua slot. Barang besar (`two_handed`) memakai kedua tangan dan disimpan di slot 0.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Carry {
    /// indeks barang di `Game::items`
    pub slot: [Option<usize>; 2],
    /// slot yang sedang dipegang
    pub sel: usize,
    /// kedua tangan terpakai satu barang besar
    pub two: bool,
}

impl Carry {
    pub fn count(&self) -> usize {
        self.slot.iter().filter(|s| s.is_some()).count()
    }
    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }
}

// ---------------------------------------------------------------- fisika barang

/// Kejadian fisika dalam satu langkah (dikumpulkan dulu karena `self.items` sedang dipinjam).
enum Fx {
    Noise(Vec2, usize, u8, f32),
    Break(Vec2, usize, f32, Kind),
    Impact(Vec2, usize, f32, Kind, f32),
}

/// Tinggi permukaan penyangga di bawah titik p: meja atau lantai.
pub fn support(world: &World, f: usize, p: Vec2) -> f32 {
    let (tx, ty) = tile_of(p);
    if world.at(f, tx, ty) == b'T' {
        let c = tile_center(tx, ty);
        if (p.x - c.x).abs() < 0.75 && (p.y - c.y).abs() < 0.75 {
            return TABLE_H;
        }
    }
    world.furn_surface(f, p).unwrap_or(0.0)
}

pub fn item_blocked(world: &World, f: usize, p: Vec2, r: f32, z: f32) -> bool {
    for (dx, dy) in [(-r, -r), (r, -r), (-r, r), (r, r)] {
        let q = vec2(p.x + dx, p.y + dy);
        let (tx, ty) = tile_of(q);
        match world.at(f, tx, ty) {
            b'#' | b'X' | b'U' | b'D' => return true,
            b'P' => {
                if world.door_closed(f, tx, ty) {
                    return true;
                }
            }
            // perabot rendah menahan barang yang meluncur di lantai
            c if is_furn_char(c) => {
                // perabot menahan barang yang lebih rendah dari permukaannya
                if let Some(fu) = world.furn.iter().find(|fu| fu.floor == f && fu.contains(q, 0.0)) {
                    let top = fu.kind.surface().unwrap_or(fu.kind.dims().2);
                    if z < top - 0.03 {
                        return true;
                    }
                }
            }
            b'T' => {
                // sisi meja menahan barang yang meluncur di lantai
                if z < TABLE_H - 0.05 {
                    let c = tile_center(tx, ty);
                    if (q.x - c.x).abs() < 0.75 && (q.y - c.y).abs() < 0.75 {
                        return true;
                    }
                }
            }
            _ => {}
        }
    }
    false
}

#[derive(Default, Clone, Copy)]
pub struct Hit {
    pub floor: f32,
    pub wall: f32,
}

/// Satu langkah fisika: gravitasi, pantulan, gesekan, menggelinding, dan terguling.
pub fn step_item(world: &World, it: &mut Item, dt: f32) -> Hit {
    let mut hit = Hit::default();
    it.knock_cd = (it.knock_cd - dt).max(0.0);
    it.snd_cd = (it.snd_cd - dt).max(0.0);
    if !it.moving || it.taken || it.broken {
        return hit;
    }
    let k = it.kind;
    let r = k.radius();
    let mut v = it.vel;
    for axis in 0..2 {
        let mut np = it.pos;
        if axis == 0 {
            np.x += v.x * dt;
        } else {
            np.y += v.y * dt;
        }
        if item_blocked(world, it.floor, np, r, it.z) {
            if axis == 0 {
                hit.wall = hit.wall.max(v.x.abs());
                v.x = -v.x * 0.35;
            } else {
                hit.wall = hit.wall.max(v.y.abs());
                v.y = -v.y * 0.35;
            }
        } else {
            it.pos = np;
        }
    }
    it.vel = v;
    let surf = support(world, it.floor, it.pos);
    // barang berputar di udara dan melambat saat meluncur di lantai
    if it.spin != 0.0 {
        let airborne = it.z > surf + 1e-3;
        if !(k.tall() && it.tilt > 0.05) {
            it.yaw += it.spin * dt;
        }
        let damp = if airborne { 0.15 } else { 3.0 + 4.0 * k.grip() };
        it.spin *= (-damp * dt).exp();
        if it.spin.abs() < 0.08 {
            it.spin = 0.0;
        }
    }
    if it.z > surf + 1e-3 || it.vz > 0.0 {
        it.vz -= GRAV * dt;
        it.z += it.vz * dt;
    }
    if it.z <= surf {
        let impact = -it.vz;
        it.z = surf;
        if impact > 0.6 {
            hit.floor = impact;
            it.vz = impact * k.bounce();
            if it.vz < 0.5 {
                it.vz = 0.0;
            }
        } else {
            it.vz = 0.0;
        }
    }
    let grounded = it.z <= surf + 1e-3 && it.vz == 0.0;
    if grounded {
        let sp = it.vel.length();
        let rolling = k.tall() && it.tilt > 0.5;
        let dec = k.grip() * if rolling { 0.45 } else { 1.0 } * GRAV * dt;
        if sp <= dec {
            it.vel = Vec2::ZERO;
        } else {
            it.vel *= (sp - dec) / sp;
        }
    }
    // terguling
    if k.tall() && it.tilt < 1.45 && (it.vel.length() > 0.8 || it.tilt > 0.05) {
        if it.vel.length() > 0.05 {
            it.yaw = it.vel.y.atan2(it.vel.x);
        }
        it.tilt = (it.tilt + dt * 4.0).min(1.45);
    }
    let settled = !k.tall() || it.tilt < 0.05 || it.tilt >= 1.45;
    if grounded && settled && it.vel.length() < 0.03 && it.spin.abs() < 0.3 {
        it.vel = Vec2::ZERO;
        it.spin = 0.0;
        it.moving = false;
    }
    hit
}

// ---------------------------------------------------------------- bingkai foto

pub struct Frame {
    /// titik di dinding (sedikit di depan permukaan), koordinat peta
    pub pos: Vec2,
    /// arah keluar dari dinding ke ruangan
    pub n: Vec2,
    pub floor: usize,
    /// < 0: masih tergantung; >= 0: detik sejak jatuh
    pub fall_t: f32,
    pub landed: bool,
    pub pic: u8,
}

impl Frame {
    pub fn trigger(&mut self) {
        if self.fall_t < 0.0 {
            self.fall_t = 0.0;
        }
    }
    pub fn hanging(&self) -> bool {
        self.fall_t < 0.0
    }
}

/// Letak bingkai tetap (acak semu dengan benih tetap, jadi sama di semua perangkat).
pub fn place_frames(world: &World) -> Vec<Frame> {
    let mut rng = Lcg(0xC0FFEE);
    let mut out: Vec<Frame> = Vec::new();
    for f in 0..FLOORS {
        let mut cand: Vec<(i32, i32, i32, i32)> = Vec::new();
        for y in 1..MH as i32 - 1 {
            for x in 1..MW as i32 - 1 {
                if world.at(f, x, y) != b'#' || is_window(f, x, y) {
                    continue;
                }
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (x + dx, y + dy);
                    let near_stair = ny >= STAIR_Y - 1 && nx >= STAIR_X0 - 1 && nx <= STAIR_X1 + 1;
                    if world.at(f, nx, ny) == b'.' && !near_stair {
                        cand.push((x, y, dx, dy));
                    }
                }
            }
        }
        for i in (1..cand.len()).rev() {
            let j = ((rng.next() * 0.5 + 0.5) * (i + 1) as f32) as usize % (i + 1);
            cand.swap(i, j);
        }
        let mut placed: Vec<Vec2> = Vec::new();
        for (x, y, dx, dy) in cand {
            if placed.len() >= 6 {
                break;
            }
            let n = vec2(dx as f32, dy as f32);
            let pos = tile_center(x, y) + n * (TILE / 2.0 + 0.06);
            if placed.iter().any(|q| (*q - pos).length() < 4.5) {
                continue;
            }
            placed.push(pos);
            out.push(Frame {
                pos,
                n,
                floor: f,
                fall_t: -1.0,
                landed: false,
                pic: (out.len() % 4) as u8,
            });
        }
    }
    out
}

fn frame_pose(fr: &Frame) -> (f32, f32, f32) {
    // (tinggi pusat, sudut miring, jarak dari dinding)
    if fr.fall_t < 0.0 {
        return (HANG_Y, 0.0, 0.0);
    }
    let rest = if fr.pic % 2 == 0 { 1.45 } else { 0.5 };
    let far = if fr.pic % 2 == 0 { 0.4 } else { 0.12 };
    let s = (fr.fall_t / FRAME_FALL_T).min(1.0);
    let th = rest * s.powf(1.5);
    let yc = 0.01 + FRAME_HALF_H * th.cos() + (HANG_Y - FRAME_HALF_H - 0.01) * (1.0 - s * s);
    (yc, th, far * s)
}

pub fn draw_frame(fr: &Frame, fog: f32) {
    let base = fr.floor as f32 * FLOOR_H;
    let (yc, th, out) = frame_pose(fr);
    let n3 = vec3(fr.n.x, 0.0, fr.n.y);
    let side = vec3(-fr.n.y, 0.0, fr.n.x);
    let upv = vec3(0.0, 1.0, 0.0);
    let up = upv * th.cos() + n3 * th.sin();
    let nn = n3 * th.cos() - upv * th.sin();
    let c = vec3(fr.pos.x + fr.n.x * out, base + yc, fr.pos.y + fr.n.y * out);
    let sh = |col: Color| shade(col, fog);
    obox(c, side * 0.26, up * FRAME_HALF_H, nn * 0.022, sh(Color::new(0.42, 0.26, 0.1, 1.0)), true);
    obox(c + nn * 0.012, side * 0.22, up * 0.17, nn * 0.016, sh(Color::new(0.93, 0.9, 0.8, 1.0)), true);
    let (bg, fg, sun) = match fr.pic {
        0 => (Color::new(0.45, 0.7, 0.95, 1.0), Color::new(0.2, 0.55, 0.25, 1.0), Color::new(1.0, 0.9, 0.3, 1.0)),
        1 => (Color::new(0.95, 0.5, 0.25, 1.0), Color::new(0.25, 0.15, 0.3, 1.0), Color::new(1.0, 0.95, 0.6, 1.0)),
        2 => (Color::new(0.3, 0.35, 0.6, 1.0), Color::new(0.85, 0.85, 0.9, 1.0), Color::new(0.95, 0.95, 0.7, 1.0)),
        _ => (Color::new(0.85, 0.75, 0.55, 1.0), Color::new(0.5, 0.3, 0.2, 1.0), Color::new(0.8, 0.2, 0.2, 1.0)),
    };
    obox(c + nn * 0.02, side * 0.19, up * 0.14, nn * 0.012, sh(bg), true);
    obox(c + nn * 0.028 - up * 0.08, side * 0.19, up * 0.055, nn * 0.006, sh(fg), true);
    draw_sphere(c + nn * 0.034 + up * 0.07 + side * 0.09, 0.032, None, sh(sun));
}

// ---------------------------------------------------------------- serpihan

pub struct Shard {
    pub p: Vec3,
    pub v: Vec3,
    pub size: f32,
    pub col: Color,
    pub rest: bool,
    pub life: f32,
}

fn surface_abs(world: &World, p: Vec3) -> f32 {
    let (tx, ty) = tile_of(vec2(p.x, p.z));
    if is_stair(tx, ty) {
        return stair_h(p.x);
    }
    let f = if p.y > FLOOR_H - 0.2 { 1 } else { 0 };
    f as f32 * FLOOR_H + support(world, f, vec2(p.x, p.z))
}

fn step_shard(world: &World, s: &mut Shard, dt: f32) {
    s.life -= dt;
    if s.rest {
        return;
    }
    s.v.y -= GRAV * dt;
    s.p += s.v * dt;
    let surf = surface_abs(world, s.p) + s.size * 0.15;
    if s.p.y <= surf {
        s.p.y = surf;
        if s.v.y < -1.0 {
            s.v.y = -s.v.y * 0.3;
            s.v.x *= 0.6;
            s.v.z *= 0.6;
        } else {
            s.rest = true;
        }
    }
}

// ---------------------------------------------------------------- gambar

pub fn cap(base: Vec3, up: Vec3, side: Vec3, r: f32, h: f32, col: Color) {
    let b = up.cross(side).normalize_or_zero();
    let segs = 12;
    let mut vertices = Vec::with_capacity(segs + 2);
    let mut indices: Vec<u16> = Vec::with_capacity(segs * 3);
    let c = base + up * h;
    vertices.push(Vertex::new(c.x, c.y, c.z, 0.0, 0.0, col));
    for j in 0..=segs {
        let a = j as f32 / segs as f32 * 2.0 * PI;
        let p = c + (side * a.cos() + b * a.sin()) * r;
        vertices.push(Vertex::new(p.x, p.y, p.z, 0.0, 0.0, col));
    }
    for j in 0..segs {
        indices.extend_from_slice(&[0, j as u16 + 1, j as u16 + 2]);
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

/// Benda putar (vas, piala, karung): profil (jari-jari, tinggi), warna per pita.
pub fn lathe(base: Vec3, up: Vec3, side: Vec3, prof: &[(f32, f32)], cols: &[Color], segs: usize) {
    if prof.len() < 2 {
        return;
    }
    let b = up.cross(side).normalize_or_zero();
    let light = vec3(0.4, 0.8, 0.3).normalize();
    let mut vertices: Vec<Vertex> = Vec::with_capacity((prof.len() - 1) * (segs + 1) * 2);
    let mut indices: Vec<u16> = Vec::with_capacity((prof.len() - 1) * segs * 6);
    for i in 0..prof.len() - 1 {
        let (r0, h0) = prof[i];
        let (r1, h1) = prof[i + 1];
        let col = cols[i.min(cols.len() - 1)];
        let (dr, dh) = (r1 - r0, h1 - h0);
        let start = vertices.len() as u16;
        for j in 0..=segs {
            let a = j as f32 / segs as f32 * 2.0 * PI;
            let rad = side * a.cos() + b * a.sin();
            let n = (rad * dh - up * dr).normalize_or_zero();
            let k = 0.45 + 0.55 * (n.dot(light) * 0.5 + 0.5);
            let cc = Color::new(col.r * k, col.g * k, col.b * k, col.a);
            let p0 = base + up * h0 + rad * r0;
            let p1 = base + up * h1 + rad * r1;
            vertices.push(Vertex::new(p0.x, p0.y, p0.z, 0.0, 0.0, cc));
            vertices.push(Vertex::new(p1.x, p1.y, p1.z, 0.0, 0.0, cc));
        }
        for j in 0..segs as u16 {
            let i0 = start + j * 2;
            indices.extend_from_slice(&[i0, i0 + 1, i0 + 2, i0 + 1, i0 + 3, i0 + 2]);
        }
    }
    draw_mesh(&Mesh { vertices, indices, texture: None });
}

pub fn draw_item(it: &Item, fog: f32) {
    draw_item_ex(it, fog, false);
}

/// `held`: barang sedang dipegang (laptop dilipat menutup).
pub fn draw_item_ex(it: &Item, fog: f32, held: bool) {
    let k = it.kind;
    let base_y = it.floor as f32 * FLOOR_H;
    let r = k.radius();
    let yaw = it.yaw;
    let tilt = if k.tall() { it.tilt } else { 0.0 };
    let d = vec3(yaw.cos(), 0.0, yaw.sin());
    let side = vec3(-yaw.sin(), 0.0, yaw.cos());
    let up = (vec3(0.0, 1.0, 0.0) * tilt.cos() + d * tilt.sin()).normalize();
    let fwd = up.cross(side).normalize_or_zero();
    let lift = if k.tall() { r * tilt.sin() } else { 0.0 };
    let p = vec3(it.pos.x, base_y + it.z + lift, it.pos.y);
    let at = |x: f32, y: f32, z: f32| p + side * x + up * y + fwd * z;
    let sh = |c: Color| shade(c, fog);
    let col = |r: f32, g: f32, b: f32| Color::new(r, g, b, 1.0);
    match k {
        Kind::Key => {
            let gold = sh(col(1.0, 0.85, 0.1));
            draw_sphere(at(-0.1, 0.05, 0.0), 0.07, None, gold);
            limb(at(-0.1, 0.05, 0.0), at(0.13, 0.05, 0.0), 0.03, gold, true);
            obox(at(0.1, 0.04, 0.03), side * 0.012, up * 0.015, fwd * 0.03, gold, true);
            obox(at(0.13, 0.04, 0.03), side * 0.012, up * 0.015, fwd * 0.03, gold, true);
            // kunci kecil dan tanpa cahaya penanda: harus dicari sendiri
        }
        Kind::Vase => {
            let gold = sh(col(0.95, 0.75, 0.2));
            let blue = sh(col(0.15, 0.3, 0.75));
            let white = sh(col(0.93, 0.93, 0.95));
            let prof = [
                (0.085, 0.0),
                (0.12, 0.03),
                (0.19, 0.14),
                (0.21, 0.23),
                (0.17, 0.33),
                (0.09, 0.40),
                (0.075, 0.45),
                (0.115, 0.51),
            ];
            lathe(p, up, side, &prof, &[gold, blue, white, blue, white, blue, gold], 14);
            cap(p, up, side, 0.1, 0.51, sh(col(0.05, 0.05, 0.08)));
        }
        Kind::Crystal => {
            let wood = sh(col(0.35, 0.22, 0.1));
            let prof = [(0.1, 0.0), (0.11, 0.02), (0.06, 0.05), (0.07, 0.08)];
            lathe(p, up, side, &prof, &[wood], 12);
            draw_sphere(at(0.0, 0.23, 0.0), 0.15, None, Color::new(0.65 * (1.0 - fog / 20.0).max(0.1), 0.85 * (1.0 - fog / 20.0).max(0.1), 1.0 * (1.0 - fog / 20.0).max(0.1), 0.6));
            draw_sphere(at(0.04, 0.27, 0.05), 0.03, None, sh(col(1.0, 1.0, 1.0)));
        }
        Kind::Gold => {
            let g = sh(col(1.0, 0.82, 0.2));
            let g2 = sh(col(1.0, 0.9, 0.4));
            obox(at(0.0, 0.025, 0.0), side * 0.055, up * 0.025, fwd * 0.1, g, true);
            obox(at(0.0, 0.07, 0.0), side * 0.04, up * 0.02, fwd * 0.08, g2, true);
        }
        Kind::Laptop => {
            let body = sh(col(0.55, 0.57, 0.6));
            let dark = sh(col(0.15, 0.16, 0.18));
            let screen = sh(col(0.15, 0.35, 0.7));
            obox(at(0.0, 0.01, 0.0), side * 0.17, up * 0.01, fwd * 0.12, body, true);
            obox(at(0.0, 0.022, 0.0), side * 0.14, up * 0.002, fwd * 0.08, dark, true);
            if held {
                obox(at(0.0, 0.034, 0.0), side * 0.17, up * 0.008, fwd * 0.12, body, true);
            } else {
                let su = (up * 0.955 - fwd * 0.296).normalize();
                let nn = (fwd * 0.955 + up * 0.296).normalize();
                let lid = at(0.0, 0.02, -0.11) + su * 0.11;
                obox(lid, side * 0.17, su * 0.11, nn * 0.008, body, true);
                obox(lid + nn * 0.009, side * 0.15, su * 0.095, nn * 0.002, screen, true);
            }
        }
        Kind::Jewel => {
            let red = sh(col(0.55, 0.08, 0.15));
            let red2 = sh(col(0.68, 0.12, 0.2));
            let gold = sh(col(0.95, 0.78, 0.2));
            obox(at(0.0, 0.05, 0.0), side * 0.13, up * 0.05, fwd * 0.09, red, true);
            obox(at(0.0, 0.095, 0.0), side * 0.137, up * 0.012, fwd * 0.097, gold, true);
            obox(at(0.0, 0.12, 0.0), side * 0.135, up * 0.025, fwd * 0.095, red2, true);
            obox(at(0.0, 0.085, 0.092), side * 0.02, up * 0.02, fwd * 0.008, gold, true);
            draw_sphere(at(0.0, 0.16, 0.0), 0.028, None, sh(col(0.2, 0.9, 0.8)));
        }
        Kind::Trophy => {
            let gold = sh(col(1.0, 0.8, 0.15));
            let dark = sh(col(0.2, 0.12, 0.08));
            obox(at(0.0, 0.02, 0.0), side * 0.09, up * 0.02, fwd * 0.09, dark, true);
            let prof = [(0.035, 0.04), (0.03, 0.1), (0.05, 0.16), (0.1, 0.24), (0.12, 0.32), (0.115, 0.34)];
            lathe(p, up, side, &prof, &[gold], 12);
            obox(at(0.13, 0.26, 0.0), side * 0.015, up * 0.04, fwd * 0.015, gold, true);
            obox(at(-0.13, 0.26, 0.0), side * 0.015, up * 0.04, fwd * 0.015, gold, true);
        }
        Kind::Clock => {
            let red = sh(col(0.7, 0.2, 0.2));
            let cream = sh(col(0.95, 0.92, 0.8));
            let dark = sh(col(0.08, 0.08, 0.1));
            let gold = sh(col(0.9, 0.75, 0.2));
            obox(at(0.0, 0.1, 0.0), side * 0.1, up * 0.1, fwd * 0.045, red, true);
            obox(at(0.0, 0.1, 0.046), side * 0.075, up * 0.075, fwd * 0.003, cream, true);
            limb(at(0.0, 0.1, 0.05), at(0.0, 0.16, 0.05), 0.012, dark, true);
            limb(at(0.0, 0.1, 0.05), at(0.04, 0.09, 0.05), 0.012, dark, true);
            draw_sphere(at(-0.055, 0.215, 0.0), 0.03, None, gold);
            draw_sphere(at(0.055, 0.215, 0.0), 0.03, None, gold);
        }
        Kind::Sack => {
            let brown = sh(col(0.55, 0.4, 0.22));
            let tie = sh(col(0.85, 0.7, 0.2));
            let prof = [
                (0.06, 0.0),
                (0.16, 0.03),
                (0.22, 0.1),
                (0.21, 0.2),
                (0.12, 0.29),
                (0.05, 0.33),
                (0.08, 0.38),
                (0.09, 0.42),
            ];
            lathe(p, up, side, &prof, &[brown, brown, brown, brown, brown, tie, brown], 12);
        }
    }
}

pub fn draw_shard(s: &Shard, fog: f32) {
    draw_cube(s.p, vec3(s.size, s.size * 0.3, s.size * 0.7), None, shade(s.col, fog));
}

// ---------------------------------------------------------------- perilaku di dalam game

impl Game {
    /// Serpihan dan bingkai yang sedang jatuh (jalan di server maupun klien).
    pub fn tick_fx(&mut self, dt: f32) {
        for fr in self.frames.iter_mut() {
            if fr.fall_t >= 0.0 {
                fr.fall_t += dt;
            }
        }
        let world = &self.world;
        for s in self.shards.iter_mut() {
            step_shard(world, s, dt);
        }
        self.shards.retain(|s| s.life > 0.0);
        for d in self.world.doors.iter_mut() {
            d.open += (d.target - d.open).clamp(-dt * 1.7, dt * 1.7);
        }
        for l in self.lamps.iter_mut() {
            l.spark = (l.spark - dt).max(0.0);
        }
    }

    pub fn spawn_shards(&mut self, pos: Vec2, floor: usize, z: f32) {
        let base = floor as f32 * FLOOR_H + z;
        let palette = [
            Color::new(0.93, 0.93, 0.95, 1.0),
            Color::new(0.15, 0.3, 0.75, 1.0),
            Color::new(0.95, 0.75, 0.2, 1.0),
            Color::new(0.75, 0.9, 1.0, 1.0),
        ];
        for i in 0..18 {
            let a = rand::gen_range(0.0f32, 2.0 * PI);
            let sp = rand::gen_range(0.6f32, 2.6);
            self.shards.push(Shard {
                p: vec3(pos.x, base + 0.15 + rand::gen_range(0.0f32, 0.3), pos.y),
                v: vec3(a.cos() * sp, rand::gen_range(0.8f32, 3.2), a.sin() * sp),
                size: rand::gen_range(0.03f32, 0.08),
                col: palette[i % palette.len()],
                rest: false,
                life: 25.0,
            });
        }
        if self.shards.len() > 140 {
            let extra = self.shards.len() - 140;
            self.shards.drain(0..extra);
        }
    }

    /// Pesan saat ada barang pecah (dipakai server dan klien).
    pub fn on_break(&mut self, kind: Kind) {
        if self.role == Role::Thief {
            let m = format!("{} pecah! -{}", kind.name(), kind.value());
            self.say(&m, 2.5);
        } else {
            self.say("Terdengar kaca pecah!", 2.0);
        }
    }

    /// Senggolan karakter yang bergerak cepat, fisika barang, bingkai jatuh.
    pub fn update_props(&mut self, dt: f32) {
        // 1. senggolan
        let mut movers: Vec<(Vec2, f32, Vec2)> = Vec::new();
        for t in &self.thieves {
            if t.alive && t.vel.length() > 2.4 {
                movers.push((t.pos, elev(t.pos, t.floor), t.vel));
            }
        }
        if self.host.vel.length() > 2.4 {
            movers.push((self.host.pos, elev(self.host.pos, self.host.floor), self.host.vel));
        }
        for (mpos, mz, mvel) in movers {
            let speed = mvel.length();
            let mdir = mvel / speed;
            for it in self.items.iter_mut() {
                if it.taken || it.broken || it.knock_cd > 0.0 {
                    continue;
                }
                if (it.world_z() - mz).abs() > 1.6 {
                    continue;
                }
                let to = it.pos - mpos;
                if to.length() < 0.4 + it.kind.radius() + 0.55 {
                    let dir = (to.normalize_or_zero() * 0.6 + mdir * 0.8).normalize_or_zero();
                    let up = if it.z > 0.3 { 1.6 } else { 1.3 };
                    it.knock(dir, 1.6 + 0.65 * speed, up);
                }
            }
            for fr in self.frames.iter_mut() {
                if !fr.hanging() || (elev(fr.pos, fr.floor) - mz).abs() > 1.6 {
                    continue;
                }
                if (fr.pos - mpos).length() < 0.9 {
                    let p = 1.0 - (-dt * 3.0).exp();
                    if rand::gen_range(0.0f32, 1.0) < p {
                        fr.trigger();
                    }
                }
            }
        }
        // 2. fisika barang
        let mut ev: Vec<Fx> = Vec::new();
        {
            let world = &self.world;
            for it in self.items.iter_mut() {
                if !it.moving || it.taken || it.broken {
                    it.knock_cd = (it.knock_cd - dt).max(0.0);
                    it.snd_cd = (it.snd_cd - dt).max(0.0);
                    continue;
                }
                let hit = step_item(world, it, dt);
                if it.kind.fragile() && (hit.floor > 2.4 || hit.wall > 3.5) {
                    it.broken = true;
                    it.moving = false;
                    ev.push(Fx::Break(it.pos, it.floor, it.z, it.kind));
                } else if (hit.floor > 0.7 || hit.wall > 1.8) && it.snd_cd <= 0.0 {
                    it.snd_cd = 0.15;
                    let strength = (hit.floor.max(hit.wall) / 5.0).clamp(0.2, 1.0);
                    ev.push(Fx::Impact(it.pos, it.floor, it.z, it.kind, strength));
                }
            }
        }
        // 3. bingkai mendarat
        for fr in self.frames.iter_mut() {
            if fr.fall_t >= FRAME_FALL_T && !fr.landed {
                fr.landed = true;
                ev.push(Fx::Noise(fr.pos + fr.n * 0.3, fr.floor, 3, 0.0));
            }
        }
        for e in ev {
            match e {
                Fx::Noise(p, f, kind, z) => self.emit_noise_z(p, f, kind, 0.0, z),
                Fx::Break(p, f, z, k) => {
                    self.emit_noise_z(p, f, 2, 0.0, z);
                    self.on_break(k);
                }
                Fx::Impact(p, f, z, k, st) => self.emit_impact(p, f, z, k, st),
            }
        }
    }

    /// Barang membentur lantai / dinding: bunyi sesuai bahan dan kekerasan benturan, plus jejak suara untuk tuan rumah.
    pub fn emit_impact(&mut self, pos: Vec2, floor: usize, z: f32, kind: Kind, strength: f32) {
        self.noises.push(Noise { pos, floor, age: 0.0, life: 4.0, yaw: 0.0, kind: 1 });
        let s = if kind == Kind::Key {
            Sfx::KeyJingle
        } else {
            match kind.material() {
                0 => Sfx::HitMetal,
                1 => Sfx::HitHard,
                2 => Sfx::HitSoft,
                _ => Sfx::HitCeramic,
            }
        };
        self.sfx_at_zg(s, pos, floor, z, 0.3 + 0.7 * strength);
    }

    /// Tembakan mengenai barang dan bingkai di sepanjang garis bidik.
    pub fn shoot_props(&mut self, origin: Vec2, dir: Vec2, hz: f32) {
        let mut ev: Vec<(Vec2, usize, f32, Kind)> = Vec::new();
        for it in self.items.iter_mut() {
            if it.taken || it.broken || (it.world_z() - hz).abs() > 1.8 {
                continue;
            }
            let to = it.pos - origin;
            let along = to.dot(dir);
            if along < 0.0 || along > 16.0 {
                continue;
            }
            let lat = (to - dir * along).length();
            if lat > it.kind.radius() + 0.25 + along * 0.1 {
                continue;
            }
            if !los(&self.world, it.floor, origin, it.pos) {
                continue;
            }
            if it.kind.fragile() {
                it.broken = true;
                it.moving = false;
                ev.push((it.pos, it.floor, it.z, it.kind));
            } else {
                it.knock(dir, 7.0 * (1.0 - along / 20.0), 1.6);
            }
        }
        for fr in self.frames.iter_mut() {
            if !fr.hanging() || (elev(fr.pos, fr.floor) - hz).abs() > 1.8 {
                continue;
            }
            let to = fr.pos - origin;
            let along = to.dot(dir);
            if along < 0.0 || along > 16.0 {
                continue;
            }
            if (to - dir * along).length() > 0.45 + along * 0.1 {
                continue;
            }
            if los(&self.world, fr.floor, origin, fr.pos) {
                fr.trigger();
            }
        }
        for (p, f, z, k) in ev {
            self.emit_noise_z(p, f, 2, 0.0, z);
            self.on_break(k);
        }
    }

    /// Barang yang bisa diambil pencuri `ti` sekarang: terjangkau tangan dan menghadap ke arahnya.
    #[allow(dead_code)]
    pub fn take_target(&self, ti: usize) -> Option<usize> {
        self.take_target_where(ti, &|_| true)
    }

    /// Sama seperti `take_target`, tetapi hanya mempertimbangkan barang yang lolos `ok`
    /// (bot tidak boleh terhalang barang lain yang tidak diinginkannya).
    pub fn take_target_where(&self, ti: usize, ok: &dyn Fn(Kind) -> bool) -> Option<usize> {
        let t = &self.thieves[ti];
        if !t.alive {
            return None;
        }
        let tz = elev(t.pos, t.floor);
        let fwd = vec2(t.yaw.cos(), t.yaw.sin());
        let hand = vec3(t.pos.x, tz + 1.15, t.pos.y);
        let mut best: Option<(f32, usize)> = None;
        for (k, it) in self.items.iter().enumerate() {
            if it.taken || it.broken || it.floor != floor_of_z(it.world_z()) || !ok(it.kind) {
                continue;
            }
            let ip = vec3(it.pos.x, it.world_z() + 0.1, it.pos.y);
            let d = (ip - hand).length();
            if d > 1.7 || (it.world_z() - tz) > 1.95 || (it.world_z() - tz) < -0.2 {
                continue;
            }
            let flat = it.pos - t.pos;
            let fl = flat.length();
            if fl > 0.7 && flat.normalize_or_zero().dot(fwd) < 0.45 {
                continue;
            }
            // dinding dan pintu tidak boleh menghalangi (perabot tempat barang berada tidak dihitung)
            let n = (fl / 0.25).ceil() as i32;
            let mut blocked = false;
            for s in 1..n {
                let q = t.pos + flat * (s as f32 / n as f32);
                let (qx, qy) = tile_of(q);
                if self.world.tall(t.floor, qx, qy) || self.world.door_sight(t.floor, q) {
                    blocked = true;
                    break;
                }
            }
            if blocked {
                continue;
            }
            let score = d + (1.0 - flat.normalize_or_zero().dot(fwd)) * 0.8;
            if best.map_or(true, |b| score < b.0) {
                best = Some((score, k));
            }
        }
        best.map(|b| b.1)
    }

    /// Apakah pencuri `ti` masih punya tangan kosong untuk barang jenis `k`?
    pub fn can_take_kind(&self, ti: usize, k: Kind) -> bool {
        let c = &self.thieves[ti].carry;
        if c.two {
            return false;
        }
        if k.two_handed() {
            c.slot[0].is_none() && c.slot[1].is_none()
        } else {
            c.slot.iter().any(|s| s.is_none())
        }
    }

    /// Jumlah kunci yang sedang dibawa pencuri `ti`.
    pub fn keys_of(&self, ti: usize) -> usize {
        self.thieves[ti].carry.slot.iter().flatten().filter(|&&k| self.items[k].kind == Kind::Key).count()
    }

    /// Jumlah kunci yang sedang dibawa semua pencuri.
    pub fn keys_carried(&self) -> usize {
        (0..self.thieves.len()).map(|i| self.keys_of(i)).sum()
    }

    /// Kunci yang masih tergeletak di rumah (belum diambil, belum dipakai).
    pub fn keys_on_map(&self) -> usize {
        self.items.iter().filter(|it| it.kind == Kind::Key && !it.taken && !it.used && !it.broken).count()
    }

    /// Nilai harta (bukan kunci) yang sedang dibawa pencuri yang masih hidup.
    pub fn carried_loot(&self) -> u32 {
        let mut v = 0;
        for t in self.thieves.iter().filter(|t| t.alive) {
            for &k in t.carry.slot.iter().flatten() {
                v += self.items[k].kind.value();
            }
        }
        v
    }

    /// Pengali kecepatan jalan: makin berat bawaan makin lambat.
    pub fn carry_speed(&self, ti: usize) -> f32 {
        let m: f32 = self.thieves[ti].carry.slot.iter().flatten().map(|&k| self.items[k].kind.mass()).sum();
        1.0 / (1.0 + 0.03 * m)
    }

    /// Pencuri `ti` mengambil barang terdekat di depannya (tombol AMBIL / klik).
    /// Hanya dua tangan: barang besar memakai kedua tangan, dan barang tidak masuk bila tangan penuh.
    #[allow(dead_code)]
    pub fn take_item(&mut self, ti: usize) -> bool {
        let Some(k) = self.take_target(ti) else { return false };
        self.take_item_k(ti, k)
    }

    /// Ambil barang nomor `k` (sudah dipastikan terjangkau).
    pub fn take_item_k(&mut self, ti: usize, k: usize) -> bool {
        let kind = self.items[k].kind;
        let me = if self.role == Role::Thief { Some(self.view_thief()) } else { None };
        if !self.can_take_kind(ti, kind) {
            if me == Some(ti) {
                let m = if self.thieves[ti].carry.two {
                    "Kedua tangan penuh! Buang barangnya dulu (G)".to_string()
                } else if kind.two_handed() {
                    format!("{} terlalu besar: kosongkan kedua tangan dulu", kind.name())
                } else {
                    "Tangan penuh! Buang satu barang dulu (G)".to_string()
                };
                self.say(&m, 2.0);
            }
            return false;
        }
        let (pos, floor, z) = {
            let it = &mut self.items[k];
            it.taken = true;
            it.moving = false;
            it.vel = Vec2::ZERO;
            (it.pos, it.floor, it.z)
        };
        {
            let c = &mut self.thieves[ti].carry;
            if kind.two_handed() {
                c.slot = [Some(k), None];
                c.two = true;
                c.sel = 0;
            } else {
                let s = if c.slot[c.sel].is_none() { c.sel } else { 1 - c.sel };
                c.slot[s] = Some(k);
                c.sel = s;
            }
        }
        if kind == Kind::Key {
            self.keys = self.keys_carried();
            // gemerincing kunci terdengar tuan rumah
            self.emit_noise_z(pos, floor, 4, 0.0, z);
            if me == Some(ti) {
                let m = format!("Kunci diambil (bawa {}). Bawa ke pintu depan!", self.keys_of(ti));
                self.say(&m, 2.0);
            }
        } else if me == Some(ti) {
            let m = if kind.two_handed() {
                format!("Mengangkat {} dengan dua tangan (+{})", kind.name(), kind.value())
            } else {
                format!("Dapat {} +{}", kind.name(), kind.value())
            };
            self.say(&m, 1.8);
        }
        let snd = if kind == Kind::Key { Sfx::KeyJingle } else { Sfx::Pickup };
        self.sfx_at_z(snd, pos, floor, z);
        true
    }

    /// Lepaskan barang di slot `s` milik pencuri `ti` ke dunia dengan fisika sungguhan:
    /// jatuh dari ketinggian tangan, membawa kecepatan pencuri, berputar, memantul, menggelinding, bisa pecah.
    fn put_down(&mut self, ti: usize, s: usize, mode: Release) -> Release {
        let Some(k) = self.thieves[ti].carry.slot[s] else { return mode };
        let (tp, tf, yaw, tvel) = (self.thieves[ti].pos, self.thieves[ti].floor, self.thieves[ti].yaw, self.thieves[ti].vel);
        let fwd = vec2(yaw.cos(), yaw.sin());
        let kind = self.items[k].kind;
        let r = kind.radius();
        // berdiri diam sambil memegang barang rapuh: orang pasti menurunkannya pelan-pelan
        let mode = if mode == Release::Drop && kind.fragile() && tvel.length() < 0.3 { Release::Place } else { mode };
        let z0 = elev(tp, tf) - tf as f32 * FLOOR_H;
        let ahead = match mode {
            Release::Place => 0.55,
            Release::Drop => 0.45,
            Release::Spill => 0.15,
        };
        let hand_z = z0 + if kind.two_handed() { 0.95 } else { 1.05 };
        let mut pos = tp + fwd * ahead;
        if item_blocked(&self.world, tf, pos, r, hand_z) {
            pos = tp;
        }
        let surf = support(&self.world, tf, pos);
        let (z, vel, vz, spin) = match mode {
            Release::Place => (surf + z0 + 0.14, fwd * 0.25, 0.0, 0.0),
            Release::Drop => {
                let sp = tvel.length();
                (
                    (surf + z0 + 0.05).max(hand_z),
                    tvel * 0.85 + fwd * 0.9,
                    0.0,
                    rand::gen_range(0.4f32, 1.0) * if rand::gen_range(0, 2) == 0 { -1.0 } else { 1.0 } * (2.5 + sp),
                )
            }
            Release::Spill => {
                let a = rand::gen_range(0.0f32, 2.0 * PI);
                let sp = rand::gen_range(0.6f32, 1.8);
                (
                    (surf + z0 + 0.05).max(hand_z + 0.1),
                    tvel * 0.5 + vec2(a.cos(), a.sin()) * sp,
                    rand::gen_range(0.4f32, 1.4),
                    rand::gen_range(2.0f32, 6.0) * if rand::gen_range(0, 2) == 0 { -1.0 } else { 1.0 },
                )
            }
        };
        {
            let it = &mut self.items[k];
            it.taken = false;
            it.pos = pos;
            it.floor = tf;
            it.z = z;
            it.vz = vz;
            it.tilt = 0.0;
            it.vel = vel;
            it.spin = spin;
            it.moving = true;
            it.knock_cd = 0.4;
        }
        let c = &mut self.thieves[ti].carry;
        c.slot[s] = None;
        if c.two {
            c.two = false;
            c.slot = [None, None];
        }
        mode
    }

    /// Jatuhkan barang yang sedang dipegang (tombol G / BUANG). Barang jatuh dari tangan dengan fisika penuh;
    /// barang rapuh diturunkan pelan bila pencuri berdiri diam.
    pub fn drop_item(&mut self, ti: usize) -> bool {
        if !self.thieves[ti].alive {
            return false;
        }
        let (tx, ty) = tile_of(self.thieves[ti].pos);
        let me = if self.role == Role::Thief { Some(self.view_thief()) } else { None };
        if is_stair(tx, ty) {
            if me == Some(ti) {
                self.say("Tidak bisa menaruh barang di tangga", 1.5);
            }
            return false;
        }
        let c = self.thieves[ti].carry;
        let s = if c.two || c.slot[c.sel].is_some() {
            if c.two { 0 } else { c.sel }
        } else if c.slot[1 - c.sel].is_some() {
            1 - c.sel
        } else {
            return false;
        };
        let k = c.slot[s].unwrap_or(0);
        let kind = self.items[k].kind;
        // pemain menjatuhkan dari tangan dengan fisika penuh; bot menaruh barang pelan-pelan
        let mode = if self.thieves[ti].human { Release::Drop } else { Release::Place };
        let how = self.put_down(ti, s, mode);
        if kind == Kind::Key {
            self.keys = self.keys_carried();
        }
        self.thieves[ti].act_t = 0.3;
        if me == Some(ti) {
            let m = if how == Release::Place {
                format!("{} diletakkan pelan", kind.name())
            } else {
                format!("{} dijatuhkan", kind.name())
            };
            self.say(&m, 1.2);
        }
        true
    }

    /// Semua bawaan jatuh (pencuri tertembak): terlepas dari ketinggian tangan sehingga barang rapuh bisa pecah.
    pub fn drop_all(&mut self, ti: usize) {
        for s in 0..2 {
            self.put_down(ti, s, Release::Spill);
        }
        self.thieves[ti].carry = Carry::default();
        self.keys = self.keys_carried();
    }

    /// Ganti slot yang dipegang. Tidak bisa bila kedua tangan memegang satu barang besar.
    pub fn swap_slot(&mut self, ti: usize) -> bool {
        let me = if self.role == Role::Thief { Some(self.view_thief()) } else { None };
        if self.thieves[ti].carry.two {
            if me == Some(ti) {
                self.say("Kedua tangan penuh: tidak bisa ganti slot", 1.5);
            }
            return false;
        }
        let c = &mut self.thieves[ti].carry;
        c.sel = 1 - c.sel;
        true
    }

    /// Kunci yang dipakai membuka gembok: hilang dari tangan pencuri `ti`.
    pub fn consume_key(&mut self, ti: usize) -> bool {
        for s in 0..2 {
            if let Some(k) = self.thieves[ti].carry.slot[s] {
                if self.items[k].kind == Kind::Key {
                    self.items[k].used = true;
                    self.thieves[ti].carry.slot[s] = None;
                    self.keys = self.keys_carried();
                    return true;
                }
            }
        }
        false
    }

    /// Barang apa yang mau diambil bot? Kunci diutamakan; harta hanya bila kunci sudah semua ditemukan / pintu terbuka.
    pub fn bot_wants(&self, ti: usize, kind: Kind) -> bool {
        if !self.can_take_kind(ti, kind) {
            return false;
        }
        if kind == Kind::Key {
            return self.locks_open < KEYS_NEEDED;
        }
        if self.keys_of(ti) > 0 && self.locks_open < KEYS_NEEDED {
            return false;
        }
        self.locks_open >= KEYS_NEEDED || self.keys_on_map() == 0
    }

    /// Bot mengambil barang yang sedang diincarnya setelah berdiri dekat sebentar.
    pub fn update_pickups(&mut self, dt: f32) {
        for ti in 0..self.thieves.len() {
            if self.thieves[ti].human || !self.thieves[ti].alive {
                continue;
            }
            let wanted = self.take_target_where(ti, &|kind| self.bot_wants(ti, kind));
            if let Some(k) = wanted {
                self.thieves[ti].grab_t += dt;
                if self.thieves[ti].grab_t > 0.35 {
                    self.thieves[ti].grab_t = 0.0;
                    self.take_item_k(ti, k);
                }
            } else {
                self.thieves[ti].grab_t = 0.0;
            }
        }
    }
}

// ---------------------------------------------------------------- bidikan crosshair (satu tombol tangan)

/// Jangkauan tangan pencuri dari mata: barang (menunduk untuk barang di lantai) dan pintu.
pub const REACH_ITEM: f32 = 1.65;
pub const REACH_DOOR: f32 = 1.8;
/// Tinggi mata pencuri di atas lantai.
pub const EYE_H: f32 = 1.5;

/// Apa yang sedang dibidik crosshair pencuri.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Aim {
    Item(usize),
    Door(usize),
    /// gembok pintu utama (tombol tangan ditahan)
    Lock,
}

impl Game {
    /// Kemiringan pandang pencuri `ti`: pemain lokal memakai `self.pitch`, pemain LAN dikirim lewat paket input.
    pub fn thief_pitch(&self, ti: usize) -> f32 {
        if self.local == ti + 1 {
            self.pitch
        } else {
            self.thieves[ti].pitch
        }
    }

    /// Sinar pandang dari mata pencuri (titik awal, arah).
    pub fn eye_ray(&self, ti: usize) -> (Vec3, Vec3) {
        let t = &self.thieves[ti];
        let p = self.thief_pitch(ti);
        let eye = vec3(t.pos.x, elev(t.pos, t.floor) + EYE_H, t.pos.y);
        let dir = vec3(t.yaw.cos() * p.cos(), p.sin(), t.yaw.sin() * p.cos());
        (eye, dir)
    }

    /// Dinding / pintu tertutup menghalangi sinar dari `eye` sejauh `t_end`?
    fn ray_blocked(&self, f: usize, eye: Vec3, dir: Vec3, t_end: f32, skip: Option<(i32, i32)>) -> bool {
        let mut s = 0.15;
        while s < t_end {
            let p = eye + dir * s;
            let q = vec2(p.x, p.z);
            let tl = tile_of(q);
            if Some(tl) != skip && (self.world.tall(f, tl.0, tl.1) || self.world.door_sight(f, q)) {
                return true;
            }
            s += 0.1;
        }
        false
    }

    /// Yang dibidik crosshair pencuri `ti`: sinar dari mata mengenai barang (bola kecil di sekitarnya),
    /// daun pintu, atau gembok pintu utama. Yang terdekat di sepanjang sinar yang dipilih.
    pub fn thief_aim(&self, ti: usize) -> Option<Aim> {
        let t = &self.thieves[ti];
        if !t.alive {
            return None;
        }
        let (eye, dir) = self.eye_ray(ti);
        let mut best: Option<(f32, Aim)> = None;
        for (k, it) in self.items.iter().enumerate() {
            if it.taken || it.broken || it.used || it.floor != t.floor {
                continue;
            }
            let h = it.kind.height();
            let c = vec3(it.pos.x, it.world_z() + h * 0.5, it.pos.y);
            let rel = c - eye;
            let along = rel.dot(dir);
            if along < 0.05 || along > REACH_ITEM {
                continue;
            }
            let off = (rel - dir * along).length();
            let rad = it.kind.radius().max(h * 0.5) + 0.06 + along * 0.05;
            if off > rad || self.ray_blocked(t.floor, eye, dir, along, None) {
                continue;
            }
            if best.map_or(true, |b| along < b.0) {
                best = Some((along, Aim::Item(k)));
            }
        }
        for (i, d) in self.world.doors.iter().enumerate() {
            if d.floor != t.floor {
                continue;
            }
            let base = d.floor as f32 * FLOOR_H;
            let (a, b) = (d.hinge(), d.tip());
            let mut s = 0.2;
            while s <= REACH_DOOR {
                let p = eye + dir * s;
                let q = vec2(p.x, p.z);
                let tl = tile_of(q);
                if tl != (d.x, d.y) && (self.world.tall(d.floor, tl.0, tl.1) || self.world.door_sight(d.floor, q)) {
                    break;
                }
                let hy = p.y - base;
                if hy > 0.0 && hy < 2.1 && seg_dist(q, a, b) < 0.16 {
                    if best.map_or(true, |bb| s < bb.0) {
                        best = Some((s, Aim::Door(i)));
                    }
                    break;
                }
                s += 0.05;
            }
        }
        if best.is_none() && self.locks_open < KEYS_NEEDED && self.near_door(t.pos, t.floor) {
            let to = Game::door_spot() - t.pos;
            let fwd = vec2(t.yaw.cos(), t.yaw.sin());
            if to.length() < 0.01 || to.normalize().dot(fwd) > 0.55 {
                return Some(Aim::Lock);
            }
        }
        best.map(|b| b.1)
    }

    /// Satu tombol tangan: apa pun yang dibidik crosshair (ambil barang atau buka/tutup pintu).
    pub fn hand_action(&mut self, ti: usize) -> bool {
        let Some(aim) = self.thief_aim(ti) else { return false };
        match aim {
            Aim::Item(k) => {
                self.thieves[ti].act_t = 0.35;
                self.take_item_k(ti, k)
            }
            Aim::Door(i) => {
                self.thieves[ti].act_t = 0.45;
                let p = self.thieves[ti].pos;
                self.toggle_door(i, p);
                true
            }
            Aim::Lock => false,
        }
    }

    /// Teks petunjuk di bawah crosshair dan apakah aksinya bisa dilakukan sekarang.
    pub fn aim_label(&self, ti: usize) -> Option<(String, bool)> {
        match self.thief_aim(ti)? {
            Aim::Item(k) => {
                let kind = self.items[k].kind;
                if self.can_take_kind(ti, kind) {
                    Some((format!("Ambil {}", kind.name()), true))
                } else {
                    Some((format!("{} (tangan penuh)", kind.name()), false))
                }
            }
            Aim::Door(i) => {
                let open = self.world.doors[i].target > 0.5;
                Some((if open { "Tutup pintu" } else { "Buka pintu" }.to_string(), true))
            }
            Aim::Lock => {
                if self.keys_of(ti) > 0 {
                    Some(("Tahan untuk membuka gembok".to_string(), true))
                } else {
                    Some(("Gembok terkunci: butuh kunci".to_string(), false))
                }
            }
        }
    }
}
