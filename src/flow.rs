// Alur misi: pintu depan (tanpa gembok), halaman, mobil pelarian, kuota harta, dan level.
use super::*;

/// Detik mesin mobil menyala sebelum kabur.
pub const CAR_T: f32 = 2.2;
/// Jarak dari mobil tempat harta otomatis disetor.
pub const DEPOSIT_R: f32 = 3.4;
/// Jarak maksimum tangan dari mobil untuk menyalakannya.
pub const CAR_REACH: f32 = 3.2;

/// Kuota harta untuk dibawa ke mobil, naik tiap level (maksimum sekitar 80% total harta).
pub fn quota_for(level: u32) -> u32 {
    let q = 3200 + 900 * level.saturating_sub(1);
    (q.min(10400) / 100) * 100
}

pub fn car_pos() -> Vec2 {
    vec2(map_w() + 8.0, door_y())
}
/// Kotak mobil: panjang di sumbu z (sejajar jalan setapak), mobil diparkir menghadap utara.
pub fn car_hit(p: Vec2, r: f32) -> bool {
    let c = car_pos();
    (p.x - c.x).abs() < 1.0 + r && (p.y - c.y).abs() < 2.3 + r
}
/// Titik di luar rumah?
pub fn outside(p: Vec2) -> bool {
    p.x < 0.0 || p.y < 0.0 || p.x > map_w() || p.y > map_d()
}
/// Halaman: dibatasi pagar, mobil, pohon, dan tiang lampu jalan. `c` = satu titik (sudut badan).
pub fn yard_solid(c: Vec2) -> bool {
    let (w, d) = (map_w(), map_d());
    if c.x < -11.5 || c.x > w + 11.5 || c.y < -10.5 || c.y > d + 10.5 {
        return true;
    }
    if car_hit(c, 0.0) {
        return true;
    }
    let pole = vec2(w + 5.0, door_y() - 5.0);
    if (c - pole).length() < 0.2 {
        return true;
    }
    TREES.iter().any(|&(tx, tz, s)| (c - vec2(tx, tz)).length() < 0.3 * s + 0.05)
}
pub fn front_center() -> Vec2 {
    let f = with_plan(|p| p.front);
    tile_center(f.0, f.1)
}

impl Game {
    pub fn front_cell(&self) -> (usize, usize) {
        let f = with_plan(|p| p.front);
        (f.0 as usize, f.1 as usize)
    }
    pub fn front_is_open(&self) -> bool {
        let (fx, fy) = self.front_cell();
        self.world.t[0][fy][fx] == b'.'
    }
    pub fn near_front(&self, pos: Vec2, floor: usize) -> bool {
        floor == 0 && (pos - front_center()).length() < 2.6
    }
    /// Buka atau tutup pintu depan.
    pub fn toggle_front(&mut self) {
        let (fx, fy) = self.front_cell();
        let c = front_center();
        if self.front_is_open() {
            // tidak menutup bila ada orang di ambangnya
            let busy = self.thieves.iter().any(|t| t.alive && t.floor == 0 && (t.pos - c).length() < 0.9)
                || (self.host.floor == 0 && (self.host.pos - c).length() < 0.9);
            if busy {
                return;
            }
            self.world.t[0][fy][fx] = b'X';
            self.front_open = false;
            self.emit_noise_z(c, 0, 6, 0.0, 1.0);
        } else {
            self.world.t[0][fy][fx] = b'.';
            self.front_open = true;
            self.emit_noise_z(c, 0, 5, 0.0, 1.0);
        }
    }

    /// Setor harta yang dibawa pencuri `ti` ke mobil.
    pub fn deposit(&mut self, ti: usize) {
        let mut value = 0;
        let mut count = 0;
        let slots = self.thieves[ti].carry.slot;
        let two = self.thieves[ti].carry.two;
        for (s, k) in slots.iter().enumerate() {
            if two && s == 1 {
                continue;
            }
            if let Some(k) = *k {
                value += self.items[k].kind.value();
                self.items[k].used = true;
                self.items[k].taken = true;
                count += 1;
            }
        }
        if count == 0 {
            return;
        }
        self.thieves[ti].carry = Carry::default();
        self.banked += value;
        let cp = car_pos();
        self.sfx_at_z(Sfx::Pickup, cp, 0, 1.0);
        let me = self.role == Role::Thief && self.view_thief() == ti;
        let reached = self.banked >= self.quota;
        let m = if reached {
            format!("+{}  Kuota tercapai {}/{}! Nyalakan mobil", value, self.banked, self.quota)
        } else {
            format!("+{}  Mobil {}/{}", value, self.banked, self.quota)
        };
        if me || self.role == Role::Host {
            self.say(&m, 3.0);
        }
    }

    /// Menyalakan mobil bila kuota sudah tercapai; pencuri `ti` harus dekat mobil.
    pub fn try_start_car(&mut self, ti: usize) -> bool {
        if self.car_on || self.state != State::Playing {
            return false;
        }
        let t = &self.thieves[ti];
        if !t.alive || t.floor != 0 || (t.pos - car_pos()).length() > CAR_REACH + 1.0 {
            return false;
        }
        if self.banked < self.quota {
            let me = self.role == Role::Thief && self.view_thief() == ti;
            if me {
                let m = format!("Mobil belum bisa menyala: kuota {}/{}", self.banked, self.quota);
                self.say(&m, 2.5);
            }
            return false;
        }
        self.car_on = true;
        self.car_t = 0.0;
        self.sfx_at_z(Sfx::Engine, car_pos(), 0, 0.8);
        self.emit_noise_z(car_pos(), 0, 1, 0.0, 0.5);
        if self.role == Role::Thief {
            self.say("Mesin menyala! Naik ke mobil!", 3.0);
        }
        true
    }

