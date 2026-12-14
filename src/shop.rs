// Mini market sebelum level, senter, sepatu anti suara, lockpick manual, dan obat bius.
use super::*;

const GOODS: [(&str, u32); 5] = [("Senter kecil", 150), ("Senter besar", 400), ("Sepatu anti suara", 500), ("Lockpick", 300), ("Obat bius (1x pakai)", 350)];
pub const START_MONEY: u32 = 1200;

#[derive(Default, Clone)]
pub struct Gear {
    pub money: u32,
    pub open: bool,
    pub owned: [bool; 5],
    pub light_on: bool,
    /// pintu yang dikunci sejak awal (tuan rumah, polisi, dan bot bisa melewatinya)
    pub locks: Vec<usize>,
    pick: Option<(usize, u8, f32)>, // pintu, pin terpasang, posisi jarum
    bot_t: f32,
    pub sleep_t: f32,
    /// posisi dan arah pandang pemain di dalam mini market
    at: Vec2,
    yaw: f32,
    pitch: f32,
}

fn tool_btn(i: usize) -> Rect {
    let (w, h) = (screen_width(), screen_height());
    Rect::new(w * (0.36 + 0.15 * i as f32), h * 0.09, w * 0.13, h * 0.08)
}

// posisi rak di lantai toko (x, z): kiri, dua di belakang, kanan
const SHELF: [(f32, f32); 5] = [(-4.2, 0.5), (-2.4, -3.2), (0.0, -3.2), (2.4, -3.2), (4.2, 0.5)];
const CASHIER: (f32, f32) = (-2.8, 2.6);
const EXIT: (f32, f32) = (0.0, 3.9);

fn blocked(p: Vec2) -> bool {
    let hit = |c: (f32, f32), hx: f32, hz: f32| (p.x - c.0).abs() < hx && (p.y - c.1).abs() < hz;
    p.x.abs() > 4.7 || p.y.abs() > 3.7 || SHELF.iter().any(|&c| hit(c, 0.95, 0.7)) || hit(CASHIER, 1.1, 0.75)
}

fn block(x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32, c: Color) {
    draw_cube(vec3(x, y, z), vec3(sx, sy, sz), None, c);
    draw_cube_wires(vec3(x, y, z), vec3(sx, sy, sz), Color::new(0.0, 0.0, 0.0, 0.35));
}

/// Model barang di atas rak.
fn goods(i: usize, x: f32, z: f32) {
    let y = 1.02;
    match i {
        0 | 1 => {
            let k = if i == 0 { 1.0 } else { 1.7 };
            block(x, y + 0.06 * k, z, 0.3 * k, 0.1 * k, 0.1 * k, if i == 0 { RED } else { DARKGRAY });
            block(x + 0.18 * k, y + 0.06 * k, z, 0.08 * k, 0.16 * k, 0.16 * k, YELLOW);
        }
        2 => {
            for d in [-0.15f32, 0.15] {
                block(x + d, y + 0.05, z, 0.18, 0.1, 0.4, BLUE);
                block(x + d, y + 0.15, z - 0.1, 0.18, 0.12, 0.18, BLUE);
            }
        }
        3 => {
            for d in [-0.12f32, 0.0, 0.12] {
                block(x + d, y + 0.02, z, 0.03, 0.03, 0.4, LIGHTGRAY);
                block(x + d, y + 0.03, z + 0.22, 0.08, 0.05, 0.1, BROWN);
            }
        }
        _ => {
            block(x, y + 0.16, z, 0.16, 0.3, 0.16, GREEN);
            block(x, y + 0.36, z, 0.08, 0.1, 0.08, WHITE);
        }
    }
}

impl Game {
    /// Dipanggil saat level dimulai dari menu (mode satu perangkat).
    pub fn open_shop(&mut self, money: u32) {
        let n = self.world.doors.len();
        for i in (1..n).step_by(3).take(4) {
            self.world.doors[i].locked = true;
            self.gear.locks.push(i);
        }
        self.gear.money = money;
        self.gear.open = self.role == Role::Thief;
        self.gear.at = vec2(0.0, 2.8);
        self.gear.yaw = -PI / 2.0;
    }

