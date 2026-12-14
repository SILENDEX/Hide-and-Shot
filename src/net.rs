// Multiplayer LAN (UDP). Perangkat pembuat game menjalankan simulasi; yang lain
// mengirim input dan menerima snapshot. Kursi kosong dimainkan bot.
use super::*;
use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::Instant;

const PORT: u16 = 47777;
const MAGIC: &[u8] = b"HS1";

struct Rd<'a>(&'a [u8]);
impl Rd<'_> {
    fn u8(&mut self) -> u8 {
        let Some((&a, rest)) = self.0.split_first() else { return 0 };
        self.0 = rest;
        a
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes([self.u8(), self.u8()])
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes([self.u8(), self.u8(), self.u8(), self.u8()])
    }
    fn f(&mut self) -> f32 {
        f32::from_bits(self.u32())
    }
    fn v(&mut self) -> Vec2 {
        vec2(self.f(), self.f())
    }
    fn floor(&mut self) -> usize {
        (self.u8() as usize).min(FLOORS - 1)
    }
}
fn q16(v: f32, scale: f32) -> u16 {
    (v / scale * 65535.0).clamp(0.0, 65535.0).round() as u16
}
fn dq16(v: u16, scale: f32) -> f32 {
    v as f32 / 65535.0 * scale
}
fn pf(b: &mut Vec<u8>, x: &[f32]) {
    for v in x {
        b.extend_from_slice(&v.to_le_bytes());
    }
}
fn packet(kind: u8) -> Vec<u8> {
    let mut b = MAGIC.to_vec();
    b.push(kind);
    b
}
fn recv(sock: &UdpSocket) -> Vec<(u8, Vec<u8>, SocketAddr)> {
    let mut out = Vec::new();
    let mut buf = [0u8; 2048];
    for _ in 0..256 {
        match sock.recv_from(&mut buf) {
            Ok((n, a)) if n >= 4 && &buf[..3] == MAGIC => out.push((buf[3], buf[4..n].to_vec(), a)),
            Ok(_) => {}
            Err(e) if e.kind() == ErrorKind::WouldBlock => break,
            Err(_) => {}
        }
    }
    out
}
fn open(port: u16) -> std::io::Result<UdpSocket> {
    let s = UdpSocket::bind(("0.0.0.0", port))?;
    s.set_nonblocking(true)?;
    s.set_broadcast(true)?;
    Ok(s)
}
fn local_ip() -> Option<Ipv4Addr> {
    for to in ["192.168.255.255:9", "10.255.255.255:9", "172.31.255.255:9"] {
        let Ok(s) = open(0) else { return None };
        if s.connect(to).is_ok() {
            if let Ok(SocketAddr::V4(a)) = s.local_addr() {
                if a.ip().is_private() {
                    return Some(*a.ip());
                }
            }
        }
    }
    None
}
fn grab(on: bool, mobile: bool) {
    if !mobile {
        set_cursor_grab(on);
        show_mouse(!on);
    }
}

struct Peer {
    addr: SocketAddr,
    pid: usize,
    seen: Instant,
    inp: Input,
    yaw: Option<f32>,
    pitch: f32,
    fire: u8,
    reload: u8,
    usec: u8,
    dropc: u8,
    swapc: u8,
    /// bergabung saat stage berjalan: baru ikut bermain di stage berikutnya
    waiting: bool,
}

#[derive(PartialEq)]
enum Screen {
    Choose,
    Lobby,
    Search,
    Play,
}

pub struct Lan {
    screen: Screen,
    server: bool,
    sock: Option<UdpSocket>,
    peers: Vec<Peer>,
    game: Option<Game>,
    role: Role,
    n: usize,
    seed: u32,
    /// level misi dan benih denah rumah (sama di semua pemain)
    level: u32,
    pseed: u32,
    tick: u32,
    pid: usize,
    addr: Option<SocketAddr>,
    seen: Instant,
    sent: Instant,
    swept: Instant,
    yaw: f32,
    fire: u8,
    reload: u8,
    usec: u8,
    dropc: u8,
    swapc: u8,
    status: String,
    /// ruang tunggu (dalam mobil): jumlah pemain, kapasitas, waktu, dan arah pandang
    count: usize,
    cap: usize,
    clock: f32,
    look: Vec2,
    drag: Option<Vec2>,
}

impl Lan {
    pub fn new(role: Role, n: usize) -> Lan {
        let now = Instant::now();
        Lan {
            screen: Screen::Choose,
            server: false,
            sock: None,
            peers: Vec::new(),
            game: None,
            role,
            n,
            seed: 0,
            level: 1,
            pseed: 0,
            tick: 0,
            pid: 0,
            addr: None,
            seen: now,
            sent: now,
            swept: now,
            yaw: 0.0,
            fire: 0,
            reload: 0,
            usec: 0,
            dropc: 0,
            swapc: 0,
            status: String::new(),
            count: 1,
            cap: n + 1,
            clock: 0.0,
            look: vec2(-PI / 2.0 - 0.5, -0.05),
            drag: None,
        }
    }

