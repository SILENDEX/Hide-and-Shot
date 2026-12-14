// Empat tipe tuan rumah, berganti tiap level: Pemburu (senapan), Warga (menelepon polisi lalu mengunci diri di kamar),
// Nenek (mengejar dengan sapu tapi pelupa), Bob (tidur; bila rumah berisik bangun dan berlari mendobrak pintu).
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HostKind {
    Hunter,
    Warga,
    Nenek,
    Bob,
    Dog,
    Ghost,
    Doll,
}

impl HostKind {
    pub fn for_level(level: u32) -> HostKind {
        use HostKind::*;
        [Hunter, Warga, Nenek, Bob, Dog, Ghost, Doll][((level.max(1) - 1) % 7) as usize]
    }
    /// Tipe tuan rumah satu babak: diacak dari benih (sama di semua pemain LAN). Benih 0 = urutan tetap (dipakai tes).
    pub fn for_stage(level: u32, seed: u32) -> HostKind {
        if seed == 0 {
            return HostKind::for_level(level);
        }
        let mut h = seed.wrapping_mul(0x9E37_79B1);
        h ^= h >> 15;
        h = h.wrapping_mul(0x85EB_CA6B);
        h ^= h >> 13;
        HostKind::for_level(1 + h % 7)
    }
    pub fn name(self) -> &'static str {
        match self {
            HostKind::Hunter => "Pemburu",
            HostKind::Warga => "Warga",
            HostKind::Nenek => "Nenek",
            HostKind::Bob => "Bob",
            HostKind::Dog => "Anjing",
            HostKind::Ghost => "Hantu",
            HostKind::Doll => "Boneka",
        }
    }
    pub fn blurb(self) -> &'static str {
        match self {
            HostKind::Hunter => "bersenjata dan peka suara",
            HostKind::Warga => "menelepon polisi (30 detik) lalu mengunci diri di kamar",
            HostKind::Nenek => "mengejar dengan sapu, tapi pelupa",
            HostKind::Bob => "tidur; kalau berisik bangun, berlari kencang, mendobrak pintu, sekali tabrak tewas",
            HostKind::Dog => "keluar dari rumah anjing, larinya cepat, dua gigitan tewas",
            HostKind::Ghost => "saat muncul seluruh rumah padam; jangan sampai tersentuh",
            HostKind::Doll => "diam bila dilihat; bila tidak, berlari dan mematahkan leher",
        }
    }
}

/// Keadaan khusus tiap tipe tuan rumah.
#[derive(Clone, Default)]
pub struct Persona {
    // Warga
    pub called: bool,
    pub phone_t: f32,
    pub police_t: f32,
    pub siren: bool,
    pub room: Option<(usize, i32, i32, i32, i32)>,
    pub locked_in: bool,
    // Nenek
    pub target: Option<usize>,
    pub memory_t: f32,
    pub confused_t: f32,
    pub swing_t: f32,
    pub swing_cd: f32,
    pub shout_cd: f32,
    // Bob
    pub asleep: bool,
    pub noise_acc: f32,
    pub awake_t: f32,
    pub snore_t: f32,
    pub bed: Vec2,
    pub bed_yaw: f32,
    pub bed_floor: usize,
    // Anjing / Hantu: belum muncul. Boneka: sedang tergeletak.
    pub hidden: bool,
    pub frozen: bool,
}

pub const POLICE_DELAY: f32 = 30.0;

fn rnd(a: f32, b: f32) -> f32 {
    rand::gen_range(a, b)
}

impl Game {
    pub fn host_kind(&self) -> HostKind {
        self.host.kind
    }

    /// Dipanggil sekali saat misi dibuat: letak awal dan keadaan sesuai tipe tuan rumah.
    pub fn setup_host(&mut self) {
        let kind = self.host.kind;
        self.host.p = Persona::default();
        self.setup_guard();
        if kind == HostKind::Bob {
            // tidur di kasur kamar tidur; bila denah tak punya kasur, di titik awal tuan rumah
            let bed = with_plan(|p| p.bed);
            if let Some((f, x, y)) = bed {
                if let Some(fu) = self.world.furn.iter().find(|u| u.kind == FKind::Bed && u.floor == f && u.tx == x && u.ty == y) {
                    let c = fu.center();
                    self.host.pos = c;
                    self.host.floor = f;
                    // kepala di dekat dinding, tubuh memanjang menjauhi dinding
                    let b = vec2(fu.back.0 as f32, fu.back.1 as f32);
                    self.host.yaw = (-b).y.atan2((-b).x);
                    self.host.p.bed = c;
                    self.host.p.bed_floor = f;
                    self.host.p.bed_yaw = self.host.yaw;
                    self.host.p.asleep = true;
                    return;
                }
            }
            self.host.p.bed = self.host.pos;
            self.host.p.bed_floor = self.host.floor;
            self.host.p.bed_yaw = self.host.yaw;
            self.host.p.asleep = true;
        }
    }