    /// Satu frame mini market 3D: berjalan, melihat barang, membeli, lalu keluar lewat pintu.
    pub fn shop_frame(&mut self, inp: &Input, dt: f32) {
        self.gear.yaw += inp.look.x;
        self.gear.pitch = (self.gear.pitch + inp.look.y).clamp(-1.2, 1.2);
        let (sn, cs) = self.gear.yaw.sin_cos();
        let mv = (vec2(cs, sn) * inp.mv.y + vec2(-sn, cs) * inp.mv.x).clamp_length_max(1.0) * dt * if inp.run { 4.0 } else { 2.5 };
        for step in [vec2(mv.x, 0.0), vec2(0.0, mv.y)] {
            if !blocked(self.gear.at + step) {
                self.gear.at += step;
            }
        }
        let at = self.gear.at;
        let eye = vec3(at.x, 1.6, at.y);
        let (ps, pc) = self.gear.pitch.sin_cos();
        let cam = Camera3D { position: eye, target: eye + vec3(cs * pc, ps, sn * pc), up: vec3(0.0, 1.0, 0.0), fovy: 1.2, ..Default::default() };
        clear_background(BLACK);
        set_camera(&cam);
        // lantai kotak-kotak dan dinding
        for ix in -5..5 {
            for iz in -4..4 {
                let c = if (ix + iz) & 1 == 0 { 0.72 } else { 0.6 };
                draw_cube(vec3(ix as f32 + 0.5, -0.05, iz as f32 + 0.5), vec3(1.0, 0.1, 1.0), None, Color::new(c, c, c * 0.95, 1.0));
            }
        }
        let wall = Color::new(0.82, 0.76, 0.6, 1.0);
        block(0.0, 1.5, -4.05, 10.2, 3.0, 0.1, wall);
        block(0.0, 1.5, 4.05, 10.2, 3.0, 0.1, wall);
        block(-5.05, 1.5, 0.0, 0.1, 3.0, 8.0, wall);
        block(5.05, 1.5, 0.0, 0.1, 3.0, 8.0, wall);
        block(EXIT.0, 1.1, 3.97, 1.4, 2.2, 0.08, DARKGREEN);
        block(0.0, 2.65, -3.97, 4.0, 0.5, 0.05, RED);
        for (i, &(x, z)) in SHELF.iter().enumerate() {
            block(x, 0.45, z, 1.3, 0.9, 0.8, BROWN);
            block(x, 0.96, z, 1.4, 0.1, 0.9, BEIGE);
            if !self.gear.owned[i] {
                goods(i, x, z);
            }
        }
        // meja kasir dan penjaganya
        block(CASHIER.0, 0.5, CASHIER.1, 1.6, 1.0, 0.8, DARKBLUE);
        block(CASHIER.0 - 1.2, 0.8, CASHIER.1, 0.4, 1.6, 0.3, ORANGE);
        draw_sphere(vec3(CASHIER.0 - 1.2, 1.8, CASHIER.1), 0.22, None, BEIGE);
        set_default_camera();

        // label harga di atas rak
        let (w, h) = (screen_width(), screen_height());
        let m = cam.matrix();
        let label = |p: Vec3, text: &str, col: Color| {
            let c = m * p.extend(1.0);
            if c.w > 0.1 && (p - eye).length() < 6.0 {
                text_c(text, (c.x / c.w + 1.0) * 0.5 * w, (1.0 - c.y / c.w) * 0.5 * h, h * 0.032, col);
            }
        };
        for (i, &(x, z)) in SHELF.iter().enumerate() {
            let (name, price) = GOODS[i];
            let text = if self.gear.owned[i] { "TERJUAL".to_string() } else { format!("{} ${}", name, price) };
            label(vec3(x, 1.6, z), &text, WHITE);
        }
        label(vec3(EXIT.0, 2.4, 3.8), "KELUAR - mulai misi", GREEN);
        text_c(&format!("MINI MARKET  -  Uang: ${}", self.gear.money), w / 2.0, h * 0.07, h * 0.05, YELLOW);
        draw_circle(w / 2.0, h / 2.0, 3.0, WHITE);

        // barang atau pintu terdekat yang sedang dihadap
        let facing = |c: (f32, f32)| {
            let to = vec2(c.0, c.1) - at;
            to.length() < 2.0 && to.normalize_or_zero().dot(vec2(cs, sn)) > 0.75
        };
        let use_it = inp.interact || inp.fire;
        if let Some(i) = (0..5).find(|&i| !self.gear.owned[i] && facing(SHELF[i])) {
            let (name, price) = GOODS[i];
            let enough = self.gear.money >= price;
            let tip = if enough { format!("E / tombol tangan: beli {} (${})", name, price) } else { format!("Uang kurang untuk {}", name) };
            text_c(&tip, w / 2.0, h * 0.62, h * 0.04, if enough { WHITE } else { RED });
            if use_it && enough {
                self.gear.money -= price;
                self.gear.owned[i] = true;
            }
        } else if facing(EXIT) {
            text_c("E / tombol tangan: keluar dan mulai misi", w / 2.0, h * 0.62, h * 0.04, GREEN);
            if use_it {
                self.gear.open = false;
            }
        }
    }