    fn start(&mut self, server: bool) {
        match open(if server { PORT } else { 0 }) {
            Ok(s) => {
                self.sock = Some(s);
                self.server = server;
                self.screen = if server { Screen::Lobby } else { Screen::Search };
                self.status.clear();
            }
            Err(e) => self.status = format!("Gagal membuka jaringan: {}", e),
        }
    }

    // ---------------- server

    fn serve(&mut self) {
        let Some(sock) = self.sock.as_ref() else { return };
        let mine = if self.role == Role::Host { 0 } else { 1 };
        for (kind, data, addr) in recv(sock) {
            let count = self.peers.len() + 1 + (kind == b'J' && self.peers.iter().all(|p| p.addr != addr)) as usize;
            let mut idx = self.peers.iter().position(|p| p.addr == addr);
            if idx.is_none() && kind == b'J' {
                let late = self.screen == Screen::Play;
                // yang telat bergabung boleh melebihi jumlah pencuri awal (maksimal 10)
                let top = if late { 10 } else { self.n };
                let free = (0..=top).find(|&i| i != mine && self.peers.iter().all(|p| p.pid != i));
                if let Some(pid) = free {
                    idx = Some(self.peers.len());
                    self.peers.push(Peer {
                        addr,
                        pid,
                        seen: Instant::now(),
                        inp: Input::default(),
                        yaw: None,
                        pitch: 0.0,
                        fire: 0,
                        reload: 0,
                        usec: 0,
                        dropc: 0,
                        swapc: 0,
                        waiting: late,
                    });
                }
            }
            let Some(i) = idx else { continue };
            let p = &mut self.peers[i];
            p.seen = Instant::now();
            if kind == b'B' {
                // ditandai kedaluwarsa, dibuang di bawah
                p.addr = SocketAddr::from(([0, 0, 0, 0], 0));
            } else if kind == b'I' {
                let mut r = Rd(&data);
                p.yaw = Some(r.f());
                p.inp.mv = r.v().clamp_length_max(1.0);
                p.pitch = r.f();
                let flags = r.u8();
                p.inp.run = flags & 1 != 0;
                p.inp.feel = flags & 2 != 0;
                let (fire, reload, usec) = (r.u8(), r.u8(), r.u8());
                p.inp.fire |= fire != p.fire;
                p.inp.reload |= reload != p.reload;
                p.fire = fire;
                p.reload = reload;
                p.inp.interact |= usec != p.usec;
                p.usec = usec;
                let (dropc, swapc) = (r.u8(), r.u8());
                p.inp.drop |= dropc != p.dropc;
                p.inp.swap |= swapc != p.swapc;
                p.dropc = dropc;
                p.swapc = swapc;
            } else if kind == b'J' && self.screen == Screen::Lobby {
                let mut b = packet(b'W');
                b.extend_from_slice(&[p.pid as u8, count as u8, self.n as u8 + 1]);
                let _ = sock.send_to(&b, addr);
            }
        }
        let game = &mut self.game;
        self.peers.retain(|p| {
            let keep = p.addr.port() != 0 && p.seen.elapsed().as_secs() < 5;
            if !keep && !p.waiting {
                if let Some(g) = game.as_mut() {
                    g.set_human(p.pid, false);
                }
            }
            keep
        });
    }

    fn begin(&mut self, mobile: bool) {
        // selalu berbeda dari stage sebelumnya (klien mengenali stage baru dari angka ini)
        self.seed = (macroquad::miniquad::date::now() as u32).max(self.seed.wrapping_add(1));
        rand::srand(self.seed as u64);
        // setiap stage: denah dan tuan rumah diacak ulang
        self.pseed = plan_gen::next_seed(self.pseed);
        let n = self.peers.iter().map(|p| p.pid).fold(self.n, usize::max);
        let mut g = Game::new_level(self.role, n, self.level, self.pseed);
        for p in self.peers.iter_mut() {
            p.waiting = false;
            g.set_human(p.pid, true);
        }
        self.game = Some(g);
        self.screen = Screen::Play;
        grab(true, mobile);
    }