    // ---------------------------------------------------------------- alat bantu gerak

    pub fn host_goal(&mut self, f: usize, x: i32, y: i32) {
        self.host.field = dist_field(&self.world, f, x, y);
    }

    /// Berjalan mengikuti medan jarak ke tujuan; kembali true bila bergerak.
    pub fn host_walk(&mut self, dt: f32, speed: f32) -> bool {
        let hpos = self.host.pos;
        let hf = self.host.floor;
        let (tx, ty) = tile_of(hpos);
        let Some((_, nx, ny)) = next_step(&self.world, &self.host.field, hf, tx, ty) else { return false };
        let c = tile_center(nx, ny);
        let sz = tile_size(nx, ny);
        let mut goal = c;
        let wall = |x: i32, y: i32| matches!(self.world.at(hf, x, y), b'#' | b'X');
        if sz.y < 0.5 && wall(nx - 1, ny) && wall(nx + 1, ny) && (hpos.x - c.x).abs() > 0.2 {
            goal = vec2(c.x, hpos.y);
        } else if sz.x < 0.5 && wall(nx, ny - 1) && wall(nx, ny + 1) && (hpos.y - c.y).abs() > 0.2 {
            goal = vec2(hpos.x, c.y);
        }
        let d = goal - hpos;
        if d.length() < 0.05 {
            return false;
        }
        let dir = d.normalize();
        self.host.yaw = turn_toward(self.host.yaw, dir.y.atan2(dir.x), dt * 8.0);
        let z = elev(hpos, hf);
        BOT_GHOST.with(|g| g.set(true));
        let np = try_move(&self.world, z, hpos, dir * speed * dt, BODY_R);
        BOT_GHOST.with(|g| g.set(false));
        self.host.anim += (np - hpos).length();
        self.host.pos = np;
        self.host.floor = floor_after(np, hf);
        true
    }

    /// Pencuri `ti` terlihat oleh tuan rumah (garis pandang bebas, dalam jarak dan sudut pandang).
    fn host_sees(&self, ti: usize, range: f32) -> bool {
        let t = &self.thieves[ti];
        if !t.alive || (elev(t.pos, t.floor) - elev(self.host.pos, self.host.floor)).abs() > 1.6 {
            return false;
        }
        let to = t.pos - self.host.pos;
        let d = to.length();
        if d > range || !los(&self.world, self.host.floor, self.host.pos, t.pos) {
            return false;
        }
        let fwd = vec2(self.host.yaw.cos(), self.host.yaw.sin());
        d < 2.2 || to.dot(fwd) / d.max(0.01) > 0.25
    }

    /// Suara baru (pertama kali terdengar pada langkah ini) dengan kekerasan terjauh yang mencapai tuan rumah.
    pub fn host_new_noises(&self, dt: f32, range: f32) -> Vec<(Vec2, usize, u8, f32)> {
        let mut v = Vec::new();
        for n in &self.noises {
            if n.age > dt * 1.5 + 1e-3 {
                continue;
            }
            let d = (n.pos - self.host.pos).length();
            if d > range {
                continue;
            }
            let vol = (1.0 - d / range) * if (elev(n.pos, n.floor) - elev(self.host.pos, self.host.floor)).abs() > 2.0 { 0.55 } else { 1.0 };
            v.push((n.pos, n.floor, n.kind, vol));
        }
        v
    }

    pub fn kill_thief(&mut self, ti: usize) {
        if !self.thieves[ti].alive {
            return;
        }
        self.thieves[ti].hp = 0.0;
        self.thieves[ti].alive = false;
        self.drop_all(ti);
        self.kills += 1;
        let alive = self.thieves.iter().filter(|t| t.alive).count();
        let m = format!("Pencuri tewas! Tersisa {}", alive);
        self.say(&m, 2.0);
    }

    // ---------------------------------------------------------------- pintu: kunci dan dobrak

