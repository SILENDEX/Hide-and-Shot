// Bos: hanya siluet hitam dengan topi koboi dan dua mata merah. Juga mobilnya, mobil polisi, dan para polisi.
use super::*;

const SHADOW: Color = Color::new(0.004, 0.004, 0.006, 1.0);

/// Bos duduk. `seat` = titik dudukan, `yaw` = arah wajah.
pub fn draw_boss(seat: Vec3, yaw: f32, time: f32) {
    let f = vec3(yaw.cos(), 0.0, yaw.sin());
    let r = vec3(-yaw.sin(), 0.0, yaw.cos());
    let u = vec3(0.0, 1.0, 0.0);
    let at = |x: f32, y: f32, z: f32| seat + r * x + u * y + f * z;
    // badan, bahu, lengan ke setir
    obox(at(0.0, 0.27, -0.03), r * 0.19, u * 0.27, f * 0.12, SHADOW, false);
    obox(at(0.0, 0.5, -0.02), r * 0.25, u * 0.07, f * 0.13, SHADOW, false);
    for sg in [-1.0f32, 1.0] {
        limb(at(sg * 0.23, 0.48, 0.0), at(sg * 0.24, 0.26, 0.18), 0.055, SHADOW, false);
        limb(at(sg * 0.24, 0.26, 0.18), at(sg * 0.14, 0.34, 0.42), 0.045, SHADOW, false);
    }
    // leher, kepala
    obox(at(0.0, 0.6, 0.0), r * 0.05, u * 0.05, f * 0.05, SHADOW, false);
    obox(at(0.0, 0.73, 0.0), r * 0.11, u * 0.11, f * 0.11, SHADOW, false);
    // topi koboi: pinggiran lebar yang tepinya melengkung ke atas, mahkota dengan lekuk di tengah
    obox(at(0.0, 0.83, 0.0), r * 0.21, u * 0.013, f * 0.23, SHADOW, false);
    for sg in [-1.0f32, 1.0] {
        limb(at(sg * 0.2, 0.835, 0.0), at(sg * 0.29, 0.9, 0.0), 0.02, SHADOW, false);
        obox(at(sg * 0.06, 0.93, 0.0), r * 0.045, u * 0.09, f * 0.11, SHADOW, false);
    }
    obox(at(0.0, 0.89, 0.0), r * 0.1, u * 0.05, f * 0.11, SHADOW, false);
    // mata merah menyala
    let pulse = 0.85 + 0.15 * (time * 2.3).sin();
    let red = Color::new(pulse, 0.03, 0.02, 1.0);
    for sg in [-1.0f32, 1.0] {
        obox(at(sg * 0.048, 0.755, 0.113), r * 0.027, u * 0.012, f * 0.006, red, false);
        glow(at(sg * 0.048, 0.755, 0.125), 0.035, Color::new(1.0, 0.05, 0.03, 0.22));
    }
}

/// Bodi mobil terbuka (bagian kabin hanya tiang dan atap) supaya pengemudinya terlihat.
fn car_shell(c: Vec2, body: Color, dark: Color) {
    cube(vec3(c.x, 0.62, c.y), vec3(1.9, 0.7, 4.5), None, body);
    cube(vec3(c.x, 1.76, c.y + 0.3), vec3(1.7, 0.08, 2.4), None, body);
    for dx in [-0.82f32, 0.82] {
        for dz in [-0.85f32, 0.35, 1.45] {
            cube(vec3(c.x + dx, 1.35, c.y + dz), vec3(0.07, 0.78, 0.07), None, body);
        }
    }
    for (dx, dz) in [(-0.95f32, -1.4f32), (0.95, -1.4), (-0.95, 1.4), (0.95, 1.4)] {
        cube(vec3(c.x + dx, 0.32, c.y + dz), vec3(0.3, 0.64, 0.64), None, dark);
    }
}

