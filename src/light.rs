// Pencahayaan halus: terang dihitung per titik pada permukaan (dinding, lantai, plafon) lalu diratakan antar titik,
// bayangannya lunak, dan hasilnya disimpan. Dihitung ulang hanya di sekitar lampu / pintu yang berubah.
use super::*;
use std::collections::HashMap;
use std::rc::Rc;

pub type PKey = (u8, i32, i32, i32, i32, i32);
type QKey = (u8, [i32; 8]);

#[derive(Default)]
pub struct LightCache {
    /// keadaan lampu, pintu, pintu depan, dan pemadaman saat cache diisi
    state: Vec<bool>,
    pub pts: HashMap<PKey, f32>,
    quads: HashMap<QKey, Rc<Vec<f32>>>,
    /// peta penghalang cahaya per lantai (kotak 10 cm), supaya uji bayangan murah
    occ: [Option<Rc<Vec<bool>>>; FLOORS],
}

const CELL: f32 = 0.1;

impl Game {
    /// Hantu sedang muncul: seluruh rumah mati lampu.
    pub fn blackout(&self) -> bool {
        self.host.kind == HostKind::Ghost && !self.host.p.hidden
    }

    /// Buang hanya nilai cahaya di sekitar lampu / pintu yang berubah. Bila tidak ada yang berubah, tidak ada yang dihitung.
    pub fn refresh_lights(&self) {
        let mut now: Vec<bool> = vec![self.blackout()];
        now.extend(self.lamps.iter().map(|l| l.on));
        now.extend(self.world.doors.iter().map(|d| d.open < 0.5));
        now.push(self.front_is_open());
        let mut c = self.light_cache.borrow_mut();
        if c.pts.len() > 60_000 || c.quads.len() > 12_000 {
            c.pts.clear();
            c.quads.clear();
        }
        if c.state == now {
            return;
        }
        if c.state.len() != now.len() {
            c.occ = Default::default();
        } else {
            // pintu berubah: peta penghalang cukup diperbarui di sekitar pintu itu
            let first_door = 1 + self.lamps.len();
            for i in first_door..now.len() {
                if c.state[i] == now[i] {
                    continue;
                }
                let (f, at) = match self.world.doors.get(i - first_door) {
                    Some(d) => (d.floor, tile_center(d.x, d.y)),
                    None => (0, front_center()),
                };
                if let Some(o) = c.occ[f].as_mut() {
                    let v: &mut Vec<bool> = Rc::make_mut(o);
                    self.paint_occ(v, f, at - vec2(2.0, 2.0), at + vec2(2.0, 2.0));
                }
            }
        }
        if c.state.len() != now.len() || c.state[0] != now[0] {
            c.pts.clear();
            c.quads.clear();
        } else {
            let (nl, nd) = (self.lamps.len(), self.world.doors.len());
            let changed: Vec<Vec2> = (1..now.len())
                .filter(|&i| c.state[i] != now[i])
                .map(|i| {
                    if i <= nl {
                        self.lamps[i - 1].pos
                    } else if i <= nl + nd {
                        let d = self.world.doors[i - 1 - nl];
                        tile_center(d.x, d.y)
                    } else {
                        front_center()
                    }
                })
                .collect();
            let far = |x: i32, z: i32, scale: f32| changed.iter().all(|p| (vec2(x as f32, z as f32) / scale - *p).length() > LAMP_R + 2.0);
            c.pts.retain(|k, _| far(k.1, k.3, 8.0));
            c.quads.retain(|k, _| far((k.1[0] + k.1[3]) / 2, (k.1[2] + k.1[5]) / 2, 16.0));
        }
        c.state = now;
    }

    fn paint_occ(&self, v: &mut [bool], f: usize, lo: Vec2, hi: Vec2) {
        let (w, d) = ((map_w() / CELL).ceil() as usize, (map_d() / CELL).ceil() as usize);
        let cell = |x: f32, max: usize| ((x.max(0.0) / CELL) as usize).min(max);
        for j in cell(lo.y, d)..cell(hi.y + CELL, d) {
            for i in cell(lo.x, w)..cell(hi.x + CELL, w) {
                let p = vec2((i as f32 + 0.5) * CELL, (j as f32 + 0.5) * CELL);
                let (tx, ty) = tile_of(p);
                v[j * w + i] = self.world.tall(f, tx, ty) || self.world.furn_sight(f, p) || self.world.door_sight(f, p);
            }
        }
    }

    fn occluders(&self, f: usize) -> Rc<Vec<bool>> {
        if let Some(o) = self.light_cache.borrow().occ[f].clone() {
            return o;
        }
        let (w, d) = ((map_w() / CELL).ceil() as usize, (map_d() / CELL).ceil() as usize);
        let mut v = vec![false; w * d];
        self.paint_occ(&mut v, f, Vec2::ZERO, vec2(map_w(), map_d()));
        let v = Rc::new(v);
        self.light_cache.borrow_mut().occ[f] = Some(v.clone());
        v
    }