    /// Kunci pintu kamar yang berbatasan dengan ruangan `rc`.
    fn lock_room_doors(&mut self, rc: (usize, i32, i32, i32, i32)) {
        let (f, x0, y0, x1, y1) = rc;
        let hostp = self.host.pos;
        let mut locked = false;
        for d in self.world.doors.iter_mut() {
            if d.floor != f || d.x < x0 || d.x > x1 || !(d.y == y0 - 1 || d.y == y1 + 1) {
                continue;
            }
            d.target = 0.0;
            d.locked = true;
            locked = true;
        }
        if locked {
            self.emit_noise_z(hostp, f, 4, 0.0, 1.0);
            self.sfx_at(Sfx::Lock, hostp, f);
        }
    }

    pub fn smash_door(&mut self, i: usize, dir: Vec2) {
        let d = &mut self.world.doors[i];
        if d.broken {
            return;
        }
        d.broken = true;
        d.locked = false;
        d.target = 1.0;
        d.open = 1.0;
        d.fly_t = 0.0;
        d.fly = dir.normalize_or_zero();
        let (c, f) = (tile_center(d.x, d.y), d.floor);
        self.emit_noise_z(c, f, 1, 0.0, 1.0);
        self.sfx_at_z(Sfx::Smash, c, f, 1.0);
    }

    // ---------------------------------------------------------------- gerak manusia (semua tipe)

    pub fn host_human_move(&mut self, dt: f32, inp: &Input, speed: f32) {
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
        let h = &mut self.host;
        let z = elev(h.pos, h.floor);
        let np = try_move(&self.world, z, h.pos, dir * speed * dt, BODY_R);
        h.anim += (np - h.pos).length();
        h.pos = np;
        h.floor = floor_after(np, h.floor);
        if inp.interact {
            let (p, f, y) = (self.host.pos, self.host.floor, self.host.yaw);
            self.use_door(p, f, y);
        }
    }

    /// Dipanggil menggantikan `update_host` untuk semua tipe selain Pemburu.
    pub fn update_host_kind(&mut self, dt: f32, inp: &Input) {
        let prev = self.host.pos;
        self.host.cd = (self.host.cd - dt).max(0.0);
        match self.host.kind {
            HostKind::Warga => self.update_warga(dt, inp),
            HostKind::Nenek => self.update_nenek(dt, inp),
            HostKind::Bob => self.update_bob(dt, inp),
            HostKind::Dog => self.update_dog(dt, inp),
            HostKind::Ghost => self.update_ghost(dt, inp),
            HostKind::Doll => self.update_doll(dt, inp),
            HostKind::Hunter => {}
        }
        let moved = (self.host.pos - prev).length();
        self.host.vel = (self.host.pos - prev) / dt.max(1e-4);
        let tg = if moved > 0.4 * dt { 1.0 } else { 0.0 };
        self.host.gait += (tg - self.host.gait) * (dt * 8.0).min(1.0);
        // lari: kaki lebih cepat dari jalan
        if moved > 4.5 * dt {
            self.host.gait = (self.host.gait + 0.6).min(1.6);
        }
    }

    // ---------------------------------------------------------------- Warga

    pub fn start_call(&mut self) {
        if self.host.p.called {
            return;
        }
        let p = &mut self.host.p;
        p.called = true;
        p.phone_t = 3.2;
        p.police_t = POLICE_DELAY;
        let (hp, hf) = (self.host.pos, self.host.floor);
        self.sfx_at_z(Sfx::Dial, hp, hf, 1.4);
        self.say("Warga: Halo, polisi? Ada maling di rumah saya!  Polisi tiba 30 detik lagi", 4.0);
    }

