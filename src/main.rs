#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]
//! HIDE AND SHOT - game 3D (PC + Android) dengan macroquad.
//! Tuan rumah buta bershotgun vs pencuri yang harus mencari 5 kunci.

use macroquad::audio::{load_sound_from_bytes, play_sound, stop_sound, PlaySoundParams, Sound};
use macroquad::prelude::*;
use std::collections::{HashSet, VecDeque};
use std::f32::consts::PI;

mod audio;
mod boss;
mod flow;
mod police;
mod shop;
mod guards;
mod hosts;
mod light;
mod lobby;
mod plan;
mod plan_gen;
mod samples;
mod house;
mod net;
mod tex;
mod props;
mod render;
#[cfg(test)]
mod tests;

use guards::*;
use house::*;
use light::*;
use lobby::*;
use boss::*;
use flow::*;
use police::*;
use hosts::*;
use plan::*;
use props::*;
use render::*;

/// Lebar petak ruangan (meter). Kolom/baris yang berisi dinding hanya setebal `THIN`.
const TILE: f32 = 2.0;
/// Tebal dinding sebenarnya (meter), seperti dinding rumah.
const THIN: f32 = 0.2;
/// Kolom dan baris peta yang berisi dinding tipis. Semua petak '#' harus berada di salah satu kolom atau baris ini.
const THIN_COLS: [usize; 6] = [0, 5, 7, 11, 17, 21];
const THIN_ROWS: [usize; 4] = [0, 5, 8, 13];
const WALL_H: f32 = 3.0;
const FLOOR_H: f32 = 3.3;
const MW: usize = 22;
const MH: usize = 14;
const FLOORS: usize = 2;
const NODES: usize = FLOORS * MW * MH;

// '#': dinding, '.': lantai, 'U': tangga (lantai 1, menanjak ke timur), 'D': lubang tangga (lantai 2),
// 'X': pintu utama, 'T': meja. Celah di baris 5 dan 8 adalah pintu kamar (lihat DOOR_TILES);
// celah lain di dinding tegak (mis. 5,3) adalah lengkung terbuka antar ruangan.
// Lantai 1: dapur | ruang makan | ruang tamu | ruang kerja / lorong / ruang tangga | kamar mandi | ruang keluarga | ruang depan.
const MAP0: [&str; MH] = [
    "######################",
    "#....#.....#.....#...#",
    "#....#.....#.....#...#",
    "#................#...#",
    "#....#.....#.....#...#",
    "###.####.#####.####.##",
    "#......#.............#",
    "#....................#",
    "######.##.###.#####.##",
    "#......#...#.....#...#",
    "#......#...#.....#...#",
    "#......#...#.........#",
    "#.UUU..#...#.....#...X",
    "######################",
];
// Lantai 2: kamar utama + kamar mandi dalam | kamar anak | kamar tamu / lorong / ruang santai | ruang kerja | kamar tidur | ruang baca.
const MAP1: [&str; MH] = [
    "######################",
    "#......#...#.....#...#",
    "#......#...#.....#...#",
    "#..........#.....#...#",
    "#......#...#.....#...#",
    "###.####.#####.####.##",
    "#......#.............#",
    "#....................#",
    "######.##.###.#####.##",
    "#......#...#.....#...#",
    "#......#...#.....#...#",
    "#......#...#.........#",
    "#.DDD..#...#.....#...#",
    "######################",
];
const TABLES: [(usize, usize, usize); 5] = [(0, 3, 3), (0, 8, 2), (0, 14, 2), (0, 14, 11), (1, 19, 11)];

// ---------------------------------------------------------------- dunia

struct World {
    t: [[[u8; MW]; MH]; FLOORS],
    furn: Vec<Furn>,
    doors: Vec<Door>,
}

// Tangga fisik: 3 petak (x = 2..4, y = 12) menanjak ke timur dari lantai 1 ke lantai 2.
const STAIR_X0: i32 = 2;
const STAIR_X1: i32 = 4;
const STAIR_Y: i32 = 12;
const TABLE_H: f32 = 0.85;
const GRAV: f32 = 9.8;
const BODY_R: f32 = 0.32; // radius badan karakter

fn is_stair(x: i32, y: i32) -> bool {
    y == stair_y() && x >= stair_x0() && x <= stair_x1()
}
/// Tinggi permukaan tangga (0 .. FLOOR_H) pada koordinat x dunia.
fn stair_h(px: f32) -> f32 {
    let x0 = xs(stair_x0() as usize);
    let len = xs(stair_x1() as usize + 1) - x0;
    ((px - x0) / len).clamp(0.0, 1.0) * FLOOR_H
}
/// Ketinggian mutlak pijakan di titik p (lantai `f` dipakai bila bukan di tangga).
fn elev(p: Vec2, f: usize) -> f32 {
    let (tx, ty) = tile_of(p);
    if is_stair(tx, ty) {
        stair_h(p.x)
    } else {
        f as f32 * FLOOR_H
    }
}
fn floor_of_z(z: f32) -> usize {
    ((z / FLOOR_H).round().max(0.0) as usize).min(FLOORS - 1)
}
/// Lantai mana saja yang perlu digambar untuk tinggi pandang z (dua lantai bila di tengah tangga).
fn floors_for(z: f32) -> Vec<usize> {
    let f = floor_of_z(z);
    let mut v = vec![f];
    if (z - f as f32 * FLOOR_H).abs() > 0.25 {
        v.push(1 - f);
    }
    v
}

impl World {
    fn new() -> World {
        with_plan(World::from_plan)
    }
    fn from_plan(pl: &Plan) -> World {
        let mut t = pl.maps;
        for &(f, x, y) in pl.tables.iter() {
            if t[f][y][x] == b'.' {
                t[f][y][x] = b'T';
            }
        }
        let mut furn = Vec::new();
        for f in pl.furn.iter().copied() {
            let (x, y) = (f.tx as usize, f.ty as usize);
            // beberapa perabot boleh berbagi satu petak (meja tulis + kursi)
            let c = t[f.floor][y][x];
            if c == b'.' || is_furn_char(c) {
                if c == b'.' {
                    t[f.floor][y][x] = f.kind.tile_char();
                }
                furn.push(f);
            }
        }
        let mut doors = Vec::new();
        for f in 0..FLOORS {
            for &(x, y) in pl.door_tiles.iter() {
                if t[f][y as usize][x as usize] == b'.' {
                    t[f][y as usize][x as usize] = b'P';
                    doors.push(Door { floor: f, x, y, open: 0.0, target: 0.0, swing: 1.0, locked: false, broken: false, fly_t: 0.0, fly: Vec2::ZERO });
                }
            }
        }
        World { t, furn, doors }
    }
    fn at(&self, f: usize, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= MW as i32 || y >= MH as i32 {
            b'#'
        } else {
            self.t[f][y as usize][x as usize]
        }
    }
    /// Petak yang menutup seluruh badan (dinding, pintu, meja). Perabot dihitung terpisah (kotak pas).
    fn solid(&self, f: usize, x: i32, y: i32) -> bool {
        matches!(self.at(f, x, y), b'#' | b'X' | b'T')
    }
    fn tall(&self, f: usize, x: i32, y: i32) -> bool {
        matches!(self.at(f, x, y), b'#' | b'X') || self.door_closed(f, x, y)
    }
    fn walkable(&self, f: usize, x: i32, y: i32) -> bool {
        !matches!(self.at(f, x, y), b'#' | b'X' | b'T') && !self.furn_tile(f, x, y)
    }
}

fn axis_of(b: &[f32], v: f32) -> i32 {
    let n = b.len() - 1;
    if v < b[0] {
        return -1 - ((b[0] - v) / TILE) as i32;
    }
    if v >= b[n] {
        return n as i32 + ((v - b[n]) / TILE) as i32;
    }
    (b.partition_point(|&e| e <= v) - 1) as i32
}
fn axis_start(b: &[f32], i: i32) -> f32 {
    let n = b.len() as i32 - 1;
    if i < 0 {
        b[0] + i as f32 * TILE
    } else if i >= n {
        b[n as usize] + (i - n) as f32 * TILE
    } else {
        b[i as usize]
    }
}
fn axis_size(b: &[f32], i: i32) -> f32 {
    let n = b.len() as i32 - 1;
    if i < 0 || i >= n {
        TILE
    } else {
        b[i as usize + 1] - b[i as usize]
    }
}
fn tile_of(p: Vec2) -> (i32, i32) {
    with_plan(|pl| (axis_of(&pl.xs, p.x), axis_of(&pl.ys, p.y)))
}
fn tile_center(x: i32, y: i32) -> Vec2 {
    with_plan(|pl| vec2(axis_start(&pl.xs, x) + axis_size(&pl.xs, x) / 2.0, axis_start(&pl.ys, y) + axis_size(&pl.ys, y) / 2.0))
}
/// Lebar (x) dan kedalaman (y) petak dalam meter.
fn tile_size(x: i32, y: i32) -> Vec2 {
    with_plan(|pl| vec2(axis_size(&pl.xs, x), axis_size(&pl.ys, y)))
}
/// Batas kiri-atas petak (meter).
fn tile_min(x: i32, y: i32) -> Vec2 {
    with_plan(|pl| vec2(axis_start(&pl.xs, x), axis_start(&pl.ys, y)))
}
fn nid(f: usize, x: i32, y: i32) -> usize {
    f * MW * MH + y as usize * MW + x as usize
}

/// Tabrakan badan. `z` = tinggi pijakan: tangga hanya bisa dimasuki bila tinggi cocok
/// (jadi hanya dari ujung bawah di lantai 1 atau ujung atas di lantai 2).
fn hits(world: &World, z: f32, p: Vec2, r: f32) -> bool {
    let fz = floor_of_z(z);
    for (dx, dy) in [(-r, -r), (r, -r), (-r, r), (r, r)] {
        let c = vec2(p.x + dx, p.y + dy);
        // di luar rumah: halaman berpagar, mobil, pohon (hanya di lantai dasar)
        if outside(c) {
            if fz != 0 || (z - 0.0).abs() > 0.6 || yard_solid(c) {
                return true;
            }
            continue;
        }
        let (tx, ty) = tile_of(c);
        if is_stair(tx, ty) {
            if (z - stair_h(c.x)).abs() > 0.6 {
                return true;
            }
        } else if world.solid(fz, tx, ty) || (z - fz as f32 * FLOOR_H).abs() > 0.6 {
            return true;
        }
    }
    (z - fz as f32 * FLOOR_H).abs() <= 0.6 && (world.furn_hit(fz, p, r) || world.door_hit(fz, p, r))
}
/// Sama seperti `hits`, tetapi tanpa daun pintu yang bergerak (untuk mendorong keluar dari daun pintu).
fn hits_static(world: &World, z: f32, p: Vec2, r: f32) -> bool {
    let fz = floor_of_z(z);
    for (dx, dy) in [(-r, -r), (r, -r), (-r, r), (r, r)] {
        let c = vec2(p.x + dx, p.y + dy);
        if outside(c) {
            if fz != 0 || yard_solid(c) {
                return true;
            }
            continue;
        }
        let (tx, ty) = tile_of(c);
        if !is_stair(tx, ty) && world.solid(fz, tx, ty) {
            return true;
        }
    }
    (z - fz as f32 * FLOOR_H).abs() <= 0.6 && world.furn_hit(fz, p, r)
}
fn try_move(world: &World, z: f32, pos: Vec2, delta: Vec2, r: f32) -> Vec2 {
    let mut p = pos;
    let fz = floor_of_z(z);
    if (z - fz as f32 * FLOOR_H).abs() <= 0.6 {
        let q = world.door_depen(fz, p, r);
        if q != p && !hits_static(world, z, q, r) {
            p = q;
        }
    }
    let nx = vec2(p.x + delta.x, p.y);
    if !hits(world, z, nx, r) {
        p = nx;
    }
    let ny = vec2(p.x, p.y + delta.y);
    if !hits(world, z, ny, r) {
        p = ny;
    }
    p
}
/// Lantai logis setelah bergerak: di tangga ditentukan oleh tinggi, di tempat lain tetap.
fn floor_after(pos: Vec2, cur: usize) -> usize {
    let (tx, ty) = tile_of(pos);
    if is_stair(tx, ty) {
        floor_of_z(stair_h(pos.x))
    } else {
        cur
    }
}
fn los(world: &World, f: usize, a: Vec2, b: Vec2) -> bool {
    let d = b - a;
    // langkah <= setengah tebal dinding (0,2 m) supaya dinding tipis tidak terlewat
    let n = (d.length() / 0.1).ceil() as i32;
    for i in 1..n {
        let p = a + d * (i as f32 / n as f32);
        let (tx, ty) = tile_of(p);
        if world.tall(f, tx, ty) || world.furn_sight(f, p) || world.door_sight(f, p) {
            return false;
        }
    }
    true
}

/// Simpul jalur: petak tangga selalu bernomor lantai 0.
fn node_floor(f: usize, x: i32, y: i32) -> usize {
    if is_stair(x, y) {
        0
    } else {
        f
    }
}
fn neighbors(world: &World, f: usize, x: i32, y: i32) -> Vec<(usize, i32, i32)> {
    let mut v = Vec::with_capacity(5);
    if is_stair(x, y) {
        // di tangga hanya bisa maju/mundur sepanjang tanjakan
        for dx in [-1, 1] {
            let nx = x + dx;
            if is_stair(nx, y) {
                v.push((0, nx, y));
            } else if dx < 0 {
                if world.walkable(0, nx, y) {
                    v.push((0, nx, y));
                }
            } else if world.walkable(1, nx, y) {
                v.push((1, nx, y));
            }
        }
        return v;
    }
    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let (nx, ny) = (x + dx, y + dy);
        if is_stair(nx, ny) {
            // masuk tangga: dari ujung bawah (lantai 1) atau ujung atas (lantai 2)
            let from_bottom = f == 0 && ny == y && nx == stair_x0();
            let from_top = f == 1 && ny == y && nx == stair_x1();
            if from_bottom || from_top {
                v.push((0, nx, ny));
            }
        } else if world.walkable(f, nx, ny) {
            v.push((f, nx, ny));
        }
    }
    v
}
fn dist_field(world: &World, f: usize, x: i32, y: i32) -> Vec<i32> {
    let f = node_floor(f, x, y);
    let mut d = vec![-1; NODES];
    let mut q = VecDeque::new();
    d[nid(f, x, y)] = 0;
    q.push_back((f, x, y));
    while let Some((cf, cx, cy)) = q.pop_front() {
        let cd = d[nid(cf, cx, cy)];
        for (nf, nx, ny) in neighbors(world, cf, cx, cy) {
            let i = nid(nf, nx, ny);
            if d[i] < 0 {
                d[i] = cd + 1;
                q.push_back((nf, nx, ny));
            }
        }
    }
    d
}
fn next_step(world: &World, d: &[i32], f: usize, x: i32, y: i32) -> Option<(usize, i32, i32)> {
    if d.is_empty() {
        return None;
    }
    let f = node_floor(f, x, y);
    let cur = d[nid(f, x, y)];
    if cur <= 0 {
        return None;
    }
    for (nf, nx, ny) in neighbors(world, f, x, y) {
        if d[nid(nf, nx, ny)] == cur - 1 {
            return Some((nf, nx, ny));
        }
    }
    None
}
fn random_free_tile(world: &World) -> Option<(usize, i32, i32)> {
    for _ in 0..300 {
        let f = rand::gen_range(0usize, FLOORS);
        let x = rand::gen_range(1i32, MW as i32 - 1);
        let y = rand::gen_range(1i32, MH as i32 - 1);
        if world.at(f, x, y) == b'.' {
            return Some((f, x, y));
        }
    }
    None
}
fn turn_toward(cur: f32, target: f32, maxstep: f32) -> f32 {
    let d = ((target - cur + PI).rem_euclid(2.0 * PI) - PI).clamp(-maxstep, maxstep);
    cur + d
}
// ---------------------------------------------------------------- entitas

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Host,
    Thief,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Playing,
    ThievesWin,
    HostWin,
}
#[derive(Clone, Copy)]
enum Sfx {
    Shot,
    Reload,
    Pickup,
    Step,
    Crash,
    Shatter,
    Frame,
    Lock,
    Touch,
    DoorOpen,
    DoorShut,
    StepTile,
    KeyJingle,
    Unlatch,
    HitMetal,
    HitHard,
    HitSoft,
    HitCeramic,
    Engine,
    Siren,
    Dial,
    Whoosh,
    Smash,
    Snore,
    Scream,
    Bark,
}

/// Satu suara yang akan diputar: sudah dihitung volume, arah kiri-kanan (-1..1) dan apakah teredam
/// (jauh, terhalang dinding, atau beda lantai).
#[derive(Clone, Copy)]
struct Cue {
    s: Sfx,
    vol: f32,
    pan: f32,
    muf: bool,
}

/// kind: 0 langkah kaki, 1 barang jatuh, 2 kaca pecah (barang / lampu), 3 bingkai jatuh, 4 bunyi gembok
struct Noise {
    pos: Vec2,
    floor: usize,
    age: f32,
    life: f32,
    yaw: f32,
    kind: u8,
}
struct Thief {
    pos: Vec2,
    floor: usize,
    yaw: f32,
    hp: f32,
    alive: bool,
    human: bool,
    running: bool,
    moving: bool,
    noise_t: f32,
    grab_t: f32,
    vel: Vec2,
    goal_t: f32,
    field: Vec<i32>,
    bias: usize,
    target: Vec2,
    target_floor: usize,
    col: Color,
    anim: f32,
    gait: f32,
    dead_t: f32,
    /// barang yang dibawa (dua tangan)
    carry: Carry,
    /// kemiringan pandang (untuk bidikan crosshair; pemain LAN mengirimnya lewat paket input)
    pitch: f32,
    /// sisa waktu animasi tangan meraih / mendorong (detik)
    act_t: f32,
    /// lama bot terhalang (detik): bila terlalu lama, pintu terbuka di dekatnya ditutup lalu dibuka dari sisi yang benar
    stuck: f32,
    /// arah menyamping yang sedang dipertahankan bot saat menghindari penghalang, dan sisa waktunya
    side: Vec2,
    side_t: f32,
    /// niat bot: 0 mencari harta, 1 mengantar harta ke mobil, 2 menunggu / menyalakan mobil
    mode: u8,
    /// barang yang sedang didekati, berapa lama sudah di dekatnya, dan barang yang menyerah diambil
    chase: (usize, f32),
    skip: Vec<usize>,
}
struct Host {
    pos: Vec2,
    floor: usize,
    yaw: f32,
    shells: u32,
    reload_t: f32,
    cd: f32,
    human: bool,
    vel: Vec2,
    flash: f32,
    feel: bool,
    field: Vec<i32>,
    goal_t: f32,
    sense_t: f32,
    wander: Option<(usize, i32, i32)>,
    anim: f32,
    gait: f32,
    /// kemiringan pandang (dikirim dari perangkat pemain bila tuan rumah dimainkan lewat LAN)
    pitch: f32,
    /// tipe tuan rumah level ini dan keadaan khususnya
    kind: HostKind,
    p: Persona,
}

#[derive(Default, Clone, Copy)]
struct Input {
    mv: Vec2,
    look: Vec2,
    run: bool,
    fire: bool,
    reload: bool,
    feel: bool,
    back: bool,
    interact: bool,
    /// buang barang yang dipegang / ganti tangan (pencuri)
    drop: bool,
    swap: bool,
}

fn thief_color(i: usize) -> Color {
    match i % 10 {
        0 => Color::new(0.2, 0.6, 1.0, 1.0),
        1 => Color::new(0.2, 0.9, 0.4, 1.0),
        2 => Color::new(1.0, 0.7, 0.2, 1.0),
        3 => Color::new(0.9, 0.3, 0.9, 1.0),
        4 => Color::new(0.3, 0.9, 0.9, 1.0),
        5 => Color::new(0.9, 0.9, 0.3, 1.0),
        6 => Color::new(0.7, 0.5, 0.3, 1.0),
        7 => Color::new(0.6, 0.6, 1.0, 1.0),
        8 => Color::new(1.0, 0.5, 0.6, 1.0),
        _ => Color::new(0.8, 0.8, 0.8, 1.0),
    }
}
// ---------------------------------------------------------------- game