    fn host_step(&mut self, dt: f32, inp: &Input) {
        let Some(g) = self.game.as_mut() else { return };
        for p in self.peers.iter_mut().filter(|p| !p.waiting) {
            g.set_human(p.pid, true);
            if let Some(y) = p.yaw {
                if p.pid == 0 {
                    g.host.yaw = y;
                    g.host.pitch = p.pitch;
                } else {
                    g.thieves[p.pid - 1].yaw = y;
                    g.thieves[p.pid - 1].pitch = p.pitch;
                }
            }
            g.inputs[p.pid] = p.inp;
            p.inp.fire = false;
            p.inp.reload = false;
            p.inp.interact = false;
        }
        g.update(dt, inp);
        self.tick += 1;
        let mut b = packet(b'S');
        b.extend_from_slice(&self.seed.to_le_bytes());
        b.extend_from_slice(&self.tick.to_le_bytes());
        b.push(g.thieves.len() as u8);
        b.extend_from_slice(&self.level.to_le_bytes());
        b.extend_from_slice(&self.pseed.to_le_bytes());
        g.write(&mut b);
        g.events.clear();
        if let Some(sock) = self.sock.as_ref() {
            for p in &self.peers {
                let mut m = b.clone();
                m.extend_from_slice(&[p.pid as u8, p.waiting as u8]);
                let _ = sock.send_to(&m, p.addr);
            }
        }
    }

    // ---------------- klien

    fn listen(&mut self, mobile: bool) {
        let Some(sock) = self.sock.as_ref() else { return };
        for (kind, data, addr) in recv(sock) {
            if self.addr.map_or(false, |a| a != addr) {
                continue;
            }
            if kind == b'W' {
                self.addr = Some(addr);
                self.seen = Instant::now();
                let mut r = Rd(&data);
                self.pid = r.u8() as usize;
                self.count = (r.u8() as usize).max(1);
                self.cap = (r.u8() as usize).max(self.count);
            } else if kind == b'S' && data.len() > 20 {
                self.addr = Some(addr);
                self.seen = Instant::now();
                let mut r = Rd(&data[..data.len() - 2]);
                let (seed, tick, n) = (r.u32(), r.u32(), r.u8() as usize);
                let (level, pseed) = (r.u32(), r.u32());
                let pid = (data[data.len() - 2] as usize).min(10);
                let waiting = data[data.len() - 1] != 0;
                let fresh = self.game.is_none() || seed != self.seed;
                if !fresh && tick <= self.tick {
                    continue;
                }
                if fresh {
                    rand::srand(seed as u64);
                    let role = if pid == 0 && !waiting { Role::Host } else { Role::Thief };
                    let mut g = Game::new_level(role, n, level, pseed);
                    self.level = level;
                    self.pseed = pseed;
                    // penonton tidak memegang kursi mana pun
                    g.local = if waiting { 100 } else { pid.min(g.thieves.len()) };
                    g.spectate = waiting;
                    self.game = Some(g);
                    self.pid = pid;
                    self.seed = seed;
                    self.screen = Screen::Play;
                    grab(true, mobile);
                }
                self.tick = tick;
                if let Some(g) = self.game.as_mut() {
                    g.read(&mut r);
                    if fresh && !g.spectate {
                        self.yaw = if pid == 0 { g.host.yaw } else { g.thieves[pid - 1].yaw };
                    }
                }
            }
        }
    }

    fn search(&mut self) {
        let Some(sock) = self.sock.as_ref() else { return };
        if self.sent.elapsed().as_millis() < 500 {
            return;
        }
        self.sent = Instant::now();
        let b = packet(b'J');
        if let Some(a) = self.addr {
            let _ = sock.send_to(&b, a);
            return;
        }
        let _ = sock.send_to(&b, (Ipv4Addr::BROADCAST, PORT));
        // cadangan bila broadcast diblokir: sapu seluruh subnet /24
        if self.swept.elapsed().as_secs() >= 2 {
            self.swept = Instant::now();
            if let Some(ip) = local_ip() {
                let o = ip.octets();
                for i in 1..255u8 {
                    let _ = sock.send_to(&b, (Ipv4Addr::new(o[0], o[1], o[2], i), PORT));
                }
            }
        }
    }

