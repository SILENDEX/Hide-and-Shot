// Ruang tunggu LAN: duduk di dalam van bos yang melaju di malam hari.
use super::*;

/// `others` = pemain lain yang ikut (duduk di kursi belakang), `yaw`/`pitch` = arah pandang.
pub fn draw_lobby(time: f32, yaw: f32, pitch: f32, others: usize) {
    clear_background(Color::new(0.09, 0.13, 0.27, 1.0));
    let eye = vec3(0.45, 1.55, 0.5);
    let front = vec3(yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos());
    set_camera(&Camera3D {
        position: eye,
        target: eye + front,
        up: vec3(0.0, 1.0, 0.0),
        fovy: 1.2,
        ..Default::default()
    });
    let c = |r: f32, g: f32, b: f32| Color::new(r, g, b, 1.0);
    let bx = |x: f32, y: f32, z: f32, w: f32, h: f32, d: f32, col: Color| cube(vec3(x, y, z), vec3(w, h, d), None, col);

    // ---- pemandangan luar yang bergerak (mobil melaju ke arah -z)
    bx(0.0, -0.15, -10.0, 60.0, 0.1, 100.0, c(0.03, 0.07, 0.05)); // rumput
    bx(0.45, -0.08, -10.0, 6.0, 0.06, 100.0, c(0.09, 0.09, 0.11)); // jalan
    let run = |i: usize, gap: f32| -((i as f32 * gap - time * 14.0).rem_euclid(60.0)) + 14.0;
    for i in 0..15 {
        bx(0.45, -0.04, run(i, 4.0), 0.18, 0.02, 1.8, c(0.75, 0.7, 0.35));
    }
    for i in 0..10 {
        let z = run(i, 6.0);
        for (side, off) in [(-1.0f32, 0.0f32), (1.0, 2.7)] {
            let x = 0.45 + side * (5.0 + (i % 3) as f32 * 1.3);
            let h = 1.4 + ((i * 7) % 4) as f32 * 0.35;
            bx(x, h / 2.0, z - off, 0.25, h, 0.25, c(0.02, 0.02, 0.02));
            bx(x, h + 0.6, z - off, 1.5, 1.4, 1.5, c(0.015, 0.045, 0.035));
        }
        if i % 3 == 0 {
            bx(-3.0, 1.6, z, 0.12, 3.2, 0.12, c(0.12, 0.12, 0.14));
            bx(-2.75, 3.2, z, 0.5, 0.18, 0.25, c(1.0, 0.85, 0.5));
            glow(vec3(-2.7, 3.1, z), 0.55, Color::new(1.0, 0.8, 0.4, 0.14));
        }
    }
    // bulan dan bintang
    bx(-14.0, 11.0, -38.0, 2.2, 2.2, 0.1, c(0.92, 0.92, 0.8));
    for i in 0..40usize {
        let x = ((i * 37) % 80) as f32 - 40.0;
        let y = 5.0 + ((i * 23) % 19) as f32;
        bx(x, y, -40.0, 0.09, 0.09, 0.09, c(0.8, 0.82, 0.9));
    }

    // ---- kabin
    let shake = (time * 19.0).sin() * 0.004;
    let trim = c(0.075, 0.075, 0.09);
    let paint = c(0.02, 0.02, 0.025);
    let seat = c(0.21, 0.13, 0.09);
    bx(0.0, 0.3, 0.2, 1.8, 0.1, 3.2, c(0.05, 0.04, 0.04)); // lantai
    for sx in [-0.9f32, 0.9] {
        bx(sx, 0.72 + shake, 0.2, 0.12, 0.8, 3.2, trim); // panel pintu
        bx(sx, 1.14 + shake, 0.2, 0.14, 0.06, 3.2, paint);
        for z in [-0.95f32, 0.75] {
            bx(sx * 0.96, 1.72 + shake, z, 0.08, 1.15, 0.08, trim); // tiang
        }
        bx(sx, 1.72 + shake, 1.3, 0.1, 1.15, 1.05, trim); // boks belakang tertutup
    }
    bx(0.0, 1.45 + shake, 1.84, 1.9, 1.7, 0.08, trim); // pintu belakang
    bx(0.0, 2.32 + shake, 0.45, 1.9, 0.08, 2.9, trim); // atap
    bx(0.0, 2.26 + shake, -0.98, 1.8, 0.07, 0.07, trim);
    bx(0.0, 1.0 + shake, -0.95, 1.75, 0.32, 0.3, c(0.09, 0.07, 0.07)); // dasbor
    bx(0.0, 0.95 + shake, -1.4, 1.75, 0.2, 0.6, paint); // moncong pendek
    bx(-0.45, 1.175 + shake, -0.88, 0.3, 0.025, 0.02, c(0.2, 0.9, 0.6)); // panel instrumen
    bx(0.0, 2.0 + shake, -0.9, 0.3, 0.09, 0.04, c(0.02, 0.02, 0.03)); // spion tengah
    for sx in [-0.45f32, 0.45] {
        bx(sx, 0.68, 0.0, 0.6, 0.16, 0.55, seat); // dudukan depan
        bx(sx, 1.0, 0.3, 0.58, 0.55, 0.13, seat);
    }
    bx(0.0, 0.68, 1.3, 1.65, 0.16, 0.6, seat); // jok belakang
    bx(0.0, 1.08, 1.66, 1.65, 0.7, 0.14, seat);
    // setir
    let turn = (time * 0.9).sin() * 0.25;
    let hub = vec3(-0.45, 1.18 + shake, -0.66);
    for k in 0..12 {
        let a = k as f32 / 12.0 * 2.0 * PI + turn;
        cube(hub + vec3(a.cos() * 0.2, a.sin() * 0.2, 0.0), vec3(0.06, 0.06, 0.06), None, c(0.03, 0.03, 0.035));
    }
    cube(hub, vec3(0.38, 0.035, 0.035), None, c(0.03, 0.03, 0.035));

    // bos menyetir; sesekali menoleh menatap penumpang dengan mata merahnya
    let k = (((time * 0.55).sin() - 0.15) * 2.5).clamp(0.0, 1.0);
    let k = k * k * (3.0 - 2.0 * k);
    draw_boss(vec3(-0.45, 0.76 + shake, 0.0), -PI / 2.0 + k * 2.2, time);

    // pemain lain di jok belakang
    for i in 0..others.min(3) {
        let x = [-0.52f32, 0.52, 0.0][i];
        let col = thief_color(i);
        let dim = c(col.r * 0.55, col.g * 0.55, col.b * 0.55);
        bx(x, 1.05 + shake, 1.4, 0.4, 0.55, 0.24, dim);
        bx(x, 1.48 + shake, 1.38, 0.23, 0.25, 0.23, c(0.5, 0.38, 0.3));
        bx(x, 1.58 + shake, 1.38, 0.25, 0.09, 0.25, c(0.04, 0.04, 0.05));
    }
    flush();
    set_default_camera();
}