/// Van hitam bos: kabin depan berjendela terbuka (supaya pengemudinya terlihat), boks belakang tertutup tinggi.
fn van_shell(c: Vec2) {
    let k = |v: f32| Color::new(v, v, v * 1.18, 1.0);
    let (body, edge, glass, tyre) = (k(0.022), k(0.11), k(0.05), k(0.012));
    let bx = |x: f32, y: f32, z: f32, w: f32, h: f32, d: f32, col: Color| cube(vec3(c.x + x, y, c.y + z), vec3(w, h, d), None, col);
    // bak bawah sepanjang mobil (termasuk moncong pendek)
    bx(0.0, 0.8, 0.0, 1.94, 0.9, 4.46, body);
    // boks belakang
    bx(0.0, 1.8, 0.8, 1.94, 1.1, 2.86, body);
    // atap menyambung sampai kabin, dengan rel di atasnya
    bx(0.0, 2.39, 0.29, 1.94, 0.1, 3.9, body);
    for x in [-0.7f32, 0.7] {
        bx(x, 2.49, 0.6, 0.07, 0.07, 2.9, edge);
    }
    // tiang kaca depan yang miring dan bingkai jendela kabin
    for x in [-0.93f32, 0.93] {
        limb(vec3(c.x + x, 1.25, c.y - 1.9), vec3(c.x + x, 2.36, c.y - 1.55), 0.045, edge, false);
        bx(x, 1.27, -1.27, 0.09, 0.06, 1.28, edge);
        // garis bodi, jendela kecil gelap di boks, spion
        bx(x * 1.05, 1.05, 0.0, 0.03, 0.07, 4.4, edge);
        bx(x * 1.05, 1.85, -0.15, 0.02, 0.5, 0.7, glass);
        bx(x * 1.05, 1.2, 0.35, 0.03, 0.06, 0.2, edge);
        bx(x * 1.18, 1.5, -1.85, 0.14, 0.3, 0.1, body);
    }
    // dinding kabin di belakang pengemudi, agak terang supaya siluet bos terbaca
    bx(0.0, 1.8, -0.65, 1.8, 1.06, 0.04, Color::new(0.2, 0.07, 0.06, 1.0));
    // bumper, gril, dan garis pintu belakang
    bx(0.0, 0.42, -2.28, 1.98, 0.18, 0.12, edge);
    bx(0.0, 0.42, 2.28, 1.98, 0.18, 0.12, edge);
    bx(0.0, 0.72, -2.245, 0.8, 0.26, 0.03, edge);
    bx(0.0, 1.45, 2.245, 0.04, 1.75, 0.02, edge);
    for (x, z) in [(-0.95f32, -1.45f32), (0.95, -1.45), (-0.95, 1.45), (0.95, 1.45)] {
        bx(x, 0.36, z, 0.32, 0.72, 0.72, tyre);
        bx(x * 1.18, 0.36, z, 0.02, 0.3, 0.3, edge);
    }
}

fn car_lamps(c: Vec2, on: bool) {
    let hl = if on { Color::new(1.0, 0.95, 0.7, 1.0) } else { Color::new(0.35, 0.34, 0.3, 1.0) };
    let tl = if on { Color::new(1.0, 0.1, 0.1, 1.0) } else { Color::new(0.3, 0.04, 0.04, 1.0) };
    for dx in [-0.65f32, 0.65] {
        cube(vec3(c.x + dx, 0.7, c.y - 2.26), vec3(0.4, 0.2, 0.06), None, hl);
        cube(vec3(c.x + dx, 0.7, c.y + 2.26), vec3(0.4, 0.2, 0.06), None, tl);
    }
}