    fn client_step(&mut self, dt: f32, inp: &Input) {
        let Some(g) = self.game.as_mut() else { return };
        self.yaw += inp.look.x;
        g.pitch = (g.pitch + inp.look.y).clamp(-1.3, 1.3);
        if g.spectate {
            g.pitch = 0.0;
        } else if self.pid == 0 {
            g.host.yaw = self.yaw;
            g.host.feel = inp.feel;
        } else {
            g.thieves[self.pid - 1].yaw = self.yaw;
            if inp.fire || inp.interact {
                g.thieves[self.pid - 1].act_t = 0.4;
            }
        }
        self.fire = self.fire.wrapping_add(inp.fire as u8);
        self.reload = self.reload.wrapping_add(inp.reload as u8);
        self.usec = self.usec.wrapping_add(inp.interact as u8);
        self.dropc = self.dropc.wrapping_add(inp.drop as u8);
        self.swapc = self.swapc.wrapping_add(inp.swap as u8);
        g.msg_t -= dt;
        g.time += dt;
        g.tick_fx(dt);
        g.animate_front(dt);
        g.update_car_away(dt);
        if g.role == Role::Host {
            g.update_touch(dt);
        }
        for it in g.items.iter_mut() {
            it.phase += dt;
        }
        for t in g.thieves.iter_mut() {
            t.act_t = (t.act_t - dt).max(0.0);
            if !t.alive {
                t.dead_t += dt;
            }
        }
        if g.state != State::Playing {
            g.end_t += dt;
        }
        let mut b = packet(b'I');
        pf(&mut b, &[self.yaw, inp.mv.x, inp.mv.y, g.pitch]);
        b.extend_from_slice(&[inp.run as u8 | (inp.feel as u8) << 1, self.fire, self.reload, self.usec, self.dropc, self.swapc]);
        if let (Some(s), Some(a)) = (self.sock.as_ref(), self.addr) {
            let _ = s.send_to(&b, a);
        }
    }

    fn leave(&self, mobile: bool) {
        if let (false, Some(s), Some(a)) = (self.server, self.sock.as_ref(), self.addr) {
            let _ = s.send_to(&packet(b'B'), a);
        }
        grab(false, mobile);
    }

    // ---------------- satu frame; true = kembali ke menu utama

    pub fn frame(&mut self, dt: f32, mobile: bool, ts: &mut Touchy, last: &mut Vec2, sounds: &Sounds) -> bool {
        if self.server {
            self.serve();
        } else {
            self.listen(mobile);
        }
        if self.screen == Screen::Play {
            let Some(role) = self.game.as_ref().map(|g| g.role) else { return true };
            let inp = if mobile { read_touch(role, ts) } else { read_pc(role, last, ts) };
            if self.server {
                self.host_step(dt, &inp);
            } else {
                self.client_step(dt, &inp);
            }
            let Some(g) = self.game.as_mut() else { return true };
            for c in g.sfx.drain(..) {
                sounds.play(c);
            }
            g.render(mobile, ts);
            let done = g.state != State::Playing && g.end_t > 1.2;
            let lost = !self.server && self.seen.elapsed().as_secs() >= 5;
            // server memulai misi berikutnya (menang) atau mengulang misi yang sama (kalah); klien ikut otomatis
            if self.server && done && (tap_pos().is_some() || is_key_pressed(KeyCode::Enter)) {
                let won = self.game.as_ref().map_or(false, |g| g.state == State::ThievesWin);
                if won {
                    self.level += 1;
                }
                self.begin(mobile);
                return false;
            }
            if inp.back || lost {
                self.leave(mobile);
                return true;
            }
            return false;
        }
        if self.screen == Screen::Search {
            if self.addr.is_some() && self.seen.elapsed().as_secs() >= 5 {
                self.addr = None;
            }
            self.search();
        }
        let (w, h) = (screen_width(), screen_height());
        let in_car = self.screen == Screen::Lobby || (self.screen == Screen::Search && self.addr.is_some());
        let button = |r: Rect, t: &str| {
            draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.5, 0.1, 0.1, 0.92));
            text_c(t, r.x + r.w / 2.0, r.y + r.h * 0.68, r.h * 0.5, WHITE);
        };
        let tap = tap_pos();
        let hit = |r: Rect| tap.map_or(false, |p| r.contains(p));
        if in_car {
            // geser layar / tahan klik untuk melihat sekeliling
            let m = Vec2::from(mouse_position());
            let held = is_mouse_button_down(MouseButton::Left);
            if let (true, Some(last)) = (held, self.drag) {
                let d = (m - last) / h.max(1.0) * 2.5;
                self.look = vec2(self.look.x - d.x, (self.look.y + d.y).clamp(-0.6, 0.6));
            }
            self.drag = held.then_some(m);
            self.clock += dt;
            if self.server {
                self.count = self.peers.len() + 1;
                self.cap = (self.n + 1).max(self.count);
            }
            draw_lobby(self.clock, self.look.x, self.look.y, self.count.saturating_sub(1));
            let ip = if self.server { local_ip().map_or("  (IP -)".to_string(), |i| format!("  (IP {})", i)) } else { String::new() };
            text_c(&format!("Pemain: {}/{}{}", self.count, self.cap, ip), w / 2.0, h * 0.08, h * 0.05, WHITE);
            let line = if self.server { "Menunggu pemain lain... tekan MULAI bila siap" } else { "Menunggu pembuat game menekan MULAI..." };
            text_c(line, w / 2.0, h * 0.14, h * 0.035, LIGHTGRAY);
            let back = Rect::new(w * 0.03, h * 0.86, w * 0.22, h * 0.1);
            let go = Rect::new(w * 0.75, h * 0.86, w * 0.22, h * 0.1);
            button(back, "KEMBALI");
            if self.server {
                button(go, "MULAI");
            }
            if hit(back) || is_key_pressed(KeyCode::Escape) {
                self.leave(mobile);
                return true;
            }
            if self.server && (hit(go) || is_key_pressed(KeyCode::Enter)) {
                self.begin(mobile);
            }
            return false;
        }
        clear_background(Color::new(0.03, 0.03, 0.06, 1.0));
        text_c("MAIN LAN", w / 2.0, h * 0.18, h * 0.1, RED);
        let bw = (w * 0.7).min(640.0);
        let rect = |y: f32| Rect::new(w / 2.0 - bw / 2.0, h * y, bw, h * 0.11);
        let (a, b, back) = (rect(0.42), rect(0.57), rect(0.76));
        let line = if self.screen == Screen::Choose {
            button(a, "BUAT GAME");
            button(b, "GABUNG");
            "Semua perangkat harus di WiFi / hotspot yang sama"
        } else {
            "Mencari game di jaringan..."
        };
        text_c(line, w / 2.0, h * 0.32, h * 0.04, LIGHTGRAY);
        text_c(&self.status, w / 2.0, h * 0.94, h * 0.035, ORANGE);
        button(back, "KEMBALI");
        if hit(back) || is_key_pressed(KeyCode::Escape) {
            self.leave(mobile);
            return true;
        }
        if self.screen == Screen::Choose && hit(a) {
            self.start(true);
        } else if self.screen == Screen::Choose && hit(b) {
            self.start(false);
        }
        false
    }
}