    fn pick_hide_room(&self) -> Option<(usize, i32, i32, i32, i32)> {
        let hp = tile_of(self.host.pos);
        let rooms = with_plan(|p| p.rooms.clone());
        let mut best: Option<(i32, (usize, i32, i32, i32, i32))> = None;
        for rc in rooms.iter() {
            if matches!(rc.kind, RoomKind::Hall | RoomKind::Stairs | RoomKind::Foyer) {
                continue;
            }
            // ruangan yang bisa dikunci: semua jalan masuknya berupa pintu (bukan lengkung)
            let mut arch = false;
            for y in rc.y0..=rc.y1 {
                for x in [rc.x0 - 1, rc.x1 + 1] {
                    if self.world.at(rc.floor, x, y) == b'.' {
                        arch = true;
                    }
                }
            }
            let has_door = self.world.doors.iter().any(|d| d.floor == rc.floor && d.x >= rc.x0 && d.x <= rc.x1 && (d.y == rc.y0 - 1 || d.y == rc.y1 + 1));
            if arch || !has_door {
                continue;
            }
            let pref = if rc.kind == RoomKind::Bedroom { 0 } else { 6 };
            let d = (rc.x0 - hp.0).abs() + (rc.y0 - hp.1).abs() + pref + if rc.floor != self.host.floor { 8 } else { 0 };
            if best.map_or(true, |b| d < b.0) {
                best = Some((d, (rc.floor, rc.x0, rc.y0, rc.x1, rc.y1)));
            }
        }
        best.map(|b| b.1)
    }