struct Game {
    world: World,
    role: Role,
    host: Host,
    thieves: Vec<Thief>,
    items: Vec<Item>,
    frames: Vec<Frame>,
    shards: Vec<Shard>,
    noises: Vec<Noise>,
    /// nilai harta yang sedang dibawa pencuri hidup
    loot: u32,
    state: State,
    msg: String,
    msg_t: f32,
    pitch: f32,
    sfx: Vec<Cue>,
    time: f32,
    kills: usize,
    end_t: f32,
    local: usize,       // 0 = tuan rumah, 1.. = pencuri ke-(n-1)
    inputs: [Input; 11], // input tiap pemain (indeks sama dengan `local`)
    /// (suara, posisi, lantai, tinggi, kekerasan 0..1) untuk disiarkan ke pemain LAN
    events: Vec<(Sfx, Vec2, usize, f32, f32)>,
    lamps: Vec<Lamp>,
    /// level misi (1, 2, ...), benih denah rumah, kuota harta, dan harta yang sudah disetor ke mobil
    level: u32,
    seed: u32,
    quota: u32,
    banked: u32,
    /// pintu depan terbuka (animasi daun pintu 0..1), mesin mobil menyala dan lama menyala
    front_open: bool,
    front_anim: f32,
    /// jeda agar bot tidak membuka-menutup pintu depan terus-menerus
    front_cd: f32,
    car_on: bool,
    car_t: f32,
    /// bekas rabaan tangan tuan rumah (hanya tampilan)
    touches: Vec<HandTouch>,
    touch_cd: f32,
    /// kotak 12 cm yang sudah punya titik rabaan (agar titik tidak menumpuk)
    touch_set: HashSet<(i32, i32, i32)>,
    /// cahaya diam yang sudah dihitung (tanda keadaan lampu/pintu, nilai per titik)
    light_cache: std::cell::RefCell<LightCache>,
    police: Police,
    /// pemain LAN yang telat bergabung: tewas (hanya menonton) sampai stage berikutnya
    spectate: bool,
    gear: shop::Gear,
}


impl Game {
    fn new(role: Role, n: usize) -> Game {
        Game::new_level(role, n, 1, 0)
    }

    /// Misi baru: level 1 memakai denah rancangan tangan, level berikutnya denah acak dari `seed`.
    fn new_level(role: Role, n: usize, level: u32, seed: u32) -> Game {
        if level <= 1 && seed == 0 {
            set_plan(Plan::classic());
        } else {
            plan_gen::generate(seed);
        }
        let world = World::new();
        let n = n.clamp(1, 10);
        // barang diletakkan di permukaan: meja, kasur, dudukan sofa, papan rak (tidak di lantai)
        // (lantai, posisi, tinggi permukaan, cocok untuk menyembunyikan kunci)
        let mut slots: Vec<(usize, Vec2, f32, bool)> = Vec::new();
        for &(f, tx, ty) in with_plan(|p| p.tables.clone()).iter() {
            if world.at(f, tx as i32, ty as i32) == b'T' {
                slots.push((f, tile_center(tx as i32, ty as i32), TABLE_H, false));
            }
        }
        for fu in &world.furn {
            let Some(sz) = fu.kind.surface() else { continue };
            if fu.has_tv() {
                continue;
            }
            let c = fu.center();
            let back = vec2(fu.back.0 as f32, fu.back.1 as f32);
            let along = vec2(back.y.abs(), back.x.abs());
            let front = match fu.kind {
                FKind::Sofa => 0.2,
                FKind::Shelf => 0.05,
                _ => 0.0,
            };
            for &o in fu.kind.slots() {
                slots.push((fu.floor, c + along * o - back * front, sz, fu.kind.hides_key()));
            }
        }
        let (front, hs, spawn_tiles) = with_plan(|p| (p.front, p.host_start, p.spawn.clone()));
        let door_in = tile_center(front.0 - 1, front.1);
        slots.retain(|&(f, p, _, _)| {
            if f == 0 {
                p.distance(door_in) >= 12.0
            } else {
                p.distance(tile_center(hs.1, hs.2)) >= 6.0
            }
        });
        for i in (1..slots.len()).rev() {
            let j = rand::gen_range(0usize, i + 1);
            slots.swap(i, j);
        }
        let mut items = Vec::new();
        for (k, &kind) in LOOT.iter().enumerate() {
            let yaw = rand::gen_range(0.0f32, 2.0 * PI);
            let fl = k % 2;
            if slots.is_empty() {
                // cadangan: denah yang sempit tidak boleh membuat game macet
                let (f, x, y) = random_free_tile(&world).unwrap_or((0, spawn_tiles[0].0, spawn_tiles[0].1));
                slots.push((f, tile_center(x, y), 0.0, false));
            }
            let idx = slots.iter().position(|t| t.0 == fl).unwrap_or(0);
            let (f, p, z, _) = slots.remove(idx);
            items.push(Item::new(kind, p, f, z, yaw));
        }
        let frames = place_frames(&world);
        let mut thieves = Vec::new();
        for i in 0..n {
            let (sx, sy) = spawn_tiles[i % spawn_tiles.len()];
            thieves.push(Thief {
                pos: tile_center(sx, sy),
                floor: 0,
                yaw: PI,
                hp: 100.0,
                alive: true,
                human: role == Role::Thief && i == 0,
                running: false,
                moving: false,
                noise_t: 0.0,
                grab_t: 0.0,
                vel: Vec2::ZERO,
                goal_t: 0.0,
                field: Vec::new(),
                bias: i,
                target: Vec2::ZERO,
                target_floor: 0,
                col: thief_color(i),
                anim: 0.0,
                gait: 0.0,
                dead_t: 0.0,
                carry: Carry::default(),
                pitch: 0.0,
                act_t: 0.0,
                stuck: 0.0,
                side: Vec2::ZERO,
                side_t: 0.0,
                mode: 0,
                chase: (usize::MAX, 0.0),
                skip: Vec::new(),
            });
        }
        let host = Host {
            pos: tile_center(hs.1, hs.2),
            floor: hs.0,
            yaw: rand::gen_range(0.0f32, 2.0 * PI),
            shells: 2,
            reload_t: 0.0,
            cd: 0.0,
            human: role == Role::Host,
            vel: Vec2::ZERO,
            flash: 0.0,
            feel: false,
            field: Vec::new(),
            goal_t: 0.0,
            sense_t: 0.0,
            wander: None,
            anim: 0.0,
            gait: 0.0,
            pitch: 0.0,
            kind: HostKind::for_stage(level, seed),
            p: Persona::default(),
        };
        let hk = HostKind::for_stage(level, seed);
        let msg = if role == Role::Host {
            match hk {
                HostKind::Hunter => "Dengarkan langkah mereka. Tembak siluet merah!".to_string(),
                HostKind::Warga => "Kamu Warga: klik = menelepon polisi (30 detik), klik lagi = kunci kamar.".to_string(),
                HostKind::Nenek => "Kamu Nenek: klik = ayunkan sapu. Jangan lupa tujuanmu!".to_string(),
                HostKind::Bob => "Kamu Bob: tidur, klik untuk bangun lalu berlari. Tabrak pencuri!".to_string(),
                HostKind::Dog => "Kamu Anjing: klik = keluar kandang. Kejar dan gigit pencuri!".to_string(),
                HostKind::Ghost => "Kamu Hantu: klik = muncul dan padamkan lampu. Sentuh pencuri!".to_string(),
                HostKind::Doll => "Kamu Boneka: hanya bisa bergerak saat tidak dilihat. Dekati pencuri!".to_string(),
            }
        } else {
            format!(
                "Misi {} ({}: {}). Bawa harta ke mobil di luar sampai kuota {} tercapai.",
                level,
                hk.name(),
                hk.blurb(),
                flow::quota_for(level)
            )
        };
        let mut g = Game {
            world,
            role,
            host,
            thieves,
            items,
            frames,
            shards: Vec::new(),
            noises: Vec::new(),
            loot: 0,
            state: State::Playing,
            msg,
            msg_t: 5.0,
            pitch: 0.0,
            sfx: Vec::new(),
            time: 0.0,
            kills: 0,
            end_t: 0.0,
            local: if role == Role::Host { 0 } else { 1 },
            inputs: [Input::default(); 11],
            events: Vec::new(),
            lamps: lamp_list(),
            level,
            seed,
            quota: flow::quota_for(level),
            banked: 0,
            front_open: false,
            front_anim: 0.0,
            front_cd: 0.0,
            car_on: false,
            car_t: 0.0,
            touches: Vec::new(),
            touch_cd: 0.0,
            touch_set: HashSet::new(),
            light_cache: Default::default(),
            police: Police::default(),
            spectate: false,
            gear: Default::default(),
        };
        g.setup_host();
        g
    }

    fn view_thief(&self) -> usize {
        let me = self.local.saturating_sub(1);
        if self.thieves.get(me).map_or(false, |t| t.alive) {
            me
        } else {
            self.thieves.iter().position(|t| t.alive).unwrap_or(0)
        }
    }
    fn listener(&self) -> (Vec2, f32) {
        if self.role == Role::Host {
            (self.host.pos, elev(self.host.pos, self.host.floor))
        } else {
            let t = &self.thieves[self.view_thief()];
            (t.pos, elev(t.pos, t.floor))
        }
    }
    fn listener_yaw(&self) -> f32 {
        if self.role == Role::Host {
            self.host.yaw
        } else {
            self.thieves[self.view_thief()].yaw
        }
    }
    fn sfx_at(&mut self, s: Sfx, pos: Vec2, floor: usize) {
        self.sfx_at_z(s, pos, floor, 0.0);
    }
    /// `z` = tinggi sumber suara di atas lantai (dipakai untuk serpihan kaca).
    fn sfx_at_z(&mut self, s: Sfx, pos: Vec2, floor: usize, z: f32) {
        self.sfx_at_zg(s, pos, floor, z, 1.0);
    }
    /// Seperti `sfx_at_z` dengan `gain` (0..1) untuk benturan lemah / keras.
    /// Suara dihitung sebagai di dunia nyata: makin jauh makin pelan, datang dari arah sumbernya
    /// (kiri/kanan), dan teredam bila terhalang dinding, pintu tertutup, atau beda lantai.
    fn sfx_at_zg(&mut self, s: Sfx, pos: Vec2, floor: usize, z: f32, gain: f32) {
        self.events.push((s, pos, floor, z, gain));
        if matches!(s, Sfx::Shatter) {
            self.spawn_shards(pos, floor, z);
        }
        let (lp, lz) = self.listener();
        let lf = floor_of_z(lz);
        let rel = pos - lp;
        let d = rel.length();
        let mut vol = (1.0 - d / 28.0).clamp(0.0, 1.0);
        vol = vol * vol * (3.0 - 2.0 * vol) * gain;
        let other_floor = (elev(pos, floor) - lz).abs() > 2.0;
        if other_floor {
            vol *= 0.45;
        }
        if self.role == Role::Host {
            vol = (vol * 1.3).min(1.0);
        }
        if matches!(s, Sfx::Lock | Sfx::Unlatch) {
            vol *= 0.8;
        }
        let ly = self.listener_yaw();
        let right = vec2(-ly.sin(), ly.cos());
        let pan = if d < 0.5 { 0.0 } else { (rel / d).dot(right) * (d / (d + 1.2)) };
        let pan = (pan * 2.0).round() / 2.0;
        let muf = d > 0.8
            && (other_floor || lf != floor || d > 15.0 || !los(&self.world, floor, lp, pos));
        if vol > 0.03 {
            self.sfx.push(Cue { s, vol, pan, muf });
        }
    }
    fn emit_noise(&mut self, pos: Vec2, floor: usize, kind: u8, yaw: f32) {
        self.emit_noise_z(pos, floor, kind, yaw, 0.0);
    }
    fn emit_noise_z(&mut self, pos: Vec2, floor: usize, kind: u8, yaw: f32, z: f32) {
        let life = match kind {
            0 => 2.6,
            1 => 4.0,
            2 => 5.0,
            4 => 3.5,
            5 | 6 => 3.0,
            _ => 6.0,
        };
        self.noises.push(Noise { pos, floor, age: 0.0, life, yaw, kind });
        let (nx, ny) = tile_of(pos);
        let sfx = match kind {
            0 => {
                if style_at(floor, nx, ny).tiled {
                    Sfx::StepTile
                } else {
                    Sfx::Step
                }
            }
            1 => Sfx::Crash,
            2 => Sfx::Shatter,
            4 => Sfx::Lock,
            5 => Sfx::DoorOpen,
            6 => Sfx::DoorShut,
            _ => Sfx::Frame,
        };
        self.sfx_at_z(sfx, pos, floor, z);
    }
    fn say(&mut self, s: &str, t: f32) {
        self.msg = s.to_string();
        self.msg_t = t;
    }

    fn update(&mut self, dt: f32, inp: &Input) {
        self.events.clear();
        self.tick_fx(dt);
        for t in self.thieves.iter_mut() {
            if !t.alive {
                t.dead_t += dt;
            }
        }
        if self.state != State::Playing {
            self.end_t += dt;
            return;
        }
        self.time += dt;
        self.msg_t -= dt;
        for n in self.noises.iter_mut() {
            n.age += dt;
        }
        self.noises.retain(|n| n.age < n.life);
        for it in self.items.iter_mut() {
            it.phase += dt;
        }
        self.inputs[self.local] = *inp;
        let host_inp = self.inputs[0];
        if self.gear.sleep_t <= 0.0 {
            self.update_host(dt, &host_inp);
        }
        self.update_gear(dt);
        for i in 0..self.thieves.len() {
            let thief_inp = self.inputs[i + 1];
            self.update_thief(i, dt, &thief_inp);
        }
        self.bots_watch_doll();
        self.update_police(dt);
        self.separate_bodies();
        self.update_props(dt);
        self.update_pickups(dt);
        self.update_flow(dt);
        self.loot = self.carried_loot();
        if self.role == Role::Host {
            self.update_touch(dt);
        }
        self.check_end();
    }

    // ---------------- tuan rumah

    /// Karakter tidak bisa saling menembus: yang bertumpuk didorong menjauh (tetap menghormati dinding).
    fn separate_bodies(&mut self) {
        const MIN_D: f32 = BODY_R * 2.0 - 0.02;
        for _ in 0..2 {
            let n = self.thieves.len() + 1;
            for a in 0..n {
                for b in (a + 1)..n {
                    let get = |g: &Game, i: usize| -> Option<(Vec2, usize)> {
                        if i == 0 {
                            if !g.host_solid() {
                                return None;
                            }
                            Some((g.host.pos, g.host.floor))
                        } else if g.thieves[i - 1].alive {
                            Some((g.thieves[i - 1].pos, g.thieves[i - 1].floor))
                        } else {
                            None
                        }
                    };
                    let (Some((pa, fa)), Some((pb, fb))) = (get(self, a), get(self, b)) else { continue };
                    let (za, zb) = (elev(pa, fa), elev(pb, fb));
                    if (za - zb).abs() > 1.0 {
                        continue;
                    }
                    let d = pb - pa;
                    let len = d.length();
                    if len >= MIN_D {
                        continue;
                    }
                    // dua bot yang berpapasan di celah pintu boleh saling lewat, supaya tidak saling mengunci
                    let bot = |i: usize| i > 0 && !self.thieves[i - 1].human;
                    let gap = |p: Vec2| {
                        let (x, y) = tile_of(p);
                        (-1..=1).any(|o| {
                            let v = tile_size(x, y + o).y < 0.5 && self.world.walkable(fa, x, y + o);
                            let h = tile_size(x + o, y).x < 0.5 && self.world.walkable(fa, x + o, y);
                            v || h || matches!(self.world.at(fa, x, y + o), b'P')
                        })
                    };
                    if bot(a) && bot(b) && (gap(pa) || gap(pb)) && self.thieves[a - 1].vel.dot(self.thieves[b - 1].vel) < 0.0 {
                        continue;
                    }
                    let nrm = if len > 1e-4 { d / len } else { vec2(1.0, 0.0) };
                    let push = (MIN_D - len) / 2.0 + 0.002;
                    let na = try_move(&self.world, za, pa, -nrm * push, BODY_R);
                    let nb = try_move(&self.world, zb, pb, nrm * push, BODY_R);
                    for (i, np) in [(a, na), (b, nb)] {
                        if i == 0 {
                            self.host.pos = np;
                            self.host.floor = floor_after(np, self.host.floor);
                        } else {
                            self.thieves[i - 1].pos = np;
                            self.thieves[i - 1].floor = floor_after(np, self.thieves[i - 1].floor);
                        }
                    }
                }
            }
        }
    }

    fn start_reload(&mut self) {
        if self.host.shells < 2 && self.host.reload_t <= 0.0 {
            self.host.reload_t = 3.0;
            let (p, f) = (self.host.pos, self.host.floor);
            self.sfx_at(Sfx::Reload, p, f);
        }
    }

    fn host_fire(&mut self) {
        if self.host.shells == 0 || self.host.reload_t > 0.0 || self.host.cd > 0.0 {
            return;
        }
        self.host.shells -= 1;
        self.host.cd = 0.8;
        self.host.flash = 0.15;
        if self.local == 0 {
            self.pitch = (self.pitch + 0.07).min(1.3);
        }
        let origin = self.host.pos;
        let floor = self.host.floor;
        let hz = elev(origin, floor);
        let dir = vec2(self.host.yaw.cos(), self.host.yaw.sin());
        self.sfx_at(Sfx::Shot, origin, floor);
        if self.host.shells == 0 {
            self.start_reload();
        }
        let mut killed = 0;
        let mut dead: Vec<usize> = Vec::new();
        for (ti, t) in self.thieves.iter_mut().enumerate() {
            if !t.alive || (elev(t.pos, t.floor) - hz).abs() > 1.8 {
                continue;
            }
            let to = t.pos - origin;
            let along = to.dot(dir);
            if along < 0.0 || along > 14.0 {
                continue;
            }
            let lat = (to - dir * along).length();
            if lat > 0.55 + along * 0.16 {
                continue;
            }
            if !los(&self.world, t.floor, origin, t.pos) {
                continue;
            }
            t.hp -= if along < 6.0 { 100.0 } else { 55.0 };
            if t.hp <= 0.0 {
                t.alive = false;
                killed += 1;
                dead.push(ti);
            }
        }
        // bawaan pencuri yang tertembak jatuh ke lantai (barang rapuh bisa pecah)
        for ti in dead {
            self.drop_all(ti);
        }
        self.shoot_props(origin, dir, hz);
        self.shoot_lamps(origin, dir, hz);
        if killed > 0 {
            self.kills += killed;
            let alive = self.thieves.iter().filter(|t| t.alive).count();
            let m = format!("Pencuri tertembak! Tersisa {}", alive);
            self.say(&m, 2.0);
        }
    }

    fn update_host(&mut self, dt: f32, inp: &Input) {
        if self.host.kind != HostKind::Hunter {
            self.update_host_kind(dt, inp);
            return;
        }
        let prev = self.host.pos;
        {
            let h = &mut self.host;
            h.cd = (h.cd - dt).max(0.0);
            h.flash = (h.flash - dt).max(0.0);
            if h.reload_t > 0.0 {
                h.reload_t -= dt;
                if h.reload_t <= 0.0 {
                    h.reload_t = 0.0;
                    h.shells = 2;
                }
            }
        }
        if self.host.human {
            self.host.yaw += inp.look.x;
            if self.local == 0 {
                self.pitch = (self.pitch + inp.look.y).clamp(-1.3, 1.3);
            }
            self.host.feel = inp.feel;
            let yaw = self.host.yaw;
            let fwd = vec2(yaw.cos(), yaw.sin());
            let right = vec2(-yaw.sin(), yaw.cos());
            let mut dir = fwd * inp.mv.y + right * inp.mv.x;
            if dir.length() > 1.0 {
                dir = dir.normalize();
            }
            let sp = if inp.feel { 1.3 } else { 2.7 };
            let h = &mut self.host;
            let z = elev(h.pos, h.floor);
            let np = try_move(&self.world, z, h.pos, dir * sp * dt, BODY_R);
            h.anim += (np - h.pos).length();
            h.pos = np;
            h.floor = floor_after(np, h.floor);
            if inp.feel {
                self.hand_nudge(dt);
            }
            if inp.interact {
                let (p, f, y) = (self.host.pos, self.host.floor, self.host.yaw);
                self.use_door(p, f, y);
            }
            if inp.fire {
                self.host_fire();
            }
            if inp.reload {
                self.start_reload();
            }
        } else {
            self.bot_host(dt);
        }
        if self.host.shells == 0 && self.host.reload_t <= 0.0 {
            self.start_reload();
        }
        let moved = (self.host.pos - prev).length();
        self.host.vel = (self.host.pos - prev) / dt.max(1e-4);
        let tg = if moved > 0.4 * dt { 1.0 } else { 0.0 };
        self.host.gait += (tg - self.host.gait) * (dt * 8.0).min(1.0);
    }