// ---------------- snapshot

impl Game {
    fn set_human(&mut self, pid: usize, on: bool) {
        if pid == 0 {
            self.host.human = on;
            if !on {
                self.host.feel = false;
            }
        } else if let Some(t) = self.thieves.get_mut(pid - 1) {
            t.human = on;
        }
        if !on {
            self.inputs[pid] = Input::default();
        }
    }

    fn write(&self, b: &mut Vec<u8>) {
        let h = &self.host;
        pf(b, &[h.pos.x, h.pos.y, h.yaw, h.reload_t, h.flash, h.anim, h.gait]);
        b.extend_from_slice(&[h.floor as u8, h.shells as u8, h.feel as u8]);
        for t in &self.thieves {
            pf(b, &[t.pos.x, t.pos.y, t.yaw, t.anim, t.gait]);
            b.extend_from_slice(&[t.floor as u8, t.alive as u8 | (t.moving as u8) << 1 | (t.running as u8) << 2]);
            // bawaan: indeks barang + 1 (0 = kosong) untuk tiap tangan, lalu slot aktif dan penanda dua tangan
            let sl = |k: Option<usize>| k.map_or(0u8, |v| v as u8 + 1);
            b.extend_from_slice(&[sl(t.carry.slot[0]), sl(t.carry.slot[1]), t.carry.sel as u8 | (t.carry.two as u8) << 1]);
        }
        for it in &self.items {
            b.extend_from_slice(&q16(it.pos.x, map_w()).to_le_bytes());
            b.extend_from_slice(&q16(it.pos.y, map_d()).to_le_bytes());
            b.extend_from_slice(&q16(it.z, 6.5).to_le_bytes());
            b.push((it.yaw.rem_euclid(2.0 * PI) / (2.0 * PI) * 255.0) as u8);
            b.push((it.tilt / 1.6 * 255.0).clamp(0.0, 255.0) as u8);
            b.push(it.taken as u8 | (it.broken as u8) << 1 | (it.moving as u8) << 2 | (it.used as u8) << 3);
        }
        for fr in &self.frames {
            b.push(!fr.hanging() as u8);
        }
        let skip = self.noises.len().saturating_sub(24);
        b.push((self.noises.len() - skip) as u8);
        for n in &self.noises[skip..] {
            pf(b, &[n.pos.x, n.pos.y, n.age, n.life, n.yaw]);
            b.extend_from_slice(&[n.floor as u8, n.kind]);
        }
        let ev = &self.events[..self.events.len().min(12)];
        b.push(ev.len() as u8);
        for (s, p, f, z, g) in ev {
            pf(b, &[p.x, p.y]);
            b.extend_from_slice(&[*s as u8, *f as u8, (z * 50.0).clamp(0.0, 255.0) as u8, (g * 100.0).clamp(0.0, 255.0) as u8]);
        }
        b.extend_from_slice(&self.loot.to_le_bytes());
        b.extend_from_slice(&[self.kills as u8, self.state as u8]);
        b.extend_from_slice(&self.banked.to_le_bytes());
        b.push(self.front_is_open() as u8 | (self.car_on as u8) << 1);
        b.push((self.car_t / CAR_T * 255.0).clamp(0.0, 255.0) as u8);
        let mut bits = vec![0u8; (self.lamps.len() + 7) / 8];
        for (i, l) in self.lamps.iter().enumerate() {
            if l.on {
                bits[i / 8] |= 1 << (i % 8);
            }
        }
        b.extend_from_slice(&bits);
        for d in &self.world.doors {
            b.push((d.target > 0.5) as u8 | ((d.swing < 0.0) as u8) << 1 | (d.locked as u8) << 2 | (d.broken as u8) << 3);
        }
        // keadaan khusus tuan rumah (telepon polisi, tidur, bingung, ayunan sapu)
        let p = &self.host.p;
        b.push(p.called as u8 | (p.asleep as u8) << 1 | ((p.confused_t > 0.0) as u8) << 2 | (p.locked_in as u8) << 3);
        b.push(p.hidden as u8 | (p.frozen as u8) << 1);
        b.push(p.awake_t.clamp(0.0, 255.0).ceil() as u8);
        b.push(p.police_t.clamp(0.0, 255.0) as u8);
        b.push((p.phone_t * 50.0).clamp(0.0, 255.0) as u8);
        b.push((p.noise_acc * 200.0).clamp(0.0, 255.0) as u8);
        b.push((p.swing_t * 100.0).clamp(0.0, 255.0) as u8);
        let po = &self.police;
        b.push(po.phase);
        b.push(po.t.clamp(0.0, 255.0).ceil() as u8);
        b.push(po.cops.len() as u8);
        for c in &po.cops {
            pf(b, &[c.pos.x, c.pos.y, c.yaw, c.anim]);
            b.push(c.floor as u8);
        }
    }