    pub fn start_pick(&mut self, door: usize) -> bool {
        if !self.gear.owned[3] {
            return false;
        }
        if self.gear.pick.map_or(true, |p| p.0 != door) {
            self.gear.pick = Some((door, 0, 0.0));
            self.say("Lockpick: tekan SPASI / ketuk saat jarum di zona hijau (3 pin)", 4.0);
        }
        true
    }

    pub fn update_gear(&mut self, dt: f32) {
        self.gear.sleep_t = (self.gear.sleep_t - dt).max(0.0);
        // tuan rumah, polisi, dan bot pencuri yang sampai di pintu terkunci membukanya
        let locks = self.gear.locks.clone();
        for i in locks {
            let d = self.world.doors[i];
            if !d.locked {
                continue;
            }
            let c = tile_center(d.x, d.y);
            let near = |p: Vec2, f: usize| f == d.floor && (p - c).length() < 1.6;
            if near(self.host.pos, self.host.floor) || self.police.cops.iter().any(|k| near(k.pos, k.floor)) {
                self.world.doors[i].locked = false;
            } else if self.thieves.iter().any(|t| t.alive && !t.human && near(t.pos, t.floor)) {
                self.gear.bot_t += dt;
                if self.gear.bot_t > 5.0 {
                    self.gear.bot_t = 0.0;
                    self.world.doors[i].locked = false;
                }
            }
        }
        if self.role != Role::Thief {
            return;
        }
        let ti = self.view_thief();
        let (pos, floor, alive) = (self.thieves[ti].pos, self.thieves[ti].floor, self.thieves[ti].alive);
        let tap = tap_pos();
        let tapped = |i: usize| tap.map_or(false, |p| tool_btn(i).contains(p));
        if (self.gear.owned[0] || self.gear.owned[1]) && (is_key_pressed(KeyCode::T) || tapped(0)) {
            self.gear.light_on = !self.gear.light_on;
        }
        if alive && self.gear.owned[4] && (is_key_pressed(KeyCode::V) || tapped(1)) {
            self.use_sedative(pos, floor);
        }
        if let Some((i, mut pins, mut t)) = self.gear.pick {
            let d = self.world.doors[i];
            if !alive || !d.locked || d.floor != floor || (tile_center(d.x, d.y) - pos).length() > 2.3 {
                self.gear.pick = None;
                return;
            }
            // jarum makin cepat di tiap pin
            // tekanan yang membuka lockpick tidak ikut dihitung (t masih 0)
            let ready = t > 0.0;
            t += dt * (1.6 + 0.6 * pins as f32);
            let h = screen_height();
            if ready && (is_key_pressed(KeyCode::Space) || tap.map_or(false, |p| p.y > h * 0.55 && p.y < h * 0.8)) {
                let x = needle(t);
                if (0.4..=0.6).contains(&x) {
                    pins += 1;
                    self.sfx_at(Sfx::Lock, pos, floor);
                } else {
                    pins = pins.saturating_sub(1);
                    self.emit_noise(pos, floor, 4, 0.0);
                }
            }
            if pins >= 3 {
                self.world.doors[i].locked = false;
                self.gear.pick = None;
                self.say("Kunci terbuka!", 2.0);
            } else {
                self.gear.pick = Some((i, pins, t));
            }
        }
    }