    /// Seberapa banyak lampu di `lamp` terlihat dari `p` (0..1). Lampu punya ukuran, jadi tepi bayangannya lunak.
    pub fn lamp_visibility(&self, f: usize, lamp: Vec2, p: Vec2) -> f32 {
        let occ = self.occluders(f);
        let w = (map_w() / CELL).ceil() as usize;
        let d = occ.len() / w;
        let clear = |a: Vec2| {
            let v = p - a;
            let n = (v.length() / CELL).ceil() as i32;
            (1..n).all(|i| {
                let q = a + v * (i as f32 / n as f32);
                let (x, y) = (q.x / CELL, q.y / CELL);
                x >= 0.0 && y >= 0.0 && (x as usize) < w && (y as usize) < d && !occ[y as usize * w + x as usize]
            })
        };
        const R: f32 = 0.45;
        let first = [clear(lamp), clear(lamp + vec2(R, R)), clear(lamp - vec2(R, R))];
        // kebanyakan titik terang penuh atau gelap penuh: tidak perlu diuji lebih jauh
        if first.iter().all(|&s| s == first[0]) {
            return if first[0] { 1.0 } else { 0.0 };
        }
        let extra = [clear(lamp + vec2(R, -R)), clear(lamp + vec2(-R, R))];
        first.iter().chain(extra.iter()).filter(|&&s| s).count() as f32 / 5.0
    }

    /// Permukaan persegi `o + du*a + dv*b` yang diterangi per titik. `n` = arah hadap (mendatar; nol untuk lantai/plafon).
    /// `ao` = penggelapan di sudut (a, b dalam 0..1).
    #[allow(clippy::too_many_arguments)]
    pub fn lit_face(&self, f: usize, o: Vec3, du: Vec3, dv: Vec3, n: Vec2, col: Color, tx: Option<&Texture2D>, cam: Vec3, ao: &dyn Fn(f32, f32) -> f32) {
        let steps = |v: Vec3| ((v.length() / 0.7).ceil() as usize).clamp(1, 4);
        let (nu, nv) = (steps(du), steps(dv));
        let mid = o + (du + dv) * 0.5;
        // titik uji pandang: sedikit keluar dari dinding, atau sedikit ke tengah petak untuk lantai
        let vis = |p: Vec3| {
            let q = vec2(p.x, p.z);
            if n == Vec2::ZERO {
                q + (vec2(mid.x, mid.z) - q).normalize_or_zero() * 0.08
            } else {
                q + n * 0.06 + (vec2(mid.x, mid.z) - q).normalize_or_zero() * 0.04
            }
        };
        let q = |v: f32| (v * 16.0).round() as i32;
        let e = o + du + dv;
        let key: QKey = (f as u8, [q(o.x), q(o.y), q(o.z), q(e.x), q(e.y), q(e.z), q(n.x), q(n.y)]);
        let cached = self.light_cache.borrow().quads.get(&key).cloned();
        let vals = match cached {
            Some(v) => v,
            None => {
                let mut v = Vec::with_capacity((nu + 1) * (nv + 1));
                for j in 0..=nv {
                    for i in 0..=nu {
                        let p = o + du * (i as f32 / nu as f32) + dv * (j as f32 / nv as f32);
                        v.push(self.compute_light(p, f, vis(p)));
                    }
                }
                let v = Rc::new(v);
                self.light_cache.borrow_mut().quads.insert(key, v.clone());
                v
            }
        };
        // cahaya sesaat (tidak disimpan): kilatan shotgun dan layar ponsel pencuri
        let flash = if self.host.flash > 0.0 && self.host.floor == f && los(&self.world, f, self.host.pos, vis(mid)) {
            1.2 * (self.host.flash / 0.15).min(1.0)
        } else {
            0.0
        };
        let phone = self.role == Role::Thief && (mid - cam).length() < 4.5;
        let mut verts = Vec::with_capacity((nu + 1) * (nv + 1));
        for j in 0..=nv {
            for i in 0..=nu {
                let (a, b) = (i as f32 / nu as f32, j as f32 / nv as f32);
                let p = o + du * a + dv * b;
                let mut l = vals[j * (nu + 1) + i];
                if flash > 0.0 {
                    let k = (1.0 - (self.host.pos - vec2(p.x, p.z)).length() / 11.0).max(0.0);
                    l += flash * k * k;
                }
                if phone {
                    let k = (1.0 - (p - cam).length() / 2.4).max(0.0);
                    l += 0.13 * k * k;
                }
                let c = shade(col, fog_of(l.clamp(0.04, 1.0)));
                let k = ao(a, b);
                // tekstur: satu kali per permukaan, baris atas gambar di atas dinding
                verts.push(Vertex::new(p.x, p.y, p.z, a, 1.0 - b, Color::new(c.r * k, c.g * k, c.b * k, c.a)));
            }
        }
        grid(tx, &verts, nu, nv);
    }
}