    /// Alur harian: animasi pintu depan, setor harta, penyalaan mobil, dan kemenangan.
    pub fn update_flow(&mut self, dt: f32) {
        let target = if self.front_is_open() { 1.0 } else { 0.0 };
        self.front_anim += (target - self.front_anim).clamp(-dt * 2.2, dt * 2.2);
        if self.state != State::Playing {
            return;
        }
        let cp = car_pos();
        for ti in 0..self.thieves.len() {
            let t = &self.thieves[ti];
            if t.alive && t.floor == 0 && outside(t.pos) && (t.pos - cp).length() < DEPOSIT_R && t.carry.count() > 0 {
                self.deposit(ti);
            }
        }
        if self.car_on {
            self.car_t += dt;
            if self.car_t >= CAR_T {
                let aboard = self.thieves.iter().any(|t| t.alive && t.floor == 0 && (t.pos - cp).length() < 7.0);
                self.state = if aboard { State::ThievesWin } else { State::HostWin };
            }
        }
    }
}

// ---------------------------------------------------------------- gambar

impl Game {
    /// Daun pintu depan berayun keluar mengikuti `front_anim`.
    pub fn draw_front_door(&self, cam: Vec3) {
        let a = self.front_anim;
        if a < 0.01 {
            return;
        }
        let hinge = vec3(door_x() + 0.1, 0.0, door_y() - 0.8);
        let ang = a * 1.75;
        let dir = vec3(ang.sin(), 0.0, ang.cos());
        let side = vec3(ang.cos(), 0.0, -ang.sin());
        let fog = self.fog_at(vec3(hinge.x, 1.0, hinge.z), 0, vec2(hinge.x, hinge.z), cam);
        let wood = shade(Color::new(0.34, 0.2, 0.1, 1.0), fog);
        let c = hinge + dir * 0.8 + vec3(0.0, 1.05, 0.0);
        obox(c, dir * 0.8, vec3(0.0, 1.05, 0.0), side * 0.03, wood, true);
        let knob = hinge + dir * 1.45 + vec3(0.0, 1.0, 0.0) + side * 0.05;
        draw_sphere(knob, 0.04, None, shade(Color::new(0.8, 0.65, 0.25, 1.0), fog));
    }

    /// Mobil pelarian di halaman: bodi, kabin kaca, roda, lampu depan menyala saat mesin hidup.
    pub fn draw_car(&self, cam: Vec3) {
        let c = car_pos();
        if (c - vec2(cam.x, cam.z)).length() > 60.0 {
            return;
        }
        // malam hari: bodi hanya diterangi bulan dan lampu jalan, jadi diredupkan; lampu mobil tetap terang
        let moon = |c: Color| shade(c, 7.0);
        let body = moon(Color::new(0.55, 0.06, 0.07, 1.0));
        let dark = moon(Color::new(0.06, 0.06, 0.07, 1.0));
        let glass = moon(Color::new(0.14, 0.2, 0.28, 1.0));
        // panjang di sumbu z, depan menghadap utara (z negatif)
        draw_cube(vec3(c.x, 0.62, c.y), vec3(1.9, 0.7, 4.5), None, body);
        draw_cube(vec3(c.x, 1.18, c.y + 0.3), vec3(1.7, 0.55, 2.5), None, glass);
        draw_cube(vec3(c.x, 1.5, c.y + 0.3), vec3(1.6, 0.08, 2.3), None, body);
        for (dx, dz) in [(-0.95f32, -1.4f32), (0.95, -1.4), (-0.95, 1.4), (0.95, 1.4)] {
            draw_cube(vec3(c.x + dx, 0.32, c.y + dz), vec3(0.3, 0.64, 0.64), None, dark);
        }
        let lamp_on = self.car_on;
        let hl = if lamp_on { Color::new(1.0, 0.95, 0.7, 1.0) } else { Color::new(0.35, 0.34, 0.3, 1.0) };
        let tl = if lamp_on { Color::new(1.0, 0.1, 0.1, 1.0) } else { Color::new(0.3, 0.04, 0.04, 1.0) };
        for dx in [-0.65f32, 0.65] {
            draw_cube(vec3(c.x + dx, 0.7, c.y - 2.26), vec3(0.4, 0.2, 0.06), None, hl);
            draw_cube(vec3(c.x + dx, 0.7, c.y + 2.26), vec3(0.4, 0.2, 0.06), None, tl);
        }
        if lamp_on {
            // kerucut cahaya samar di depan mobil
            for k in 1..6 {
                let z = c.y - 2.4 - k as f32 * 1.6;
                draw_sphere(vec3(c.x, 0.6, z), 0.5 + k as f32 * 0.5, None, Color::new(1.0, 0.95, 0.7, 0.05));
            }
        }
    }
}
