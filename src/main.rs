#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]
//! HIDE AND SHOT - game 3D (PC + Android) dengan macroquad.
//! Tuan rumah buta bershotgun vs pencuri yang harus mencari 5 kunci.

use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};
use macroquad::prelude::*;
use std::collections::VecDeque;
use std::f32::consts::PI;

mod net;

const TILE: f32 = 2.0;
const WALL_H: f32 = 3.0;
const FLOOR_H: f32 = 3.3;
const MW: usize = 22;
const MH: usize = 14;
const FLOORS: usize = 2;
const KEYS_NEEDED: usize = 5;
const NODES: usize = FLOORS * MW * MH;

// '#': dinding, '.': lantai, 'U': tangga naik, 'D': tangga turun, 'X': pintu utama, 'T': meja
const MAP0: [&str; MH] = [
    "######################",
    "#.........#..........#",
    "#.........#..........#",
    "#.........#..........#",
    "#....................#",
    "####.#####.####.######",
    "#........#...#.......#",
    "#........#...#.......#",
    "#....................#",
    "####.#######.####.####",
    "#.........#...#......#",
    "#.........#...#......#",
    "#..U......#...#......X",
    "######################",
];
const MAP1: [&str; MH] = [
    "######################",
    "#.....#.......#......#",
    "#.....#.......#......#",
    "#.....#.......#......#",
    "#....................#",
    "####.#####.####.######",
    "#........#...#.......#",
    "#........#...#.......#",
    "#....................#",
    "####.#######.####.####",
    "#.........#...#......#",
    "#.........#...#......#",
    "#..D......#...#......#",
    "######################",
];
const TABLES: [(usize, usize, usize); 8] = [
    (0, 3, 2),
    (0, 15, 2),
    (0, 11, 7),
    (0, 7, 11),
    (1, 3, 2),
    (1, 17, 2),
    (1, 12, 7),
    (1, 7, 11),
];

// ---------------------------------------------------------------- dunia

struct World {
    t: [[[u8; MW]; MH]; FLOORS],
    up: (i32, i32),
    down: (i32, i32),
}

impl World {
    fn new() -> World {
        let mut t = [[[b'#'; MW]; MH]; FLOORS];
        let maps = [MAP0, MAP1];
        let mut up = (0, 0);
        let mut down = (0, 0);
        for f in 0..FLOORS {
            for y in 0..MH {
                let row = maps[f][y].as_bytes();
                for x in 0..MW {
                    let c = if x < row.len() { row[x] } else { b'#' };
                    t[f][y][x] = c;
                    if c == b'U' {
                        up = (x as i32, y as i32);
                    }
                    if c == b'D' {
                        down = (x as i32, y as i32);
                    }
                }
            }
        }
        for &(f, x, y) in TABLES.iter() {
            if t[f][y][x] == b'.' {
                t[f][y][x] = b'T';
            }
        }
        World { t, up, down }
    }
    fn at(&self, f: usize, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= MW as i32 || y >= MH as i32 {
            b'#'
        } else {
            self.t[f][y as usize][x as usize]
        }
    }
    fn solid(&self, f: usize, x: i32, y: i32) -> bool {
        matches!(self.at(f, x, y), b'#' | b'X' | b'T')
    }
    fn tall(&self, f: usize, x: i32, y: i32) -> bool {
        matches!(self.at(f, x, y), b'#' | b'X')
    }
    fn walkable(&self, f: usize, x: i32, y: i32) -> bool {
        !self.solid(f, x, y)
    }
}

fn tile_of(p: Vec2) -> (i32, i32) {
    ((p.x / TILE).floor() as i32, (p.y / TILE).floor() as i32)
}
fn tile_center(x: i32, y: i32) -> Vec2 {
    vec2((x as f32 + 0.5) * TILE, (y as f32 + 0.5) * TILE)
}
fn nid(f: usize, x: i32, y: i32) -> usize {
    f * MW * MH + y as usize * MW + x as usize
}

fn hits(world: &World, f: usize, p: Vec2, r: f32) -> bool {
    for (dx, dy) in [(-r, -r), (r, -r), (-r, r), (r, r)] {
        let (tx, ty) = tile_of(vec2(p.x + dx, p.y + dy));
        if world.solid(f, tx, ty) {
            return true;
        }
    }
    false
}
fn try_move(world: &World, f: usize, pos: Vec2, delta: Vec2, r: f32) -> Vec2 {
    let mut p = pos;
    let nx = vec2(p.x + delta.x, p.y);
    if !hits(world, f, nx, r) {
        p = nx;
    }
    let ny = vec2(p.x, p.y + delta.y);
    if !hits(world, f, ny, r) {
        p = ny;
    }
    p
}
fn los(world: &World, f: usize, a: Vec2, b: Vec2) -> bool {
    let d = b - a;
    let n = (d.length() / 0.3).ceil() as i32;
    for i in 1..n {
        let p = a + d * (i as f32 / n as f32);
        let (tx, ty) = tile_of(p);
        if world.tall(f, tx, ty) {
            return false;
        }
    }
    true
}

fn neighbors(world: &World, f: usize, x: i32, y: i32) -> Vec<(usize, i32, i32)> {
    let mut v = Vec::with_capacity(5);
    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let (nx, ny) = (x + dx, y + dy);
        if world.walkable(f, nx, ny) {
            v.push((f, nx, ny));
        }
    }
    match world.at(f, x, y) {
        b'U' => v.push((1, world.down.0, world.down.1)),
        b'D' => v.push((0, world.up.0, world.up.1)),
        _ => {}
    }
    v
}
fn dist_field(world: &World, f: usize, x: i32, y: i32) -> Vec<i32> {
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
/// Tangga: injak 'U'/'D' untuk pindah lantai. Mengembalikan true jika pindah.
fn portal(world: &World, floor: &mut usize, pos: &mut Vec2, lock: &mut bool) -> bool {
    let (tx, ty) = tile_of(*pos);
    let c = world.at(*floor, tx, ty);
    if c == b'U' || c == b'D' {
        if !*lock {
            if c == b'U' {
                *floor = 1;
                *pos = tile_center(world.down.0, world.down.1);
            } else {
                *floor = 0;
                *pos = tile_center(world.up.0, world.up.1);
            }
            *lock = true;
            return true;
        }
    } else {
        *lock = false;
    }
    false
}

// ---------------------------------------------------------------- entitas

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Host,
    Thief,
}
#[derive(Clone, Copy, PartialEq)]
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
}

