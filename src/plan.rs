// Denah rumah sebagai data: tiap level punya denah sendiri (denah klasik di level 1, acak di level berikutnya).
// Semua fungsi koordinat (tile_of, tile_center, ...) membaca denah yang sedang aktif lewat thread_local.
use super::*;
use std::cell::RefCell;

#[derive(Clone)]
pub struct Plan {
    pub seed: u32,
    /// peta tiap lantai: '.' lantai, '#' dinding, 'X' pintu depan, 'U' / 'D' lubang tangga, 'T' meja diberikan lewat `tables`
    pub maps: [[[u8; MW]; MH]; 2],
    pub xs: [f32; MW + 1],
    pub ys: [f32; MH + 1],
    /// tangga: kolom awal, kolom akhir, baris
    pub stair: (i32, i32, i32),
    pub door_tiles: Vec<(i32, i32)>,
    pub windows: Vec<(usize, i32, i32)>,
    pub lamps: Vec<(usize, i32, i32, u8)>,
    pub rugs: Vec<(usize, i32, i32, f32, f32, [f32; 3])>,
    pub tables: Vec<(usize, usize, usize)>,
    pub rooms: Vec<RoomRect>,
    pub furn: Vec<Furn>,
    /// petak pintu depan (kolom paling timur)
    pub front: (i32, i32),
    /// petak awal pencuri (di dalam, dekat pintu depan)
    pub spawn: Vec<(i32, i32)>,
    /// petak awal tuan rumah (lantai, x, y)
    pub host_start: (usize, i32, i32),
    /// petak kasur untuk Bob yang tidur (lantai, x, y)
    pub bed: Option<(usize, i32, i32)>,
}

fn axes(thin_cols: &[usize], thin_rows: &[usize]) -> ([f32; MW + 1], [f32; MH + 1]) {
    let mut xs = [0.0f32; MW + 1];
    let mut ys = [0.0f32; MH + 1];
    for i in 0..MW {
        xs[i + 1] = xs[i] + if thin_cols.contains(&i) { THIN } else { TILE };
    }
    for i in 0..MH {
        ys[i + 1] = ys[i] + if thin_rows.contains(&i) { THIN } else { TILE };
    }
    (xs, ys)
}

impl Plan {
    /// Denah rancangan tangan (level 1).
    pub fn classic() -> Plan {
        let mut maps = [[[b'#'; MW]; MH]; 2];
        for (f, m) in [MAP0, MAP1].iter().enumerate() {
            for y in 0..MH {
                let row = m[y].as_bytes();
                for x in 0..MW {
                    maps[f][y][x] = if x < row.len() { row[x] } else { b'#' };
                }
            }
        }
        let (xs, ys) = axes(&THIN_COLS, &THIN_ROWS);
        Plan {
            seed: 0,
            maps,
            xs,
            ys,
            stair: (STAIR_X0, STAIR_X1, STAIR_Y),
            door_tiles: house::DOOR_TILES.to_vec(),
            windows: house::WINDOWS.to_vec(),
            lamps: house::LAMPS.to_vec(),
            rugs: house::RUGS.to_vec(),
            tables: TABLES.to_vec(),
            rooms: house::ROOMS.to_vec(),
            furn: house::furniture(),
            front: (21, 12),
            spawn: vec![(20, 12), (19, 12), (20, 11), (19, 11), (18, 12), (18, 11), (20, 10), (19, 10), (17, 12), (17, 11)],
            host_start: (1, 10, 6),
            bed: Some((1, 3, 1)),
        }
    }
}

thread_local! {
    static PLAN: RefCell<Plan> = RefCell::new(Plan::classic());
}

pub fn set_plan(p: Plan) {
    PLAN.with(|c| *c.borrow_mut() = p);
}
pub fn with_plan<R>(f: impl FnOnce(&Plan) -> R) -> R {
    PLAN.with(|c| f(&c.borrow()))
}
pub fn plan_clone() -> Plan {
    with_plan(|p| p.clone())
}

pub fn xs(i: usize) -> f32 {
    with_plan(|p| p.xs[i])
}
pub fn ys(i: usize) -> f32 {
    with_plan(|p| p.ys[i])
}
pub fn map_w() -> f32 {
    with_plan(|p| p.xs[MW])
}
pub fn map_d() -> f32 {
    with_plan(|p| p.ys[MH])
}
pub fn stair_x0() -> i32 {
    with_plan(|p| p.stair.0)
}
pub fn stair_x1() -> i32 {
    with_plan(|p| p.stair.1)
}
pub fn stair_y() -> i32 {
    with_plan(|p| p.stair.2)
}
/// Sisi dalam pintu depan (x) dan tengah baris pintu depan (y).
pub fn door_x() -> f32 {
    with_plan(|p| p.xs[p.front.0 as usize])
}
pub fn door_y() -> f32 {
    with_plan(|p| (p.ys[p.front.1 as usize] + p.ys[p.front.1 as usize + 1]) / 2.0)
}