    fn bot_host(&mut self, dt: f32) {
        let (hp0, hf0) = (self.host.pos, self.host.floor);
        self.auto_open(hp0, hf0);
        let hpos = self.host.pos;
        let hf = self.host.floor;
        let mut best: Option<usize> = None;
        let mut bs = f32::MAX;
        for (i, n) in self.noises.iter().enumerate() {
            let pen = if (elev(n.pos, n.floor) - elev(hpos, hf)).abs() > 2.0 { 6.0 } else { 0.0 };
            let s = n.age * 1.5 + (n.pos - hpos).length() * 0.1 + pen;
            if s < bs {
                bs = s;
                best = Some(i);
            }
        }
        // indra: langkah kaki dan orang tepat di depan menarik perhatian tuan rumah
        let senses = self.host_senses();
        let sensed = senses
            .iter()
            .map(|&(i, s)| (i, s, (self.thieves[i].pos - hpos).length()))
            .min_by(|a, b| a.2.partial_cmp(&b.2).unwrap());
        self.host.goal_t -= dt;
        if self.host.goal_t <= 0.0 {
            self.host.goal_t = 0.5;
            let mut goal: Option<(usize, i32, i32)> = None;
            if let Some((i, _, _)) = sensed {
                let (x, y) = tile_of(self.thieves[i].pos);
                goal = Some((self.thieves[i].floor, x, y));
            }
            if goal.is_some() {
            } else if let Some(i) = best {
                let n = &self.noises[i];
                let (x, y) = tile_of(n.pos);
                if !self.world.tall(n.floor, x, y) {
                    goal = Some((n.floor, x, y));
                }
            }
            if goal.is_none() {
                let reached = match self.host.wander {
                    Some((f, x, y)) => f == hf && (tile_center(x, y) - hpos).length() < 1.2,
                    None => true,
                };
                if reached {
                    self.host.wander = random_free_tile(&self.world);
                }
                goal = self.host.wander;
            }
            if let Some((f, x, y)) = goal {
                self.host.field = dist_field(&self.world, f, x, y);
            }
        }
        let (tx, ty) = tile_of(hpos);
        if let Some((_, nx, ny)) = next_step(&self.world, &self.host.field, hf, tx, ty) {
            let d = tile_center(nx, ny) - hpos;
            if d.length() > 0.05 {
                let dir = d.normalize();
                self.host.yaw = turn_toward(self.host.yaw, dir.y.atan2(dir.x), dt * 8.0);
                let z = elev(hpos, hf);
                let np = try_move(&self.world, z, hpos, dir * 2.5 * dt, BODY_R);
                self.host.anim += (np - hpos).length();
                self.host.pos = np;
                self.host.floor = floor_after(np, hf);
            }
        }
        // membidik suara segar / pencuri yang menabrak
        if self.host.reload_t <= 0.0 && self.host.shells > 0 {
            let hpos = self.host.pos;
            let mut tgt: Option<Vec2> = None;
            for n in &self.noises {
                if n.floor == hf && n.age < 1.2 {
                    let d = (n.pos - hpos).length();
                    if d < 9.0 && d > 0.5 && los(&self.world, hf, hpos, n.pos) {
                        tgt = Some(n.pos);
                        break;
                    }
                }
            }
            for t in &self.thieves {
                if t.alive && t.floor == hf && (t.pos - hpos).length() < 1.6 {
                    tgt = Some(t.pos);
                }
            }
            // orang yang terasa tepat di depan: bidik setelah sempat mendeteksi sebentar
            match sensed {
                Some((i, Sense::Front, _)) | Some((i, Sense::Near, _)) => {
                    self.host.sense_t += dt;
                    if self.host.sense_t > 0.7 {
                        tgt = Some(self.thieves[i].pos);
                    }
                }
                _ => self.host.sense_t = 0.0,
            }
            if let Some(p) = tgt {
                let d = p - hpos;
                let want = d.y.atan2(d.x);
                self.host.yaw = turn_toward(self.host.yaw, want, dt * 7.0);
                let diff = ((want - self.host.yaw + PI).rem_euclid(2.0 * PI) - PI).abs();
                if diff < 0.1 {
                    self.host_fire();
                }
            }
        }
        if self.host.shells < 2 && self.host.reload_t <= 0.0 && self.noises.is_empty() {
            self.start_reload();
        }
    }

    // ---------------- pencuri

