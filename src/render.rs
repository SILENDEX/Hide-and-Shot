// Penggambaran hemat: kotak-kotak dikumpulkan per tekstur lalu dikirim sekaligus (jauh lebih sedikit draw call),
// dan hanya benda yang masuk pandangan kamera yang digambar.
use super::*;
use std::cell::RefCell;

/// Batas satu mesh macroquad (bawaan: 10000 titik, 5000 indeks).
const MAX_IDX: usize = 4980;

struct Batch {
    key: usize,
    tex: Option<Texture2D>,
    v: Vec<Vertex>,
    i: Vec<u16>,
}

thread_local! {
    static BATCH: RefCell<Vec<Batch>> = RefCell::new(Vec::new());
    /// bola tembus pandang (pendar lampu) digambar paling akhir supaya tidak melubangi benda di belakangnya
    static GLOWS: RefCell<Vec<(Vec3, f32, Color)>> = RefCell::new(Vec::new());
}

fn send(b: &mut Batch) {
    if b.i.is_empty() {
        return;
    }
    let m = Mesh { vertices: std::mem::take(&mut b.v), indices: std::mem::take(&mut b.i), texture: b.tex.clone() };
    draw_mesh(&m);
    b.v = m.vertices;
    b.i = m.indices;
    b.v.clear();
    b.i.clear();
}

/// Tambahkan sebuah kotak (24 titik, 36 indeks) ke kumpulan tekstur `tx`.
pub fn push(tx: Option<&Texture2D>, verts: &[Vertex; 24]) {
    let key = tx.map_or(0, |t| t as *const Texture2D as usize);
    BATCH.with(|all| {
        let mut all = all.borrow_mut();
        let idx = match all.iter().position(|b| b.key == key) {
            Some(i) => i,
            None => {
                all.push(Batch { key, tex: tx.cloned(), v: Vec::with_capacity(3400), i: Vec::with_capacity(MAX_IDX + 36) });
                all.len() - 1
            }
        };
        let b = &mut all[idx];
        if b.i.len() + 36 > MAX_IDX {
            send(b);
        }
        let n = b.v.len() as u16;
        b.v.extend_from_slice(verts);
        for f in 0..6u16 {
            let q = n + f * 4;
            b.i.extend_from_slice(&[q, q + 1, q + 2, q, q + 2, q + 3]);
        }
    });
}

/// Permukaan berupa kisi (nu x nv petak) dengan warna per titik.
pub fn grid(tx: Option<&Texture2D>, verts: &[Vertex], nu: usize, nv: usize) {
    let key = tx.map_or(0, |t| t as *const Texture2D as usize);
    BATCH.with(|all| {
        let mut all = all.borrow_mut();
        let idx = match all.iter().position(|b| b.key == key) {
            Some(i) => i,
            None => {
                all.push(Batch { key, tex: tx.cloned(), v: Vec::with_capacity(3400), i: Vec::with_capacity(MAX_IDX + 36) });
                all.len() - 1
            }
        };
        let b = &mut all[idx];
        if b.i.len() + nu * nv * 6 > MAX_IDX {
            send(b);
        }
        let base = b.v.len() as u16;
        b.v.extend_from_slice(verts);
        let w = nu as u16 + 1;
        for j in 0..nv as u16 {
            for i in 0..nu as u16 {
                let a = base + j * w + i;
                b.i.extend_from_slice(&[a, a + 1, a + w + 1, a, a + w + 1, a + w]);
            }
        }
    });
}

/// Pengganti `draw_cube` yang ikut dikumpulkan.
pub fn cube(c: Vec3, size: Vec3, tx: Option<&Texture2D>, col: Color) {
    let h = size * 0.5;
    let mut out = [Vertex::new(0.0, 0.0, 0.0, 0.0, 0.0, col); 24];
    let axes = [vec3(h.x, 0.0, 0.0), vec3(0.0, h.y, 0.0), vec3(0.0, 0.0, h.z)];
    let mut k = 0;
    for a in 0..3 {
        let (u, v) = (axes[(a + 1) % 3], axes[(a + 2) % 3]);
        for sg in [-1.0f32, 1.0] {
            let cf = c + axes[a] * sg;
            for (su, sv) in [(1.0f32, 1.0f32), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)] {
                let p = cf + u * su + v * sv;
                out[k] = Vertex::new(p.x, p.y, p.z, su * 0.5 + 0.5, sv * 0.5 + 0.5, col);
                k += 1;
            }
        }
    }
    push(tx, &out);
}

pub fn glow(p: Vec3, r: f32, col: Color) {
    GLOWS.with(|g| g.borrow_mut().push((p, r, col)));
}

/// Kirim semua kumpulan ke GPU. Dipanggil di akhir tiap adegan 3D.
pub fn flush() {
    BATCH.with(|all| {
        let mut all = all.borrow_mut();
        for b in all.iter_mut() {
            send(b);
        }
        // tekstur lama tidak ditahan bila kumpulan membengkak
        if all.len() > 24 {
            all.clear();
        }
    });
    GLOWS.with(|g| {
        for (p, r, c) in g.borrow_mut().drain(..) {
            draw_sphere(p, r, None, c);
        }
    });
}

/// Volume pandang kamera: benda di belakang atau di luar layar tidak digambar.
#[derive(Clone, Copy)]
pub struct View {
    pos: Vec3,
    front: Vec3,
    right: Vec3,
    up: Vec3,
    tan_x: f32,
    tan_y: f32,
}

impl View {
    pub fn new(pos: Vec3, front: Vec3, fovy: f32, aspect: f32) -> View {
        let front = front.normalize();
        let right = front.cross(vec3(0.0, 1.0, 0.0)).normalize();
        let up = right.cross(front);
        let tan_y = (fovy / 2.0).tan() * 1.08;
        View { pos, front, right, up, tan_x: tan_y * aspect, tan_y }
    }
    /// Apakah bola (pusat `c`, jari-jari `r`) terlihat?
    pub fn sees(&self, c: Vec3, r: f32) -> bool {
        let v = c - self.pos;
        let z = v.dot(self.front);
        if z < -r {
            return false;
        }
        let (tx, ty) = (self.tan_x, self.tan_y);
        v.dot(self.right).abs() <= z * tx + r * (1.0 + tx * tx).sqrt() && v.dot(self.up).abs() <= z * ty + r * (1.0 + ty * ty).sqrt()
    }
}