impl Game {
    /// Van hitam bos di halaman (dengan bos di balik setir), atau mobil polisi selama bos pergi.
    pub fn draw_car(&self, cam: Vec3) {
        let spot = car_pos();
        if (spot - vec2(cam.x, cam.z)).length() > 70.0 {
            return;
        }
        // malam hari: bodi hanya diterangi bulan dan lampu jalan, jadi diredupkan; lampu mobil tetap terang
        let moon = |c: Color| shade(c, 7.0);
        let dark = moon(Color::new(0.06, 0.06, 0.07, 1.0));
        let away = self.police.away;
        if away < 0.98 {
            // bos pergi ke utara
            let c = spot - vec2(0.0, away * away * 40.0);
            van_shell(c);
            car_lamps(c, self.car_on || away > 0.0);
            // menghadap ke depan, sesekali melirik ke arah rumah
            let look = ((self.time * 0.45).sin() * 3.0).clamp(0.0, 1.0);
            draw_boss(vec3(c.x - 0.45, 0.85, c.y - 1.15), -PI / 2.0 - look * PI / 2.0, self.time);
            if self.car_on {
                // kerucut cahaya samar di depan mobil
                for k in 1..6 {
                    let z = c.y - 2.4 - k as f32 * 1.6;
                    glow(vec3(c.x, 0.6, z), 0.5 + k as f32 * 0.5, Color::new(1.0, 0.95, 0.7, 0.05));
                }
            }
        }
        if away > 0.02 {
            // mobil polisi datang dari selatan dan parkir di tempat bos
            let c = spot + vec2(0.0, (1.0 - away) * (1.0 - away) * 30.0);
            car_shell(c, moon(Color::new(0.75, 0.76, 0.8, 1.0)), dark);
            cube(vec3(c.x, 0.62, c.y + 0.1), vec3(1.93, 0.3, 2.0), None, moon(Color::new(0.08, 0.1, 0.3, 1.0)));
            car_lamps(c, true);
            let red_turn = (self.time * 6.0).sin() > 0.0;
            for (dx, col, on) in [(-0.3f32, vec3(1.0, 0.08, 0.05), red_turn), (0.3, vec3(0.1, 0.3, 1.0), !red_turn)] {
                let k = if on { 1.0 } else { 0.25 };
                let p = vec3(c.x + dx, 1.87, c.y + 0.3);
                cube(p, vec3(0.45, 0.13, 0.25), None, Color::new(col.x * k, col.y * k, col.z * k, 1.0));
                if on {
                    glow(p, 1.1, Color::new(col.x, col.y, col.z, 0.16));
                }
            }
        }
    }

    pub fn draw_cops(&self, cam: Vec3, floors: &[usize], view: &View) {
        for c in &self.police.cops {
            let z = elev(c.pos, c.floor);
            if (!outside(c.pos) && !floors.contains(&floor_of_z(z))) || !view.sees(vec3(c.pos.x, z + 1.0, c.pos.y), 1.3) {
                continue;
            }
            let d = if outside(c.pos) { 5.0 } else { self.fog_at(vec3(c.pos.x, z + 1.2, c.pos.y), c.floor, c.pos, cam) };
            let blue = Color::new(0.1, 0.17, 0.42, 1.0);
            let look = Look {
                skin: Color::new(0.8, 0.62, 0.48, 1.0),
                shirt: blue,
                pants: Color::new(0.06, 0.09, 0.2, 1.0),
                accent: Color::new(0.04, 0.06, 0.16, 1.0),
                thief: false,
                host: false,
            };
            let pose = Pose {
                yaw: c.yaw,
                phase: c.anim * 4.0,
                gait: 1.6,
                death: 0.0,
                recoil: 0.0,
                reload: 0.0,
                time: self.time,
                hold: [None, None],
                two: false,
                prop: 0,
            };
            draw_human(vec3(c.pos.x, z, c.pos.y), &look, &pose, d, 1.0, true, false);
            // lencana emas
            let f = vec3(c.yaw.cos(), 0.0, c.yaw.sin());
            let r = vec3(-c.yaw.sin(), 0.0, c.yaw.cos());
            cube(vec3(c.pos.x, z + 1.3, c.pos.y) + f * 0.17 + r * 0.07, vec3(0.06, 0.07, 0.06), None, shade(Color::new(1.0, 0.82, 0.25, 1.0), d));
        }
    }
}