    fn bot_thief_dir(&mut self, i: usize, dt: f32) -> (Vec2, bool) {
        let pos = self.thieves[i].pos;
        let fl = self.thieves[i].floor;
        let out = outside(pos);
        let front = with_plan(|p| p.front);
        let door_in = tile_center(front.0 - 1, front.1);
        let door_out = vec2(map_w() + 1.2, door_y());
        let car_side = car_pos() - vec2(1.9, 0.0);
        if self.police.active() {
            if let Some(d) = self.flee_from_cops(pos, fl) {
                return (d, true);
            }
        }
        // mobil siap dan bot dekat mobil: nyalakan
        if self.banked >= self.quota && !self.car_on && (pos - car_pos()).length() < CAR_REACH + 1.0 {
            self.try_start_car(i);
        }
        self.thieves[i].goal_t -= dt;
        if self.thieves[i].goal_t <= 0.0 {
            self.thieves[i].goal_t = 0.7;
            let bias = self.thieves[i].bias;
            let carry = self.thieves[i].carry;
            let carried: u32 = carry.slot.iter().flatten().map(|&k| self.items[k].kind.value()).sum::<u32>() / if carry.two { 2 } else { 1 };
            let carried = if carry.two { self.items[carry.slot[0].unwrap_or(0)].kind.value() } else { carried };
            let need = self.quota.saturating_sub(self.banked);
            let mut cands: Vec<(f32, usize, i32, i32, Vec2, usize)> = Vec::new();
            for (k, it) in self.items.iter().enumerate() {
                if it.taken || it.broken || it.used || !self.bot_wants(i, it.kind) || self.thieves[i].skip.contains(&k) {
                    continue;
                }
                let floor_pen = if it.floor != fl { 10.0 } else { 0.0 };
                let jitter = ((bias * 7 + k * 13) % 6) as f32;
                let mut s = (it.pos - pos).length() + floor_pen + jitter;
                if s > 40.0 {
                    continue;
                }
                s -= it.kind.value() as f32 * 0.0012;
                let (x, y) = tile_of(it.pos);
                cands.push((s, it.floor, x, y, it.pos, k));
            }
            // ambil sasaran terbaik yang benar-benar ada jalannya (barang di balik perabot bisa tak terjangkau)
            cands.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let (bx, by) = tile_of(pos);
            let free = !is_stair(bx, by) && self.world.walkable(fl, bx, by);
            let best = cands.into_iter().find(|c| !free || dist_field(&self.world, c.1, c.2, c.3)[nid(fl, bx, by)] >= 0);
            let n = carry.count();
            let mode = if self.car_on {
                2
            } else if n > 0 && (carried >= need || best.is_none() || !self.can_take_kind(i, Kind::Clock)) {
                1
            } else if n == 0 && self.banked >= self.quota {
                2
            } else if best.is_none() {
                if n > 0 { 1 } else { 2 }
            } else {
                0
            };
            self.thieves[i].mode = mode;
            // sudah lama di dekat sasaran tapi tak terambil (terhalang perabot): cari yang lain
            match best {
                Some((_, f, _, _, p, k)) if mode == 0 => {
                    let t = &mut self.thieves[i];
                    if t.chase.0 != k {
                        t.chase = (k, 0.0);
                    } else if f == fl && (p - pos).length() < 3.0 {
                        t.chase.1 += 0.7;
                        if t.chase.1 > 6.0 {
                            t.skip.push(k);
                        }
                    }
                }
                None => self.thieves[i].skip.clear(),
                _ => {}
            }
            let (gf, gx, gy, gp) = match (mode, best) {
                (0, Some((_, f, x, y, p, _))) => (f, x, y, p),
                _ => (0usize, front.0 - 1, front.1, door_in),
            };
            self.thieves[i].target = gp;
            self.thieves[i].target_floor = gf;
            self.thieves[i].field = dist_field(&self.world, gf, gx, gy);
        }
        let run = self.host.floor == fl && !out && (self.host.pos - pos).length() < 9.0;
        let mode = self.thieves[i].mode;
        let mut dir = Vec2::ZERO;
        // ---- bos sedang pergi: jangan menunggu di halaman, sembunyi dulu di dalam
        if mode != 0 && !self.boss_here() {
            return if out { ((front_center() - pos).normalize_or_zero(), true) } else { (Vec2::ZERO, false) };
        }
        // ---- di halaman: langsung ke mobil, atau kembali ke pintu depan untuk mengambil harta lagi
        if out {
            let goal = if mode == 0 { if pos.x > door_out.x + 0.3 { door_out } else { front_center() } } else { car_side };
            if mode != 0 && (pos - car_side).length() < 0.7 {
                return (Vec2::ZERO, false);
            }
            return ((goal - pos).normalize_or_zero(), false);
        }
        // ---- di dalam, menuju mobil: lewat pintu depan (dibuka dulu bila tertutup)
        if mode != 0 && fl == 0 && (pos - door_in).length() < 1.6 {
            if !self.front_is_open() {
                if self.front_cd <= 0.0 {
                    self.front_cd = 1.0;
                    self.toggle_front();
                }
                return (Vec2::ZERO, false);
            }
            return ((door_out - pos).normalize_or_zero(), run);
        }
        // ---- di dalam, mengambil harta di dekat pintu depan yang tertutup tidak perlu membuka pintu
        let tgt = self.thieves[i].target;
        let tf = self.thieves[i].target_floor;
        if tf == fl
            && !is_stair(tile_of(pos).0, tile_of(pos).1)
            && (tgt - pos).length() < 3.0
            && los(&self.world, fl, pos, tgt)
        {
            dir = (tgt - pos).normalize_or_zero();
        } else {
            let (tx, ty) = tile_of(pos);
            if let Some((_, nx, ny)) = next_step(&self.world, &self.thieves[i].field, fl, tx, ty) {
                let c = tile_center(nx, ny);
                let sz = tile_size(nx, ny);
                let mut goal = c;
                // celah di dinding tipis (pintu, lengkung): sejajarkan dulu dengan celah supaya tidak menyangkut di kusen
                let wall = |x: i32, y: i32| matches!(self.world.at(fl, x, y), b'#' | b'X');
                if sz.y < 0.5 && wall(nx - 1, ny) && wall(nx + 1, ny) && (pos.x - c.x).abs() > 0.2 {
                    goal = vec2(c.x, pos.y);
                } else if sz.x < 0.5 && wall(nx, ny - 1) && wall(nx, ny + 1) && (pos.y - c.y).abs() > 0.2 {
                    goal = vec2(pos.x, c.y);
                }
                dir = (goal - pos).normalize_or_zero();
            } else if tf == fl && !is_stair(tx, ty) && (tgt - pos).length() < 4.5 {
                // sudah di petak sebelah meja: dekati barangnya langsung
                dir = (tgt - pos).normalize_or_zero();
            } else if !is_stair(tx, ty) && !self.world.walkable(fl, tx, ty) {
                // berdiri di petak perabot (sebagian bebas): keluar ke petak jalan terdekat
                let field = &self.thieves[i].field;
                let mut best: Option<(i32, Vec2)> = None;
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (tx + dx, ty + dy);
                    if is_stair(nx, ny) || !self.world.walkable(fl, nx, ny) {
                        continue;
                    }
                    let dv = field.get(nid(fl, nx, ny)).copied().filter(|d| *d >= 0).unwrap_or(9999);
                    if best.map_or(true, |b| dv < b.0) {
                        best = Some((dv, tile_center(nx, ny)));
                    }
                }
                if let Some((_, c)) = best {
                    dir = (c - pos).normalize_or_zero();
                }
            }
        }
        (dir, run)
    }

    fn update_thief(&mut self, i: usize, dt: f32, inp: &Input) {
        if !self.thieves[i].alive {
            return;
        }
        self.thieves[i].act_t = (self.thieves[i].act_t - dt).max(0.0);
        self.front_cd = (self.front_cd - dt / self.thieves.len().max(1) as f32).max(0.0);
        let human = self.thieves[i].human;
        let dir;
        let run;
        if human {
            self.thieves[i].yaw += inp.look.x;
            if self.local == i + 1 {
                self.pitch = (self.pitch + inp.look.y).clamp(-1.3, 1.3);
            }
            let yaw = self.thieves[i].yaw;
            let fwd = vec2(yaw.cos(), yaw.sin());
            let right = vec2(-yaw.sin(), yaw.cos());
            let mut d = fwd * inp.mv.y + right * inp.mv.x;
            if d.length() > 1.0 {
                d = d.normalize();
            }
            dir = d;
            run = inp.run;
            if self.local == i + 1 {
                self.thieves[i].pitch = self.pitch;
            }
            // satu tombol tangan: ambil barang atau buka/tutup pintu, sesuai yang dibidik crosshair
            if inp.fire || inp.interact {
                self.hand_action(i);
            }
            if inp.drop {
                self.drop_item(i);
            }
            if inp.swap {
                self.swap_slot(i);
            }
        } else {
            let (p, f) = (self.thieves[i].pos, self.thieves[i].floor);
            self.auto_open(p, f);
            let (d, r) = self.bot_thief_dir(i, dt);
            if d.length() > 0.01 {
                let y = self.thieves[i].yaw;
                self.thieves[i].yaw = turn_toward(y, d.y.atan2(d.x), dt * 8.0);
            }
            dir = d;
            run = r;
        }
        // kedua tangan memegang barang besar: tidak bisa berlari; makin berat makin lambat
        let run = run && !self.thieves[i].carry.two;
        let sp = (if run { 4.4 } else { 2.3 }) * self.carry_speed(i);
        let world = &self.world;
        let t = &mut self.thieves[i];
        let z = elev(t.pos, t.floor);
        // bot yang terhalang (misalnya ujung daun pintu yang terbuka) berjalan menyamping beberapa saat lalu lanjut,
        // seperti orang yang memutari penghalang
        let mut mv = dir;
        if !human && t.side_t > 0.0 {
            mv = t.side;
            t.side_t -= dt;
        }
        BOT_GHOST.with(|g| g.set(!human));
        let mut np = try_move(world, z, t.pos, mv * sp * dt, BODY_R);
        if !human && dir.length() > 0.01 && (np - t.pos).length() < sp * dt * 0.2 {
            t.side_t = 0.0;
            for ang in [1.2f32, -1.2, 1.57, -1.57, 2.4, -2.4] {
                let (sn, cs) = ang.sin_cos();
                let d2 = vec2(dir.x * cs - dir.y * sn, dir.x * sn + dir.y * cs);
                let q = try_move(world, z, t.pos, d2 * sp * dt, BODY_R);
                if (q - t.pos).length() > sp * dt * 0.5 {
                    np = q;
                    t.side = d2;
                    t.side_t = 0.7;
                    break;
                }
            }
        }
        BOT_GHOST.with(|g| g.set(false));
        let moved = (np - t.pos).length();
        if !human {
            if dir.length() > 0.01 && moved < sp * dt * 0.3 {
                t.stuck += dt;
            } else {
                t.stuck = (t.stuck - dt * 2.0).max(0.0);
            }
        }
        t.vel = (np - t.pos) / dt.max(1e-4);
        t.pos = np;
        t.floor = floor_after(np, t.floor);
        t.moving = moved > 0.01;
        t.running = run && t.moving;
        let tg = if !t.moving { 0.0 } else if t.running { 2.0 } else { 1.0 };
        t.gait += (tg - t.gait) * (dt * 8.0).min(1.0);
        t.anim += moved;
        let mut emit = false;
        if t.running {
            t.noise_t -= dt;
            if t.noise_t <= 0.0 {
                t.noise_t = 0.5;
                emit = true;
            }
        } else {
            t.noise_t = 0.1;
        }
        let (p, f) = (t.pos, t.floor);
        let yw = t.yaw;
        if !human && self.thieves[i].stuck > 0.8 {
            // terjepit daun pintu yang terbuka ke arahnya: tutup pintu itu, nanti dibuka lagi dari sisi yang benar
            self.thieves[i].stuck = 0.0;
            for d in self.world.doors.iter_mut() {
                if d.floor == f && d.target > 0.5 && (tile_center(d.x, d.y) - p).length() < 2.5 {
                    d.target = 0.0;
                }
            }
        }
        if emit && self.step_audible(i) {
            self.emit_noise(p, f, 0, yw);
        }
    }

    fn check_end(&mut self) {
        if self.thieves.iter().all(|t| !t.alive) && self.state == State::Playing {
            self.state = State::HostWin;
        }
    }

    // ---------------- render

    fn render(&self, mobile: bool, ts: &Touchy) {
        let w = screen_width();
        let h = screen_height();
        let host_view = self.role == Role::Host;
        let (vpos, vf, yaw) = if host_view {
            (self.host.pos, self.host.floor, self.host.yaw)
        } else {
            let t = &self.thieves[self.view_thief()];
            (t.pos, t.floor, t.yaw)
        };
        let (h_anim, h_gait) = if host_view {
            (self.host.anim, self.host.gait)
        } else {
            let t = &self.thieves[self.view_thief()];
            (t.anim, t.gait)
        };
        let vz = elev(vpos, vf);
        let bob = (h_anim * 8.0).cos().abs() * 0.035 * h_gait.clamp(0.0, 2.0);
        let eye = match self.host.kind {
            HostKind::Dog => 0.95,
            HostKind::Doll => 0.6,
            _ => HOST_EYE,
        };
        let cam_y = vz + if host_view { eye } else { 1.5 } + bob;
        let cam_pos = vec3(vpos.x, cam_y, vpos.y);
        let front = vec3(
            yaw.cos() * self.pitch.cos(),
            self.pitch.sin(),
            yaw.sin() * self.pitch.cos(),
        );
        let blind = host_view && self.host.kind == HostKind::Hunter;
        clear_background(if blind {
            Color::new(0.0, 0.0, 0.015, 1.0)
        } else {
            // langit malam
            Color::new(0.025, 0.04, 0.10, 1.0)
        });
        set_camera(&Camera3D {
            position: cam_pos,
            target: cam_pos + front,
            up: vec3(0.0, 1.0, 0.0),
            fovy: 1.2,
            ..Default::default()
        });
        if blind {
            self.draw_dark(vz);
        } else {
            self.draw_lit(cam_pos, vz, View::new(cam_pos, front, 1.2, w / h.max(1.0)));
        }
        // anjing, hantu, dan boneka tidak memegang senapan
        if !(host_view && matches!(self.host.kind, HostKind::Dog | HostKind::Ghost | HostKind::Doll)) {
            self.draw_viewmodel(cam_pos, front, host_view);
        }
        flush();
        set_default_camera();
        self.draw_hud(w, h, mobile, ts, floor_of_z(vz));
    }

    /// Anak tangga (3 petak, 15 anak tangga) dari lantai 1 naik ke timur sampai lantai 2.
    fn draw_stairs(&self, cam: Vec3, wires: bool, tint: Color) {
        let (sx0, sx1) = (xs(stair_x0() as usize), xs(stair_x1() as usize + 1));
        let (sy0, sy1) = (ys(stair_y() as usize), ys(stair_y() as usize + 1));
        let ctr_x = (sx0 + sx1) / 2.0;
        let cy = (sy0 + sy1) / 2.0;
        if wires && ((ctr_x - cam.x).powi(2) + (cy - cam.z).powi(2)).sqrt() > 3.0 {
            return;
        }
        let tx = tex::textures();
        let n = 15;
        let xs = sx0;
        let run = (sx1 - sx0) / n as f32;
        for i in 0..n {
            let top = FLOOR_H * (i as f32 + 1.0) / n as f32;
            let p = vec3(xs + run * (i as f32 + 0.5), top / 2.0, cy);
            let sz = vec3(run, top, sy1 - sy0);
            if wires {
                if i % 3 == 2 {
                    draw_cube_wires(p, sz, tint);
                }
            } else {
                // terang anak tangga: lampu lantai 1 dan lantai 2 sama-sama bisa menyinari
                let pt = vec3(p.x, top, p.z);
                let v2 = vec2(p.x, p.z);
                let d = self.fog_at(pt, 0, v2, cam).min(self.fog_at(pt, 1, v2, cam));
                let k = if i % 2 == 0 { 1.0 } else { 0.88 };
                let c = Color::new(tint.r * k, tint.g * k, tint.b * k, 1.0);
                cube(p, sz, tx.as_ref().map(|t| &t.grain), shade(c, d));
            }
        }
        if !wires {
            // pegangan tangga di sisi utara + pagar lubang di lantai 2
            let rail = shade(Color::new(0.35, 0.2, 0.08, 1.0), 6.0);
            // denah yang dicerminkan menaruh tangga menempel dinding utara
            let flip = stair_y() == 1;
            let (y0, y1) = if flip { (sy1 - 0.05, sy0) } else { (sy0 + 0.05, sy1) };
            let xe = sx1;
            limb(vec3(xs, 0.95, y0), vec3(xe, FLOOR_H + 0.95, y0), 0.07, rail, true);
            limb(vec3(xs, FLOOR_H + 0.95, y0), vec3(xe, FLOOR_H + 0.95, y0), 0.07, rail, true);
            limb(vec3(xs, FLOOR_H + 0.95, y0), vec3(xs, FLOOR_H + 0.95, y1), 0.07, rail, true);
            for k in 0..4 {
                let x = xs + k as f32 * (xe - xs) / 3.0;
                limb(vec3(x, FLOOR_H, y0), vec3(x, FLOOR_H + 0.95, y0), 0.05, rail, true);
            }
            limb(vec3(xs, FLOOR_H, y1), vec3(xs, FLOOR_H + 0.95, y1), 0.05, rail, true);
        }
    }

    fn draw_lit(&self, cam: Vec3, vz: f32, view: View) {
        // lantai lain tetap digambar bila dekat lubang tangga (tidak lenyap saat naik/turun)
        let mut floors = floors_for(vz);
        let cur_f = floors[0];
        let out = outside(vec2(cam.x, cam.z));
        if floors.len() == 1 {
            let sc = vec2((xs(stair_x0() as usize) + xs(stair_x1() as usize + 1)) / 2.0, (ys(stair_y() as usize) + ys(stair_y() as usize + 1)) / 2.0);
            if out || sc.distance(vec2(cam.x, cam.z)) < 16.0 {
                floors.push(1 - cur_f);
            }
        }
        NEAR_LAMPS.with(|l| {
            let mut l = l.borrow_mut();
            l.clear();
            for lamp in &self.lamps {
                if lamp.on && !self.blackout() && floors.contains(&lamp.floor) {
                    let lp = vec3(lamp.pos.x, lamp.floor as f32 * FLOOR_H + lamp.z(), lamp.pos.y);
                    if (lp - cam).length() < 20.0 {
                        l.push(lp);
                    }
                }
            }
        });
        let tx = tex::textures();
        let tp = tx.as_ref().map(|t| &t.plaster);
        let tg_ = tx.as_ref().map(|t| &t.grain);
        // pemandangan luar (langit, bulan, pohon) terlihat lewat jendela
        self.refresh_lights();
        self.draw_exterior(cam, view);
        self.draw_car(cam);
        self.draw_front_door(cam);
        for &vf in &floors {
            let base = vf as f32 * FLOOR_H;
            for y in 0..MH as i32 {
                for x in 0..MW as i32 {
                    // dari halaman, lantai lain cukup tembok luarnya
                    if out && vf != cur_f && x > 0 && y > 0 && x < MW as i32 - 1 && y < MH as i32 - 1 {
                        continue;
                    }
                    let c = self.world.at(vf, x, y);
                    let ctr = tile_center(x, y);
                    let sz = tile_size(x, y);
                    let radius = 0.5 * (sz.x * sz.x + sz.y * sz.y + FLOOR_H * FLOOR_H).sqrt();
                    if !view.sees(vec3(ctr.x, base + FLOOR_H / 2.0, ctr.y), radius) {
                        continue;
                    }
                    let hole = is_stair(x, y);
                    match c {
                        b'#' => {
                            self.draw_wall(vf, x, y, cam, tx.as_deref());
                        }
                        b'X' => {
                            let fg = self.wall_fog(vf, ctr, 1.5, cam);
                            let p = vec3(ctr.x, base + FLOOR_H / 2.0, ctr.y);
                            let s = vec3(tile_size(x, y).x, FLOOR_H, tile_size(x, y).y);
                            let col = Color::new(0.38, 0.2, 0.08, 1.0);
                            cube(p, s, tg_, shade(col, fg));
                        }
                        _ => {
                            // lantai dan langit-langit (tidak digambar di atas lubang tangga)
                            let st = style_at(vf, x, y);
                            let (x0, x1, z0, z1) = (ctr.x - sz.x / 2.0, ctr.x + sz.x / 2.0, ctr.y - sz.y / 2.0, ctr.y + sz.y / 2.0);
                            // sudut yang menempel dinding sedikit lebih gelap
                            let solid = |dx: i32, dy: i32| self.world.at(vf, x + dx, y + dy) == b'#';
                            let (w0, w1, n0, n1) = (solid(-1, 0), solid(1, 0), solid(0, -1), solid(0, 1));
                            let edge = |d: f32| 1.0 - 0.24 * (-d / 0.35).exp();
                            let ao = |a: f32, b: f32| {
                                let mut k = 1.0;
                                if w0 { k *= edge(a * sz.x); }
                                if w1 { k *= edge((1.0 - a) * sz.x); }
                                if n0 { k *= edge(b * sz.y); }
                                if n1 { k *= edge((1.0 - b) * sz.y); }
                                k
                            };
                            if !hole {
                                let ftex = if st.tiled {
                                    tx.as_ref().map(|t| &t.tiles)
                                } else {
                                    tx.as_ref().map(|t| &t.planks[((x * 7 + y * 13) % 3) as usize])
                                };
                                let y0 = base + 0.001;
                                self.lit_face(vf, vec3(x0, y0, z0), vec3(sz.x, 0.0, 0.0), vec3(0.0, 0.0, sz.y), Vec2::ZERO, st.floor_a, ftex, cam, &ao);
                            }
                            if !hole || vf == 1 {
                                let y1 = base + WALL_H;
                                self.lit_face(vf, vec3(x0, y1, z0), vec3(sz.x, 0.0, 0.0), vec3(0.0, 0.0, sz.y), Vec2::ZERO, Color::new(0.80, 0.78, 0.74, 1.0), tp, cam, &ao);
                            }
                            // tepi lubang tangga: tutup celah antara plafon dan lantai atas
                            if vf == 0 && !hole && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| is_stair(x + dx, y + dy)) {
                                cube(vec3(ctr.x, (WALL_H + FLOOR_H) / 2.0, ctr.y), vec3(sz.x, FLOOR_H - WALL_H - 0.01, sz.y), None, Color::new(0.08, 0.07, 0.06, 1.0));
                            }
                            if c == b'P' {
                                if let Some(i) = self.world.door_idx(vf, x, y) {
                                    let dg = self.wall_fog(vf, ctr, 1.3, cam);
                                    draw_door(&self.world.doors[i], dg, tx.as_deref());
                                    self.draw_door_wall(vf, x, y, cam, tp);
                                }
                            }
                            if c == b'T' {
                                let tg = self.fog_at(vec3(ctr.x, base + TABLE_H, ctr.y), vf, ctr, cam);
                                let p = vec3(ctr.x, base + TABLE_H / 2.0, ctr.y);
                                let s = vec3(1.5, TABLE_H, 1.5);
                                cube(p, s, tg_, shade(Color::new(0.40, 0.28, 0.18, 1.0), tg));
                            }
                        }
                    }
                }
            }
        }
        if out {
            // atap, supaya rumah tidak menganga dilihat dari halaman
            let (mw, md) = (map_w(), map_d());
            cube(vec3(mw / 2.0, FLOORS as f32 * FLOOR_H + 0.12, md / 2.0), vec3(mw + 0.6, 0.24, md + 0.6), None, Color::new(0.09, 0.07, 0.07, 1.0));
        }
        for &vf in &floors {
            self.draw_rugs(vf, cam);
        }
        // tangga (fisik) selalu digambar satu kali
        self.draw_stairs(cam, false, Color::new(0.52, 0.38, 0.27, 1.0));
        // lampu gantung
        for l in &self.lamps {
            if !floors.contains(&l.floor) || !view.sees(vec3(l.pos.x, l.floor as f32 * FLOOR_H + 2.4, l.pos.y), 1.2) {
                continue;
            }
            let mut l = *l;
            l.on &= !self.blackout();
            draw_lamp(&l, self.time);
        }
        // perabot
        for fu in &self.world.furn {
            let fz = fu.floor as f32 * FLOOR_H;
            let ctr = fu.center();
            if !floors.contains(&fu.floor) || !view.sees(vec3(ctr.x, fz + 1.0, ctr.y), 1.7) {
                continue;
            }
            let h = fu.kind.dims().2;
            let fg = self.fog_at(vec3(ctr.x, fz + h * 0.5, ctr.y), fu.floor, fu.front(), cam);
            draw_furn(fu, fg, tx.as_deref());
        }
        // bingkai foto
        for fr in &self.frames {
            let fz = elev(fr.pos, fr.floor);
            if !floors.contains(&floor_of_z(fz)) || !view.sees(vec3(fr.pos.x, fz + 1.0, fr.pos.y), 1.2) {
                continue;
            }
            let fg = self.fog_at(vec3(fr.pos.x, fz + 1.5, fr.pos.y), fr.floor, fr.pos, cam);
            draw_frame(fr, fg);
        }
        // barang
        for it in &self.items {
            if it.taken || it.broken || !floors.contains(&floor_of_z(it.world_z())) || !view.sees(vec3(it.pos.x, it.world_z() + 0.2, it.pos.y), 0.7) {
                continue;
            }
            let fg = self.fog_at(vec3(it.pos.x, it.world_z() + 0.2, it.pos.y), it.floor, it.pos, cam);
            draw_item(it, fg);
        }
        // serpihan pecahan
        for sh in &self.shards {
            if view.sees(sh.p, 0.3) && (sh.p.y - cam.y).abs() < 4.0 {
                let sf = if sh.p.y > FLOOR_H - 0.2 { 1 } else { 0 };
                let fg = self.fog_at(sh.p, sf, vec2(sh.p.x, sh.p.z), cam);
                draw_shard(sh, fg);
            }
        }
        self.draw_cops(cam, &floors, &view);
        // orang
        for (i, t) in self.thieves.iter().enumerate() {
            let tz = elev(t.pos, t.floor);
            if !floors.contains(&floor_of_z(tz)) {
                continue;
            }
            if self.role == Role::Thief && i == self.view_thief() {
                continue;
            }
            if !view.sees(vec3(t.pos.x, tz + 1.0, t.pos.y), 1.3) {
                continue;
            }
            let d = self.fog_at(vec3(t.pos.x, tz + 1.0, t.pos.y), t.floor, t.pos, cam);
            let look = Look {
                skin: Color::new(0.85, 0.68, 0.55, 1.0),
                shirt: t.col,
                pants: Color::new(0.14, 0.14, 0.2, 1.0),
                accent: Color::new(0.07, 0.07, 0.07, 1.0),
                thief: true,
                host: false,
            };
            let pose = Pose {
                yaw: t.yaw,
                phase: t.anim * 4.0,
                gait: if t.alive { t.gait } else { 0.0 },
                death: if t.alive { 0.0 } else { (t.dead_t * 2.5).min(1.0) },
                recoil: 0.0,
                reload: 0.0,
                time: self.time,
                hold: [
                    t.carry.slot[0].filter(|_| t.alive).map(|k| self.items[k].kind),
                    t.carry.slot[1].filter(|_| t.alive).map(|k| self.items[k].kind),
                ],
                two: t.carry.two,
                prop: 0,
            };
            draw_human(vec3(t.pos.x, tz, t.pos.y), &look, &pose, d, 1.0, true, false);
        }
        let hs = &self.host;
        // rumah anjing selalu ada di tempatnya
        if hs.kind == HostKind::Dog {
            let k = hs.p.bed;
            let kz = hs.p.bed_floor as f32 * FLOOR_H;
            if floors.contains(&hs.p.bed_floor) && view.sees(vec3(k.x, kz + 0.6, k.y), 1.3) {
                draw_kennel(vec3(k.x, kz, k.y), hs.p.bed_yaw, self.fog_at(vec3(k.x, kz + 0.8, k.y), hs.p.bed_floor, k, cam));
            }
        }
        let hz = elev(hs.pos, hs.floor);
        // tubuh sendiri tidak digambar di POV tuan rumah
        if self.role != Role::Host && !hs.p.hidden && floors.contains(&floor_of_z(hz)) && view.sees(vec3(hs.pos.x, hz + 1.1, hs.pos.y), 2.0) {
            let d = self.fog_at(vec3(hs.pos.x, hz + 1.2, hs.pos.y), hs.floor, hs.pos, cam);
            let feet = vec3(hs.pos.x, hz, hs.pos.y);
            match hs.kind {
                HostKind::Bob if hs.p.asleep => return draw_bob_asleep(feet, hs.yaw, d, self.time),
                HostKind::Bob => return draw_bob(feet, hs.yaw, hs.anim * 2.6, hs.gait, d),
                HostKind::Dog => return draw_dog(feet, hs.yaw, hs.anim * 4.0, hs.gait, d),
                HostKind::Ghost => return draw_ghost(feet, hs.yaw, self.time),
                HostKind::Doll => return draw_doll(feet, hs.yaw, hs.anim * 4.0, hs.p.frozen, d.min(9.0)),
                _ => {}
            }
            let skin = Color::new(0.93, 0.7, 0.58, 1.0);
            let look = match hs.kind {
                HostKind::Hunter => Look { skin, shirt: Color::new(0.75, 0.2, 0.12, 1.0), pants: Color::new(0.16, 0.2, 0.38, 1.0), accent: Color::new(0.72, 0.72, 0.72, 1.0), thief: false, host: true },
                HostKind::Warga => Look { skin, shirt: Color::new(0.3, 0.62, 0.45, 1.0), pants: Color::new(0.25, 0.3, 0.52, 1.0), accent: Color::new(0.28, 0.18, 0.1, 1.0), thief: false, host: false },
                HostKind::Nenek => Look { skin, shirt: Color::new(0.55, 0.3, 0.6, 1.0), pants: Color::new(0.5, 0.27, 0.55, 1.0), accent: Color::new(0.85, 0.85, 0.88, 1.0), thief: false, host: false },
                _ => return,
            };
            let prop = match hs.kind {
                HostKind::Warga if hs.p.called && hs.p.phone_t > 0.0 => 1,
                HostKind::Nenek => 2,
                _ => 0,
            };
            let swing = if hs.kind == HostKind::Nenek && hs.p.swing_t > 0.0 { (hs.p.swing_t / 0.6).clamp(0.0, 1.0) } else { 0.0 };
            let pose = Pose {
                yaw: hs.yaw,
                phase: hs.anim * 4.0,
                gait: hs.gait,
                death: 0.0,
                recoil: if hs.kind == HostKind::Nenek { (1.0 - (swing * 2.0 - 1.0).abs()).clamp(0.0, 1.0) } else { (hs.flash / 0.15).clamp(0.0, 1.0) },
                reload: if hs.kind == HostKind::Hunter && hs.reload_t > 0.0 { (1.0 - hs.reload_t / 3.0).max(0.001) } else { 0.0 },
                time: self.time,
                hold: [None, None],
                two: false,
                prop,
            };
            let armed = hs.kind == HostKind::Hunter || hs.kind == HostKind::Nenek;
            draw_human(feet, &look, &pose, d, 1.0, true, armed);
        }
    }

    /// Model tangan/senjata sudut pandang orang pertama.
    fn draw_viewmodel(&self, cam: Vec3, front: Vec3, host_view: bool) {
        let right = front.cross(vec3(0.0, 1.0, 0.0)).normalize_or_zero();
        let upc = right.cross(front).normalize_or_zero();
        let p = |x: f32, y: f32, z: f32| cam + right * x + upc * y + front * z;
        let (anim, gait) = if host_view {
            (self.host.anim, self.host.gait)
        } else {
            let t = &self.thieves[self.view_thief()];
            (t.anim, t.gait)
        };
        let g = gait.clamp(0.0, 2.0);
        let ph = anim * 4.0;
        let bx = ph.sin() * 0.012 * g;
        let by = (ph * 2.0).cos().abs() * 0.014 * g;
        if host_view && self.host.kind != HostKind::Hunter {
            // tangan sendiri sesuai tipe tuan rumah (tanpa senapan)
            let h = &self.host;
            let (sleeve, skin) = match h.kind {
                HostKind::Warga => (Color::new(0.3, 0.62, 0.45, 1.0), Color::new(0.93, 0.7, 0.58, 1.0)),
                HostKind::Nenek => (Color::new(0.55, 0.3, 0.6, 1.0), Color::new(0.82, 0.66, 0.56, 1.0)),
                _ => (Color::new(0.9, 0.9, 0.86, 1.0), Color::new(0.93, 0.7, 0.58, 1.0)),
            };
            let swing = if h.p.swing_t > 0.0 { (h.p.swing_t * 10.0).sin() * 0.3 } else { 0.0 };
            for side in [-1.0f32, 1.0] {
                let reach = if h.feel && side < 0.0 { 0.2 } else { 0.0 };
                let hand = p(side * 0.24 + bx - swing * 0.5, -0.27 + by * side, 0.5 + reach);
                limb(p(side * 0.38, -0.5, 0.05), hand, 0.045, sleeve, true);
                obox(hand, right * 0.04, upc * 0.035, front * 0.05, skin, true);
            }
            if h.kind == HostKind::Nenek {
                // sapu
                let hand = p(0.24 + bx - swing * 0.5, -0.27 + by, 0.5);
                let tip = p(0.1 - swing, 0.12, 1.05);
                limb(hand - (tip - hand) * 0.3, tip, 0.018, Color::new(0.5, 0.33, 0.16, 1.0), true);
                obox(tip, right * 0.11, upc * 0.07, front * 0.03, Color::new(0.85, 0.7, 0.3, 1.0), true);
            }
            return;
        }
        let dim = if host_view { 0.4 } else { 1.0 };
        let sc = |c: Color| Color::new(c.r * dim, c.g * dim, c.b * dim, 1.0);
        let skin = sc(Color::new(0.85, 0.68, 0.55, 1.0));
        if host_view {
            let h = &self.host;
            let kick = (h.flash / 0.15).clamp(0.0, 1.0);
            let rl = if h.reload_t > 0.0 { (1.0 - h.reload_t / 3.0).max(0.001) } else { 0.0 };
            let mut dip = if rl > 0.0 {
                (rl * 6.0).min(1.0) * (1.0 - ((rl - 0.88) * 8.0).clamp(0.0, 1.0)) * 0.6
            } else {
                0.0
            };
            if h.feel {
                dip = dip.max(0.35);
            }
            let pump = if rl > 0.8 && rl < 0.95 { ((rl - 0.8) / 0.15 * PI).sin() * 0.1 } else { 0.0 };
            let o = p(0.17 + bx, -0.19 + by + kick * 0.03 - dip * 0.08, 0.38 - kick * 0.1);
            let gd = (front + upc * (0.03 + kick * 0.3 - dip * 0.9) + right * -0.04).normalize();
            let gu = right.cross(gd).normalize_or_zero();
            let steel = sc(Color::new(0.17, 0.17, 0.19, 1.0));
            let wood = sc(Color::new(0.4, 0.25, 0.12, 1.0));
            let sleeve = sc(Color::new(0.55, 0.12, 0.2, 1.0));
            limb(o + gd * 0.05, o + gd * 0.75, 0.022, steel, true);
            limb(o + gd * 0.08 - gu * 0.045, o + gd * 0.6 - gu * 0.045, 0.018, steel, true);
            limb(o + gd * (0.3 - pump) - gu * 0.05, o + gd * (0.5 - pump) - gu * 0.05, 0.03, wood, true);
            limb(o - gd * 0.05, o + gd * 0.12, 0.035, steel, true);
            limb(o - gd * 0.05, o - gd * 0.34 - gu * 0.08, 0.035, wood, true);
            // tangan kanan (pelatuk)
            let rh = o - gd * 0.07 - gu * 0.045;
            limb(p(0.36 + bx, -0.45, 0.0), rh, 0.04, sleeve, true);
            obox(rh, right * 0.032, gu * 0.032, gd * 0.045, skin, true);
            // tangan kiri (pump / reload / meraba)
            let (lh, flat) = if h.feel {
                let a = (self.time * 2.6).sin() * 0.8;
                let reach = self.host_hand().map_or(0.7, |hh| (hh.t - 0.12).clamp(0.3, 0.7));
                (p(a.sin() * reach, -0.1, a.cos() * reach), true)
            } else if rl > 0.0 && rl < 0.8 {
                (o + gd * 0.1 - gu * 0.12 + right * ((rl * 24.0).sin() * 0.03), false)
            } else {
                (o + gd * (0.32 - pump) - gu * 0.06, false)
            };
            limb(p(-0.34, -0.45, 0.0), lh, 0.04, sleeve, true);
            if flat {
                obox(lh, right * 0.05, gu * 0.012, gd * 0.06, skin, true);
            } else {
                obox(lh, right * 0.032, gu * 0.032, gd * 0.045, skin, true);
            }
            if kick > 0.3 {
                draw_sphere(o + gd * 0.82, 0.07 * kick + 0.03, None, Color::new(1.0, 0.8, 0.3, 1.0));
            }
        } else {
            let t = &self.thieves[self.view_thief()];
            let sleeve = sc(Color::new(t.col.r * 0.8, t.col.g * 0.8, t.col.b * 0.8, 1.0));
            let glove = sc(Color::new(0.1, 0.1, 0.1, 1.0));
            let ff = vec3(t.yaw.cos(), 0.0, t.yaw.sin());
            // posisi barang yang dibawa: satu per tangan, barang besar di depan dada dengan dua tangan
            let mut shown: [Option<(Kind, Vec3)>; 2] = [None, None];
            for sl in 0..2usize {
                let Some(k) = t.carry.slot[sl] else { continue };
                let kind = self.items[k].kind;
                let lift = -0.1 - 0.55 * kind.height();
                if t.carry.two {
                    shown[0] = Some((kind, p(bx, lift - 0.03 + by, 0.64)));
                } else {
                    let x = if sl == 0 { -0.2 } else { 0.2 };
                    let up = if t.carry.sel == sl { 0.06 } else { 0.0 };
                    shown[sl] = Some((kind, p(x + bx, lift + up + by, 0.58)));
                }
            }
            // tangan yang kosong meraih ke arah bidikan saat tombol tangan ditekan
            let reach_hand = if t.act_t > 0.0 {
                if shown[1].is_none() && !t.carry.two {
                    Some(1usize)
                } else if shown[0].is_none() {
                    Some(0usize)
                } else {
                    None
                }
            } else {
                None
            };
            for (ai, sg) in [-1.0f32, 1.0].iter().enumerate() {
                let sg = *sg;
                let shoulder = p(sg * 0.38, -0.45, 0.0);
                let item = if t.carry.two { shown[0] } else { shown[ai] };
                if let Some((kd, o)) = item {
                    let gp = grip(kd, sg);
                    let (wr, d, n, th) = hand_world(o, right, ff, &gp);
                    limb(shoulder, wr, 0.04, sleeve, true);
                    draw_hand(wr, d, n, th, gp.curl, gp.wrap, glove);
                    continue;
                }
                let pl = ph + if sg > 0.0 { 0.0 } else { PI };
                let sw = pl.sin() * 0.09 * g;
                let mut hand = p(sg * 0.22 + bx, -0.25 + by + pl.cos() * 0.03 * g, 0.5 + sw);
                let mut dir = (front + upc * 0.35).normalize();
                let mut curl = 0.4;
                if reach_hand == Some(ai) {
                    let u = (1.0 - t.act_t / 0.4).clamp(0.0, 1.0);
                    let ext = (u * PI).sin();
                    hand = p(sg * 0.12, -0.22 + 0.1 * ext, 0.4 + 0.5 * ext);
                    dir = (front + upc * 0.1).normalize();
                    // jari terbuka saat meraih, menggenggam di ujung gerakan
                    curl = if u < 0.5 { 0.1 } else { 0.1 + 0.8 * ((u - 0.5) * 2.0) };
                }
                limb(shoulder, hand, 0.04, sleeve, true);
                draw_hand(hand, dir, right * -sg, upc, curl, 0.3, glove);
            }
            for it in shown.iter().flatten() {
                let held = Item::new(it.0, vec2(it.1.x, it.1.z), 0, it.1.y, t.yaw);
                draw_item_ex(&held, 2.0, true);
            }
        }
    }

    fn draw_dark(&self, hz: f32) {
        let hp = self.host.pos;
        // tanpa meraba, tuan rumah hanya merasakan benda yang menempel di badannya
        let r = 1.2;
        let (cx, cy) = tile_of(hp);
        let rr = 2;
        for &f in &floors_for(hz) {
            let base = f as f32 * FLOOR_H;
            for dy in -rr..=rr {
                for dx in -rr..=rr {
                    let x = cx + dx;
                    let y = cy + dy;
                    if x < 0 || y < 0 || x >= MW as i32 || y >= MH as i32 {
                        continue;
                    }
                    let c = self.world.at(f, x, y);
                    if !matches!(c, b'#' | b'X' | b'T') && !self.world.door_closed(f, x, y) {
                        continue;
                    }
                    let ctr = tile_center(x, y);
                    let hs = tile_size(x, y) / 2.0;
                    let q = vec2(hp.x.clamp(ctr.x - hs.x, ctr.x + hs.x), hp.y.clamp(ctr.y - hs.y, ctr.y + hs.y));
                    let d = (hp - q).length();
                    if d > r {
                        continue;
                    }
                    let a = (1.0 - d / r).clamp(0.0, 1.0) * 0.7;
                    match c {
                        b'#' | b'X' | b'P' => {
                            let col = if c == b'X' {
                                Color::new(1.0, 0.8, 0.2, a)
                            } else {
                                Color::new(0.35, 0.75, 1.0, a)
                            };
                            draw_cube_wires(vec3(ctr.x, base + WALL_H / 2.0, ctr.y), vec3(tile_size(x, y).x, WALL_H, tile_size(x, y).y), col);
                        }
                        _ => draw_cube_wires(
                            vec3(ctr.x, base + TABLE_H / 2.0, ctr.y),
                            vec3(1.5, TABLE_H, 1.5),
                            Color::new(0.6, 0.9, 0.5, a),
                        ),
                    }
                }
            }
        }
        for fu in &self.world.furn {
            if elev(hp, self.host.floor) - fu.floor as f32 * FLOOR_H > 1.5 || fu.floor != self.host.floor {
                continue;
            }
            let c2 = fu.center();
            let hf = fu.half();
            let q = vec2(hp.x.clamp(c2.x - hf.x, c2.x + hf.x), hp.y.clamp(c2.y - hf.y, c2.y + hf.y));
            let d = (hp - q).length();
            if d > r {
                continue;
            }
            let h = fu.kind.dims().2;
            let a = (1.0 - d / r).clamp(0.0, 1.0) * 0.7;
            draw_cube_wires(
                vec3(c2.x, fu.floor as f32 * FLOOR_H + h / 2.0, c2.y),
                vec3(hf.x * 2.0, h, hf.y * 2.0),
                Color::new(1.0, 0.75, 0.35, a),
            );
        }
        self.draw_touches();
        // tangga terasa lewat dinding anak tangga
        self.draw_stairs(vec3(hp.x, hz, hp.y), true, Color::new(1.0, 0.6, 0.2, 0.7));
        for n in &self.noises {
            let nz = elev(n.pos, n.floor);
            if (nz - hz).abs() > 2.2 {
                continue;
            }
            let life = 1.0 - n.age / n.life;
            let blink = 0.5 + 0.5 * (self.time * 2.2 + n.pos.x).sin();
            let a = (0.1 + 0.3 * blink) * life;
            let red = Color::new(1.0, 0.08, 0.08, 1.0);
            if n.kind == 0 {
                let look = Look { skin: red, shirt: red, pants: red, accent: red, thief: false, host: false };
                let pose = Pose {
                    yaw: n.yaw,
                    phase: self.time * 9.0 + n.pos.x,
                    gait: 2.0,
                    death: 0.0,
                    recoil: 0.0,
                    reload: 0.0,
                    time: self.time,
                    hold: [None, None],
                    two: false,
                    prop: 0,
                };
                draw_human(vec3(n.pos.x, nz, n.pos.y), &look, &pose, 0.0, a, false, false);
            } else {
                // benda jatuh / kaca pecah / bingkai: cincin merah yang melebar di lantai
                let rad = 0.25 + n.age * 0.9;
                let col = Color::new(1.0, 0.08, 0.08, (0.25 + 0.5 * blink) * life);
                let segs = 18;
                for k in 0..segs {
                    let a0 = k as f32 / segs as f32 * 2.0 * PI;
                    let a1 = (k + 1) as f32 / segs as f32 * 2.0 * PI;
                    draw_line_3d(
                        vec3(n.pos.x + rad * a0.cos(), nz + 0.05, n.pos.y + rad * a0.sin()),
                        vec3(n.pos.x + rad * a1.cos(), nz + 0.05, n.pos.y + rad * a1.sin()),
                        col,
                    );
                }
                draw_sphere(vec3(n.pos.x, nz + 0.2, n.pos.y), 0.12, None, col);
            }
        }
        // merasakan orang: menempel di badan / tepat di depan (oranye), langkah kaki berjalan (merah berdenyut)
        for (ti, sense) in self.host_senses() {
            let t = &self.thieves[ti];
            let tz = elev(t.pos, t.floor);
            let d = (t.pos - hp).length();
            let (col, a) = match sense {
                Sense::Near => (Color::new(1.0, 0.6, 0.1, 1.0), 0.5),
                Sense::Front => (Color::new(1.0, 0.6, 0.1, 1.0), 0.2 + 0.3 * (1.0 - d / 3.3)),
                Sense::Step => {
                    let pulse = (t.anim * 4.0).cos().abs().powf(6.0);
                    (Color::new(1.0, 0.1, 0.1, 1.0), (0.08 + 0.3 * pulse) * (1.0 - d / 5.0).clamp(0.2, 1.0))
                }
            };
            let look = Look { skin: col, shirt: col, pants: col, accent: col, thief: false, host: false };
            let pose = Pose {
                yaw: t.yaw,
                phase: t.anim * 4.0,
                gait: if sense == Sense::Step { t.gait } else { t.gait.min(1.0) },
                death: 0.0,
                recoil: 0.0,
                reload: 0.0,
                time: self.time,
                hold: [None, None],
                two: false,
                prop: 0,
            };
            draw_human(vec3(t.pos.x, tz, t.pos.y), &look, &pose, 0.0, a, false, false);
        }
    }

    fn draw_hud(&self, w: f32, h: f32, mobile: bool, ts: &Touchy, vf: usize) {
        // panah arah dan jarak ke mobil pelarian
        if self.role == Role::Thief && self.state == State::Playing && self.thieves[self.view_thief()].alive {
            let t = &self.thieves[self.view_thief()];
            let to = car_pos() - t.pos;
            let (fwd, right) = (vec2(t.yaw.cos(), t.yaw.sin()), vec2(-t.yaw.sin(), t.yaw.cos()));
            let rel = vec2(to.dot(right), -to.dot(fwd)).normalize_or_zero();
            let c = vec2(w * 0.07, h * 0.24);
            let s = h * 0.035;
            let perp = vec2(-rel.y, rel.x);
            let col = if self.banked >= self.quota { Color::new(0.4, 1.0, 0.5, 0.95) } else { Color::new(1.0, 1.0, 1.0, 0.7) };
            let (a1, a2, a3) = (c + rel * s * 1.2, c - rel * s * 0.8 + perp * s * 0.8, c - rel * s * 0.8 - perp * s * 0.8);
            draw_triangle(a1, a2, a3, col);
            let label = if self.boss_here() { format!("mobil {:.0} m", to.length()) } else { "bos pergi".to_string() };
            text_c(&label, c.x, c.y + s * 2.2, h * 0.028, col);
        }
        // keadaan tuan rumah yang penting bagi semua pemain: hitung mundur polisi, kebisingan di dekat Bob
        if self.state == State::Playing {
            let hk = self.host.kind;
            if self.police.phase == COPS_IN {
                let col = if (self.time * 6.0).sin() > 0.0 { Color::new(1.0, 0.3, 0.25, 1.0) } else { Color::new(0.4, 0.6, 1.0, 1.0) };
                text_c(&format!("POLISI BERJAGA! Bos pergi. {:.0} DETIK", self.police.t.max(0.0).ceil()), w / 2.0, h * 0.12, h * 0.05, col);
            }
            if hk == HostKind::Warga && self.host.p.called && !self.car_on && self.police.phase == 0 {
                let t = self.host.p.police_t.max(0.0);
                let col = if t < 10.0 && (self.time * 4.0).sin() > 0.0 { Color::new(1.0, 0.3, 0.25, 1.0) } else { Color::new(1.0, 0.75, 0.3, 1.0) };
                text_c(&format!("POLISI TIBA {:.0} DETIK", t.ceil()), w / 2.0, h * 0.12, h * 0.05, col);
            }
            if self.blackout() {
                text_c(&format!("LAMPU PADAM - HANTU! {:.0} DETIK", self.host.p.awake_t.max(0.0).ceil()), w / 2.0, h * 0.12, h * 0.05, Color::new(1.0, 0.2, 0.15, 1.0));
            }
            if hk == HostKind::Bob && self.host.p.asleep {
                let bw = w * 0.22;
                let (bx, by) = (w / 2.0 - bw / 2.0, h * 0.09);
                draw_rectangle(bx, by, bw, h * 0.018, Color::new(0.0, 0.0, 0.0, 0.55));
                let v = self.host.p.noise_acc.clamp(0.0, 1.0);
                let c = Color::new(0.4 + 0.6 * v, 0.9 - 0.6 * v, 0.3, 1.0);
                draw_rectangle(bx, by, bw * v, h * 0.018, c);
                text_c("Bob tidur: jangan berisik", w / 2.0, by - h * 0.012, h * 0.032, Color::new(1.0, 1.0, 1.0, 0.85));
            }
        }
        if self.role == Role::Thief && !self.spectate && self.state == State::Playing && self.thieves[self.view_thief()].alive {
            // crosshair: titik + garis pendek; membesar dan berwarna saat membidik sesuatu yang bisa dijangkau tangan
            let vt = self.view_thief();
            let c = vec2(w / 2.0, h / 2.0);
            let aim = self.aim_label(vt);
            let base = Color::new(1.0, 1.0, 1.0, 0.7);
            let (col, gap) = match &aim {
                Some((_, true)) => (Color::new(1.0, 0.92, 0.4, 1.0), h * 0.018),
                Some((_, false)) => (Color::new(1.0, 0.4, 0.3, 1.0), h * 0.018),
                None => (base, h * 0.012),
            };
            draw_circle(c.x, c.y, 2.0, col);
            let len = h * 0.012;
            for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                draw_line(c.x + dx * gap, c.y + dy * gap, c.x + dx * (gap + len), c.y + dy * (gap + len), 2.0, col);
            }
            if aim.is_some() {
                draw_circle_lines(c.x, c.y, gap * 0.9, 1.5, col);
            }
            if let Some((txt, ok)) = aim {
                let col = if ok { Color::new(1.0, 0.95, 0.6, 1.0) } else { Color::new(1.0, 0.55, 0.45, 1.0) };
                text_c(&txt, c.x, c.y + h * 0.09, h * 0.038, col);
            }
        }
        let fs = h * 0.045;
        if self.role == Role::Host {
            // moncong tembak
            if self.host.flash > 0.0 {
                draw_rectangle(0.0, 0.0, w, h, Color::new(1.0, 0.8, 0.3, (self.host.flash * 4.0).min(0.7)));
            }
            draw_circle(w / 2.0, h / 2.0, 3.0, Color::new(1.0, 1.0, 1.0, 0.3));
            if self.host.kind == HostKind::Doll && self.host.p.frozen {
                text_c("DILIHAT - tidak bisa bergerak", w / 2.0, h * 0.8, h * 0.045, RED);
            }
            for s in 0..if self.host.kind == HostKind::Hunter { 2u32 } else { 0 } {
                let col = if s < self.host.shells { ORANGE } else { Color::new(0.3, 0.3, 0.3, 0.6) };
                draw_rectangle(12.0 + s as f32 * 28.0, h - 70.0, 20.0, 50.0, col);
            }
            if self.host.reload_t > 0.0 {
                let p = 1.0 - self.host.reload_t / 3.0;
                draw_rectangle(80.0, h - 50.0, 200.0, 14.0, Color::new(0.2, 0.2, 0.2, 0.8));
                draw_rectangle(80.0, h - 50.0, 200.0 * p, 14.0, ORANGE);
                draw_text("RELOAD", 80.0, h - 56.0, fs * 0.8, WHITE);
            }
            let alive = self.thieves.iter().filter(|t| t.alive).count();
            draw_text(
                &format!("PENCURI HIDUP: {}   LANTAI {}", alive, vf + 1),
                12.0,
                fs + 4.0,
                fs,
                Color::new(1.0, 0.4, 0.4, 1.0),
            );
            let mut up = false;
            let mut down = false;
            let hz = elev(self.host.pos, self.host.floor);
            for n in &self.noises {
                let life = 1.0 - n.age / n.life;
                let dz = elev(n.pos, n.floor) - hz;
                if dz > 2.0 {
                    up = true;
                }
                if dz < -2.0 {
                    down = true;
                }
                let dv = n.pos - self.host.pos;
                if dz.abs() <= 2.0 && dv.length() > 1.5 {
                    let rel = dv.y.atan2(dv.x) - self.host.yaw;
                    let sv = vec2(rel.sin(), -rel.cos());
                    let c = vec2(w / 2.0, h / 2.0) + sv * h * 0.38;
                    let blink = 0.5 + 0.5 * (self.time * 2.2 + n.pos.x).sin();
                    draw_circle(c.x, c.y, h * 0.018, Color::new(1.0, 0.1, 0.1, (0.15 + 0.5 * blink) * life));
                }
            }
            if up {
                text_c("Suara di lantai ATAS", w / 2.0, h * 0.1, fs, Color::new(1.0, 0.3, 0.3, 0.8));
            }
            if down {
                text_c("Suara di lantai BAWAH", w / 2.0, h * 0.1, fs, Color::new(1.0, 0.3, 0.3, 0.8));
            }
        } else {
            draw_text(
                &format!(
                    "MISI {} ({})   MOBIL {}/{}   DIBAWA {}   LANTAI {}",
                    self.level, self.host.kind.name(), self.banked, self.quota, self.loot, vf + 1
                ),
                12.0,
                fs + 4.0,
                fs,
                GOLD,
            );
            let vt = &self.thieves[self.view_thief()];
            // dua tangan = dua slot; barang besar memenuhi keduanya
            let (sw, sh) = (w * 0.15, h * 0.09);
            let (x0, y0) = (w / 2.0 - sw - 6.0, h - sh - h * 0.05);
            for sl in 0..2usize {
                let x = x0 + sl as f32 * (sw + 12.0);
                let active = vt.carry.sel == sl || vt.carry.two;
                draw_rectangle(x, y0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.55));
                draw_rectangle_lines(x, y0, sw, sh, 3.0, if active { GOLD } else { GRAY });
                let label = match vt.carry.slot[sl] {
                    Some(k) => self.items[k].kind.name().to_string(),
                    None if vt.carry.two => "(dua tangan)".to_string(),
                    None => "kosong".to_string(),
                };
                text_c(&label, x + sw / 2.0, y0 + sh * 0.62, fs * 0.8, WHITE);
            }
            if !mobile {
                text_c("[Klik / E / F] tangan: ambil barang, buka pintu   [G] jatuhkan   [Q] ganti tangan", w / 2.0, y0 - 8.0, fs * 0.65, LIGHTGRAY);
            }
            if self.spectate {
                text_c("KAMU TEWAS - hidup lagi di stage selanjutnya", w / 2.0, h * 0.12, fs, RED);
            } else if self.thieves.get(self.local.saturating_sub(1)).map_or(false, |t| !t.alive) {
                text_c("KAMU TERTEMBAK - menonton rekan", w / 2.0, h * 0.12, fs, RED);
            } else if vt.running {
                draw_text("LARI (berisik!)", 12.0, fs * 2.2, fs * 0.8, ORANGE);
            }
        }
        if self.msg_t > 0.0 {
            text_c(&self.msg, w / 2.0, h * 0.2, fs * 1.1, WHITE);
        }
        if mobile {
            draw_touch_ui(self.role, ts);
        }
        if self.state != State::Playing {
            draw_rectangle(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.0, 0.7));
            let won = (self.role == Role::Host && self.state == State::HostWin)
                || (self.role == Role::Thief && self.state == State::ThievesWin);
            let title = if won { "KAMU MENANG!" } else { "KAMU KALAH" };
            text_c(title, w / 2.0, h * 0.4, h * 0.12, if won { GOLD } else { RED });
            let sub = if self.state == State::ThievesWin {
                format!("Pencuri kabur membawa harta {}", self.loot)
            } else {
                format!("Semua pencuri tumbang ({})", self.kills)
            };
            text_c(&sub, w / 2.0, h * 0.52, fs * 1.2, WHITE);
            if self.end_t > 1.2 {
                text_c("Tekan Enter / sentuh layar untuk ke menu", w / 2.0, h * 0.64, fs, LIGHTGRAY);
            }
        }
    }

    #[allow(dead_code)]
    fn draw_minimap(&self, vf: usize, vp: Vec2, oy: f32) {
        let s = (screen_height() * 0.011).max(4.0);
        let ox = 10.0;
        draw_rectangle(ox - 2.0, oy - 2.0, MW as f32 * s + 4.0, MH as f32 * s + 4.0, Color::new(0.0, 0.0, 0.0, 0.5));
        for y in 0..MH as i32 {
            for x in 0..MW as i32 {
                let c = self.world.at(vf, x, y);
                let col = match c {
                    b'#' => Some(Color::new(0.6, 0.6, 0.6, 0.9)),
                    b'X' => Some(Color::new(0.9, 0.6, 0.1, 1.0)),
                    b'T' => Some(Color::new(0.5, 0.3, 0.15, 0.9)),
                    b'U' | b'D' => Some(Color::new(0.2, 0.7, 0.9, 1.0)),
                    _ => None,
                };
                if let Some(col) = col {
                    let (m0, ms) = (tile_min(x, y), tile_size(x, y));
                    draw_rectangle(ox + m0.x / TILE * s, oy + m0.y / TILE * s, ms.x / TILE * s, ms.y / TILE * s, col);
                }
            }
        }
        let mp = |p: Vec2| vec2(ox + p.x / TILE * s, oy + p.y / TILE * s);
        for it in &self.items {
            if it.taken || it.floor != vf {
                continue;
            }
            let p = mp(it.pos);
            draw_circle(p.x, p.y, s * 0.4, if it.kind == Kind::Key { YELLOW } else { SKYBLUE });
        }
        for t in &self.thieves {
            if t.alive && t.floor == vf {
                let p = mp(t.pos);
                draw_circle(p.x, p.y, s * 0.45, GREEN);
            }
        }
        if self.host.floor == vf && (self.host.pos - vp).length() < 12.0 {
            let p = mp(self.host.pos);
            draw_circle(p.x, p.y, s * 0.55, RED);
        }
        let p = mp(vp);
        draw_circle(p.x, p.y, s * 0.5, WHITE);
    }
}