    fn read(&mut self, r: &mut Rd) {
        let me = self.local;
        let old_shells = self.host.shells;
        let (yaw, feel) = (self.host.yaw, self.host.feel);
        let h = &mut self.host;
        h.pos = r.v();
        h.yaw = r.f();
        h.reload_t = r.f();
        h.flash = r.f();
        h.anim = r.f();
        h.gait = r.f();
        h.floor = r.floor();
        h.shells = r.u8() as u32;
        h.feel = r.u8() != 0;
        if me == 0 {
            h.yaw = yaw;
            h.feel = feel;
            if h.shells < old_shells {
                self.pitch = (self.pitch + 0.07).min(1.3);
            }
        }
        for (i, t) in self.thieves.iter_mut().enumerate() {
            let own_yaw = t.yaw;
            t.pos = r.v();
            t.yaw = r.f();
            if me == i + 1 {
                t.yaw = own_yaw;
            }
            t.anim = r.f();
            t.gait = r.f();
            t.floor = r.floor();
            let f = r.u8();
            t.alive = f & 1 != 0;
            t.moving = f & 2 != 0;
            t.running = f & 4 != 0;
            let (a, bb, fl) = (r.u8(), r.u8(), r.u8());
            let un = |v: u8| if v == 0 { None } else { Some(v as usize - 1) };
            t.carry = Carry { slot: [un(a), un(bb)], sel: (fl & 1) as usize, two: fl & 2 != 0 };
        }
        let mut broke: Vec<Kind> = Vec::new();
        for it in self.items.iter_mut() {
            let x = dq16(r.u16(), map_w());
            let y = dq16(r.u16(), map_d());
            it.pos = vec2(x, y);
            it.z = dq16(r.u16(), 6.5);
            it.yaw = r.u8() as f32 / 255.0 * 2.0 * PI;
            it.tilt = r.u8() as f32 / 255.0 * 1.6;
            let f = r.u8();
            it.taken = f & 1 != 0;
            if f & 2 != 0 && !it.broken {
                broke.push(it.kind);
            }
            it.broken = f & 2 != 0;
            it.moving = f & 4 != 0;
            it.used = f & 8 != 0;
        }
        for k in broke {
            self.on_break(k);
        }
        for fr in self.frames.iter_mut() {
            if r.u8() != 0 {
                fr.trigger();
            }
        }
        let count = r.u8();
        self.noises.clear();
        for _ in 0..count {
            let (pos, age, life, yaw) = (r.v(), r.f(), r.f(), r.f());
            let floor = r.floor();
            let kind = r.u8();
            self.noises.push(Noise { pos, floor, age, life, yaw, kind });
        }
        for _ in 0..r.u8() {
            let pos = r.v();
            let s = match r.u8() {
                0 => Sfx::Shot,
                1 => Sfx::Reload,
                2 => Sfx::Pickup,
                3 => Sfx::Step,
                4 => Sfx::Crash,
                5 => Sfx::Shatter,
                7 => Sfx::Lock,
                9 => Sfx::DoorOpen,
                10 => Sfx::DoorShut,
                11 => Sfx::StepTile,
                12 => Sfx::KeyJingle,
                13 => Sfx::Unlatch,
                14 => Sfx::HitMetal,
                15 => Sfx::HitHard,
                16 => Sfx::HitSoft,
                17 => Sfx::HitCeramic,
                18 => Sfx::Engine,
                19 => Sfx::Siren,
                20 => Sfx::Dial,
                21 => Sfx::Whoosh,
                22 => Sfx::Smash,
                23 => Sfx::Snore,
                24 => Sfx::Scream,
                25 => Sfx::Bark,
                _ => Sfx::Frame,
            };
            let floor = r.floor();
            let z = r.u8() as f32 / 50.0;
            let gain = r.u8() as f32 / 100.0;
            self.sfx_at_zg(s, pos, floor, z, gain);
        }
        self.events.clear();
        self.loot = r.u32();
        let kills = r.u8() as usize;
        self.state = match r.u8() {
            0 => State::Playing,
            1 => State::ThievesWin,
            _ => State::HostWin,
        };
        let banked = r.u32();
        if banked > self.banked {
            if banked >= self.quota {
                self.say("Kuota tercapai! Nyalakan mobil", 3.0);
            } else {
                self.say(&format!("Mobil {}/{}", banked, self.quota), 2.0);
            }
        }
        self.banked = banked;
        let flags = r.u8();
        let (fx, fy) = self.front_cell();
        let open = flags & 1 != 0;
        self.world.t[0][fy][fx] = if open { b'.' } else { b'X' };
        self.front_open = open;
        let car_on = flags & 2 != 0;
        if car_on && !self.car_on && me > 0 {
            self.say("Mesin menyala! Naik ke mobil!", 3.0);
        }
        self.car_on = car_on;
        self.car_t = r.u8() as f32 / 255.0 * CAR_T;
        let nb = (self.lamps.len() + 7) / 8;
        let bits: Vec<u8> = (0..nb).map(|_| r.u8()).collect();
        for (i, l) in self.lamps.iter_mut().enumerate() {
            let on = bits[i / 8] & (1 << (i % 8)) != 0;
            if l.on && !on {
                l.spark = 0.9;
            }
            l.on = on;
        }
        for d in self.world.doors.iter_mut() {
            let v = r.u8();
            d.target = (v & 1) as f32;
            d.swing = if v & 2 != 0 { -1.0 } else { 1.0 };
            d.locked = v & 4 != 0;
            let broken = v & 8 != 0;
            if broken && !d.broken {
                d.fly_t = 0.0;
                d.fly = vec2(d.swing, 0.0);
            }
            d.broken = broken;
        }
        let fl = r.u8();
        let guard = r.u8();
        let awake = r.u8() as f32;
        let (police, phone, noise, swing) = (r.u8() as f32, r.u8() as f32 / 50.0, r.u8() as f32 / 200.0, r.u8() as f32 / 100.0);
        let p = &mut self.host.p;
        p.called = fl & 1 != 0;
        let was_asleep = p.asleep;
        p.asleep = fl & 2 != 0;
        p.confused_t = if fl & 4 != 0 { 1.0 } else { 0.0 };
        p.locked_in = fl & 8 != 0;
        p.hidden = guard & 1 != 0;
        p.frozen = guard & 2 != 0;
        p.awake_t = awake;
        p.police_t = police;
        p.phone_t = phone;
        p.noise_acc = noise;
        p.swing_t = swing;
        self.police.phase = r.u8();
        self.police.t = r.u8() as f32;
        let nc = (r.u8() as usize).min(4);
        self.police.cops.resize(nc, Cop::new(Vec2::ZERO));
        for c in self.police.cops.iter_mut() {
            c.pos = r.v();
            c.yaw = r.f();
            c.anim = r.f();
            c.floor = r.floor();
        }
        let _ = was_asleep;
        if kills > self.kills {
            self.say("Pencuri tertembak!", 2.0);
        }
        self.kills = kills;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_bolak_balik() {
        rand::srand(11);
        let mut a = Game::new(Role::Thief, 2);
        a.host.human = true;
        // barang pecah, bingkai jatuh, barang melayang, dan jejak suara harus ikut terkirim
        let vi = a.items.iter().position(|i| i.kind == Kind::Vase).unwrap();
        a.items[vi].broken = true;
        let gi = a.items.iter().position(|i| i.kind == Kind::Gold).unwrap();
        a.items[gi].pos = vec2(10.25, 6.5);
        a.items[gi].z = 0.4;
        a.items[gi].moving = true;
        a.frames[2].trigger();
        a.lamps[3].on = false;
        a.banked = 1700;
        a.car_t = 1.1;
        a.car_on = true;
        a.emit_noise(vec2(5.0, 5.0), 0, 3, 0.0);
        a.emit_noise_z(vec2(6.0, 5.0), 0, 2, 0.0, 0.85);
        let mut b = Vec::new();
        a.write(&mut b);
        assert!(b.len() < 1400, "paket terlalu besar: {}", b.len());

        rand::srand(11);
        let mut c = Game::new(Role::Thief, 2);
        c.local = 1;
        c.read(&mut Rd(&b));
        assert!(c.items[vi].broken);
        assert!((c.items[gi].pos - vec2(10.25, 6.5)).length() < 0.01);
        assert!((c.items[gi].z - 0.4).abs() < 0.001);
        assert!(!c.frames[2].hanging() && c.frames[0].hanging());
        assert_eq!(c.noises.len(), 2);
        assert_eq!(c.noises[0].kind, 3);
        assert_eq!(c.noises[1].kind, 2);
        assert!(!c.shards.is_empty(), "pecahan harus muncul juga di klien");
        assert!(!c.lamps[3].on && c.lamps[2].on, "lampu pecah harus ikut terkirim");
        assert_eq!(c.banked, 1700);
        assert!(c.car_on && (c.car_t - 1.1).abs() < 0.02);
    }

    fn pump(host: &mut Lan, cli: &mut Lan) {
        for _ in 0..4 {
            cli.sent = Instant::now() - std::time::Duration::from_secs(1);
            if cli.screen != Screen::Play {
                cli.search();
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
            host.serve();
            if host.screen == Screen::Play {
                host.host_step(1.0 / 60.0, &Input::default());
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
            cli.listen(true);
            if cli.screen == Screen::Play {
                cli.client_step(1.0 / 60.0, &Input::default());
            }
        }
    }

    #[test]
    fn telat_bergabung_menonton_lalu_hidup_di_stage_berikutnya() {
        for server_role in [Role::Host, Role::Thief] {
            let mut host = Lan::new(server_role, 2);
            host.sock = Some(open(0).unwrap());
            host.server = true;
            host.screen = Screen::Lobby;
            let port = host.sock.as_ref().unwrap().local_addr().unwrap().port();
            let join = || {
                let mut c = Lan::new(Role::Thief, 2);
                c.sock = Some(open(0).unwrap());
                c.screen = Screen::Search;
                c.addr = Some(SocketAddr::from(([127, 0, 0, 1], port)));
                c
            };
            let mut early = join();
            pump(&mut host, &mut early);
            assert_eq!((early.count, early.cap), (2, 3));
            host.begin(true);
            let first = host.pseed;
            pump(&mut host, &mut early);
            assert!(early.game.as_ref().map_or(false, |g| !g.spectate));

            let mut a = join();
            pump(&mut host, &mut a);
            let mut b = join();
            pump(&mut host, &mut b);
            for c in [&a, &b] {
                let g = c.game.as_ref().expect("yang telat harus menerima snapshot");
                assert!(g.spectate, "yang telat bergabung harus menonton");
                g.view_thief();
            }
            assert!(host.peers.iter().filter(|p| p.waiting).count() == 2);

            host.begin(true);
            assert_ne!(first, host.pseed);
            pump(&mut host, &mut a);
            pump(&mut host, &mut b);
            for c in [&a, &b] {
                let g = c.game.as_ref().unwrap();
                assert!(!g.spectate, "stage berikutnya harus hidup");
                assert!(g.local == 0 || g.thieves[g.local - 1].alive);
            }
        }
    }

    #[test]
    fn snapshot_sepuluh_pencuri_dan_polisi_muat() {
        rand::srand(5);
        let mut g = Game::new(Role::Thief, 10);
        g.police_arrive();
        for _ in 0..240 {
            g.update_police(1.0 / 30.0);
        }
        for i in 0..30 {
            g.emit_noise(vec2(3.0 + i as f32 * 0.1, 5.0), 0, 2, 0.0);
        }
        g.events = vec![(Sfx::Shot, vec2(1.0, 1.0), 0, 0.0, 1.0); 20];
        let mut buf = Vec::new();
        g.write(&mut buf);
        assert!(buf.len() + 24 < 1472, "paket terlalu besar: {}", buf.len());
    }

}