struct Noise {
    pos: Vec2,
    floor: usize,
    age: f32,
    life: f32,
    yaw: f32,
}
struct Item {
    key: bool,
    value: u32,
    pos: Vec2,
    floor: usize,
    taken: bool,
    fallen: bool,
    col: Color,
    phase: f32,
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
    lock: bool,
    goal_t: f32,
    field: Vec<i32>,
    bias: usize,
    target: Vec2,
    target_floor: usize,
    col: Color,
    anim: f32,
    gait: f32,
    dead_t: f32,
}
struct Host {
    pos: Vec2,
    floor: usize,
    yaw: f32,
    shells: u32,
    reload_t: f32,
    cd: f32,
    human: bool,
    lock: bool,
    flash: f32,
    feel: bool,
    field: Vec<i32>,
    goal_t: f32,
    wander: Option<(usize, i32, i32)>,
    anim: f32,
    gait: f32,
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
fn loot_def(i: usize) -> (u32, Color) {
    match i % 6 {
        0 => (800, Color::new(0.2, 0.9, 1.0, 1.0)),
        1 => (500, Color::new(1.0, 0.4, 0.8, 1.0)),
        2 => (300, Color::new(0.5, 1.0, 0.5, 1.0)),
        3 => (600, Color::new(1.0, 0.6, 0.1, 1.0)),
        4 => (200, Color::new(0.8, 0.8, 1.0, 1.0)),
        _ => (400, Color::new(1.0, 1.0, 0.4, 1.0)),
    }
}

// ---------------------------------------------------------------- game

struct Game {
    world: World,
    role: Role,
    host: Host,
    thieves: Vec<Thief>,
    items: Vec<Item>,
    noises: Vec<Noise>,
    keys: usize,
    loot: u32,
    state: State,
    msg: String,
    msg_t: f32,
    pitch: f32,
    fade: f32,
    sfx: Vec<(Sfx, f32)>,
    time: f32,
    kills: usize,
    end_t: f32,
    local: usize,       // 0 = tuan rumah, 1.. = pencuri ke-(n-1)
    inputs: [Input; 11], // input tiap pemain (indeks sama dengan `local`)
    events: Vec<(Sfx, Vec2, usize)>,
}

impl Game {
    fn new(role: Role, n: usize) -> Game {
        let world = World::new();
        let n = n.clamp(1, 10);
        let far = |x: i32, y: i32, ax: i32, ay: i32, r: f32| -> bool {
            (((x - ax) * (x - ax) + (y - ay) * (y - ay)) as f32).sqrt() >= r
        };
        let mut free: Vec<(usize, i32, i32)> = Vec::new();
        for f in 0..FLOORS {
            for y in 0..MH as i32 {
                for x in 0..MW as i32 {
                    if world.at(f, x, y) != b'.' {
                        continue;
                    }
                    if f == 0 && !far(x, y, 20, 12, 6.0) {
                        continue;
                    }
                    if f == 1 && !far(x, y, 10, 2, 3.0) {
                        continue;
                    }
                    free.push((f, x, y));
                }
            }
        }
        for i in (1..free.len()).rev() {
            let j = rand::gen_range(0usize, i + 1);
            free.swap(i, j);
        }
        let mut items = Vec::new();
        for k in 0..KEYS_NEEDED {
            let fl = k % 2;
            let idx = free.iter().position(|t| t.0 == fl).unwrap();
            let (f, x, y) = free.remove(idx);
            items.push(Item {
                key: true,
                value: 0,
                pos: tile_center(x, y),
                floor: f,
                taken: false,
                fallen: false,
                col: Color::new(1.0, 0.85, 0.1, 1.0),
                phase: k as f32,
            });
        }
        for k in 0..14 {
            let fl = k % 2;
            let idx = free.iter().position(|t| t.0 == fl).unwrap();
            let (f, x, y) = free.remove(idx);
            let (value, col) = loot_def(k);
            items.push(Item {
                key: false,
                value,
                pos: tile_center(x, y),
                floor: f,
                taken: false,
                fallen: false,
                col,
                phase: k as f32,
            });
        }
        let spawn = [
            (20, 12),
            (19, 12),
            (20, 11),
            (19, 11),
            (18, 12),
            (18, 11),
            (20, 10),
            (19, 10),
            (17, 12),
            (17, 11),
        ];
        let mut thieves = Vec::new();
        for i in 0..n {
            let (sx, sy) = spawn[i];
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
                lock: false,
                goal_t: 0.0,
                field: Vec::new(),
                bias: i,
                target: Vec2::ZERO,
                target_floor: 0,
                col: thief_color(i),
                anim: 0.0,
                gait: 0.0,
                dead_t: 0.0,
            });
        }
        let host = Host {
            pos: tile_center(10, 2),
            floor: 1,
            yaw: rand::gen_range(0.0f32, 2.0 * PI),
            shells: 2,
            reload_t: 0.0,
            cd: 0.0,
            human: role == Role::Host,
            lock: false,
            flash: 0.0,
            feel: false,
            field: Vec::new(),
            goal_t: 0.0,
            wander: None,
            anim: 0.0,
            gait: 0.0,
        };
        let msg = if role == Role::Host {
            "Dengarkan langkah mereka. Tembak siluet merah!".to_string()
        } else {
            "Pintu terkunci! Cari 5 kunci dan harta. Jangan berlari di dekat tuan rumah.".to_string()
        };
        Game {
            world,
            role,
            host,
            thieves,
            items,
            noises: Vec::new(),
            keys: 0,
            loot: 0,
            state: State::Playing,
            msg,
            msg_t: 5.0,
            pitch: 0.0,
            fade: 0.0,
            sfx: Vec::new(),
            time: 0.0,
            kills: 0,
            end_t: 0.0,
            local: if role == Role::Host { 0 } else { 1 },
            inputs: [Input::default(); 11],
            events: Vec::new(),
        }
    }

    fn view_thief(&self) -> usize {
        let me = self.local.saturating_sub(1);
        if self.thieves[me].alive {
            me
        } else {
            self.thieves.iter().position(|t| t.alive).unwrap_or(0)
        }
    }
    fn listener(&self) -> (Vec2, usize) {
        if self.role == Role::Host {
            (self.host.pos, self.host.floor)
        } else {
            let t = &self.thieves[self.view_thief()];
            (t.pos, t.floor)
        }
    }
    fn sfx_at(&mut self, s: Sfx, pos: Vec2, floor: usize) {
        self.events.push((s, pos, floor));
        let (lp, lf) = self.listener();
        let d = (pos - lp).length();
        let mut vol = (1.0 - d / 28.0).clamp(0.0, 1.0);
        if lf != floor {
            vol *= 0.4;
        }
        if self.role == Role::Host {
            vol = (vol * 1.3).min(1.0);
        }
        if vol > 0.03 {
            self.sfx.push((s, vol));
        }
    }
    fn emit_noise(&mut self, pos: Vec2, floor: usize, crash: bool, yaw: f32) {
        self.noises.push(Noise {
            pos,
            floor,
            age: 0.0,
            life: if crash { 4.0 } else { 2.6 },
            yaw,
        });
        self.sfx_at(if crash { Sfx::Crash } else { Sfx::Step }, pos, floor);
    }
    fn say(&mut self, s: &str, t: f32) {
        self.msg = s.to_string();
        self.msg_t = t;
    }

    fn update(&mut self, dt: f32, inp: &Input) {
        self.events.clear();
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
        self.fade = (self.fade - dt * 2.5).max(0.0);
        for n in self.noises.iter_mut() {
            n.age += dt;
        }
        self.noises.retain(|n| n.age < n.life);
        for it in self.items.iter_mut() {
            it.phase += dt;
        }
        self.inputs[self.local] = *inp;
        let host_inp = self.inputs[0];
        self.update_host(dt, &host_inp);
        for i in 0..self.thieves.len() {
            let thief_inp = self.inputs[i + 1];
            self.update_thief(i, dt, &thief_inp);
        }
        self.update_items();
        self.check_end();
    }

    // ---------------- tuan rumah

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
        let dir = vec2(self.host.yaw.cos(), self.host.yaw.sin());
        self.sfx_at(Sfx::Shot, origin, floor);
        if self.host.shells == 0 {
            self.start_reload();
        }
        let mut killed = 0;
        for t in self.thieves.iter_mut() {
            if !t.alive || t.floor != floor {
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
            if !los(&self.world, floor, origin, t.pos) {
                continue;
            }
            t.hp -= if along < 6.0 { 100.0 } else { 55.0 };
            if t.hp <= 0.0 {
                t.alive = false;
                killed += 1;
            }
        }
        if killed > 0 {
            self.kills += killed;
            let alive = self.thieves.iter().filter(|t| t.alive).count();
            let m = format!("Pencuri tertembak! Tersisa {}", alive);
            self.say(&m, 2.0);
        }
    }

    fn update_host(&mut self, dt: f32, inp: &Input) {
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
            let np = try_move(&self.world, h.floor, h.pos, dir * sp * dt, 0.4);
            h.anim += (np - h.pos).length();
            h.pos = np;
            if inp.fire {
                self.host_fire();
            }
            if inp.reload {
                self.start_reload();
            }
        } else {
            self.bot_host(dt);
        }
        let tele = {
            let h = &mut self.host;
            portal(&self.world, &mut h.floor, &mut h.pos, &mut h.lock)
        };
        if tele && self.local == 0 {
            self.fade = 0.5;
        }
        if self.host.shells == 0 && self.host.reload_t <= 0.0 {
            self.start_reload();
        }
        let moved = (self.host.pos - prev).length();
        let tg = if moved > 0.4 * dt { 1.0 } else { 0.0 };
        self.host.gait += (tg - self.host.gait) * (dt * 8.0).min(1.0);
    }

    fn bot_host(&mut self, dt: f32) {
        let hpos = self.host.pos;
        let hf = self.host.floor;
        let mut best: Option<usize> = None;
        let mut bs = f32::MAX;
        for (i, n) in self.noises.iter().enumerate() {
            let pen = if n.floor != hf { 6.0 } else { 0.0 };
            let s = n.age * 1.5 + (n.pos - hpos).length() * 0.1 + pen;
            if s < bs {
                bs = s;
                best = Some(i);
            }
        }
        self.host.goal_t -= dt;
        if self.host.goal_t <= 0.0 {
            self.host.goal_t = 0.5;
            let mut goal: Option<(usize, i32, i32)> = None;
            if let Some(i) = best {
                let n = &self.noises[i];
                let (x, y) = tile_of(n.pos);
                if self.world.walkable(n.floor, x, y) {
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
        if let Some((nf, nx, ny)) = next_step(&self.world, &self.host.field, hf, tx, ty) {
            if nf == hf {
                let d = tile_center(nx, ny) - hpos;
                if d.length() > 0.05 {
                    let dir = d.normalize();
                    self.host.yaw = turn_toward(self.host.yaw, dir.y.atan2(dir.x), dt * 8.0);
                    let np = try_move(&self.world, hf, hpos, dir * 2.5 * dt, 0.4);
                    self.host.anim += (np - hpos).length();
                    self.host.pos = np;
                }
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
        self.thieves[i].goal_t -= dt;
        if self.thieves[i].goal_t <= 0.0 {
            self.thieves[i].goal_t = 0.7;
            let bias = self.thieves[i].bias;
            let keys_done = self.keys >= KEYS_NEEDED;
            let mut best: Option<(f32, usize, i32, i32, Vec2)> = None;
            for (k, it) in self.items.iter().enumerate() {
                if it.taken {
                    continue;
                }
                let floor_pen = if it.floor != fl { 10.0 } else { 0.0 };
                let jitter = ((bias * 7 + k * 13) % 6) as f32;
                let mut s = (it.pos - pos).length() + floor_pen + jitter;
                if it.key {
                    if !keys_done {
                        s *= 0.6;
                    }
                } else if keys_done {
                    if s > 14.0 {
                        continue;
                    }
                } else {
                    s *= 1.3;
                }
                let (x, y) = tile_of(it.pos);
                if best.map_or(true, |b| s < b.0) {
                    best = Some((s, it.floor, x, y, it.pos));
                }
            }
            let (gf, gx, gy, gp) = match best {
                Some((_, f, x, y, p)) => (f, x, y, p),
                None => (0usize, 20, 12, tile_center(21, 12)),
            };
            self.thieves[i].target = gp;
            self.thieves[i].target_floor = gf;
            self.thieves[i].field = dist_field(&self.world, gf, gx, gy);
        }
        let run = self.host.floor == fl && (self.host.pos - pos).length() < 9.0;
        let tgt = self.thieves[i].target;
        let tf = self.thieves[i].target_floor;
        let mut dir = Vec2::ZERO;
        if tf == fl && (tgt - pos).length() < 2.2 {
            dir = (tgt - pos).normalize_or_zero();
        } else {
            let (tx, ty) = tile_of(pos);
            if let Some((nf, nx, ny)) = next_step(&self.world, &self.thieves[i].field, fl, tx, ty) {
                if nf == fl {
                    dir = (tile_center(nx, ny) - pos).normalize_or_zero();
                }
            }
        }
        (dir, run)
    }

    fn update_thief(&mut self, i: usize, dt: f32, inp: &Input) {
        if !self.thieves[i].alive {
            return;
        }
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
        } else {
            let (d, r) = self.bot_thief_dir(i, dt);
            if d.length() > 0.01 {
                let y = self.thieves[i].yaw;
                self.thieves[i].yaw = turn_toward(y, d.y.atan2(d.x), dt * 8.0);
            }
            dir = d;
            run = r;
        }
        let sp = if run { 4.4 } else { 2.3 };
        let world = &self.world;
        let t = &mut self.thieves[i];
        let np = try_move(world, t.floor, t.pos, dir * sp * dt, 0.4);
        let moved = (np - t.pos).length();
        t.pos = np;
        t.moving = moved > 0.01;
        t.running = run && t.moving;
        let tg = if !t.moving { 0.0 } else if t.running { 2.0 } else { 1.0 };
        t.gait += (tg - t.gait) * (dt * 8.0).min(1.0);
        t.anim += moved;
        let tele = portal(world, &mut t.floor, &mut t.pos, &mut t.lock);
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
        if tele && self.local == i + 1 {
            self.fade = 0.5;
        }
        if emit {
            self.emit_noise(p, f, false, yw);
        }
    }

    fn update_items(&mut self) {
        let mut ev: Vec<(Vec2, usize, u8)> = Vec::new();
        let mut key_msg = false;
        for t in &self.thieves {
            if !t.alive {
                continue;
            }
            for it in self.items.iter_mut() {
                if it.taken || it.floor != t.floor {
                    continue;
                }
                let d = (it.pos - t.pos).length();
                if !it.key && !it.fallen && t.running && d < 1.5 {
                    it.fallen = true;
                    ev.push((it.pos, it.floor, 0));
                }
                if d < 0.9 {
                    it.taken = true;
                    if it.key {
                        self.keys += 1;
                        key_msg = true;
                    } else {
                        self.loot += it.value;
                    }
                    ev.push((it.pos, it.floor, 1));
                }
            }
        }
        for (p, f, k) in ev {
            if k == 0 {
                self.emit_noise(p, f, true, 0.0);
            } else {
                self.sfx_at(Sfx::Pickup, p, f);
            }
        }
        if key_msg && self.role == Role::Thief {
            let m = format!("Kunci ditemukan! {}/{}", self.keys, KEYS_NEEDED);
            self.say(&m, 2.0);
        }
    }

    fn check_end(&mut self) {
        if self.thieves.iter().all(|t| !t.alive) {
            self.state = State::HostWin;
            return;
        }
        let dc = tile_center(21, 12);
        for t in &self.thieves {
            if t.alive && t.floor == 0 && (t.pos - dc).length() < 2.3 && self.keys >= KEYS_NEEDED {
                self.state = State::ThievesWin;
                return;
            }
        }
        if self.role == Role::Thief && self.msg_t <= 0.0 {
            let t = &self.thieves[self.view_thief()];
            if t.alive && t.floor == 0 && (t.pos - dc).length() < 2.6 && self.keys < KEYS_NEEDED {
                let m = format!("Pintu terkunci! Kunci {}/{}", self.keys, KEYS_NEEDED);
                self.say(&m, 1.5);
            }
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
        let bob = (h_anim * 8.0).cos().abs() * 0.035 * h_gait.clamp(0.0, 2.0);
        let cam_y = vf as f32 * FLOOR_H + if host_view { 1.6 } else { 1.5 } + bob;
        let cam_pos = vec3(vpos.x, cam_y, vpos.y);
        let front = vec3(
            yaw.cos() * self.pitch.cos(),
            self.pitch.sin(),
            yaw.sin() * self.pitch.cos(),
        );
        clear_background(if host_view {
            Color::new(0.0, 0.0, 0.015, 1.0)
        } else {
            Color::new(0.02, 0.02, 0.04, 1.0)
        });
        set_camera(&Camera3D {
            position: cam_pos,
            target: cam_pos + front,
            up: vec3(0.0, 1.0, 0.0),
            fovy: 1.2,
            ..Default::default()
        });
        if host_view {
            self.draw_dark();
        } else {
            self.draw_lit(cam_pos, vf);
        }
        self.draw_viewmodel(cam_pos, front, host_view);
        set_default_camera();
        self.draw_hud(w, h, mobile, ts, vf);
    }

    fn draw_lit(&self, cam: Vec3, vf: usize) {
        let base = vf as f32 * FLOOR_H;
        draw_cube(
            vec3(MW as f32 * TILE / 2.0, base + WALL_H + 0.06, MH as f32 * TILE / 2.0),
            vec3(MW as f32 * TILE, 0.1, MH as f32 * TILE),
            None,
            Color::new(0.1, 0.09, 0.09, 1.0),
        );
        let (cx, cy) = tile_of(vec2(cam.x, cam.z));
        let rr = 7;
        for dy in -rr..=rr {
            for dx in -rr..=rr {
                let x = cx + dx;
                let y = cy + dy;
                if x < 0 || y < 0 || x >= MW as i32 || y >= MH as i32 {
                    continue;
                }
                let c = self.world.at(vf, x, y);
                let ctr = tile_center(x, y);
                let d = ((ctr.x - cam.x).powi(2) + (ctr.y - cam.z).powi(2)).sqrt();
                let wire = shade(Color::new(0.12, 0.09, 0.07, 1.0), d);
                match c {
                    b'#' => {
                        let p = vec3(ctr.x, base + WALL_H / 2.0, ctr.y);
                        let s = vec3(TILE, WALL_H, TILE);
                        draw_cube(p, s, None, shade(Color::new(0.62, 0.55, 0.48, 1.0), d));
                        draw_cube_wires(p, s, wire);
                    }
                    b'X' => {
                        let p = vec3(ctr.x, base + WALL_H / 2.0, ctr.y);
                        let s = vec3(TILE, WALL_H, TILE);
                        let col = if self.keys >= KEYS_NEEDED {
                            Color::new(0.2, 0.8, 0.3, 1.0)
                        } else {
                            Color::new(0.45, 0.22, 0.08, 1.0)
                        };
                        draw_cube(p, s, None, shade(col, d));
                        draw_cube_wires(p, s, shade(GOLD, d));
                    }
                    _ => {
                        let fc = if (x + y) % 2 == 0 {
                            Color::new(0.34, 0.26, 0.2, 1.0)
                        } else {
                            Color::new(0.3, 0.22, 0.17, 1.0)
                        };
                        draw_cube(
                            vec3(ctr.x, base - 0.05, ctr.y),
                            vec3(TILE, 0.1, TILE),
                            None,
                            shade(fc, d),
                        );
                        if c == b'T' {
                            let p = vec3(ctr.x, base + 0.425, ctr.y);
                            let s = vec3(1.5, 0.85, 1.5);
                            draw_cube(p, s, None, shade(Color::new(0.45, 0.28, 0.14, 1.0), d));
                            draw_cube_wires(p, s, wire);
                        } else if c == b'U' || c == b'D' {
                            let col = if c == b'U' {
                                Color::new(1.0, 0.55, 0.15, 1.0)
                            } else {
                                Color::new(0.2, 0.7, 0.9, 1.0)
                            };
                            for k in 0..5 {
                                let hh = 0.18 * (k as f32 + 1.0);
                                draw_cube(
                                    vec3(ctr.x - 0.8 + k as f32 * 0.4, base + hh / 2.0, ctr.y),
                                    vec3(0.4, hh, TILE * 0.9),
                                    None,
                                    shade(col, d),
                                );
                            }
                            draw_line_3d(
                                vec3(ctr.x, base + 0.3, ctr.y),
                                vec3(ctr.x, base + WALL_H, ctr.y),
                                shade(col, d),
                            );
                        }
                    }
                }
            }
        }
        // barang
        for it in &self.items {
            if it.taken || it.floor != vf {
                continue;
            }
            let d = ((it.pos.x - cam.x).powi(2) + (it.pos.y - cam.z).powi(2)).sqrt();
            if d > 16.0 {
                continue;
            }
            let bob = (it.phase * 2.0).sin() * 0.08;
            if it.key {
                let p = vec3(it.pos.x, base + 0.9 + bob, it.pos.y);
                draw_sphere(p, 0.2, None, shade(it.col, d * 0.5));
                draw_cube(p + vec3(0.0, -0.3, 0.0), vec3(0.08, 0.35, 0.08), None, shade(it.col, d * 0.5));
                draw_line_3d(p, vec3(p.x, base + WALL_H, p.z), shade(it.col, d * 0.6));
            } else {
                let y = if it.fallen { base + 0.2 } else { base + 0.9 + bob };
                draw_sphere(vec3(it.pos.x, y, it.pos.y), 0.22, None, shade(it.col, d));
            }
        }
        // orang
        for (i, t) in self.thieves.iter().enumerate() {
            if t.floor != vf {
                continue;
            }
            if self.role == Role::Thief && i == self.view_thief() {
                continue;
            }
            let d = ((t.pos.x - cam.x).powi(2) + (t.pos.y - cam.z).powi(2)).sqrt();
            if d > 16.0 {
                continue;
            }
            let look = Look {
                skin: Color::new(0.85, 0.68, 0.55, 1.0),
                shirt: t.col,
                pants: Color::new(0.14, 0.14, 0.2, 1.0),
                accent: Color::new(0.07, 0.07, 0.07, 1.0),
                thief: true,
            };
            let pose = Pose {
                yaw: t.yaw,
                phase: t.anim * 4.0,
                gait: if t.alive { t.gait } else { 0.0 },
                death: if t.alive { 0.0 } else { (t.dead_t * 2.5).min(1.0) },
                recoil: 0.0,
                reload: 0.0,
                time: self.time,
            };
            draw_human(vec3(t.pos.x, base, t.pos.y), &look, &pose, d, 1.0, true, false);
        }
        if self.host.floor == vf {
            let hs = &self.host;
            let d = ((hs.pos.x - cam.x).powi(2) + (hs.pos.y - cam.z).powi(2)).sqrt();
            let look = Look {
                skin: Color::new(0.9, 0.75, 0.65, 1.0),
                shirt: Color::new(0.55, 0.12, 0.2, 1.0),
                pants: Color::new(0.3, 0.3, 0.36, 1.0),
                accent: Color::new(0.72, 0.72, 0.72, 1.0),
                thief: false,
            };
            let pose = Pose {
                yaw: hs.yaw,
                phase: hs.anim * 4.0,
                gait: hs.gait,
                death: 0.0,
                recoil: (hs.flash / 0.15).clamp(0.0, 1.0),
                reload: if hs.reload_t > 0.0 { (1.0 - hs.reload_t / 3.0).max(0.001) } else { 0.0 },
                time: self.time,
            };
            draw_human(vec3(hs.pos.x, base, hs.pos.y), &look, &pose, d, 1.0, true, true);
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
                (p(-0.05 + (self.time * 3.0).sin() * 0.18, -0.12, 0.6 + (self.time * 3.0).cos() * 0.04), true)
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
            for sg in [-1.0f32, 1.0] {
                let pl = ph + if sg > 0.0 { 0.0 } else { PI };
                let sw = pl.sin() * 0.09 * g;
                let hand = p(sg * 0.22 + bx, -0.25 + by + pl.cos() * 0.03 * g, 0.5 + sw);
                limb(p(sg * 0.38, -0.45, 0.0), hand, 0.04, sleeve, true);
                obox(hand, right * 0.035, upc * 0.03, front * 0.05, glove, true);
            }
        }
    }

    fn draw_dark(&self) {
        let hp = self.host.pos;
        let f = self.host.floor;
        let base = f as f32 * FLOOR_H;
        let r = if self.host.feel { 5.0 } else { 2.6 };
        let (cx, cy) = tile_of(hp);
        let rr = 4;
        for dy in -rr..=rr {
            for dx in -rr..=rr {
                let x = cx + dx;
                let y = cy + dy;
                if x < 0 || y < 0 || x >= MW as i32 || y >= MH as i32 {
                    continue;
                }
                let c = self.world.at(f, x, y);
                let ctr = tile_center(x, y);
                let d = (ctr - hp).length();
                if d > r + 1.0 {
                    continue;
                }
                let a = (1.0 - d / (r + 1.0)).clamp(0.0, 1.0) * 0.85;
                match c {
                    b'#' | b'X' => {
                        let col = if c == b'X' {
                            Color::new(1.0, 0.8, 0.2, a)
                        } else {
                            Color::new(0.35, 0.75, 1.0, a)
                        };
                        draw_cube_wires(vec3(ctr.x, base + WALL_H / 2.0, ctr.y), vec3(TILE, WALL_H, TILE), col);
                    }
                    b'T' => draw_cube_wires(
                        vec3(ctr.x, base + 0.425, ctr.y),
                        vec3(1.5, 0.85, 1.5),
                        Color::new(0.6, 0.9, 0.5, a),
                    ),
                    b'U' | b'D' => draw_cube_wires(
                        vec3(ctr.x, base + 0.45, ctr.y),
                        vec3(TILE, 0.9, TILE),
                        Color::new(1.0, 0.6, 0.2, a),
                    ),
                    _ => {}
                }
            }
        }
        for n in &self.noises {
            if n.floor != f {
                continue;
            }
            let life = 1.0 - n.age / n.life;
            let blink = 0.5 + 0.5 * (self.time * 2.2 + n.pos.x).sin();
            let a = (0.1 + 0.3 * blink) * life;
            let red = Color::new(1.0, 0.08, 0.08, 1.0);
            let look = Look { skin: red, shirt: red, pants: red, accent: red, thief: false };
            let pose = Pose {
                yaw: n.yaw,
                phase: self.time * 9.0 + n.pos.x,
                gait: 2.0,
                death: 0.0,
                recoil: 0.0,
                reload: 0.0,
                time: self.time,
            };
            draw_human(vec3(n.pos.x, base, n.pos.y), &look, &pose, 0.0, a, false, false);
        }
    }

    fn draw_hud(&self, w: f32, h: f32, mobile: bool, ts: &Touchy, vf: usize) {
        let fs = h * 0.045;
        if self.role == Role::Host {
            // moncong tembak
            if self.host.flash > 0.0 {
                draw_rectangle(0.0, 0.0, w, h, Color::new(1.0, 0.8, 0.3, (self.host.flash * 4.0).min(0.7)));
            }
            draw_circle(w / 2.0, h / 2.0, 3.0, Color::new(1.0, 1.0, 1.0, 0.3));
            for s in 0..2u32 {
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
            for n in &self.noises {
                let life = 1.0 - n.age / n.life;
                if n.floor > self.host.floor {
                    up = true;
                }
                if n.floor < self.host.floor {
                    down = true;
                }
                let dv = n.pos - self.host.pos;
                if n.floor == self.host.floor && dv.length() > 1.5 {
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
                &format!("KUNCI {}/{}   HARTA {}   LANTAI {}", self.keys, KEYS_NEEDED, self.loot, vf + 1),
                12.0,
                fs + 4.0,
                fs,
                GOLD,
            );
            let vt = &self.thieves[self.view_thief()];
            if !self.thieves[0].alive {
                text_c("KAMU TERTEMBAK - menonton rekan", w / 2.0, h * 0.12, fs, RED);
            } else if vt.running {
                draw_text("LARI (berisik!)", 12.0, fs * 2.2, fs * 0.8, ORANGE);
            }
        }
        if self.msg_t > 0.0 {
            text_c(&self.msg, w / 2.0, h * 0.2, fs * 1.1, WHITE);
        }
        if self.fade > 0.0 {
            draw_rectangle(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.0, (self.fade * 2.0).min(1.0)));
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
                format!("Semua pencuri tertembak ({})", self.kills)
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
                    draw_rectangle(ox + x as f32 * s, oy + y as f32 * s, s, s, col);
                }
            }
        }
        let mp = |p: Vec2| vec2(ox + p.x / TILE * s, oy + p.y / TILE * s);
        for it in &self.items {
            if it.taken || it.floor != vf {
                continue;
            }
            let p = mp(it.pos);
            draw_circle(p.x, p.y, s * 0.4, if it.key { YELLOW } else { SKYBLUE });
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
    Color::new(c.r * k, c.g * k, c.b * k, c.a)
}

// ---------------------------------------------------------------- model manusia (rig + animasi)

/// Kotak berorientasi bebas (3 vektor setengah-sisi) dengan pencahayaan per sisi.
fn obox(c: Vec3, ax: Vec3, ay: Vec3, az: Vec3, col: Color, lit: bool) {
    let light = vec3(0.4, 0.8, 0.3).normalize();
    let axes = [ax, ay, az];
    let mut vertices: Vec<Vertex> = Vec::with_capacity(24);
    let mut indices: Vec<u16> = Vec::with_capacity(36);
    for a in 0..3 {
        let u = axes[(a + 1) % 3];
        let v = axes[(a + 2) % 3];
        for sg in [-1.0f32, 1.0] {
            let n = axes[a] * sg;
            let k = if lit {
                0.45 + 0.55 * (n.normalize_or_zero().dot(light) * 0.5 + 0.5)
            } else {
                1.0
            };
            let cc = Color::new(col.r * k, col.g * k, col.b * k, col.a);
            let cf = c + n;
            let base = vertices.len() as u16;
            for (su, sv) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)] {
                let p = cf + u * su + v * sv;
                vertices.push(Vertex::new(p.x, p.y, p.z, 0.0, 0.0, cc));
            }
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    draw_mesh(&Mesh {
        vertices,
        indices,
        texture: None,
    });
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
    let f = vec3(yaw.cos(), 0.0, yaw.sin());
    let r = vec3(-yaw.sin(), 0.0, yaw.cos());
    let u = vec3(0.0, 1.0, 0.0);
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
    let lean = 0.05 + 0.1 * g;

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
        limb(w(hx, y0, 0.0), w(hx, knee_y, knee_z), 0.07, pants, lit);
        limb(w(hx, knee_y, knee_z), w(hx, ank_y, ank_z), 0.06, pants, lit);
        limb(w(hx, ank_y, ank_z - 0.03), w(hx, ank_y, ank_z + 0.2), 0.05, dark, lit);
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

    // shotgun
    let mut gun_o = Vec3::ZERO;
    let mut gd = Vec3::ZERO;
    let mut pump = 0.0f32;
    let mut grip = Vec3::ZERO;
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
        grip = gun_o - gd * 0.05 - fu * 0.05;
        fore = if rl > 0.0 && rl < 0.8 {
            gun_o + gd * 0.12 - fu * 0.12 + r * ((rl * 24.0).sin() * 0.03)
        } else {
            gun_o + gd * (0.42 - pump) - fu * 0.06
        };
        let wood = sc(Color::new(0.4, 0.25, 0.12, 1.0));
        let steel = sc(Color::new(0.17, 0.17, 0.19, 1.0));
        limb(gun_o + gd * 0.1, gun_o + gd * 0.85, 0.022, steel, lit);
        limb(gun_o + gd * 0.1 - fu * 0.045, gun_o + gd * 0.7 - fu * 0.045, 0.018, steel, lit);
        limb(gun_o + gd * (0.4 - pump) - fu * 0.05, gun_o + gd * (0.62 - pump) - fu * 0.05, 0.03, wood, lit);
        limb(gun_o - gd * 0.05, gun_o + gd * 0.12, 0.035, steel, lit);
        limb(gun_o - gd * 0.05, gun_o - gd * 0.38 - fu * 0.08, 0.035, wood, lit);
        if kick > 0.5 {
            draw_sphere(gun_o + gd * 0.92, 0.1, None, Color::new(1.0, 0.8, 0.3, alpha));
        }
    }

    // lengan
    for sg in [-1.0f32, 1.0] {
        let sh = w(sg * 0.21, sh_y - 0.03, chest_z - twist * sg);
        let (elbow, hand);
        if gun {
            hand = if sg > 0.0 { grip } else { fore };
            elbow = two_bone(sh, hand, 0.28, 0.26, -u + r * sg * 0.7);
        } else {
            let pl = p + if sg > 0.0 { 0.0 } else { PI };
            let ta = amp * 1.1 * pl.sin();
            let fa = ta + 0.25 + 0.4 * g;
            let ey = sh_y - 0.03 - 0.28 * ta.cos();
            let ez = chest_z + 0.28 * ta.sin();
            elbow = w(sg * 0.23, ey, ez);
            hand = w(sg * 0.23, ey - 0.26 * fa.cos(), ez + 0.26 * fa.sin());
        }
        limb(sh, elbow, 0.05, shirt, lit);
        limb(elbow, hand, 0.042, shirt, lit);
        obox(hand, r * 0.035, fu * 0.04, ff * 0.04, skin, lit);
    }

    // kepala
    let neck = w(0.0, sh_y + 0.04, chest_z);
    let head_c = w(0.0, sh_y + 0.2, chest_z + lean * 0.1);
    limb(neck, head_c - fu * 0.08, 0.04, skin, lit);
    obox(head_c, r * 0.095, fu * 0.115, ff * 0.1, skin, lit);
    obox(head_c + fu * 0.11, r * 0.1, fu * 0.035, ff * 0.105, accent, lit);
    let band = if look.thief { dark } else { sc(Color::new(0.85, 0.85, 0.8, 1.0)) };
    obox(head_c + fu * 0.02 + ff * 0.005, r * 0.1, fu * 0.032, ff * 0.103, band, lit);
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
}

fn buttons(role: Role) -> Vec<(Rect, &'static str, u8)> {
    let w = screen_width();
    let h = screen_height();
    let s = h * 0.16;
    let mut v = vec![(Rect::new(w - s, 8.0, s * 0.9, s * 0.5), "MENU", 4u8)];
    match role {
        Role::Host => {
            v.push((Rect::new(w - s * 1.8, h - s * 1.9, s * 1.5, s * 1.5), "TEMBAK", 0));
            v.push((Rect::new(w - s * 3.0, h - s * 1.3, s, s), "RELOAD", 1));
            v.push((Rect::new(w - s * 3.0, h - s * 2.5, s, s), "RABA", 2));
        }
        Role::Thief => {
            v.push((Rect::new(w - s * 1.8, h - s * 1.9, s * 1.5, s * 1.5), "LARI", 3));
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
            0 => ICON_FIRE,
            1 => ICON_RELOAD,
            2 => ICON_HAND,
            3 => ICON_RUN,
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

fn read_pc(last: &mut Vec2) -> Input {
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
    Input {
        mv,
        look,
        run: is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift),
        fire: is_mouse_button_pressed(MouseButton::Left) || is_key_pressed(KeyCode::Space),
        reload: is_key_pressed(KeyCode::R),
        feel: is_key_down(KeyCode::E) || is_mouse_button_down(MouseButton::Right),
        back: is_key_pressed(KeyCode::Escape),
    }
}

fn read_touch(role: Role, ts: &mut Touchy) -> Input {
    let w = screen_width();
    let h = screen_height();
    let btns = buttons(role);
    let mut inp = Input::default();
    for t in touches() {
        let p = t.position;
        let started = matches!(t.phase, TouchPhase::Started);
        let ended = matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled);
        if started {
            if let Some(b) = btns.iter().find(|b| b.0.contains(p)) {
                match b.2 {
                    0 => inp.fire = true,
                    1 => inp.reload = true,
                    4 => inp.back = true,
                    _ => {}
                }
            } else if p.x < w * 0.45 && ts.joy_id.is_none() {
                ts.joy_id = Some(t.id);
                ts.joy_org = p;
                ts.joy_pos = p;
            } else if p.x >= w * 0.45 && ts.look_id.is_none() {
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
    inp
}

fn tap_pos() -> Option<Vec2> {
    for t in touches() {
        if matches!(t.phase, TouchPhase::Started) {
            return Some(t.position);
        }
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

fn make_wav(s: &[f32]) -> Vec<u8> {
    let mut data = Vec::with_capacity(s.len() * 2);
    for v in s {
        let i = (v.clamp(-1.0, 1.0) * 30000.0) as i16;
        data.extend_from_slice(&i.to_le_bytes());
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend(data);
    out
}
fn synth(secs: f32, f: impl Fn(f32, &mut Lcg) -> f32) -> Vec<u8> {
    let n = (secs * RATE as f32) as usize;
    let mut r = Lcg(12345);
    let v: Vec<f32> = (0..n).map(|i| f(i as f32 / RATE as f32, &mut r)).collect();
    make_wav(&v)
}

struct Sounds {
    shot: Option<Sound>,
    reload: Option<Sound>,
    pickup: Option<Sound>,
    step: Option<Sound>,
    crash: Option<Sound>,
}
impl Sounds {
    async fn load() -> Sounds {
        let shot = synth(0.6, |t, r| (r.next() * 0.9 + (t * 2.0 * PI * 60.0).sin() * 0.7) * (-t * 8.0).exp());
        let reload = synth(0.6, |t, r| {
            let c = |t0: f32| {
                let u = t - t0;
                if u >= 0.0 && u < 0.06 {
                    (-u * 60.0).exp()
                } else {
                    0.0
                }
            };
            (c(0.0) + c(0.3)) * (r.next() * 0.4 + (t * 2.0 * PI * 900.0).sin() * 0.5)
        });
        let pickup = synth(0.25, |t, _| {
            let f = if t < 0.1 { 880.0 } else { 1320.0 };
            (t * 2.0 * PI * f).sin() * 0.4 * (-t * 6.0).exp()
        });
        let step = synth(0.12, |t, r| ((t * 2.0 * PI * 110.0).sin() * 0.8 + r.next() * 0.2) * (-t * 30.0).exp());
        let crash = synth(0.4, |t, r| (r.next() * 0.8 + (t * 2.0 * PI * 300.0).sin() * 0.3) * (-t * 9.0).exp());
        Sounds {
            shot: load_sound_from_bytes(&shot).await.ok(),
            reload: load_sound_from_bytes(&reload).await.ok(),
            pickup: load_sound_from_bytes(&pickup).await.ok(),
            step: load_sound_from_bytes(&step).await.ok(),
            crash: load_sound_from_bytes(&crash).await.ok(),
        }
    }
    fn play(&self, s: Sfx, vol: f32) {
        let snd = match s {
            Sfx::Shot => &self.shot,
            Sfx::Reload => &self.reload,
            Sfx::Pickup => &self.pickup,
            Sfx::Step => &self.step,
            Sfx::Crash => &self.crash,
        };
        if let Some(x) = snd {
            play_sound(x, PlaySoundParams { looped: false, volume: vol });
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

#[macroquad::main(window_conf)]
async fn main() {
    rand::srand(macroquad::miniquad::date::now() as u64);
    let sounds = Sounds::load().await;
    let mobile = cfg!(any(target_os = "android", target_os = "ios"));
    let mut in_menu = true;
    let mut role = Role::Thief;
    let mut n_thieves: usize = 3;
    let mut game: Option<Game> = None;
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
                "Pencuri terjebak di rumah terkunci. Tuan rumah buta, tapi bersenjata.",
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
                    "Pencuri: ikon orang berlari = lari (berisik, terlihat siluet merah).",
                    "Tuan rumah: ikon bidik = tembak, panah memutar = reload, tangan = raba.",
                ]
            } else {
                [
                    "WASD gerak, mouse/panah lihat, Shift lari, Esc menu.",
                    "Pencuri: lari = berisik. Tuan rumah: klik/Spasi tembak, R reload, E raba.",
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
                game = Some(Game::new(role, n_thieves));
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
            if let Some(g) = game.as_mut() {
                let inp = if mobile { read_touch(g.role, &mut ts) } else { read_pc(&mut last_mouse) };
                g.update(dt, &inp);
                for (s, v) in g.sfx.drain(..) {
                    sounds.play(s, v);
                }
                g.render(mobile, &ts);
                if inp.back {
                    to_menu = true;
                }
                if g.state != State::Playing && g.end_t > 1.2 {
                    if tap_pos().is_some() || is_key_pressed(KeyCode::Enter) {
                        to_menu = true;
                    }
                }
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
        next_frame().await;
    }
}