fn shade(c: Color, d: f32) -> Color {
    let k = (1.0 - d / 15.0).clamp(0.04, 1.0);
    // kurva gamma: cahaya jatuh lebih alami (terang dekat lampu, gelap cepat menjauh)
    let kg = k.powf(1.2);
    // bohlam pijar menghangatkan area terang; bayangan di tepi gelap condong kebiruan (cahaya bulan)
    let m = ((k - 0.12) / 0.7).clamp(0.0, 1.0);
    let m = m * m * (3.0 - 2.0 * m);
    let tint = (0.72 + 0.28 * m, 0.82 + 0.08 * m, 1.0 - 0.24 * m);
    Color::new(c.r * kg * tint.0, c.g * kg * tint.1, c.b * kg * tint.2, c.a)
}

thread_local! {
    /// Lampu menyala di sekitar kamera (posisi dunia), diisi tiap frame di `draw_lit`.
    static NEAR_LAMPS: std::cell::RefCell<Vec<Vec3>> = std::cell::RefCell::new(Vec::new());
}

/// Terang sisi benda menurut arah lampu terdekat (0.35 .. 1.0): sisi yang menghadap lampu lebih terang,
/// sisi membelakangi lampu lebih gelap, sehingga benda terlihat bervolume.
fn face_light(center: Vec3, n: Vec3) -> f32 {
    NEAR_LAMPS.with(|l| {
        let l = l.borrow();
        let mut dir = Vec3::ZERO;
        for &lp in l.iter() {
            let d = lp - center;
            let len = d.length();
            if len < 0.01 || len > 14.0 {
                continue;
            }
            let wgt = (1.0 - len / 14.0).powi(2);
            dir += d / len * wgt;
        }
        if dir.length() < 1e-3 {
            return 0.7;
        }
        let ndl = n.dot(dir.normalize());
        0.35 + 0.65 * (ndl * 0.5 + 0.5).powf(1.3)
    })
}