    fn use_sedative(&mut self, pos: Vec2, floor: usize) {
        let near = |p: Vec2, f: usize| f == floor && (p - pos).length() < 1.8;
        if let Some(n) = self.police.cops.iter().position(|k| near(k.pos, k.floor)) {
            self.police.cops.remove(n);
        } else if near(self.host.pos, self.host.floor) && !matches!(self.host.kind, HostKind::Ghost | HostKind::Doll) {
            self.gear.sleep_t = 40.0;
            self.host.vel = Vec2::ZERO;
        } else {
            self.say("Tidak ada manusia/hewan di dekatmu", 2.0);
            return;
        }
        self.gear.owned[4] = false;
        self.say("Target terbius!", 2.5);
    }

    /// Sepatu anti suara: langkah lari hanya terdengar dari dekat.
    pub fn step_audible(&self, ti: usize) -> bool {
        let t = &self.thieves[ti];
        !(t.human && self.gear.owned[2]) || (t.floor == self.host.floor && (t.pos - self.host.pos).length() < 4.0)
    }

    /// Terang tambahan dari senter pada titik `p` dilihat dari `cam`.
    pub fn torch(&self, p: Vec3, cam: Vec3) -> f32 {
        if !self.gear.light_on || self.role != Role::Thief {
            return 0.0;
        }
        let (range, cone) = if self.gear.owned[1] { (13.0, 0.82) } else { (7.0, 0.92) };
        let yaw = self.thieves[self.view_thief()].yaw;
        let fwd = vec3(yaw.cos() * self.pitch.cos(), self.pitch.sin(), yaw.sin() * self.pitch.cos());
        let to = p - cam;
        let d = to.length();
        if d > range || to.normalize_or_zero().dot(fwd) < cone {
            return 0.0;
        }
        0.95 * (1.0 - 0.6 * d / range)
    }

    pub fn draw_gear(&self) {
        if self.role != Role::Thief {
            return;
        }
        let (w, h) = (screen_width(), screen_height());
        let torch = if self.gear.light_on { "Senter ON (T)" } else { "Senter (T)" };
        for (i, (show, label)) in [(self.gear.owned[0] || self.gear.owned[1], torch), (self.gear.owned[4], "Bius (V)")].iter().enumerate() {
            if *show {
                let r = tool_btn(i);
                draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.0, 0.0, 0.0, 0.55));
                text_c(label, r.x + r.w / 2.0, r.y + r.h * 0.65, h * 0.032, WHITE);
            }
        }
        if self.gear.sleep_t > 0.0 {
            text_c(&format!("Tuan rumah tertidur {:.0} dtk", self.gear.sleep_t), w / 2.0, h * 0.21, h * 0.035, SKYBLUE);
        }
        if let Some((_, pins, t)) = self.gear.pick {
            let (x, y, bw) = (w * 0.3, h * 0.66, w * 0.4);
            draw_rectangle(x, y, bw, h * 0.05, DARKGRAY);
            draw_rectangle(x + bw * 0.4, y, bw * 0.2, h * 0.05, GREEN);
            draw_rectangle(x + bw * needle(t) - 3.0, y - 6.0, 6.0, h * 0.05 + 12.0, WHITE);
            text_c(&format!("Pin {}/3", pins), w / 2.0, y - h * 0.02, h * 0.04, WHITE);
        }
    }
}

fn needle(t: f32) -> f32 {
    0.5 + 0.5 * t.sin()
}
