// Polisi: bila telepon Warga sampai, pencuri tidak langsung kalah. Bos kabur dulu dengan mobilnya,
// polisi berjaga dan mengejar pencuri; setelah polisi pergi, bos kembali.
use super::*;

/// Lama polisi berjaga (detik).
pub const POLICE_STAY: f32 = 45.0;
/// Waktu paling lama polisi berjalan pulang ke mobilnya.
const LEAVE_MAX: f32 = 12.0;
/// Jeda polisi turun dari mobil sebelum mengejar.
const ARRIVE_GRACE: f32 = 2.0;
/// Lebih lambat dari lari (4,4) tapi lebih cepat dari jalan (2,3).
pub const COP_SPEED: f32 = 3.1;
const CATCH_R: f32 = 0.95;

pub const COPS_IN: u8 = 1;
pub const COPS_LEAVING: u8 = 2;
pub const COPS_GONE: u8 = 3;

#[derive(Clone)]
pub struct Cop {
    pub pos: Vec2,
    pub floor: usize,
    pub yaw: f32,
    pub anim: f32,
    field: Vec<i32>,
    goal: (usize, i32, i32),
    goal_t: f32,
    side: Vec2,
    side_t: f32,
}

impl Cop {
    pub fn new(pos: Vec2) -> Cop {
        Cop { pos, floor: 0, yaw: PI, anim: 0.0, field: Vec::new(), goal: (0, 0, 0), goal_t: 0.0, side: Vec2::ZERO, side_t: 0.0 }
    }
}

#[derive(Clone, Default)]
pub struct Police {
    /// 0 = belum datang, lalu COPS_IN, COPS_LEAVING, COPS_GONE
    pub phase: u8,
    pub t: f32,
    pub cops: Vec<Cop>,
    /// 0 = mobil bos parkir di halaman, 1 = sudah pergi (dipakai untuk animasi)
    pub away: f32,
}

impl Police {
    pub fn active(&self) -> bool {
        self.phase == COPS_IN || self.phase == COPS_LEAVING
    }
}

impl Game {
    /// Mobil bos ada di tempat dan bisa dipakai?
    pub fn boss_here(&self) -> bool {
        !self.police.active() && self.police.away < 0.05
    }

    pub fn police_arrive(&mut self) {
        if self.police.phase != 0 {
            return;
        }
        let c = car_pos() - vec2(2.0, 0.0);
        self.police = Police { phase: COPS_IN, t: POLICE_STAY, cops: vec![Cop::new(c + vec2(0.0, -1.4)), Cop::new(c + vec2(0.0, 1.4))], away: self.police.away };
        self.sfx_at_z(Sfx::Siren, c, 0, 1.0);
        self.say("POLISI DATANG! Bos kabur dulu. Lari dan sembunyi!", 4.0);
    }

    pub fn update_car_away(&mut self, dt: f32) {
        let target = if self.police.active() { 1.0 } else { 0.0 };
        self.police.away += (target - self.police.away).clamp(-dt / 2.5, dt / 2.5);
    }

    pub fn update_police(&mut self, dt: f32) {
        self.update_car_away(dt);
        if !self.police.active() || self.state != State::Playing {
            return;
        }
        self.police.t -= dt;
        // melihat pencuri: waktu jaga polisi diulang dari awal
        let spotted = self.police.cops.iter().any(|c| {
            self.thieves.iter().any(|t| {
                let to = t.pos - c.pos;
                let ahead = to.length() < 1.5 || to.normalize_or_zero().dot(vec2(c.yaw.cos(), c.yaw.sin())) > 0.5;
                t.alive && t.floor == c.floor && to.length() < 10.0 && ahead && los(&self.world, c.floor, c.pos, t.pos)
            })
        });
        if spotted && self.police.t < POLICE_STAY - ARRIVE_GRACE {
            self.police.phase = COPS_IN;
            self.police.t = POLICE_STAY - ARRIVE_GRACE - 0.01;
        }
        if self.police.phase == COPS_IN && self.police.t <= 0.0 {
            self.police.phase = COPS_LEAVING;
            self.police.t = LEAVE_MAX;
            self.say("Polisi menyerah dan kembali ke mobilnya", 3.0);
        }
        let leaving = self.police.phase == COPS_LEAVING;
        if !leaving && self.police.t > POLICE_STAY - ARRIVE_GRACE {
            return;
        }
        let spot = car_pos() - vec2(2.0, 0.0);
        let mut cops = std::mem::take(&mut self.police.cops);
        for (n, cop) in cops.iter_mut().enumerate() {
            if leaving {
                self.cop_walk(cop, spot, 0, dt);
                continue;
            }
            // kejar pencuri terdekat; polisi kedua mengincar yang lain bila ada
            let mut near: Vec<(f32, usize)> = self
                .thieves
                .iter()
                .enumerate()
                .filter(|(_, t)| t.alive)
                .map(|(i, t)| ((t.pos - cop.pos).length() + (t.floor as f32 - cop.floor as f32).abs() * 8.0, i))
                .collect();
            near.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let Some(&(_, ti)) = near.get(n).or_else(|| near.first()) else { continue };
            let (tp, tf) = (self.thieves[ti].pos, self.thieves[ti].floor);
            self.cop_walk(cop, tp, tf, dt);
            let close = (self.thieves[ti].pos - cop.pos).length() < CATCH_R;
            if close && (elev(tp, tf) - elev(cop.pos, cop.floor)).abs() < 1.2 {
                self.kill_thief(ti);
                let left = self.thieves.iter().filter(|t| t.alive).count();
                self.say(&format!("Tertangkap polisi! Tersisa {}", left), 2.5);
            }
        }
        let home = cops.iter().all(|c| (c.pos - spot).length() < 1.2);
        if leaving && (home || self.police.t <= 0.0) {
            cops.clear();
            self.police.phase = COPS_GONE;
            self.say("Polisi sudah pergi. Bos kembali!", 4.0);
            self.sfx_at_z(Sfx::Engine, car_pos(), 0, 0.8);
        }
        self.police.cops = cops;
    }