// ---------------------------------------------------------------- model manusia (rig + animasi)

/// Kotak berorientasi bebas (3 vektor setengah-sisi) dengan pencahayaan per sisi.
fn obox(c: Vec3, ax: Vec3, ay: Vec3, az: Vec3, col: Color, lit: bool) {
    obox_t(c, ax, ay, az, col, lit, None);
}

/// Seperti `obox`, dengan tekstur yang dipetakan satu kali pada tiap sisi.
fn obox_t(c: Vec3, ax: Vec3, ay: Vec3, az: Vec3, col: Color, lit: bool, tx: Option<&Texture2D>) {
    let light = vec3(0.4, 0.8, 0.3).normalize();
    let axes = [ax, ay, az];
    let mut out = [Vertex::new(0.0, 0.0, 0.0, 0.0, 0.0, col); 24];
    let mut i = 0;
    for a in 0..3 {
        let u = axes[(a + 1) % 3];
        let v = axes[(a + 2) % 3];
        for sg in [-1.0f32, 1.0] {
            let n = axes[a] * sg;
            let k = if lit {
                let nn = n.normalize_or_zero();
                let base = 0.45 + 0.55 * (nn.dot(light) * 0.5 + 0.5);
                0.5 * base + 0.5 * face_light(c + n, nn) * 1.15
            } else {
                1.0
            };
            let cc = Color::new(col.r * k, col.g * k, col.b * k, col.a);
            let cf = c + n;
            for (su, sv) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)] {
                let p = cf + u * su + v * sv;
                out[i] = Vertex::new(p.x, p.y, p.z, su * 0.5 + 0.5, sv * 0.5 + 0.5, cc);
                i += 1;
            }
        }
    }
    push(tx, &out);
}

/// Anggota badan: kotak memanjang dari titik a ke b.
fn limb(a: Vec3, b: Vec3, w: f32, col: Color, lit: bool) {
    let d = b - a;
    let len = d.length();
    if len < 1e-4 {
        return;
    }
    let dn = d / len;
    let ext = dn * (w * 0.5);
    let helper = if dn.y.abs() > 0.9 { vec3(1.0, 0.0, 0.0) } else { vec3(0.0, 1.0, 0.0) };
    let ax = dn.cross(helper).normalize() * w;
    let az = dn.cross(ax).normalize() * w;
    obox((a + b) * 0.5, ax, (d + ext * 2.0) * 0.5, az, col, lit);
}

/// Tangan berjari: telapak, empat jari yang menekuk bertahap, dan ibu jari.
/// `dir` = arah jari saat lurus, `n` = arah telapak menghadap, `thumb` = arah ibu jari,
/// `curl` 0..1 = kepalan jari, `wrap` 0..1 = ibu jari melingkar ke telapak.
fn draw_hand(w: Vec3, dir: Vec3, n: Vec3, thumb: Vec3, curl: f32, wrap: f32, col: Color) {
    let dir = dir.normalize_or_zero();
    if dir == Vec3::ZERO {
        return;
    }
    let n = (n - dir * n.dot(dir)).normalize_or_zero();
    let th = (thumb - dir * thumb.dot(dir) - n * thumb.dot(n)).normalize_or_zero();
    if n == Vec3::ZERO || th == Vec3::ZERO {
        return;
    }
    obox(w + dir * 0.04, th * 0.037, n * 0.013, dir * 0.042, col, true);
    let lens = [0.036f32, 0.04, 0.037, 0.03];
    for (i, len) in lens.iter().enumerate() {
        let base = w + dir * 0.082 + th * ((1.5 - i as f32) * 0.0235);
        let mut p0 = base;
        let mut ang = 0.0f32;
        for (si, f) in [1.0f32, 0.75, 0.6].iter().enumerate() {
            ang += curl * [1.15f32, 1.4, 1.0][si];
            let d = dir * ang.cos() + n * ang.sin();
            let p1 = p0 + d * (len * f);
            limb(p0, p1, 0.02, col, true);
            p0 = p1;
        }
    }
    let td = (dir * 0.6 + th * 0.7 * (1.0 - wrap) + n * (0.2 + 0.7 * wrap)).normalize_or_zero();
    let tb = w + dir * 0.03 + th * 0.04;
    let t1 = tb + td * 0.035;
    let td2 = (td + n * wrap * 0.6 - th * wrap * 0.2).normalize_or_zero();
    limb(tb, t1, 0.022, col, true);
    limb(t1, t1 + td2 * 0.03, 0.02, col, true);
}

/// Posisi tangan relatif terhadap barang (sumbu barang: x = kanan, y = atas, z = depan).
#[derive(Clone, Copy)]
struct HandPose {
    w: Vec3,
    dir: Vec3,
    n: Vec3,
    thumb: Vec3,
    curl: f32,
    wrap: f32,
}

/// Cara memegang tiap barang. `sgn` = -1 tangan kiri, +1 tangan kanan.
/// Satu tangan: kunci dijepit, laptop/kotak/jam ditopang telapak, bola kristal digenggam dari bawah, piala dicengkeram di batangnya.
/// Dua tangan: vas dipegang di kedua sisi perutnya, emas ditopang dari bawah, karung dipeluk.
fn grip(kind: Kind, sgn: f32) -> HandPose {
    let v = |x: f32, y: f32, z: f32| vec3(x, y, z);
    let hp = |w: Vec3, dir: Vec3, n: Vec3, thumb: Vec3, curl: f32, wrap: f32| HandPose { w, dir, n, thumb, curl, wrap };
    match kind {
        Kind::Key => hp(v(sgn * 0.2, 0.03, 0.0), v(-sgn, 0.0, 0.0), v(0.0, -1.0, 0.0), v(0.0, 0.0, -1.0), 0.8, 0.8),
        Kind::Laptop => hp(v(sgn * 0.02, -0.012, -0.2), v(0.0, 0.0, 1.0), v(0.0, 1.0, 0.0), v(-sgn, 0.0, 0.0), 0.12, 0.5),
        Kind::Jewel => hp(v(0.0, -0.012, -0.17), v(0.0, 0.0, 1.0), v(0.0, 1.0, 0.0), v(-sgn, 0.0, 0.0), 0.3, 0.6),
        Kind::Clock => hp(v(0.0, -0.012, -0.15), v(0.0, 0.0, 1.0), v(0.0, 1.0, 0.0), v(-sgn, 0.0, 0.0), 0.3, 0.5),
        Kind::Crystal => hp(v(0.0, 0.0, -0.17), v(0.0, 0.25, 1.0), v(0.0, 1.0, 0.0), v(-sgn, 0.0, 0.0), 0.6, 0.5),
        Kind::Trophy => hp(v(0.0, 0.1, -0.08), v(0.0, 0.0, 1.0), v(-sgn, 0.0, 0.0), v(0.0, 1.0, 0.0), 0.95, 0.9),
        Kind::Vase => hp(v(sgn * 0.3, 0.2, -0.03), v(-sgn * 0.35, 0.2, 0.9), v(-sgn, 0.0, 0.0), v(0.0, 1.0, 0.0), 0.55, 0.5),
        Kind::Gold => hp(v(sgn * 0.07, -0.012, -0.17), v(0.0, 0.0, 1.0), v(0.0, 1.0, 0.0), v(-sgn, 0.0, 0.0), 0.2, 0.3),
        Kind::Sack => hp(v(sgn * 0.24, 0.12, -0.06), v(-sgn * 0.5, -0.15, 0.85), v(-sgn, 0.0, 0.0), v(0.0, 1.0, 0.0), 0.45, 0.4),
    }
}

/// Ubah pose tangan dari sumbu barang ke dunia: titik asal barang `p`, kanan `side`, depan `fwd`.
fn hand_world(p: Vec3, side: Vec3, fwd: Vec3, h: &HandPose) -> (Vec3, Vec3, Vec3, Vec3) {
    let m = |a: Vec3| side * a.x + vec3(0.0, a.y, 0.0) + fwd * a.z;
    (p + m(h.w), m(h.dir), m(h.n), m(h.thumb))
}

/// IK dua tulang: posisi siku untuk bahu s menuju tangan t.
fn two_bone(s: Vec3, t: Vec3, l1: f32, l2: f32, pole: Vec3) -> Vec3 {
    let d = t - s;
    let dist = d.length().clamp(0.01, l1 + l2 - 0.002);
    let dir = d.normalize_or_zero();
    let a = (l1 * l1 - l2 * l2 + dist * dist) / (2.0 * dist);
    let h = (l1 * l1 - a * a).max(0.0).sqrt();
    let pp = (pole - dir * pole.dot(dir)).normalize_or_zero();
    s + dir * a + pp * h
}

#[derive(Clone, Copy)]
struct Look {
    skin: Color,
    shirt: Color,
    pants: Color,
    accent: Color,
    thief: bool,
    /// tuan rumah: badan besar, botak, alis lebat menutupi mata, hidung besar, kumis tebal
    host: bool,
}
#[derive(Clone, Copy)]
struct Pose {
    yaw: f32,
    phase: f32,
    gait: f32,
    death: f32,
    recoil: f32,
    reload: f32,
    time: f32,
    /// barang di tangan kiri / kanan; `two` = satu barang besar di kedua tangan
    hold: [Option<Kind>; 2],
    two: bool,
    /// benda di tangan tuan rumah: 0 tidak ada / senapan, 1 telepon di telinga, 2 sapu
    prop: u8,
}