    fn update_warga(&mut self, dt: f32, inp: &Input) {
        // polisi menghitung mundur setelah ditelepon
        if self.host.p.called {
            self.host.p.phone_t = (self.host.p.phone_t - dt).max(0.0);
            self.host.p.police_t -= dt;
            if self.host.p.police_t <= 12.0 && !self.host.p.siren {
                self.host.p.siren = true;
                let (hp, hf) = (self.host.pos, self.host.floor);
                self.sfx_at_z(Sfx::Siren, hp, hf, 1.5);
            }
            if self.host.p.police_t <= 0.0 && self.state == State::Playing {
                if self.car_on {
                    // sudah menyalakan mobil: lolos, polisi datang terlambat
                } else {
                    self.police_arrive();
                }
            }
        }
        if self.host.human {
            self.host_human_move(dt, inp, if self.host.p.called { 3.4 } else { 2.6 });
            if inp.fire {
                if !self.host.p.called {
                    if (0..self.thieves.len()).any(|i| self.host_sees(i, 8.0)) {
                        self.start_call();
                    } else {
                        self.say("Kamu harus melihat pencurinya dulu!", 2.0);
                    }
                } else if let Some(rc) = self.pick_hide_room() {
                    self.lock_room_doors(rc);
                }
            }
            return;
        }
        let hpos = self.host.pos;
        let hf = self.host.floor;
        if !self.host.p.called {
            // belum tahu ada maling: berkeliling pelan, memperhatikan suara dan orang di depannya
            self.auto_open(hpos, hf);
            // Warga hanya menelepon bila benar-benar melihat pencuri
            let seen = (0..self.thieves.len()).any(|i| self.host_sees(i, 8.0));
            if seen {
                self.start_call();
                return;
            }
            self.host.goal_t -= dt;
            if self.host.goal_t <= 0.0 {
                self.host.goal_t = 0.5;
                let reached = match self.host.wander {
                    Some((f, x, y)) => f == hf && (tile_center(x, y) - hpos).length() < 1.2,
                    None => true,
                };
                if reached {
                    self.host.wander = random_free_tile(&self.world);
                }
                if let Some((f, x, y)) = self.host.wander {
                    self.host_goal(f, x, y);
                }
            }
            self.host_walk(dt, 1.9);
            return;
        }
        // sedang menelepon: berdiri diam menghadap pencuri terdekat
        if self.host.p.phone_t > 0.0 {
            return;
        }
        if self.host.p.locked_in {
            return;
        }
        // lari ke kamar lalu kunci pintunya
        if self.host.p.room.is_none() {
            self.host.p.room = self.pick_hide_room();
            if let Some((f, x0, y0, x1, y1)) = self.host.p.room {
                // petak tujuan: jauh dari pintu, di dalam ruangan
                let mut best: Option<(i32, i32, i32)> = None;
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        if !self.world.walkable(f, x, y) {
                            continue;
                        }
                        let dd = self.world.doors.iter().filter(|d| d.floor == f).map(|d| (d.x - x).abs() + (d.y - y).abs()).min().unwrap_or(0);
                        if best.map_or(true, |b| dd > b.0) {
                            best = Some((dd, x, y));
                        }
                    }
                }
                if let Some((_, x, y)) = best {
                    self.host_goal(f, x, y);
                }
            } else {
                // tak ada kamar yang bisa dikunci: berdiri menjauh
                self.host.p.locked_in = true;
            }
        }
        self.auto_open(hpos, hf);
        self.host_walk(dt, 3.5);
        if let Some(rc) = self.host.p.room {
            let (f, x0, y0, x1, y1) = rc;
            let (tx, ty) = tile_of(self.host.pos);
            let inside = self.host.floor == f && tx >= x0 && tx <= x1 && ty >= y0 && ty <= y1;
            // sudah beberapa langkah di dalam kamar: kunci pintunya
            let door_d = self.world.doors.iter().filter(|d| d.floor == f && d.x >= x0 && d.x <= x1 && (d.y == y0 - 1 || d.y == y1 + 1)).map(|d| (tile_center(d.x, d.y) - self.host.pos).length()).fold(99.0f32, f32::min);
            if inside && door_d > 2.2 {
                self.lock_room_doors(rc);
                self.host.p.locked_in = true;
                self.say("Warga mengunci diri di kamar!", 3.0);
            }
        }
    }

    // ---------------------------------------------------------------- Nenek

    fn nenek_swing(&mut self) {
        if self.host.p.swing_cd > 0.0 || self.host.p.swing_t > 0.0 {
            return;
        }
        self.host.p.swing_t = 0.6;
        self.host.p.swing_cd = 1.5;
        let (hp, hf) = (self.host.pos, self.host.floor);
        self.sfx_at_z(Sfx::Whoosh, hp, hf, 1.0);
    }

    fn update_nenek(&mut self, dt: f32, inp: &Input) {
        let (hpos, hf) = (self.host.pos, self.host.floor);
        let fwd = vec2(self.host.yaw.cos(), self.host.yaw.sin());
        {
            let p = &mut self.host.p;
            p.swing_cd = (p.swing_cd - dt).max(0.0);
            p.shout_cd = (p.shout_cd - dt).max(0.0);
            if p.swing_t > 0.0 {
                let before = p.swing_t;
                p.swing_t = (p.swing_t - dt).max(0.0);
                // sapu mengenai di tengah ayunan
                if before > 0.3 && p.swing_t <= 0.3 {
                    let mut hits: Vec<usize> = Vec::new();
                    for (i, t) in self.thieves.iter().enumerate() {
                        if !t.alive || t.floor != hf {
                            continue;
                        }
                        let to = t.pos - hpos;
                        let d = to.length();
                        if d < 1.8 && (d < 0.5 || to.dot(fwd) / d > 0.2) {
                            hits.push(i);
                        }
                    }
                    for i in hits {
                        self.thieves[i].hp -= 34.0;
                        let tp = self.thieves[i].pos;
                        self.sfx_at_z(Sfx::HitHard, tp, hf, 1.0);
                        self.thieves[i].vel += fwd * 2.5;
                        if self.thieves[i].hp <= 0.0 {
                            self.kill_thief(i);
                        } else if self.thieves[i].human {
                            self.say("Kena sapu nenek!", 1.5);
                        }
                    }
                }
            }
        }
        if self.host.human {
            self.host_human_move(dt, inp, 2.0);
            if inp.fire {
                self.nenek_swing();
            }
            return;
        }
        if self.host.p.confused_t > 0.0 {
            // bingung: diam, menoleh pelan kiri-kanan
            self.host.p.confused_t -= dt;
            self.host.yaw += (self.time * 1.7).sin() * dt * 1.6;
            return;
        }
        self.auto_open(hpos, hf);
        // mencari sasaran: pencuri yang terlihat
        let mut seen: Option<(f32, usize)> = None;
        for i in 0..self.thieves.len() {
            if self.host_sees(i, 8.0) {
                let d = (self.thieves[i].pos - hpos).length();
                if seen.map_or(true, |s| d < s.0) {
                    seen = Some((d, i));
                }
            }
        }
        if let Some((_, i)) = seen {
            if self.host.p.target != Some(i) {
                self.host.p.target = Some(i);
                self.host.p.memory_t = rnd(3.0, 7.0);
                if self.host.p.shout_cd <= 0.0 {
                    self.host.p.shout_cd = 6.0;
                    self.say("Nenek: MALING! Sini kamu!", 2.5);
                }
            } else {
                // melihatnya lagi: ingatan sedikit diperpanjang
                self.host.p.memory_t = self.host.p.memory_t.max(1.5);
            }
        }
        // pelupa: ingatan menyusut dan kadang hilang tiba-tiba
        if self.host.p.target.is_some() {
            self.host.p.memory_t -= dt;
            if rnd(0.0, 1.0) < dt * 0.12 {
                self.host.p.memory_t = 0.0;
            }
            if self.host.p.memory_t <= 0.0 {
                self.host.p.target = None;
                self.host.p.confused_t = rnd(2.0, 4.0);
                self.host.field = Vec::new();
                self.say("Nenek: Hmm... tadi mau ngapain ya?", 2.5);
                return;
            }
        }
        // suara keras menarik perhatiannya sebentar
        for (p, f, k, v) in self.host_new_noises(dt, 9.0) {
            if self.host.p.target.is_none() && matches!(k, 1 | 2 | 5 | 6) && v > 0.2 {
                let (x, y) = tile_of(p);
                self.host_goal(f, x, y);
                self.host.goal_t = 3.0;
                self.host.wander = Some((f, x, y));
            }
        }
        if let Some(ti) = self.host.p.target {
            let tp = self.thieves[ti].pos;
            let tf = self.thieves[ti].floor;
            if !self.thieves[ti].alive {
                self.host.p.target = None;
                return;
            }
            self.host.goal_t -= dt;
            if self.host.goal_t <= 0.0 {
                self.host.goal_t = 0.4;
                let (x, y) = tile_of(tp);
                self.host_goal(tf, x, y);
            }
            let d = (tp - hpos).length();
            if d < 1.45 && tf == hf {
                // menghadap dan mengayunkan sapu
                let want = (tp - hpos).y.atan2((tp - hpos).x);
                self.host.yaw = turn_toward(self.host.yaw, want, dt * 9.0);
                self.nenek_swing();
            } else if !self.host_walk(dt, 2.5) && tf == hf && d < 4.0 {
                let dir = (tp - hpos).normalize_or_zero();
                let z = elev(hpos, hf);
                BOT_GHOST.with(|g| g.set(true));
                let np = try_move(&self.world, z, hpos, dir * 2.5 * dt, BODY_R);
                BOT_GHOST.with(|g| g.set(false));
                self.host.pos = np;
                self.host.yaw = turn_toward(self.host.yaw, dir.y.atan2(dir.x), dt * 8.0);
            }
            return;
        }
        // berjalan pelan tanpa tujuan
        self.host.goal_t -= dt;
        if self.host.goal_t <= 0.0 {
            self.host.goal_t = 0.6;
            let reached = match self.host.wander {
                Some((f, x, y)) => f == hf && (tile_center(x, y) - hpos).length() < 1.2,
                None => true,
            };
            if reached {
                self.host.wander = random_free_tile(&self.world);
            }
            if let Some((f, x, y)) = self.host.wander {
                self.host_goal(f, x, y);
            }
        }
        self.host_walk(dt, 1.5);
    }

    // ---------------------------------------------------------------- Bob

    fn bob_wake(&mut self) {
        if !self.host.p.asleep {
            return;
        }
        self.host.p.asleep = false;
        self.host.p.awake_t = 40.0;
        self.host.p.noise_acc = 0.0;
        self.host.pos = self.bob_stand_spot();
        self.host.field = Vec::new();
        self.host.wander = None;
        self.host.goal_t = 0.0;
        let (hp, hf) = (self.host.pos, self.host.floor);
        self.sfx_at_z(Sfx::Scream, hp, hf, 1.5);
        self.say("BOB TERBANGUN!! Lari dan bersembunyi!", 4.0);
    }

    fn update_bob(&mut self, dt: f32, inp: &Input) {
        let (hpos, hf) = (self.host.pos, self.host.floor);
        let noises = self.host_new_noises(dt, 30.0);
        if self.host.p.asleep {
            // dengkur dan kuping sensitif: kebisingan menumpuk sampai membangunkannya
            self.host.pos = self.host.p.bed;
            self.host.yaw = self.host.p.bed_yaw;
            self.host.p.snore_t -= dt;
            if self.host.p.snore_t <= 0.0 {
                self.host.p.snore_t = 3.4;
                self.sfx_at_z(Sfx::Snore, hpos, hf, 0.6);
            }
            let w = |k: u8| match k {
                0 => 0.17,
                1 => 0.85,
                2 => 1.3,
                3 => 0.9,
                5 | 6 => 0.45,
                _ => 0.3,
            };
            let mut add = 0.0;
            for &(_, _, k, v) in &noises {
                add += w(k) * v;
            }
            self.host.p.noise_acc = (self.host.p.noise_acc + add - dt * 0.012).max(0.0);
            if self.host.human {
                if inp.fire {
                    self.bob_wake();
                }
            } else if self.host.p.noise_acc >= 1.0 {
                self.bob_wake();
            }
            return;
        }
        // ---- terbangun: sangat cepat
        let speed = 6.3;
        if self.host.human {
            self.host_human_move(dt, inp, speed);
        } else {
            self.bob_ai(dt, &noises, speed);
        }
        // menabrak pencuri: tewas seketika
        let (hpos, hf) = (self.host.pos, self.host.floor);
        for ti in 0..self.thieves.len() {
            let t = &self.thieves[ti];
            if t.alive && (t.pos - hpos).length() < 0.95 && (elev(t.pos, t.floor) - elev(hpos, hf)).abs() < 1.4 {
                self.kill_thief(ti);
            }
        }
        // pintu tertutup di depan didobrak (terlempar)
        let fwd = vec2(self.host.yaw.cos(), self.host.yaw.sin());
        let mut smash: Option<usize> = None;
        for (i, d) in self.world.doors.iter().enumerate() {
            if d.floor != hf || d.broken || d.open > 0.7 {
                continue;
            }
            let to = tile_center(d.x, d.y) - hpos;
            if to.length() < 1.5 && to.normalize_or_zero().dot(fwd) > 0.35 {
                smash = Some(i);
                break;
            }
        }
        if let Some(i) = smash {
            self.smash_door(i, fwd);
        }
    }

    fn bob_ai(&mut self, dt: f32, noises: &[(Vec2, usize, u8, f32)], speed: f32) {
        let (hpos, hf) = (self.host.pos, self.host.floor);
        for &(p, f, k, v) in noises {
            if v > 0.03 && matches!(k, 0 | 1 | 2 | 3 | 5 | 6) {
                self.host.p.awake_t = self.host.p.awake_t.max(26.0);
                self.host.wander = Some((f, tile_of(p).0, tile_of(p).1));
                self.host.goal_t = 0.0;
            }
        }
        self.host.p.awake_t -= dt;
        // lihat pencuri: kejar langsung
        let mut chase: Option<(f32, usize)> = None;
        for i in 0..self.thieves.len() {
            if self.host_sees(i, 16.0) {
                let d = (self.thieves[i].pos - hpos).length();
                if chase.map_or(true, |c| d < c.0) {
                    chase = Some((d, i));
                }
            }
        }
        self.host.goal_t -= dt;
        if let Some((_, i)) = chase {
            self.host.p.awake_t = self.host.p.awake_t.max(20.0);
            if self.host.goal_t <= 0.0 {
                self.host.goal_t = 0.25;
                let (x, y) = tile_of(self.thieves[i].pos);
                self.host_goal(self.thieves[i].floor, x, y);
            }
        } else if self.host.p.awake_t <= 0.0 {
            // lelah: kembali ke kasur dan tidur lagi
            if self.host.goal_t <= 0.0 {
                self.host.goal_t = 0.6;
                let (x, y) = tile_of(self.bob_stand_spot());
                let bf = self.host.p.bed_floor;
                self.host_goal(bf, x, y);
            }
            if self.host.floor == self.host.p.bed_floor && (self.host.pos - self.host.p.bed).length() < 1.9 {
                self.host.p.asleep = true;
                self.host.p.noise_acc = 0.0;
                self.host.pos = self.host.p.bed;
                return;
            }
        } else if self.host.goal_t <= 0.0 {
            // berlari mengelilingi rumah: dari satu tempat ke tempat acak
            self.host.goal_t = 0.4;
            let reached = match self.host.wander {
                Some((f, x, y)) => f == hf && (tile_center(x, y) - hpos).length() < 1.6,
                None => true,
            };
            if reached {
                self.host.wander = random_free_tile(&self.world);
            }
            if let Some((f, x, y)) = self.host.wander {
                self.host_goal(f, x, y);
            }
        }
        if !self.host_walk(dt, speed) {
            // tidak ada langkah: dorong lurus ke arah pandang agar tidak terjebak
            let fwd = vec2(self.host.yaw.cos(), self.host.yaw.sin());
            let z = elev(hpos, hf);
            BOT_GHOST.with(|g| g.set(true));
            let np = try_move(&self.world, z, hpos, fwd * speed * 0.5 * dt, BODY_R);
            BOT_GHOST.with(|g| g.set(false));
            self.host.pos = np;
        }
    }
}