    /// Berjalan ke `target` (boleh di luar rumah atau di lantai lain) lewat pintu depan dan tangga.
    fn cop_walk(&mut self, cop: &mut Cop, target: Vec2, target_floor: usize, dt: f32) {
        let pos = cop.pos;
        let front = with_plan(|p| p.front);
        let door_in = tile_center(front.0 - 1, front.1);
        let door_out = vec2(map_w() + 1.2, door_y());
        let (inside, goal_inside) = (!outside(pos), !outside(target));
        self.auto_open(pos, cop.floor);
        // lewat ambang pintu depan bila harus keluar atau masuk
        let at_door = (pos.y - door_y()).abs() < 0.9 && pos.x > door_in.x - 0.5 && pos.x < door_out.x + 0.4;
        let crossing = inside != goal_inside && cop.floor == 0;
        let mut direct: Option<Vec2> = None;
        if crossing && !inside {
            direct = Some(if at_door || (pos - door_out).length() < 0.6 { door_in } else { door_out });
        } else if crossing && at_door {
            direct = Some(door_out);
        } else if !inside {
            direct = Some(target);
        }
        if direct.map_or(false, |d| (d.x - map_w()).abs() < 2.5) && !self.front_is_open() && (pos - front_center()).length() < 2.6 {
            self.toggle_front();
        }
        let dir = match direct {
            Some(d) => (d - pos).normalize_or_zero(),
            None => {
                let goal = if goal_inside { (target_floor, tile_of(target).0, tile_of(target).1) } else { (0, front.0 - 1, front.1) };
                cop.goal_t -= dt;
                if cop.goal_t <= 0.0 || cop.field.is_empty() {
                    cop.goal_t = 0.4;
                    cop.goal = goal;
                    cop.field = dist_field(&self.world, goal.0, goal.1, goal.2);
                }
                let (tx, ty) = tile_of(pos);
                let near = goal_inside && target_floor == cop.floor && (target - pos).length() < 2.5 && los(&self.world, cop.floor, pos, target);
                match next_step(&self.world, &cop.field, cop.floor, tx, ty) {
                    Some((_, nx, ny)) if !near => {
                        let c = tile_center(nx, ny);
                        let sz = tile_size(nx, ny);
                        let fl = cop.floor;
                        let wall = |x: i32, y: i32| matches!(self.world.at(fl, x, y), b'#' | b'X');
                        let mut g = c;
                        if sz.y < 0.5 && wall(nx - 1, ny) && wall(nx + 1, ny) && (pos.x - c.x).abs() > 0.2 {
                            g = vec2(c.x, pos.y);
                        } else if sz.x < 0.5 && wall(nx, ny - 1) && wall(nx, ny + 1) && (pos.y - c.y).abs() > 0.2 {
                            g = vec2(pos.x, c.y);
                        }
                        (g - pos).normalize_or_zero()
                    }
                    _ => (target - pos).normalize_or_zero(),
                }
            }
        };
        if dir.length() < 0.5 {
            return;
        }
        cop.yaw = turn_toward(cop.yaw, dir.y.atan2(dir.x), dt * 9.0);
        let z = elev(pos, cop.floor);
        let step = COP_SPEED * dt;
        let mut mv = dir;
        if cop.side_t > 0.0 {
            cop.side_t -= dt;
            mv = cop.side;
        }
        BOT_GHOST.with(|g| g.set(true));
        let mut np = try_move(&self.world, z, pos, mv * step, BODY_R);
        if (np - pos).length() < step * 0.3 {
            // terhalang perabot atau mobil: melipir beberapa saat
            for ang in [1.2f32, -1.2, 1.57, -1.57, 2.4, -2.4] {
                let (sn, cs) = ang.sin_cos();
                let d2 = vec2(dir.x * cs - dir.y * sn, dir.x * sn + dir.y * cs);
                let q = try_move(&self.world, z, pos, d2 * step, BODY_R);
                if (q - pos).length() > step * 0.6 {
                    np = q;
                    cop.side = d2;
                    cop.side_t = 0.6;
                    break;
                }
            }
        }
        BOT_GHOST.with(|g| g.set(false));
        cop.anim += (np - pos).length();
        cop.pos = np;
        cop.floor = floor_after(np, cop.floor);
    }

    /// Arah kabur bot bila ada polisi di dekatnya.
    pub fn flee_from_cops(&self, pos: Vec2, floor: usize) -> Option<Vec2> {
        let cop = self
            .police
            .cops
            .iter()
            .filter(|c| c.floor == floor && (c.pos - pos).length() < 6.0)
            .min_by(|a, b| (a.pos - pos).length().partial_cmp(&(b.pos - pos).length()).unwrap_or(std::cmp::Ordering::Equal))?;
        let away = (pos - cop.pos).normalize_or_zero();
        let z = elev(pos, floor);
        for ang in [0.0f32, 0.8, -0.8, 1.57, -1.57, 2.3, -2.3] {
            let (sn, cs) = ang.sin_cos();
            let d = vec2(away.x * cs - away.y * sn, away.x * sn + away.y * cs);
            if !hits(&self.world, z, pos + d * 0.5, BODY_R) {
                return Some(d);
            }
        }
        Some(away)
    }
}