/// Manusia beranimasi: siklus jalan/lari (kaki, lengan, badan condong, bobbing),
/// napas saat diam, jatuh saat mati, dan shotgun dengan recoil/reload/pump.
fn draw_human(feet: Vec3, look: &Look, pose: &Pose, fog: f32, alpha: f32, lit: bool, gun: bool) {
    let k = (1.0 - fog / 15.0).clamp(0.04, 1.0);
    let sc = |c: Color| Color::new(c.r * k, c.g * k, c.b * k, alpha);
    let skin = sc(look.skin);
    let shirt = sc(look.shirt);
    let pants = sc(look.pants);
    let accent = sc(look.accent);
    let dark = sc(Color::new(0.08, 0.08, 0.09, 1.0));
    let yaw = pose.yaw;
    // tuan rumah bertubuh besar: lebih lebar dan lebih tinggi dari pencuri
    let (sw, sv) = if look.host { (1.5, 1.16) } else { (1.0, 1.0) };
    let tk = if look.host { 1.7 } else { 1.0 }; // anggota badan lebih tebal
    let f = vec3(yaw.cos(), 0.0, yaw.sin()) * sw;
    let r = vec3(-yaw.sin(), 0.0, yaw.cos()) * sw;
    let u = vec3(0.0, 1.0, 0.0) * sv;
    let lb = |a: Vec3, b: Vec3, wd: f32, c: Color, l: bool| limb(a, b, wd * sw * tk, c, l);
    let fall = -pose.death.clamp(0.0, 1.0) * 1.45;
    let (fs_, fc) = fall.sin_cos();
    let fu = u * fc + f * fs_;
    let ff = f * fc - u * fs_;
    let w = |rx: f32, ry: f32, fz: f32| -> Vec3 {
        let ny = (ry * fc - fz * fs_).max(0.05);
        let nz = ry * fs_ + fz * fc;
        feet + r * rx + u * ny + f * nz
    };
    let g = pose.gait.clamp(0.0, 2.0);
    let amp = g * 0.35;
    let p = pose.phase;
    let y0 = 0.92 + 0.03 * g * (p * 2.0).cos();
    let breath = (pose.time * 1.6).sin() * 0.006;
    let lean = if look.host { 0.02 + 0.06 * g } else { 0.05 + 0.1 * g };

    // kaki
    for sg in [-1.0f32, 1.0] {
        let pl = p + if sg > 0.0 { PI } else { 0.0 };
        let th = amp * pl.sin();
        let flex = amp * 1.3 * pl.cos().max(0.0);
        let hx = sg * 0.1;
        let knee_y = y0 - 0.45 * th.cos();
        let knee_z = 0.45 * th.sin();
        let ph = th - flex;
        let ank_y = (knee_y - 0.45 * ph.cos()).max(0.05);
        let ank_z = knee_z + 0.45 * ph.sin();
        lb(w(hx, y0, 0.0), w(hx, knee_y, knee_z), 0.07, pants, lit);
        lb(w(hx, knee_y, knee_z), w(hx, ank_y, ank_z), 0.06, pants, lit);
        lb(w(hx, ank_y, ank_z - 0.03), w(hx, ank_y, ank_z + 0.2), 0.05, dark, lit);
    }

    // badan
    let sh_y = y0 + 0.5 + breath;
    let chest_z = lean * 0.5;
    let twist = amp * 0.12 * p.sin();
    let pel = w(0.0, y0, 0.0);
    let che = w(0.0, sh_y - 0.05, chest_z);
    obox((pel + che) * 0.5, r * 0.16, (che - pel) * 0.5, ff * 0.1, shirt, lit);
    obox(w(0.0, y0 - 0.03, 0.0), r * 0.165, fu * 0.07, ff * 0.1, pants, lit);
    obox(w(0.0, sh_y, chest_z), r * 0.22, fu * 0.05, ff * 0.1, shirt, lit);
    if look.host {
        // perut buncit dan bahu lebar
        obox(w(0.0, y0 + 0.2, chest_z * 0.5 + 0.1), r * 0.25, fu * 0.22, ff * 0.16, shirt, lit);
        obox(w(0.0, sh_y - 0.02, chest_z), r * 0.28, fu * 0.07, ff * 0.13, shirt, lit);
        // perut bulat besar yang menonjol ke depan
        draw_sphere(w(0.0, y0 + 0.24, chest_z * 0.5 + 0.2), 0.3, None, shirt);
        // tali celana (suspender)
        let sus = sc(Color::new(0.9, 0.85, 0.7, 1.0));
        for sg in [-1.0f32, 1.0] {
            lb(w(sg * 0.12, sh_y + 0.03, chest_z + 0.14), w(sg * 0.12, y0 + 0.2, chest_z * 0.5 + 0.4), 0.02, sus, lit);
        }
    }

    // shotgun
    let mut gun_o = Vec3::ZERO;
    let mut gd = Vec3::ZERO;
    let mut pump = 0.0f32;
    let mut grip_pt = Vec3::ZERO;
    let mut fore = Vec3::ZERO;
    if gun {
        let kick = pose.recoil.clamp(0.0, 1.0);
        let rl = pose.reload;
        let dip = if rl > 0.0 {
            (rl * 6.0).min(1.0) * (1.0 - ((rl - 0.88) * 8.0).clamp(0.0, 1.0)) * 0.6
        } else {
            0.0
        };
        let pitch = 0.05 + kick * 0.35 - dip;
        gd = (ff * pitch.cos() + fu * pitch.sin()).normalize();
        gun_o = w(0.13, y0 + 0.42, 0.28 - kick * 0.12);
        if rl > 0.8 && rl < 0.95 {
            pump = ((rl - 0.8) / 0.15 * PI).sin() * 0.12;
        }
        grip_pt = gun_o - gd * 0.05 - fu * 0.05;
        fore = if rl > 0.0 && rl < 0.8 {
            gun_o + gd * 0.12 - fu * 0.12 + r * ((rl * 24.0).sin() * 0.03)
        } else {
            gun_o + gd * (0.42 - pump) - fu * 0.06
        };
        let wood = sc(Color::new(0.4, 0.25, 0.12, 1.0));
        let steel = sc(Color::new(0.17, 0.17, 0.19, 1.0));
        if pose.prop == 2 {
            // sapu: gagang kayu panjang dan ijuk di ujungnya
            let top = gun_o - gd * 0.3;
            let tip = gun_o + gd * 0.95 - fu * 0.1;
            lb(top, tip, 0.022, wood, lit);
            let straw = sc(Color::new(0.75, 0.62, 0.3, 1.0));
            obox(tip + gd * 0.08 - fu * 0.12, r * 0.09, fu * 0.14, ff * 0.07, straw, lit);
            for sg in [-1.0f32, 0.0, 1.0] {
                lb(tip + gd * 0.08 + r * (sg * 0.06) - fu * 0.14, tip + gd * 0.12 + r * (sg * 0.07) - fu * 0.3, 0.02, straw, lit);
            }
        } else {
        lb(gun_o + gd * 0.1, gun_o + gd * 0.85, 0.022, steel, lit);
        lb(gun_o + gd * 0.1 - fu * 0.045, gun_o + gd * 0.7 - fu * 0.045, 0.018, steel, lit);
        lb(gun_o + gd * (0.4 - pump) - fu * 0.05, gun_o + gd * (0.62 - pump) - fu * 0.05, 0.03, wood, lit);
        lb(gun_o - gd * 0.05, gun_o + gd * 0.12, 0.035, steel, lit);
        lb(gun_o - gd * 0.05, gun_o - gd * 0.38 - fu * 0.08, 0.035, wood, lit);
        if kick > 0.5 {
            draw_sphere(gun_o + gd * 0.92, 0.1, None, Color::new(1.0, 0.8, 0.3, alpha));
        }
        }
    }

    // lengan (tangan memegang barang bila ada)
    let mut shown: Vec<(Kind, Vec3)> = Vec::new();
    if !gun {
        if pose.two {
            if let Some(kd) = pose.hold[0] {
                shown.push((kd, w(0.0, 0.98, 0.45)));
            }
        } else {
            for (i, sg) in [-1.0f32, 1.0].iter().enumerate() {
                if let Some(kd) = pose.hold[i] {
                    shown.push((kd, w(sg * 0.2, 0.95, 0.4)));
                }
            }
        }
    }
    let (fside, ffwd) = (vec3(-yaw.sin(), 0.0, yaw.cos()), vec3(yaw.cos(), 0.0, yaw.sin()));
    for (ai, sg) in [-1.0f32, 1.0].iter().enumerate() {
        let sg = *sg;
        let sh = w(sg * 0.21, sh_y - 0.03, chest_z - twist * sg);
        let mut held: Option<(Vec3, Vec3, Vec3, Vec3, f32, f32)> = None;
        if !gun {
            let item = if pose.two {
                pose.hold[0].map(|kd| (kd, shown[0].1))
            } else {
                pose.hold[ai].map(|kd| (kd, shown.iter().find(|(k2, _)| *k2 == kd).map(|x| x.1).unwrap_or(Vec3::ZERO)))
            };
            if let Some((kd, p)) = item {
                let gp = grip(kd, sg);
                let (wr, d, n, th) = hand_world(p, fside, ffwd, &gp);
                held = Some((wr, d, n, th, gp.curl, gp.wrap));
            }
        }
        let (elbow, hand);
        if let Some((wr, ..)) = held {
            hand = wr;
            elbow = two_bone(sh, hand, 0.28, 0.26, -u + r * sg * 0.7);
        } else if gun {
            hand = if sg > 0.0 { grip_pt } else { fore };
            elbow = two_bone(sh, hand, 0.28, 0.26, -u + r * sg * 0.7);
        } else if pose.prop == 1 && sg > 0.0 {
            // menelepon: tangan kanan memegang telepon di telinga
            hand = w(0.15, sh_y + 0.2, chest_z + 0.03);
            elbow = two_bone(sh, hand, 0.28, 0.26, -u + r * sg * 0.9);
            obox(hand + r * 0.015, r * 0.02, fu * 0.07, ff * 0.03, dark, lit);
        } else {
            let pl = p + if sg > 0.0 { 0.0 } else { PI };
            let ta = amp * 1.1 * pl.sin();
            let fa = ta + 0.25 + 0.4 * g;
            let ey = sh_y - 0.03 - 0.28 * ta.cos();
            let ez = chest_z + 0.28 * ta.sin();
            elbow = w(sg * 0.23, ey, ez);
            hand = w(sg * 0.23, ey - 0.26 * fa.cos(), ez + 0.26 * fa.sin());
        }
        lb(sh, elbow, 0.05, shirt, lit);
        lb(elbow, hand, 0.042, shirt, lit);
        if let Some((wr, d, n, th, cu, wp)) = held {
            draw_hand(wr, d, n, th, cu, wp, skin);
        } else if gun {
            obox(hand, r * 0.035, fu * 0.04, ff * 0.04, skin, lit);
        } else {
            // tangan kosong: jari setengah menekuk mengikuti ayunan lengan
            let dd = (hand - elbow).normalize_or_zero();
            draw_hand(hand, dd, r * -sg, fu, 0.35, 0.3, skin);
        }
    }
    for (kd, p) in &shown {
        let held_item = Item::new(*kd, vec2(p.x, p.z), 0, p.y, yaw);
        draw_item_ex(&held_item, fog, true);
    }

    // kepala
    let neck = w(0.0, sh_y + 0.04, chest_z);
    let head_c = w(0.0, sh_y + 0.2, chest_z + lean * 0.1);
    lb(neck, head_c - fu * 0.08, 0.04, skin, lit);
    if look.host {
        // kepala bulat lebar, pipi gemuk, dagu berlapis
        obox(head_c, r * 0.125, fu * 0.12, ff * 0.11, skin, lit);
        let at0 = |x: f32, y: f32, z: f32| head_c + r * x + fu * y + ff * z;
        let blush = sc(Color::new(0.95, 0.55, 0.5, 1.0));
        for sg in [-1.0f32, 1.0] {
            obox(at0(sg * 0.1, -0.04, 0.09), r * 0.035, fu * 0.05, ff * 0.03, blush, lit);
            obox(at0(sg * 0.13, 0.0, 0.0), r * 0.012, fu * 0.04, ff * 0.03, skin, lit); // telinga
        }
        obox(at0(0.0, -0.13, 0.05), r * 0.1, fu * 0.03, ff * 0.08, skin, lit);
    } else {
        obox(head_c, r * 0.095, fu * 0.115, ff * 0.1, skin, lit);
    }
    if look.host {
        // botak; alis lebat menutupi mata; hidung besar; kumis sangat besar menjuntai
        let at = |x: f32, y: f32, z: f32| head_c + r * x + fu * y + ff * z;
        let brow = sc(Color::new(0.1, 0.08, 0.07, 1.0));
        let mus = sc(Color::new(0.04, 0.03, 0.03, 1.0));
        let nose = sc(Color::new(
            (look.skin.r * 0.98).min(1.0),
            look.skin.g * 0.8,
            look.skin.b * 0.78,
            1.0,
        ));
        for sg in [-1.0f32, 1.0] {
            obox(at(sg * 0.05, 0.03, 0.105), r * 0.054, fu * 0.024, ff * 0.032, brow, lit);
            obox(at(sg * 0.058, 0.057, 0.1), r * 0.05, fu * 0.012, ff * 0.026, brow, lit);
            obox(at(sg * 0.085, 0.015, 0.098), r * 0.022, fu * 0.03, ff * 0.03, brow, lit);
            // kumis menjuntai ke bawah di kedua sisi mulut
            lb(at(sg * 0.1, -0.07, 0.115), at(sg * 0.15, -0.16, 0.1), 0.034, mus, lit);
        }
        obox(at(0.0, -0.015, 0.12), r * 0.026, fu * 0.052, ff * 0.04, nose, lit);
        draw_sphere(at(0.0, -0.05, 0.155), 0.045, None, nose);
        obox(at(0.0, -0.075, 0.118), r * 0.13, fu * 0.03, ff * 0.03, mus, lit);
        obox(at(0.0, -0.105, 0.11), r * 0.09, fu * 0.02, ff * 0.026, mus, lit);
    } else {
        obox(head_c + fu * 0.11, r * 0.1, fu * 0.035, ff * 0.105, accent, lit);
        if pose.prop == 2 {
            // nenek: sanggul beruban di belakang kepala
            draw_sphere(head_c + fu * 0.17 - ff * 0.07, 0.065, None, accent);
        }
        let band = if look.thief { dark } else { sc(Color::new(0.85, 0.85, 0.8, 1.0)) };
        obox(head_c + fu * 0.02 + ff * 0.005, r * 0.1, fu * 0.032, ff * 0.103, band, lit);
    }
    if look.thief {
        obox(
            w(0.0, sh_y - 0.18, chest_z - 0.17),
            r * 0.13,
            fu * 0.16,
            ff * 0.07,
            sc(Color::new(0.35, 0.28, 0.18, 1.0)),
            lit,
        );
    }
}

fn text_c(t: &str, cx: f32, y: f32, size: f32, col: Color) {
    let d = measure_text(t, None, size as u16, 1.0);
    draw_text(t, cx - d.width / 2.0, y, size, col);
}

// ---------------------------------------------------------------- input

#[derive(Default)]
struct Touchy {
    joy_id: Option<u64>,
    joy_org: Vec2,
    joy_pos: Vec2,
    look_id: Option<u64>,
    look_last: Vec2,
    known: Vec<u64>, // jari yang sudah terlihat (agar tap super cepat tidak hilang)
    /// tombol tangan tuan rumah: apakah sedang ditahan, dan kapan mulai ditahan (untuk membedakan ketuk dan tahan)
    hand_prev: bool,
    hand_at: f64,
}

/// Ketukan singkat (< 0.3 detik) pada tombol tangan tuan rumah = buka/tutup pintu; menahan = meraba.
fn hand_tap(ts: &mut Touchy, held: bool) -> bool {
    let now = macroquad::miniquad::date::now();
    let mut tap = false;
    if held && !ts.hand_prev {
        ts.hand_at = now;
    }
    if !held && ts.hand_prev && now - ts.hand_at < 0.3 {
        tap = true;
    }
    ts.hand_prev = held;
    tap
}

fn buttons(role: Role) -> Vec<(Rect, &'static str, u8)> {
    buttons_for(role, screen_width(), screen_height())
}

fn buttons_for(role: Role, w: f32, h: f32) -> Vec<(Rect, &'static str, u8)> {
    let s = h * 0.16;
    let mut v = vec![(Rect::new(w - s, 8.0, s * 0.9, s * 0.5), "MENU", 4u8)];
    match role {
        Role::Host => {
            v.push((Rect::new(w - s * 1.8, h - s * 1.9, s * 1.5, s * 1.5), "TEMBAK", 0));
            v.push((Rect::new(w - s * 3.0, h - s * 1.3, s, s), "RELOAD", 1));
            // satu tombol tangan: tahan = meraba, ketuk = buka/tutup pintu di depan
            v.push((Rect::new(w - s * 3.0, h - s * 2.5, s, s), "TANGAN", 2));
        }
        Role::Thief => {
            v.push((Rect::new(w - s * 1.8, h - s * 1.9, s * 1.5, s * 1.5), "LARI", 3));
            // satu tombol tangan: ambil barang / buka-tutup pintu sesuai yang dibidik crosshair; tahan di pintu depan = buka gembok
            v.push((Rect::new(w - s * 3.2, h - s * 1.5, s * 1.3, s * 1.3), "TANGAN", 0));
            v.push((Rect::new(w - s * 4.4, h - s * 1.3, s, s), "BUANG", 6));
            v.push((Rect::new(w - s * 4.4, h - s * 2.5, s, s), "GANTI", 7));
        }
    }
    v
}

fn draw_touch_ui(role: Role, ts: &Touchy) {
    let h = screen_height();
    let fs = h * 0.035;
    let _ = fs;
    for (r, _label, id) in buttons(role) {
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(1.0, 1.0, 1.0, 0.15));
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0, Color::new(1.0, 1.0, 1.0, 0.5));
        let ic = match id {
            0 if role == Role::Thief => ICON_HAND,
            0 => ICON_FIRE,
            1 => ICON_RELOAD,
            2 => ICON_HAND,
            3 => ICON_RUN,
            6 => ICON_MINUS,
            7 => ICON_RELOAD,
            _ => ICON_MENU,
        };
        draw_icon(ic, r.x + r.w / 2.0, r.y + r.h / 2.0, r.w.min(r.h) * 0.8, WHITE);
    }
    let rad = h * 0.13;
    if ts.joy_id.is_some() {
        draw_circle_lines(ts.joy_org.x, ts.joy_org.y, rad, 3.0, Color::new(1.0, 1.0, 1.0, 0.5));
        let k = ts.joy_org + (ts.joy_pos - ts.joy_org).clamp_length_max(rad);
        draw_circle(k.x, k.y, rad * 0.4, Color::new(1.0, 1.0, 1.0, 0.4));
    } else {
        draw_circle_lines(screen_width() * 0.14, h * 0.72, rad, 2.0, Color::new(1.0, 1.0, 1.0, 0.2));
    }
}

fn read_pc(role: Role, last: &mut Vec2, ts: &mut Touchy) -> Input {
    let mp = Vec2::from(mouse_position());
    let md = mp - *last;
    *last = mp;
    let mut look = vec2(md.x * 0.0025, -md.y * 0.0025);
    if is_key_down(KeyCode::Left) {
        look.x -= 0.03;
    }
    if is_key_down(KeyCode::Right) {
        look.x += 0.03;
    }
    if is_key_down(KeyCode::Up) {
        look.y += 0.02;
    }
    if is_key_down(KeyCode::Down) {
        look.y -= 0.02;
    }
    let mut mv = Vec2::ZERO;
    if is_key_down(KeyCode::W) {
        mv.y += 1.0;
    }
    if is_key_down(KeyCode::S) {
        mv.y -= 1.0;
    }
    if is_key_down(KeyCode::D) {
        mv.x += 1.0;
    }
    if is_key_down(KeyCode::A) {
        mv.x -= 1.0;
    }
    let hand_down = is_key_down(KeyCode::E) || is_mouse_button_down(MouseButton::Right);
    let mut inp = Input {
        mv,
        look,
        run: is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift),
        fire: is_mouse_button_pressed(MouseButton::Left) || is_key_pressed(KeyCode::Space),
        reload: is_key_pressed(KeyCode::R),
        feel: hand_down,
        back: is_key_pressed(KeyCode::Escape),
        interact: is_key_pressed(KeyCode::F),
        drop: is_key_pressed(KeyCode::G),
        swap: is_key_pressed(KeyCode::Q),
    };
    match role {
        // pencuri: klik / Spasi / E / F = tombol tangan (barang atau pintu yang dibidik); tahan E di pintu depan = gembok
        Role::Thief => {
            inp.fire |= is_key_pressed(KeyCode::E) || is_mouse_button_pressed(MouseButton::Right);
        }
        // tuan rumah: tahan E = meraba, ketuk E = buka/tutup pintu di depan
        Role::Host => {
            if hand_tap(ts, hand_down) {
                inp.interact = true;
            }
        }
    }
    inp
}

fn read_touch(role: Role, ts: &mut Touchy) -> Input {
    read_touch_from(role, ts, &touches(), screen_width(), screen_height())
}

fn read_touch_from(role: Role, ts: &mut Touchy, list: &[Touch], w: f32, h: f32) -> Input {
    let btns = buttons_for(role, w, h);
    let mut inp = Input::default();
    // jari yang sudah tidak ada lagi (event Ended terlewat) dilepas, supaya joystick/kamera tidak macet
    let alive = |id: u64| list.iter().any(|t| t.id == id && !matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled));
    if let Some(id) = ts.joy_id {
        if !alive(id) {
            ts.joy_id = None;
        }
    }
    if let Some(id) = ts.look_id {
        if !alive(id) {
            ts.look_id = None;
        }
    }
    ts.known.retain(|k| list.iter().any(|t| t.id == *k));
    for t in list {
        let p = t.position;
        let ended = matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled);
        // tap yang mulai dan selesai dalam satu frame hanya muncul sebagai Ended: tetap dianggap awal sentuhan
        let first = !ts.known.contains(&t.id);
        if first {
            ts.known.push(t.id);
        }
        let started = first || matches!(t.phase, TouchPhase::Started);
        if started {
            if let Some(b) = btns.iter().find(|b| b.0.contains(p)) {
                match b.2 {
                    0 => inp.fire = true,
                    1 => inp.reload = true,
                    // tombol tangan tuan rumah ditekan lalu langsung dilepas dalam satu frame = ketukan
                    2 if ended && role == Role::Host => inp.interact = true,
                    4 => inp.back = true,
                    6 => inp.drop = true,
                    7 => inp.swap = true,
                    _ => {}
                }
            } else if !ended && p.x < w * 0.45 && ts.joy_id.is_none() {
                ts.joy_id = Some(t.id);
                ts.joy_org = p;
                ts.joy_pos = p;
            } else if !ended && p.x >= w * 0.45 && ts.look_id.is_none() {
                ts.look_id = Some(t.id);
                ts.look_last = p;
            }
        }
        if Some(t.id) == ts.joy_id {
            if ended {
                ts.joy_id = None;
            } else {
                ts.joy_pos = p;
            }
        } else if Some(t.id) == ts.look_id {
            if ended {
                ts.look_id = None;
            } else {
                let d = p - ts.look_last;
                ts.look_last = p;
                inp.look.x += d.x * 0.006;
                inp.look.y -= d.y * 0.006;
            }
        } else if !ended {
            if let Some(b) = btns.iter().find(|b| b.0.contains(p)) {
                match b.2 {
                    2 => inp.feel = true,
                    // pencuri menahan tombol tangan di pintu depan = membuka gembok
                    0 if role == Role::Thief => inp.feel = true,
                    3 => inp.run = true,
                    _ => {}
                }
            }
        }
    }
    if ts.joy_id.is_some() {
        let d = ((ts.joy_pos - ts.joy_org) / (h * 0.13)).clamp_length_max(1.0);
        if d.length() > 0.15 {
            inp.mv = vec2(d.x, -d.y);
        }
    }
    if role == Role::Host && hand_tap(ts, inp.feel) {
        inp.interact = true;
    }
    inp
}

thread_local! {
    static TAP_KNOWN: std::cell::RefCell<Vec<u64>> = std::cell::RefCell::new(Vec::new());
}

fn tap_from(list: &[Touch], known: &mut Vec<u64>) -> Option<Vec2> {
    known.retain(|k| list.iter().any(|t| t.id == *k));
    let mut res = None;
    for t in list {
        let first = !known.contains(&t.id);
        if first {
            known.push(t.id);
        }
        if res.is_none() && (first || matches!(t.phase, TouchPhase::Started)) {
            res = Some(t.position);
        }
    }
    res
}

fn tap_pos() -> Option<Vec2> {
    let l = touches();
    if let Some(p) = TAP_KNOWN.with(|k| tap_from(&l, &mut k.borrow_mut())) {
        return Some(p);
    }
    if is_mouse_button_pressed(MouseButton::Left) {
        return Some(Vec2::from(mouse_position()));
    }
    None
}

