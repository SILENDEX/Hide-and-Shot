// Penjaga tambahan (Anjing, Hantu, Boneka), perilaku Bob bangun dari kasur, dan model khusus mereka.
use super::*;

fn rnd(a: f32, b: f32) -> f32 {
    rand::gen_range(a, b)
}

const DOG_SPEED: f32 = 5.4;
const DOLL_SPEED: f32 = 6.5;
const GHOST_SPEED: f32 = 2.2;
/// lama hantu berada di rumah (lampu padam)
pub const GHOST_STAY: f32 = 22.0;

impl Game {
    /// Penjaga punya badan yang bisa bertabrakan (bukan hantu, boneka kecil, atau yang belum muncul).
    pub fn host_solid(&self) -> bool {
        !self.host.p.hidden && !matches!(self.host.kind, HostKind::Ghost | HostKind::Doll)
    }

    /// Petak kosong untuk rumah anjing: menempel dinding dan sejauh mungkin dari pintu depan (hasilnya tetap untuk denah yang sama).
    fn kennel_tile(&self) -> Option<(usize, i32, i32)> {
        let door = front_center();
        let mut best: Option<(f32, (usize, i32, i32))> = None;
        for f in 0..FLOORS {
            for y in 1..MH as i32 - 1 {
                for x in 1..MW as i32 - 1 {
                    let sz = tile_size(x, y);
                    if sz.x < 1.0 || sz.y < 1.0 || is_stair(x, y) || self.world.at(f, x, y) != b'.' || self.world.furn_tile(f, x, y) {
                        continue;
                    }
                    let wall = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| self.world.at(f, x + dx, y + dy) == b'#');
                    let door_near = self.world.doors.iter().any(|d| d.floor == f && (d.x - x).abs() + (d.y - y).abs() <= 1);
                    if !wall || door_near {
                        continue;
                    }
                    // lantai 1 diutamakan
                    let score = (tile_center(x, y) - door).length().min(30.0) + if f == 0 { 8.0 } else { 0.0 };
                    if best.map_or(true, |b| score > b.0) {
                        best = Some((score, (f, x, y)));
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Keadaan awal penjaga tambahan.
    pub fn setup_guard(&mut self) {
        match self.host.kind {
            HostKind::Dog => {
                if let Some((f, x, y)) = self.kennel_tile() {
                    self.host.pos = tile_center(x, y);
                    self.host.floor = f;
                }
                self.host.p.bed = self.host.pos;
                // mulut rumah anjing menghadap petak terbuka
                let (x, y) = tile_of(self.host.pos);
                let open = [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().find(|&(dx, dy)| self.world.walkable(self.host.floor, x + dx, y + dy)).unwrap_or((1, 0));
                self.host.yaw = (open.1 as f32).atan2(open.0 as f32);
                self.host.p.bed_yaw = self.host.yaw;
                self.host.p.bed_floor = self.host.floor;
                self.host.p.hidden = true;
                self.host.p.awake_t = 14.0;
            }
            HostKind::Ghost => {
                self.host.p.hidden = true;
                self.host.p.awake_t = 18.0;
            }
            HostKind::Doll => {
                // jeda awal sebelum boneka mulai bergerak
                self.host.p.awake_t = 9.0;
                self.host.p.frozen = true;
            }
            _ => {}
        }
    }

    /// Pencuri hidup terdekat (jarak mendatar, beda lantai dihitung lebih jauh).
    fn nearest_prey(&self, range: f32) -> Option<(f32, usize)> {
        let mut best: Option<(f32, usize)> = None;
        for (i, t) in self.thieves.iter().enumerate() {
            if !t.alive {
                continue;
            }
            let d = (t.pos - self.host.pos).length() + if (elev(t.pos, t.floor) - elev(self.host.pos, self.host.floor)).abs() > 1.6 { 10.0 } else { 0.0 };
            if d < range && best.map_or(true, |b| d < b.0) {
                best = Some((d, i));
            }
        }
        best
    }

    fn near_same_floor(&self, ti: usize, r: f32) -> bool {
        let t = &self.thieves[ti];
        (t.pos - self.host.pos).length() < r && (elev(t.pos, t.floor) - elev(self.host.pos, self.host.floor)).abs() < 1.4
    }

    /// Mengejar pencuri lewat jalur; bila sudah dekat, lurus ke arahnya.
    fn hunt(&mut self, dt: f32, ti: usize, speed: f32) {
        let (tp, tf) = (self.thieves[ti].pos, self.thieves[ti].floor);
        let (hpos, hf) = (self.host.pos, self.host.floor);
        self.host.goal_t -= dt;
        if self.host.goal_t <= 0.0 {
            self.host.goal_t = 0.25;
            let (x, y) = tile_of(tp);
            self.host_goal(tf, x, y);
        }
        self.auto_open(hpos, hf);
        let direct = tf == hf && (tp - hpos).length() < 2.5 && los(&self.world, hf, hpos, tp);
        if direct || !self.host_walk(dt, speed) {
            let dir = (tp - hpos).normalize_or_zero();
            let z = elev(hpos, hf);
            BOT_GHOST.with(|g| g.set(true));
            let np = try_move(&self.world, z, hpos, dir * speed * dt, BODY_R * 0.7);
            BOT_GHOST.with(|g| g.set(false));
            self.host.anim += (np - hpos).length();
            self.host.pos = np;
            self.host.floor = floor_after(np, hf);
            self.host.yaw = turn_toward(self.host.yaw, dir.y.atan2(dir.x), dt * 10.0);
        }
    }

    // ---------------------------------------------------------------- Anjing

    pub fn update_dog(&mut self, dt: f32, inp: &Input) {
        self.host.p.swing_cd = (self.host.p.swing_cd - dt).max(0.0);
        if self.host.p.hidden {
            self.host.pos = self.host.p.bed;
            self.host.floor = self.host.p.bed_floor;
            self.host.p.awake_t -= dt;
            let heard = self.host_new_noises(dt, 14.0).iter().any(|&(_, _, _, v)| v > 0.1);
            let close = (0..self.thieves.len()).any(|i| self.near_same_floor(i, 6.0));
            let out = if self.host.human { inp.fire } else { heard || close || self.host.p.awake_t <= 0.0 };
            if out {
                self.host.p.hidden = false;
                let (p, f) = (self.host.pos, self.host.floor);
                self.sfx_at_z(Sfx::Bark, p, f, 0.5);
                self.say("GUK! GUK! Anjing keluar dari rumahnya!", 3.0);
            }
            return;
        }
        self.host.p.shout_cd -= dt;
        if self.host.human {
            self.host_human_move(dt, inp, DOG_SPEED);
        } else if let Some((_, i)) = self.nearest_prey(60.0) {
            self.hunt(dt, i, DOG_SPEED);
        }
        if self.host.p.shout_cd <= 0.0 {
            self.host.p.shout_cd = rnd(2.0, 3.5);
            let (p, f) = (self.host.pos, self.host.floor);
            self.sfx_at_z(Sfx::Bark, p, f, 0.5);
        }
        // gigitan
        if self.host.p.swing_cd <= 0.0 {
            let victim = (0..self.thieves.len()).find(|&i| self.thieves[i].alive && self.near_same_floor(i, 1.0));
            if let Some(i) = victim {
                self.host.p.swing_cd = 1.4;
                self.thieves[i].hp -= 50.0;
                let (p, f) = (self.thieves[i].pos, self.thieves[i].floor);
                self.sfx_at_z(Sfx::HitSoft, p, f, 0.6);
                self.sfx_at_z(Sfx::Bark, p, f, 0.5);
                if self.thieves[i].hp <= 0.0 {
                    self.kill_thief(i);
                } else {
                    self.say("Digigit anjing! Sekali lagi tewas", 2.0);
                }
            }
        }
    }

    // ---------------------------------------------------------------- Hantu

    fn ghost_appear(&mut self) {
        // muncul di lantai salah satu pencuri, tidak terlalu dekat
        let prey: Vec<usize> = (0..self.thieves.len()).filter(|&i| self.thieves[i].alive).collect();
        if prey.is_empty() {
            return;
        }
        let ti = prey[rand::gen_range(0usize, prey.len())];
        let (tp, tf) = (self.thieves[ti].pos, self.thieves[ti].floor);
        let mut spot = tp + vec2(8.0, 0.0);
        for _ in 0..80 {
            let p = tile_center(rand::gen_range(1i32, MW as i32 - 1), rand::gen_range(1i32, MH as i32 - 1));
            let d = (p - tp).length();
            if d > 7.0 && d < 13.0 {
                spot = p;
                break;
            }
        }
        self.host.pos = spot.clamp(vec2(1.0, 1.0), vec2(map_w() - 1.0, map_d() - 1.0));
        self.host.floor = tf;
        self.host.p.hidden = false;
        self.host.p.awake_t = GHOST_STAY;
        self.host.p.memory_t = 0.0;
        let (p, f) = (self.host.pos, self.host.floor);
        self.sfx_at_z(Sfx::Scream, p, f, 1.5);
        self.say("LAMPU PADAM... hantu datang. Menjauhlah!", 4.0);
    }

    pub fn update_ghost(&mut self, dt: f32, inp: &Input) {
        self.host.p.awake_t -= dt;
        if self.host.p.hidden {
            let call = self.host.human && inp.fire && self.host.p.awake_t < 14.0;
            if call || (!self.host.human && self.host.p.awake_t <= 0.0) {
                self.ghost_appear();
            }
            return;
        }
        if self.host.p.awake_t <= 0.0 {
            self.host.p.hidden = true;
            self.host.p.awake_t = rnd(22.0, 32.0);
            self.say("Lampu menyala kembali. Hantunya pergi", 3.0);
            return;
        }
        // melayang menembus dinding dan perabot
        let hpos = self.host.pos;
        let mut dir = Vec2::ZERO;
        if self.host.human {
            self.host.yaw += inp.look.x;
            if self.local == 0 {
                self.pitch = (self.pitch + inp.look.y).clamp(-1.3, 1.3);
            }
            let fwd = vec2(self.host.yaw.cos(), self.host.yaw.sin());
            let right = vec2(-fwd.y, fwd.x);
            dir = (fwd * inp.mv.y + right * inp.mv.x).clamp_length_max(1.0);
            if inp.interact {
                self.host.floor = 1 - self.host.floor;
            }
        } else if let Some((_, i)) = self.nearest_prey(80.0) {
            let (tp, tf) = (self.thieves[i].pos, self.thieves[i].floor);
            dir = (tp - hpos).normalize_or_zero();
            self.host.yaw = turn_toward(self.host.yaw, dir.y.atan2(dir.x), dt * 6.0);
            // menembus lantai / plafon setelah beberapa saat
            if tf != self.host.floor {
                self.host.p.memory_t += dt;
                if self.host.p.memory_t > 3.0 {
                    self.host.floor = tf;
                    self.host.p.memory_t = 0.0;
                }
            } else {
                self.host.p.memory_t = 0.0;
            }
        }
        let np = (hpos + dir * GHOST_SPEED * dt).clamp(vec2(0.5, 0.5), vec2(map_w() - 0.5, map_d() - 0.5));
        self.host.anim += (np - hpos).length();
        self.host.pos = np;
        // detik pertama belum bisa menyakiti
        if self.host.p.awake_t < GHOST_STAY - 1.5 {
            for i in 0..self.thieves.len() {
                if self.thieves[i].alive && self.thieves[i].floor == self.host.floor && (self.thieves[i].pos - np).length() < 0.85 {
                    self.kill_thief(i);
                }
            }
        }
    }

    // ---------------------------------------------------------------- Boneka

    /// Ada pencuri hidup yang sedang memandang boneka?
    pub fn doll_watched(&self) -> bool {
        let p = self.host.pos;
        let z = elev(p, self.host.floor);
        self.thieves.iter().any(|t| {
            if !t.alive || (elev(t.pos, t.floor) - z).abs() > 1.6 {
                return false;
            }
            let to = p - t.pos;
            let d = to.length();
            d < 18.0 && (d < 0.6 || to.dot(vec2(t.yaw.cos(), t.yaw.sin())) / d > 0.55) && los(&self.world, self.host.floor, t.pos, p)
        })
    }

    pub fn update_doll(&mut self, dt: f32, inp: &Input) {
        self.host.p.awake_t = (self.host.p.awake_t - dt).max(0.0);
        let watched = self.doll_watched();
        if watched || self.host.p.awake_t > 0.0 {
            self.host.p.frozen = true;
            self.host.p.memory_t = 0.0;
            if self.host.human {
                // pemain boneka tetap bisa menoleh
                self.host.yaw += inp.look.x;
            }
            return;
        }
        // jeda sangat singkat setelah tidak dilihat
        self.host.p.memory_t += dt;
        if self.host.p.memory_t < 0.3 {
            return;
        }
        if self.host.p.frozen {
            self.host.p.frozen = false;
            let (p, f) = (self.host.pos, self.host.floor);
            self.sfx_at_z(Sfx::StepTile, p, f, 0.1);
        }
        if self.host.human {
            self.host_human_move(dt, inp, DOLL_SPEED);
        } else if let Some((_, i)) = self.nearest_prey(80.0) {
            self.hunt(dt, i, DOLL_SPEED);
        }
        for i in 0..self.thieves.len() {
            if self.thieves[i].alive && self.near_same_floor(i, 0.85) {
                let (p, f) = (self.thieves[i].pos, self.thieves[i].floor);
                self.sfx_at_z(Sfx::HitHard, p, f, 1.4);
                self.kill_thief(i);
                self.say("KREK! Lehernya dipatahkan boneka", 3.0);
                // boneka diam sebentar setelah menyerang
                self.host.p.awake_t = 3.0;
                break;
            }
        }
    }

    /// Bot pencuri menoleh ke boneka yang dekat (supaya boneka jatuh).
    pub fn bots_watch_doll(&mut self) {
        if self.host.kind != HostKind::Doll {
            return;
        }
        let (p, f) = (self.host.pos, self.host.floor);
        for i in 0..self.thieves.len() {
            let t = &self.thieves[i];
            if t.alive && !t.human && t.floor == f && (p - t.pos).length() < 4.5 && los(&self.world, f, t.pos, p) {
                let to = p - t.pos;
                self.thieves[i].yaw = to.y.atan2(to.x);
            }
        }
    }

    // ---------------------------------------------------------------- Bob

    /// Turun dari kasur: pindah ke titik kosong terdekat di samping kasur (kalau tidak, ia terjepit di dalam kasur).
    pub fn bob_stand_spot(&self) -> Vec2 {
        let (bed, f) = (self.host.p.bed, self.host.p.bed_floor);
        let z = f as f32 * FLOOR_H;
        for k in 3..30 {
            let r = k as f32 * 0.15;
            for a in 0..16 {
                let a = self.host.p.bed_yaw + a as f32 / 16.0 * 2.0 * PI;
                let q = bed + vec2(a.cos(), a.sin()) * r;
                if !outside(q) && !hits(&self.world, z, q, BODY_R) && los_walls(&self.world, f, bed, q) {
                    return q;
                }
            }
        }
        bed
    }
}

/// Tidak ada dinding di antara dua titik (perabot diabaikan).
fn los_walls(world: &World, f: usize, a: Vec2, b: Vec2) -> bool {
    let d = b - a;
    let n = (d.length() / 0.1).ceil() as i32;
    (1..=n).all(|i| {
        let p = a + d * (i as f32 / n as f32);
        let (x, y) = tile_of(p);
        !matches!(world.at(f, x, y), b'#' | b'X')
    })
}

// ---------------------------------------------------------------- model

struct Rig {
    feet: Vec3,
    f: Vec3,
    r: Vec3,
    k: f32,
}

impl Rig {
    fn new(feet: Vec3, yaw: f32, fog: f32) -> Rig {
        Rig { feet, f: vec3(yaw.cos(), 0.0, yaw.sin()), r: vec3(-yaw.sin(), 0.0, yaw.cos()), k: (1.0 - fog / 15.0).clamp(0.04, 1.0) }
    }
    fn at(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.feet + self.r * x + vec3(0.0, y, 0.0) + self.f * z
    }
    fn c(&self, r: f32, g: f32, b: f32) -> Color {
        Color::new(r * self.k, g * self.k, b * self.k, 1.0)
    }
    /// Kotak sejajar arah hadap, ukuran setengah-sisi (samping, tinggi, depan).
    fn bx(&self, p: (f32, f32, f32), h: (f32, f32, f32), col: Color) {
        obox(self.at(p.0, p.1, p.2), self.r * h.0, vec3(0.0, h.1, 0.0), self.f * h.2, col, true);
    }
    fn lb(&self, a: (f32, f32, f32), b: (f32, f32, f32), w: f32, col: Color) {
        limb(self.at(a.0, a.1, a.2), self.at(b.0, b.1, b.2), w, col, true);
    }
}

/// Bob: kurus jangkung, piyama bergaris, topi tidur panjang, sandal, mata melotot.
pub fn draw_bob(feet: Vec3, yaw: f32, phase: f32, gait: f32, fog: f32) {
    let m = Rig::new(feet, yaw, fog);
    let (skin, pj, stripe, cap) = (m.c(0.92, 0.72, 0.6), m.c(0.55, 0.75, 0.95), m.c(0.95, 0.95, 0.98), m.c(0.85, 0.2, 0.22));
    let g = gait.clamp(0.0, 1.6);
    let lean = 0.16 * g;
    for sg in [-1.0f32, 1.0] {
        let s = (phase + if sg > 0.0 { PI } else { 0.0 }).sin() * g;
        let lift = (phase + if sg > 0.0 { PI } else { 0.0 }).cos().max(0.0) * g * 0.16;
        let foot = (sg * 0.12, 0.07 + lift, s * 0.34);
        m.lb((sg * 0.11, 1.0, 0.0), (sg * 0.12, 0.54 + lift * 0.5, s * 0.2 + 0.06), 0.06, pj);
        m.lb((sg * 0.12, 0.54 + lift * 0.5, s * 0.2 + 0.06), foot, 0.05, pj);
        m.bx((foot.0, foot.1 - 0.02, foot.2 + 0.07), (0.07, 0.045, 0.14), m.c(0.45, 0.28, 0.2));
        // lengan panjang terjulur ke depan saat mengejar
        let reach = 0.75 * (g / 1.2).min(1.0);
        let hand = (sg * (0.3 - reach * 0.12), 0.85 + reach * 0.55, -s * 0.2 * (1.0 - reach) + reach * 0.62);
        let elbow = (sg * 0.31, 1.18 + reach * 0.22, reach * 0.26);
        m.lb((sg * 0.2, 1.52, lean), elbow, 0.05, pj);
        m.lb(elbow, hand, 0.042, pj);
        m.bx(hand, (0.055, 0.035, 0.08), skin);
    }
    // badan piyama bergaris dengan kancing
    m.bx((0.0, 1.28, lean * 0.6), (0.19, 0.3, 0.11), pj);
    for x in [-0.12f32, 0.0, 0.12] {
        m.bx((x, 1.28, lean * 0.6), (0.018, 0.302, 0.113), stripe);
    }
    for y in [1.14f32, 1.3, 1.46] {
        m.bx((0.06, y, lean * 0.6 + 0.118), (0.018, 0.018, 0.006), m.c(0.2, 0.2, 0.25));
    }
    // leher panjang dan kepala
    m.bx((0.0, 1.63, lean), (0.045, 0.07, 0.045), skin);
    let hz = lean + 0.02;
    m.bx((0.0, 1.83, hz), (0.135, 0.15, 0.125), skin);
    for sg in [-1.0f32, 1.0] {
        m.bx((sg * 0.058, 1.86, hz + 0.127), (0.042, 0.04, 0.004), m.c(1.0, 1.0, 1.0));
        m.bx((sg * 0.058, 1.855, hz + 0.133), (0.014, 0.014, 0.003), m.c(0.05, 0.02, 0.02));
        m.bx((sg * 0.06, 1.91, hz + 0.13), (0.045, 0.008, 0.004), m.c(0.2, 0.12, 0.08));
        m.bx((sg * 0.155, 1.82, hz), (0.022, 0.045, 0.03), skin);
    }
    m.bx((0.0, 1.81, hz + 0.135), (0.022, 0.035, 0.02), m.c(0.85, 0.55, 0.45));
    // mulut: terbuka lebar saat berlari
    m.bx((0.0, 1.735, hz + 0.128), (0.055, 0.008 + 0.028 * g.min(1.0), 0.004), m.c(0.2, 0.03, 0.03));
    // topi tidur: pinggiran, lalu ujung panjang yang terkulai dengan pompom
    m.bx((0.0, 1.985, hz), (0.148, 0.035, 0.138), stripe);
    m.lb((0.0, 2.0, hz), (0.0, 2.17, hz - 0.1), 0.085, cap);
    let sway = phase.sin() * 0.08 * g;
    m.lb((0.0, 2.17, hz - 0.1), (sway, 2.02, hz - 0.36), 0.045, cap);
    draw_sphere(m.at(sway, 2.0, hz - 0.39), 0.06, None, stripe);
}

/// Bob tidur telentang di kasur, berselimut; kepala di dekat dinding.
pub fn draw_bob_asleep(pos: Vec3, yaw: f32, fog: f32, time: f32) {
    let m = Rig::new(pos + vec3(0.0, 0.52, 0.0), yaw, fog);
    let skin = m.c(0.92, 0.72, 0.6);
    let breath = (time * 1.3).sin() * 0.012;
    m.bx((0.0, 0.05, -0.72), (0.22, 0.05, 0.15), m.c(0.9, 0.9, 0.85));
    m.bx((0.0, 0.18, -0.68), (0.12, 0.09, 0.13), skin);
    for sg in [-1.0f32, 1.0] {
        m.bx((sg * 0.05, 0.272, -0.66), (0.032, 0.004, 0.006), m.c(0.2, 0.1, 0.08));
    }
    m.lb((0.0, 0.18, -0.83), (0.2, 0.1, -1.02), 0.075, m.c(0.85, 0.2, 0.22));
    draw_sphere(m.at(0.23, 0.09, -1.05), 0.055, None, m.c(0.95, 0.95, 0.98));
    m.bx((0.0, 0.14 + breath, 0.15), (0.4, 0.12, 0.7), m.c(0.35, 0.5, 0.75));
    for z in [-0.25f32, 0.15, 0.55] {
        m.bx((0.0, 0.145 + breath, z), (0.402, 0.122, 0.04), m.c(0.9, 0.9, 0.95));
    }
    for sg in [-1.0f32, 1.0] {
        m.bx((sg * 0.14, 0.08, 0.98), (0.06, 0.06, 0.09), skin);
    }
}

pub fn draw_dog(feet: Vec3, yaw: f32, phase: f32, gait: f32, fog: f32) {
    let m = Rig::new(feet, yaw, fog);
    let (fur, dark, red) = (m.c(0.36, 0.2, 0.09), m.c(0.09, 0.06, 0.045), m.c(0.8, 0.1, 0.1));
    let g = gait.clamp(0.0, 1.4);
    for (x, z, o) in [(-0.14f32, 0.3f32, 0.0f32), (0.14, 0.3, 0.7), (-0.14, -0.3, PI), (0.14, -0.3, PI + 0.7)] {
        let s = (phase * 1.3 + o).sin() * g;
        let lift = (phase * 1.3 + o).cos().max(0.0) * g * 0.12;
        m.lb((x, 0.45, z), (x, 0.06 + lift, z + s * 0.24), 0.055, fur);
        m.bx((x, 0.05 + lift, z + s * 0.24 + 0.04), (0.055, 0.04, 0.085), dark);
    }
    m.bx((0.0, 0.56, -0.02), (0.18, 0.17, 0.42), fur);
    m.bx((0.0, 0.6, 0.22), (0.2, 0.19, 0.18), dark);
    m.lb((0.0, 0.66, 0.38), (0.0, 0.84, 0.54), 0.1, fur);
    m.bx((0.0, 0.88, 0.6), (0.14, 0.12, 0.13), fur);
    m.bx((0.0, 0.855, 0.79), (0.075, 0.055, 0.1), dark);
    // rahang bawah mengatup-ngatup, gigi putih, lidah
    let jaw = 0.02 + 0.03 * (phase * 2.0).sin().abs();
    m.bx((0.0, 0.775 - jaw, 0.77), (0.065, 0.02, 0.09), dark);
    m.bx((0.0, 0.79 - jaw, 0.8), (0.035, 0.008, 0.07), red);
    for sg in [-1.0f32, 1.0] {
        m.bx((sg * 0.05, 0.795, 0.875), (0.008, 0.018, 0.008), m.c(0.95, 0.95, 0.9));
        m.bx((sg * 0.06, 0.915, 0.733), (0.022, 0.018, 0.005), Color::new(1.0, 0.75, 0.1, 1.0));
        m.lb((sg * 0.09, 0.97, 0.56), (sg * 0.13, 1.1, 0.53), 0.042, dark);
    }
    // kalung merah dan ekor
    m.bx((0.0, 0.74, 0.46), (0.115, 0.03, 0.11), red);
    m.lb((0.0, 0.66, -0.42), ((phase * 2.0).sin() * 0.09, 0.9, -0.62), 0.035, dark);
}

/// Rumah anjing kayu dengan mulut menghadap `yaw`.
pub fn draw_kennel(feet: Vec3, yaw: f32, fog: f32) {
    let m = Rig::new(feet, yaw, fog);
    let (wood, roof, hole) = (m.c(0.55, 0.36, 0.18), m.c(0.55, 0.12, 0.1), m.c(0.02, 0.015, 0.01));
    for sg in [-1.0f32, 1.0] {
        m.bx((sg * 0.5, 0.4, -0.05), (0.05, 0.4, 0.55), wood);
        m.bx((sg * 0.37, 0.4, 0.5), (0.13, 0.4, 0.04), wood);
        obox(m.at(sg * 0.29, 0.98, -0.02), (m.r * sg + vec3(0.0, -0.62, 0.0)).normalize() * 0.38, (m.r * sg * 0.62 + vec3(0.0, 1.0, 0.0)).normalize() * 0.035, m.f * 0.66, roof, true);
    }
    m.bx((0.0, 0.4, -0.6), (0.55, 0.4, 0.04), wood);
    m.bx((0.0, 0.74, 0.5), (0.24, 0.09, 0.04), wood);
    m.bx((0.0, 0.34, -0.55), (0.44, 0.33, 0.005), hole);
    m.bx((0.0, 0.9, 0.5), (0.2, 0.09, 0.02), m.c(0.9, 0.85, 0.7));
    // mangkuk
    m.bx((0.62, 0.05, 0.65), (0.13, 0.05, 0.13), m.c(0.7, 0.72, 0.75));
}

/// Hantu: sosok hitam melayang dengan mata merah menyala (tidak terpengaruh gelap).
pub fn draw_ghost(feet: Vec3, yaw: f32, time: f32) {
    let m = Rig::new(feet + vec3(0.0, 0.12 + (time * 2.1).sin() * 0.08, 0.0), yaw, 0.0);
    let black = Color::new(0.0, 0.0, 0.0, 1.0);
    // jubah: makin ke bawah makin lebar dan compang-camping
    for (y, w, h) in [(1.35f32, 0.2f32, 0.2f32), (1.0, 0.25, 0.18), (0.68, 0.3, 0.16)] {
        m.bx((0.0, y, 0.0), (w, h, w * 0.6), black);
    }
    for i in 0..7 {
        let x = -0.3 + i as f32 * 0.1;
        let wave = (time * 4.0 + i as f32 * 1.7).sin() * 0.06;
        m.lb((x, 0.56, 0.0), (x * 1.15 + wave, 0.14 + (i % 3) as f32 * 0.08, -0.08), 0.045, black);
    }
    m.bx((0.0, 1.74, 0.02), (0.17, 0.2, 0.16), black);
    for sg in [-1.0f32, 1.0] {
        let sway = (time * 1.7 + sg).sin() * 0.06;
        m.lb((sg * 0.2, 1.48, 0.0), (sg * 0.36, 1.25 + sway, 0.36), 0.05, black);
        m.lb((sg * 0.36, 1.25 + sway, 0.36), (sg * 0.3, 1.3 - sway, 0.72), 0.03, black);
        m.bx((sg * 0.07, 1.77, 0.182), (0.04, 0.02, 0.006), Color::new(1.0, 0.04, 0.02, 1.0));
        glow(m.at(sg * 0.07, 1.77, 0.19), 0.075, Color::new(1.0, 0.05, 0.03, 0.3));
    }
}

/// Boneka kecil. `fallen`: tergeletak seperti boneka biasa.
pub fn draw_doll(feet: Vec3, yaw: f32, phase: f32, fallen: bool, fog: f32) {
    let m = Rig::new(feet, yaw, fog);
    let (skin, dress, hair, white) = (m.c(0.96, 0.84, 0.76), m.c(0.75, 0.12, 0.2), m.c(0.12, 0.07, 0.04), m.c(0.95, 0.95, 0.92));
    // (samping, tinggi, depan) saat berdiri -> saat tergeletak diputar rebah ke belakang
    let p = |x: f32, y: f32, z: f32| if fallen { m.at(x, z + 0.09, -y + 0.3) } else { m.at(x, y, z) };
    let (up, fw) = if fallen { (-m.f, vec3(0.0, 1.0, 0.0)) } else { (vec3(0.0, 1.0, 0.0), m.f) };
    let bx = |c: Vec3, x: f32, y: f32, z: f32, col: Color| obox(c, m.r * x, up * y, fw * z, col, true);
    for sg in [-1.0f32, 1.0] {
        let s = if fallen { 0.0 } else { (phase * 3.0 + if sg > 0.0 { PI } else { 0.0 }).sin() * 0.11 };
        let splay = if fallen { 0.07 } else { 0.0 };
        limb(p(sg * 0.05, 0.22, 0.0), p(sg * (0.06 + splay), 0.03, s), 0.025, white, true);
        bx(p(sg * (0.06 + splay), 0.025, s + 0.025), 0.033, 0.025, 0.05, hair);
        let out = if fallen { 0.19 } else { 0.11 };
        limb(p(sg * 0.07, 0.38, 0.0), p(sg * out, 0.22, if fallen { 0.0 } else { 0.1 }), 0.022, skin, true);
    }
    bx(p(0.0, 0.3, 0.0), 0.075, 0.1, 0.055, dress);
    bx(p(0.0, 0.22, 0.0), 0.115, 0.035, 0.085, dress);
    bx(p(0.0, 0.385, 0.0), 0.05, 0.015, 0.057, white);
    bx(p(0.0, 0.51, 0.0), 0.11, 0.105, 0.095, skin);
    bx(p(0.0, 0.605, -0.02), 0.125, 0.04, 0.11, hair);
    bx(p(0.0, 0.5, -0.085), 0.125, 0.12, 0.03, hair);
    for sg in [-1.0f32, 1.0] {
        bx(p(sg * 0.125, 0.47, -0.02), 0.025, 0.1, 0.04, hair);
        // mata: kosong biasa saat jatuh, merah saat memburu
        let eye = if fallen { m.c(0.08, 0.08, 0.1) } else { Color::new(0.9, 0.05, 0.03, 1.0) };
        bx(p(sg * 0.042, 0.525, 0.097), 0.022, 0.022, 0.004, eye);
        bx(p(sg * 0.065, 0.48, 0.096), 0.016, 0.01, 0.003, m.c(0.95, 0.5, 0.5));
    }
    bx(p(0.0, 0.455, 0.097), 0.03, 0.006, 0.004, m.c(0.4, 0.05, 0.08));
}