// ---------------------------------------------------------------- audio (disintesis, tanpa file)

struct Lcg(u32);
impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.0 >> 8) as f32 / 16777216.0) * 2.0 - 1.0
    }
}
const RATE: u32 = 22050;

/// Satu jenis suara dengan beberapa variasi (agar tidak terdengar berulang). Tiap variasi dibuat dalam
/// versi stereo per arah (kiri, kiri-tengah, tengah, kanan-tengah, kanan) dan versi teredam (kiri, tengah, kanan).
struct Voice {
    clips: Vec<Vec<Sound>>,
}
impl Voice {
    async fn build(variants: Vec<Vec<f32>>) -> Voice {
        let mut clips = Vec::new();
        for v in variants {
            let mut set = Vec::new();
            for pan in [-1.0f32, -0.5, 0.0, 0.5, 1.0] {
                if let Ok(c) = load_sound_from_bytes(&audio::stereo_wav(&v, pan)).await {
                    set.push(c);
                }
            }
            let m = audio::muffle(&v);
            for pan in [-1.0f32, 0.0, 1.0] {
                if let Ok(c) = load_sound_from_bytes(&audio::stereo_wav(&m, pan)).await {
                    set.push(c);
                }
            }
            if set.len() == 8 {
                clips.push(set);
            }
        }
        Voice { clips }
    }
    fn play(&self, cue: &Cue) {
        if self.clips.is_empty() {
            return;
        }
        let set = &self.clips[rand::gen_range(0usize, self.clips.len())];
        let idx = if cue.muf {
            5 + if cue.pan < -0.25 { 0 } else if cue.pan > 0.25 { 2 } else { 1 }
        } else {
            ((cue.pan * 2.0).round() as i32 + 2).clamp(0, 4) as usize
        };
        play_sound(&set[idx], PlaySoundParams { looped: false, volume: cue.vol });
    }
}

struct Sounds {
    voices: Vec<Voice>,
    ambience: Option<Sound>,
    amb_on: std::cell::Cell<bool>,
}
impl Sounds {
    async fn load() -> Sounds {
        // urutan harus sama dengan urutan `Sfx`
        let one = |v: Vec<f32>| vec![v];
        let voices = vec![
            Voice::build(one(audio::shot())).await,
            Voice::build(one(audio::reload())).await,
            Voice::build(one(audio::grab())).await,
            Voice::build((0..5).map(audio::step).collect()).await,
            Voice::build(one(audio::crash())).await,
            Voice::build(one(audio::shatter())).await,
            Voice::build(one(audio::frame())).await,
            Voice::build(one(audio::lock())).await,
            Voice::build(one(audio::touch())).await,
            Voice::build((0..2).map(audio::door_open).collect()).await,
            Voice::build((0..2).map(audio::door_shut).collect()).await,
            Voice::build((0..5).map(audio::step_tile).collect()).await,
            Voice::build((0..2).map(audio::key_jingle).collect()).await,
            Voice::build(one(audio::unlatch())).await,
            Voice::build((0..3).map(audio::hit_metal).collect()).await,
            Voice::build((0..3).map(audio::hit_hard).collect()).await,
            Voice::build((0..3).map(audio::hit_soft).collect()).await,
            Voice::build((0..3).map(audio::hit_ceramic).collect()).await,
            Voice::build(one(audio::engine())).await,
            Voice::build(one(audio::siren())).await,
            Voice::build(one(audio::dial())).await,
            Voice::build(one(audio::whoosh())).await,
            Voice::build(one(audio::smash())).await,
            Voice::build(one(audio::snore())).await,
            Voice::build(one(audio::scream())).await,
            Voice::build(one(audio::bark())).await,
        ];
        Sounds {
            voices,
            ambience: load_sound_from_bytes(&audio::mono_wav(&audio::ambience())).await.ok(),
            amb_on: std::cell::Cell::new(false),
        }
    }
    fn play(&self, cue: Cue) {
        if let Some(v) = self.voices.get(cue.s as usize) {
            v.play(&cue);
        }
    }
    /// Suasana rumah berputar pelan selama bermain.
    fn set_ambient(&self, on: bool) {
        if on == self.amb_on.get() {
            return;
        }
        self.amb_on.set(on);
        if let Some(a) = &self.ambience {
            if on {
                play_sound(a, PlaySoundParams { looped: true, volume: 0.22 });
            } else {
                stop_sound(a);
            }
        }
    }
}

// ---------------------------------------------------------------- main

fn window_conf() -> Conf {
    Conf {
        window_title: "Hide And Shot".to_owned(),
        window_width: 1280,
        window_height: 720,
        sample_count: if cfg!(target_os = "android") { 1 } else { 4 },
        ..Default::default()
    }
}

const ICON_FIRE: u8 = 0;
const ICON_RELOAD: u8 = 1;
const ICON_HAND: u8 = 2;
const ICON_RUN: u8 = 3;
const ICON_MENU: u8 = 4;
const ICON_EYE: u8 = 5;
const ICON_KEY: u8 = 6;
const ICON_MINUS: u8 = 7;
const ICON_PLUS: u8 = 8;
const ICON_PLAY: u8 = 9;
const ICON_PERSON: u8 = 10;
const ICON_DOOR: u8 = 11;

/// Ikon digambar dari bentuk dasar (tanpa teks / emoji / file gambar).
fn draw_icon(id: u8, cx: f32, cy: f32, s: f32, col: Color) {
    let t = (s * 0.08).max(2.0);
    match id {
        ICON_FIRE => {
            draw_circle_lines(cx, cy, s * 0.3, t, col);
            draw_line(cx - s * 0.5, cy, cx - s * 0.16, cy, t, col);
            draw_line(cx + s * 0.16, cy, cx + s * 0.5, cy, t, col);
            draw_line(cx, cy - s * 0.5, cx, cy - s * 0.16, t, col);
            draw_line(cx, cy + s * 0.16, cx, cy + s * 0.5, t, col);
            draw_circle(cx, cy, t * 0.9, col);
        }
        ICON_RELOAD => {
            let r = s * 0.3;
            let n = 18;
            let (a_start, a_len) = (0.6f32, 4.6f32);
            for i in 0..n {
                let a0 = a_start + a_len * i as f32 / n as f32;
                let a1 = a_start + a_len * (i + 1) as f32 / n as f32;
                draw_line(cx + r * a0.cos(), cy + r * a0.sin(), cx + r * a1.cos(), cy + r * a1.sin(), t, col);
            }
            let a = a_start + a_len;
            let p = vec2(cx + r * a.cos(), cy + r * a.sin());
            let tg = vec2(-a.sin(), a.cos());
            let nr = vec2(a.cos(), a.sin());
            draw_triangle(p + tg * s * 0.22, p + nr * s * 0.17, p - nr * s * 0.17, col);
        }
        ICON_HAND => {
            draw_rectangle(cx - s * 0.2, cy, s * 0.4, s * 0.3, col);
            for k in 0..4 {
                let x = cx - s * 0.2 + k as f32 * s * 0.105;
                let extra = if k == 1 || k == 2 { s * 0.07 } else { 0.0 };
                draw_rectangle(x, cy - s * 0.3 - extra, s * 0.085, s * 0.32 + extra, col);
            }
            draw_rectangle(cx - s * 0.32, cy + s * 0.02, s * 0.13, s * 0.16, col);
        }
        ICON_RUN => {
            draw_circle(cx + s * 0.08, cy - s * 0.33, s * 0.08, col);
            draw_line(cx + s * 0.04, cy - s * 0.22, cx - s * 0.06, cy + s * 0.06, t * 1.3, col);
            draw_line(cx, cy - s * 0.15, cx + s * 0.22, cy - s * 0.05, t, col);
            draw_line(cx, cy - s * 0.15, cx - s * 0.2, cy - s * 0.08, t, col);
            draw_line(cx - s * 0.06, cy + s * 0.06, cx + s * 0.16, cy + s * 0.18, t, col);
            draw_line(cx + s * 0.16, cy + s * 0.18, cx + s * 0.08, cy + s * 0.38, t, col);
            draw_line(cx - s * 0.06, cy + s * 0.06, cx - s * 0.2, cy + s * 0.22, t, col);
            draw_line(cx - s * 0.2, cy + s * 0.22, cx - s * 0.32, cy + s * 0.36, t, col);
            for k in 0..3 {
                let y = cy - s * 0.1 + k as f32 * s * 0.14;
                draw_line(cx - s * 0.5, y, cx - s * 0.38, y, t * 0.8, col);
            }
        }
        ICON_MENU => {
            for k in 0..3 {
                let y = cy + (k as f32 - 1.0) * s * 0.2;
                draw_line(cx - s * 0.32, y, cx + s * 0.32, y, t * 1.3, col);
            }
        }
        ICON_EYE => {
            let n = 28;
            for i in 0..n {
                let a0 = 2.0 * PI * i as f32 / n as f32;
                let a1 = 2.0 * PI * (i + 1) as f32 / n as f32;
                draw_line(
                    cx + s * 0.42 * a0.cos(),
                    cy + s * 0.2 * a0.sin(),
                    cx + s * 0.42 * a1.cos(),
                    cy + s * 0.2 * a1.sin(),
                    t,
                    col,
                );
            }
            draw_circle(cx, cy, s * 0.09, col);
            draw_line(cx - s * 0.42, cy + s * 0.32, cx + s * 0.42, cy - s * 0.32, t * 1.4, col);
        }
        ICON_KEY => {
            draw_circle_lines(cx - s * 0.24, cy, s * 0.14, t, col);
            draw_line(cx - s * 0.1, cy, cx + s * 0.4, cy, t, col);
            draw_line(cx + s * 0.22, cy, cx + s * 0.22, cy + s * 0.14, t, col);
            draw_line(cx + s * 0.34, cy, cx + s * 0.34, cy + s * 0.12, t, col);
        }
        ICON_MINUS => {
            draw_line(cx - s * 0.3, cy, cx + s * 0.3, cy, t * 1.5, col);
        }
        ICON_PLUS => {
            draw_line(cx - s * 0.3, cy, cx + s * 0.3, cy, t * 1.5, col);
            draw_line(cx, cy - s * 0.3, cx, cy + s * 0.3, t * 1.5, col);
        }
        ICON_PLAY => {
            draw_triangle(
                vec2(cx - s * 0.22, cy - s * 0.32),
                vec2(cx - s * 0.22, cy + s * 0.32),
                vec2(cx + s * 0.34, cy),
                col,
            );
        }
        ICON_DOOR => {
            draw_rectangle_lines(cx - s * 0.2, cy - s * 0.38, s * 0.4, s * 0.76, t * 1.3, col);
            draw_circle(cx + s * 0.1, cy + s * 0.04, t * 0.8, col);
            draw_line(cx - s * 0.2, cy - s * 0.38, cx - s * 0.42, cy - s * 0.3, t, col);
            draw_line(cx - s * 0.2, cy + s * 0.38, cx - s * 0.42, cy + s * 0.46, t, col);
            draw_line(cx - s * 0.42, cy - s * 0.3, cx - s * 0.42, cy + s * 0.46, t, col);
        }
        _ => {
            // ICON_PERSON
            draw_circle(cx, cy - s * 0.28, s * 0.14, col);
            draw_rectangle(cx - s * 0.2, cy - s * 0.1, s * 0.4, s * 0.34, col);
            draw_rectangle(cx - s * 0.2, cy + s * 0.26, s * 0.16, s * 0.24, col);
            draw_rectangle(cx + s * 0.04, cy + s * 0.26, s * 0.16, s * 0.24, col);
        }
    }
}

fn draw_btn(r: Rect, icon: u8, col: Color) {
    draw_rectangle(r.x, r.y, r.w, r.h, col);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, Color::new(1.0, 1.0, 1.0, 0.6));
    draw_icon(icon, r.x + r.w / 2.0, r.y + r.h / 2.0, r.h.min(r.w) * 0.8, WHITE);
}

fn role_of(g: &Game) -> Role {
    g.role
}

#[macroquad::main(window_conf)]
async fn main() {
    rand::srand(macroquad::miniquad::date::now() as u64);
    let sounds = Sounds::load().await;
    tex::init();
    let mobile = cfg!(any(target_os = "android", target_os = "ios"));
    let mut in_menu = true;
    let mut role = Role::Thief;
    let mut n_thieves: usize = 3;
    let mut game: Option<Game> = None;
    // misi berjalan: nomor level dan benih denah (level 1 memakai denah rancangan tangan)
    let mut level: u32 = 1;
    let mut pseed: u32 = 0;
    let mut lan: Option<net::Lan> = None;
    let mut ts = Touchy::default();
    let mut last_mouse = Vec2::ZERO;

    loop {
        let dt = get_frame_time().min(0.05);
        if let Some(l) = lan.as_mut() {
            if l.frame(dt, mobile, &mut ts, &mut last_mouse, &sounds) {
                lan = None;
            }
        } else if in_menu {
            let w = screen_width();
            let h = screen_height();
            clear_background(Color::new(0.03, 0.03, 0.06, 1.0));
            text_c("HIDE AND SHOT", w / 2.0, h * 0.15, h * 0.11, Color::new(0.9, 0.15, 0.15, 1.0));
            text_c(
                "Curi harta, bawa ke mobil sampai kuota tercapai. Tiap babak rumah dan tuan rumah diacak.",
                w / 2.0,
                h * 0.23,
                h * 0.035,
                LIGHTGRAY,
            );
            let bw = (w * 0.7).min(640.0);
            let bh = h * 0.09;
            let x0 = w / 2.0 - bw / 2.0;
            let r_role = Rect::new(x0, h * 0.32, bw, bh);
            let r_minus = Rect::new(x0, h * 0.45, bh, bh);
            let r_plus = Rect::new(x0 + bw - bh, h * 0.45, bh, bh);
            let r_start = Rect::new(x0, h * 0.6, bw * 0.65, bh * 1.2);
            let r_lan = Rect::new(x0 + bw * 0.68, h * 0.6, bw * 0.32, bh * 1.2);
            // tombol peran: kiri = tuan rumah (mata dicoret), kanan = pencuri (kunci)
            let half = r_role.w / 2.0;
            let sel = Color::new(0.6, 0.1, 0.1, 1.0);
            let dim = Color::new(0.2, 0.2, 0.3, 1.0);
            draw_btn(
                Rect::new(r_role.x, r_role.y, half, r_role.h),
                ICON_EYE,
                if role == Role::Host { sel } else { dim },
            );
            draw_btn(
                Rect::new(r_role.x + half, r_role.y, half, r_role.h),
                ICON_KEY,
                if role == Role::Thief { sel } else { dim },
            );
            draw_btn(r_minus, ICON_MINUS, Color::new(0.25, 0.25, 0.25, 1.0));
            draw_btn(r_plus, ICON_PLUS, Color::new(0.25, 0.25, 0.25, 1.0));
            // jumlah pencuri ditampilkan sebagai deretan ikon orang
            let step = ((bw - bh * 2.4) / 10.0).min(bh * 0.7);
            let startx = w / 2.0 - step * (n_thieves as f32 - 1.0) / 2.0;
            for i in 0..n_thieves {
                draw_icon(ICON_PERSON, startx + i as f32 * step, h * 0.45 + bh / 2.0, step * 0.95, thief_color(i));
            }
            draw_btn(r_start, ICON_PLAY, Color::new(0.6, 0.1, 0.1, 1.0));
            draw_rectangle(r_lan.x, r_lan.y, r_lan.w, r_lan.h, Color::new(0.1, 0.35, 0.6, 1.0));
            text_c("LAN", r_lan.x + r_lan.w / 2.0, r_lan.y + r_lan.h * 0.68, r_lan.h * 0.55, WHITE);
            let info: [&str; 3] = if mobile {
                [
                    "Kiri: joystick. Kanan: geser untuk melihat.",
                    "Pencuri: bidik dengan titik tengah, ikon tangan = ambil barang / buka pintu / nyalakan mobil.",
                    "Tuan rumah: tombol aksi sesuai tokoh (tembak / telepon / sapu / bangun), tangan: tahan = raba, ketuk = pintu.",
                ]
            } else {
                [
                    "WASD gerak, mouse/panah lihat, Shift lari, Esc menu. Pencuri: klik / E / F = ambil barang atau buka pintu yang dibidik.",
                    "Pintu depan dan mobil juga lewat tombol tangan. Tuan rumah: klik = aksi tokoh, R reload, tahan E raba, ketuk E / F pintu.",
                    "Menu: panah kiri/kanan peran, atas/bawah jumlah, Enter mulai.",
                ]
            };
            for (i, l) in info.iter().enumerate() {
                text_c(l, w / 2.0, h * 0.8 + i as f32 * h * 0.05, h * 0.03, GRAY);
            }
            let mut start = false;
            if let Some(p) = tap_pos() {
                if r_role.contains(p) {
                    role = if p.x < r_role.x + r_role.w / 2.0 { Role::Host } else { Role::Thief };
                } else if r_minus.contains(p) {
                    n_thieves = (n_thieves - 1).max(1);
                } else if r_plus.contains(p) {
                    n_thieves = (n_thieves + 1).min(10);
                } else if r_start.contains(p) {
                    start = true;
                } else if r_lan.contains(p) {
                    lan = Some(net::Lan::new(role, n_thieves));
                    ts = Touchy::default();
                }
            }
            if is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::Right) {
                role = if role == Role::Host { Role::Thief } else { Role::Host };
            }
            if is_key_pressed(KeyCode::Up) {
                n_thieves = (n_thieves + 1).min(10);
            }
            if is_key_pressed(KeyCode::Down) {
                n_thieves = (n_thieves - 1).max(1);
            }
            if is_key_pressed(KeyCode::Enter) {
                start = true;
            }
            if !mobile && is_key_pressed(KeyCode::Escape) {
                std::process::exit(0);
            }
            if start {
                level = 1;
                pseed = plan_gen::next_seed(pseed);
                let mut g = Game::new_level(role, n_thieves, level, pseed);
                g.open_shop(shop::START_MONEY);
                game = Some(g);
                ts = Touchy::default();
                in_menu = false;
                if !mobile {
                    set_cursor_grab(true);
                    show_mouse(false);
                    last_mouse = Vec2::from(mouse_position());
                }
            }
        } else {
            let mut to_menu = false;
            let mut next_game: Option<Game> = None;
            if let Some(g) = game.as_mut() {
                let inp = if mobile { read_touch(g.role, &mut ts) } else { read_pc(g.role, &mut last_mouse, &mut ts) };
                if g.gear.open {
                    g.shop_frame(&inp, dt);
                    if mobile {
                        draw_touch_ui(g.role, &ts);
                    }
                } else {
                    g.update(dt, &inp);
                    for c in g.sfx.drain(..) {
                        sounds.play(c);
                    }
                    g.render(mobile, &ts);
                    g.draw_gear();
                }
                if inp.back {
                    to_menu = true;
                }
                if g.state != State::Playing && g.end_t > 1.2 && !to_menu {
                    if tap_pos().is_some() || is_key_pressed(KeyCode::Enter) {
                        // menang: level naik; menang atau kalah, rumah dan tuan rumah diacak lagi
                        if g.state == State::ThievesWin {
                            level += 1;
                        }
                        pseed = plan_gen::next_seed(pseed);
                        let won = g.state == State::ThievesWin;
                        let money = if won { g.gear.money + 400 + g.banked / 10 } else { shop::START_MONEY };
                        let mut ng = Game::new_level(role_of(g), n_thieves, level, pseed);
                        ng.open_shop(money);
                        next_game = Some(ng);
                    }
                }
            }
            if let Some(ng) = next_game {
                game = Some(ng);
                ts = Touchy::default();
            }
            if to_menu {
                in_menu = true;
                game = None;
                if !mobile {
                    set_cursor_grab(false);
                    show_mouse(true);
                }
            }
        }
        sounds.set_ambient(game.is_some() || lan.is_some());
        // layout permainan hanya untuk landscape: bila perangkat sempat portrait, minta diputar
        if mobile && screen_height() > screen_width() {
            let (w, h) = (screen_width(), screen_height());
            draw_rectangle(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.0, 0.92));
            text_c("Putar perangkat ke landscape", w / 2.0, h / 2.0, w * 0.06, WHITE);
        }
        next_frame().await;
    }
}
