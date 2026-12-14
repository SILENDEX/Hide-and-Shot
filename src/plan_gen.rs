// Pembuat denah rumah acak (satu denah per level). Prinsip: rumah berupa dua deret ruangan dengan lorong di tengah,
// dinding hanya pada kolom/baris tipis (aturan peta), tiap ruangan punya pintu ke lorong, tangga di ruangan lebar,
// pintu depan di sisi timur. Hasil diperiksa: semua petak penting harus terjangkau dari titik awal pencuri.
use super::*;
use std::collections::HashSet;

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u32) as usize
    }
    fn chance(&mut self, p: f32) -> bool {
        (self.next() % 10000) as f32 / 10000.0 < p
    }
    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.below(i + 1);
            v.swap(i, j);
        }
    }
}

pub fn generate(seed: u32) -> Plan {
    for attempt in 0..80u32 {
        let s = seed.wrapping_mul(2654435761).wrapping_add(attempt.wrapping_mul(40503)) | 1;
        if let Some(mut p) = try_generate(s, seed) {
            if (s >> 7) & 1 == 1 {
                flip_ns(&mut p);
            }
            set_plan(p.clone());
            if plan_valid(&p) {
                return p;
            }
        }
    }
    let p = Plan::classic();
    set_plan(p.clone());
    p
}

/// Benih babak berikutnya: acak, bukan nol, dan tuan rumahnya pasti berbeda dari babak sebelumnya.
pub fn next_seed(prev: u32) -> u32 {
    let now = (macroquad::miniquad::date::now() * 1000.0) as u64 as u32;
    let mut s = prev.wrapping_mul(1664525).wrapping_add(1013904223) ^ now.wrapping_mul(2654435761);
    loop {
        if s != 0 && (prev == 0 || HostKind::for_stage(2, s) != HostKind::for_stage(2, prev)) {
            return s;
        }
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
    }
}

/// Cerminkan denah utara-selatan, supaya tangga, pintu depan, dan ruangan tidak selalu di sisi yang sama.
fn flip_ns(p: &mut Plan) {
    let last = MH as i32 - 1;
    let fy = |y: i32| last - y;
    for f in p.maps.iter_mut() {
        f.reverse();
    }
    let mut ys = [0.0f32; MH + 1];
    for i in 0..MH {
        ys[i + 1] = ys[i] + (p.ys[MH - i] - p.ys[MH - 1 - i]);
    }
    p.ys = ys;
    p.stair.2 = fy(p.stair.2);
    p.door_tiles.iter_mut().for_each(|d| d.1 = fy(d.1));
    p.windows.iter_mut().for_each(|w| w.2 = fy(w.2));
    p.lamps.iter_mut().for_each(|l| l.2 = fy(l.2));
    p.rugs.iter_mut().for_each(|r| r.2 = fy(r.2));
    p.tables.iter_mut().for_each(|t| t.2 = MH - 1 - t.2);
    for r in p.rooms.iter_mut() {
        (r.y0, r.y1) = (fy(r.y1), fy(r.y0));
    }
    for u in p.furn.iter_mut() {
        u.ty = fy(u.ty);
        u.back.1 = -u.back.1;
        u.off.y = -u.off.y;
        if u.back.0 != 0 {
            u.side = -u.side;
        }
    }
    p.front.1 = fy(p.front.1);
    p.spawn.iter_mut().for_each(|s| s.1 = fy(s.1));
    p.host_start.2 = fy(p.host_start.2);
    if let Some(b) = p.bed.as_mut() {
        b.2 = fy(b.2);
    }
}

struct Room {
    x0: i32,
    x1: i32,
}

fn try_generate(s: u32, seed: u32) -> Option<Plan> {
    let mut r = Rng(s);
    for _ in 0..5 {
        r.next();
    }
    // ---------- baris: dua deret ruangan dan lorong
    let opts = [(4usize, 2usize, 4usize), (3, 2, 5), (5, 2, 3), (4, 3, 3), (3, 3, 4), (3, 4, 3)];
    let (h1, hc, h2) = opts[r.below(opts.len())];
    let r1 = h1 + 1;
    let r2 = r1 + hc + 1;
    let last = MH - 1;
    debug_assert_eq!(r2 + h2 + 1, last);
    let thin_rows = vec![0, r1, r2, last];
    // ---------- kolom: lebar tiap ruangan (petak tebal) dan kolom dinding di antaranya
    let k = 2 + r.below(2); // jumlah dinding tegak: 3 atau 4 ruangan per deret
    let mut widths = vec![3usize; k + 1];
    let mut spare = 20 - k - 3 * (k + 1);
    while spare > 0 {
        let i = r.below(k + 1);
        if widths[i] < 8 {
            widths[i] += 1;
            spare -= 1;
        }
    }
    if !widths.iter().any(|&w| w >= 5) {
        return None;
    }
    let mut vcols: Vec<usize> = Vec::new();
    let mut rooms: Vec<Room> = Vec::new();
    let mut c = 1usize;
    for (i, &w) in widths.iter().enumerate() {
        rooms.push(Room { x0: c as i32, x1: (c + w - 1) as i32 });
        c += w;
        if i < k {
            vcols.push(c);
            c += 1;
        }
    }
    let mut thin_cols = vec![0usize, MW - 1];
    thin_cols.extend(vcols.iter().copied());
    thin_cols.sort();
    let (xs, ys) = {
        let mut xs = [0.0f32; MW + 1];
        let mut ys = [0.0f32; MH + 1];
        for i in 0..MW {
            xs[i + 1] = xs[i] + if thin_cols.contains(&i) { THIN } else { TILE };
        }
        for i in 0..MH {
            ys[i + 1] = ys[i] + if thin_rows.contains(&i) { THIN } else { TILE };
        }
        (xs, ys)
    };
    // ---------- peta
    let mut maps = [[[b'#'; MW]; MH]; 2];
    for f in 0..2 {
        for y in 1..MH - 1 {
            for x in 1..MW - 1 {
                if y == r1 || y == r2 {
                    continue;
                }
                let in_corridor = y > r1 && y < r2;
                if in_corridor || !vcols.contains(&x) {
                    maps[f][y][x] = b'.';
                }
            }
        }
    }
    let band_a: Vec<usize> = (1..r1).collect();
    let band_c: Vec<usize> = (r2 + 1..last).collect();
    // pintu tiap ruangan ke lorong
    let mut door_tiles: Vec<(i32, i32)> = Vec::new();
    for rm in &rooms {
        for &wall_row in &[r1, r2] {
            let col = rm.x0 + r.below((rm.x1 - rm.x0 + 1) as usize) as i32;
            door_tiles.push((col, wall_row as i32));
            for f in 0..2 {
                maps[f][wall_row][col as usize] = b'.';
            }
        }
    }
    // lengkung antar ruangan bersebelahan
    let mut arches: Vec<(i32, i32)> = Vec::new();
    for (i, &vc) in vcols.iter().enumerate() {
        let _ = i;
        for band in [&band_a, &band_c] {
            if r.chance(0.5) {
                let row = band[r.below(band.len())];
                arches.push((vc as i32, row as i32));
                for f in 0..2 {
                    maps[f][row][vc] = b'.';
                }
            }
        }
    }
    // ---------- tangga: di ruangan deret bawah yang cukup lebar, di baris paling bawah
    let eligible: Vec<usize> = (0..rooms.len()).filter(|&i| rooms[i].x1 - rooms[i].x0 + 1 >= 5).collect();
    let stair_room = eligible[r.below(eligible.len())];
    let sr = &rooms[stair_room];
    let wr = (sr.x1 - sr.x0 + 1) as usize;
    let sx0 = sr.x0 + 1 + r.below(wr - 4) as i32;
    let sx1 = sx0 + 2;
    let sy = (last - 1) as i32;
    for x in sx0..=sx1 {
        maps[0][sy as usize][x as usize] = b'U';
        maps[1][sy as usize][x as usize] = b'D';
    }
    // ---------- pintu depan (sisi timur, deret bawah)
    let fr = band_c[r.below(band_c.len())] as i32;
    maps[0][fr as usize][MW - 1] = b'X';
    let mut reserved: [HashSet<(i32, i32)>; 2] = [HashSet::new(), HashSet::new()];
    let mut add_res = |f: Option<usize>, x: i32, y: i32| {
        for ff in 0..2 {
            if f.map_or(true, |q| q == ff) {
                reserved[ff].insert((x, y));
            }
        }
    };
    for &(dx, dy) in &door_tiles {
        for ox in -1..=1 {
            add_res(None, dx + ox, dy - 1);
            add_res(None, dx + ox, dy + 1);
        }
    }
    for &(ax, ay) in &arches {
        add_res(None, ax - 1, ay);
        add_res(None, ax + 1, ay);
    }
    for x in sx0 - 1..=sx1 + 1 {
        add_res(None, x, sy);
        add_res(None, x, sy - 1);
    }
    for ox in 17..=20 {
        for oy in -1..=1 {
            add_res(Some(0), ox, fr + oy);
        }
    }
    // titik awal pencuri: petak terbuka terdekat dari pintu depan di lantai 1
    let mut spawn_cells: Vec<(i32, i32)> = Vec::new();
    for y in band_c.iter() {
        for x in 1..MW - 1 {
            if !thin_cols.contains(&x) && maps[0][*y][x] == b'.' {
                spawn_cells.push((x as i32, *y as i32));
            }
        }
    }
    spawn_cells.sort_by_key(|&(x, y)| (20 - x).abs() * 3 + (fr - y).abs());
    let spawn: Vec<(i32, i32)> = spawn_cells.iter().copied().take(10).collect();
    if spawn.len() < 10 {
        return None;
    }
    for &(x, y) in &spawn {
        add_res(Some(0), x, y);
    }
    // titik awal tuan rumah: lorong lantai 2
    let host_cell = (2 + r.below(3) as i32, (r1 + 1) as i32);
    add_res(None, host_cell.0, host_cell.1);
    // ---------- jenis ruangan
    let mut rects: Vec<RoomRect> = Vec::new();
    let nrooms = rooms.len();
    for f in 0..2usize {
        let mut a_kinds: Vec<RoomKind> = if f == 0 {
            vec![RoomKind::Kitchen, RoomKind::Dining, RoomKind::Living, RoomKind::Study]
        } else {
            vec![RoomKind::Bedroom, RoomKind::Bath, RoomKind::Bedroom, RoomKind::Study]
        };
        a_kinds.truncate(nrooms);
        let tail: Vec<RoomKind> = a_kinds.split_off(1);
        let mut tail = tail;
        r.shuffle(&mut tail);
        a_kinds.extend(tail);
        let mut c_kinds: Vec<RoomKind> = Vec::new();
        for i in 0..nrooms {
            let kind = if i == stair_room {
                RoomKind::Stairs
            } else if i == nrooms - 1 {
                if f == 0 {
                    RoomKind::Foyer
                } else {
                    RoomKind::Study
                }
            } else if f == 0 {
                if i % 2 == 0 { RoomKind::Bath } else { RoomKind::Living }
            } else if i % 2 == 0 {
                RoomKind::Bedroom
            } else {
                RoomKind::Bath
            };
            c_kinds.push(kind);
        }
        let movable: Vec<usize> = (0..nrooms).filter(|&i| !matches!(c_kinds[i], RoomKind::Stairs | RoomKind::Foyer)).collect();
        let mut picked: Vec<RoomKind> = movable.iter().map(|&i| c_kinds[i]).collect();
        r.shuffle(&mut picked);
        for (&i, k) in movable.iter().zip(picked) {
            c_kinds[i] = k;
        }
        for (i, rm) in rooms.iter().enumerate() {
            rects.push(RoomRect { floor: f, x0: rm.x0, y0: 1, x1: rm.x1, y1: (r1 - 1) as i32, kind: a_kinds[i], tone: r.below(3) as u8 });
            rects.push(RoomRect { floor: f, x0: rm.x0, y0: (r2 + 1) as i32, x1: rm.x1, y1: (last - 1) as i32, kind: c_kinds[i], tone: r.below(3) as u8 });
        }
        rects.push(RoomRect { floor: f, x0: 1, y0: (r1 + 1) as i32, x1: (MW - 2) as i32, y1: (r2 - 1) as i32, kind: RoomKind::Hall, tone: 0 });
    }
    // ---------- jendela di dinding luar
    let mut windows: Vec<(usize, i32, i32)> = Vec::new();
    for f in 0..2usize {
        let p = if f == 0 { 0.45 } else { 0.55 };
        for x in 1..MW - 1 {
            if thin_cols.contains(&x) {
                continue;
            }
            if r.chance(p) {
                windows.push((f, x as i32, 0));
            }
            if r.chance(p) {
                windows.push((f, x as i32, last as i32));
            }
        }
        for y in 1..MH - 1 {
            if thin_rows.contains(&y) {
                continue;
            }
            if r.chance(p) {
                windows.push((f, 0, y as i32));
            }
            if r.chance(p) && !(f == 0 && y as i32 == fr) {
                windows.push((f, (MW - 1) as i32, y as i32));
            }
        }
    }
    // jendela hanya di tembok yang menghadap ruang terbuka biasa (bukan lengkung pintu)
    windows.retain(|&(f, x, y)| {
        let (ix, iy) = if y == 0 {
            (x, 1)
        } else if y == last as i32 {
            (x, y - 1)
        } else if x == 0 {
            (1, y)
        } else {
            (x - 1, y)
        };
        maps[f][y as usize][x as usize] == b'#' && maps[f][iy as usize][ix as usize] == b'.'
    });
    // ---------- lampu
    let mut lamps: Vec<(usize, i32, i32, u8)> = Vec::new();
    for rc in &rects {
        let thick = |x: i32, y: i32| !thin_cols.contains(&(x as usize)) && !thin_rows.contains(&(y as usize));
        let mut best: Option<(i32, i32, i32)> = None;
        let (cx, cy) = ((rc.x0 + rc.x1) / 2, (rc.y0 + rc.y1) / 2);
        if rc.kind == RoomKind::Hall {
            let mut x = rc.x0 + 1;
            while x <= rc.x1 {
                if thick(x, cy) && maps[rc.floor][cy as usize][x as usize] == b'.' {
                    lamps.push((rc.floor, x, cy, 1));
                }
                x += 5;
            }
            continue;
        }
        for y in rc.y0..=rc.y1 {
            for x in rc.x0..=rc.x1 {
                if thick(x, y) && maps[rc.floor][y as usize][x as usize] == b'.' {
                    let d = (x - cx).abs() + (y - cy).abs();
                    if best.map_or(true, |b| d < b.0) {
                        best = Some((d, x, y));
                    }
                }
            }
        }
        if let Some((_, x, y)) = best {
            let kind = if matches!(rc.kind, RoomKind::Kitchen | RoomKind::Bath | RoomKind::Stairs | RoomKind::Foyer) { 1 } else { 0 };
            lamps.push((rc.floor, x, y, kind));
        }
    }
    // ---------- perabot, meja, karpet
    let mut furn: Vec<Furn> = Vec::new();
    let mut tables: Vec<(usize, usize, usize)> = Vec::new();
    let mut rugs: Vec<(usize, i32, i32, f32, f32, [f32; 3])> = Vec::new();
    let mut used: [HashSet<(i32, i32)>; 2] = [HashSet::new(), HashSet::new()];
    let dirs = [(0, -1), (0, 1), (-1, 0), (1, 0)];
    let mut bed: Option<(usize, i32, i32)> = None;
    for rc in rects.clone() {
        let f = rc.floor;
        let thick = |x: i32, y: i32| !thin_cols.contains(&(x as usize)) && !thin_rows.contains(&(y as usize));
        let free = |x: i32, y: i32, used: &HashSet<(i32, i32)>| {
            x >= 0
                && y >= 0
                && (x as usize) < MW
                && (y as usize) < MH
                && thick(x, y)
                && maps[f][y as usize][x as usize] == b'.'
                && !reserved[f].contains(&(x, y))
                && !used.contains(&(x, y))
        };
        // meja (petak T) untuk ruang makan / kerja di lantai bawah, kelilingi kursi
        if f == 0 && rc.kind == RoomKind::Dining && rc.y1 - rc.y0 >= 2 {
            let (cx, cy) = ((rc.x0 + rc.x1) / 2, (rc.y0 + rc.y1) / 2);
            let mut cands: Vec<(i32, i32)> = Vec::new();
            for y in rc.y0 + 1..rc.y1 {
                for x in rc.x0 + 1..rc.x1 {
                    if free(x, y, &used[f]) {
                        cands.push((x, y));
                    }
                }
            }
            cands.sort_by_key(|&(x, y)| (x - cx).abs() + (y - cy).abs());
            if let Some(&(tx, ty)) = cands.first() {
                tables.push((f, tx as usize, ty as usize));
                used[f].insert((tx, ty));
                for &(dx, dy) in &dirs {
                    let (nx, ny) = (tx + dx, ty + dy);
                    let mut probe = used[f].clone();
                    probe.insert((nx, ny));
                    if free(nx, ny, &used[f]) && r.chance(0.6) && room_connected(&maps[f], &rc, &probe) {
                        let mut ch = Furn::new(FKind::Chair, f, nx, ny, (dx, dy));
                        ch.shift = 1.3;
                        furn.push(ch);
                        used[f].insert((nx, ny));
                    }
                }
            }
        }
        // kit perabot menurut fungsi ruangan
        use FKind::*;
        let kit: Vec<FKind> = match rc.kind {
            RoomKind::Kitchen => vec![Fridge, Counter, Counter, Counter, Counter, Plant],
            RoomKind::Dining => vec![Cabinet, Cabinet, Shelf, Plant, Plant],
            RoomKind::Living => vec![Sofa, Cabinet, Shelf, Shelf, Plant, Plant],
            RoomKind::Study => vec![Desk, Shelf, Shelf, Cabinet, Plant],
            RoomKind::Bath => vec![Bath, Toilet, Vanity, Shelf],
            RoomKind::Bedroom => vec![Bed, Nightstand, Nightstand, Wardrobe, Cabinet, Plant],
            RoomKind::Foyer => vec![Cabinet, Plant, Plant],
            RoomKind::Stairs => vec![Shelf, Shelf, Cabinet, Plant, Plant],
            RoomKind::Hall => vec![Cabinet, Plant, Cabinet, Plant, Shelf],
        };
        let hall = rc.kind == RoomKind::Hall;
        for kind in kit {
            // petak yang bersandar ke dinding ('#'), tidak mengganggu pintu, lengkung, tangga, pintu depan
            let mut cands: Vec<(i32, i32, (i32, i32))> = Vec::new();
            for y in rc.y0..=rc.y1 {
                for x in rc.x0..=rc.x1 {
                    if !free(x, y, &used[f]) {
                        continue;
                    }
                    for &d in &dirs {
                        let (nx, ny) = (x + d.0, y + d.1);
                        if maps[f][ny as usize][nx as usize] == b'#' {
                            // lorong: hanya bersandar di dinding baris (utara / selatan), jarak antar perabot >= 2 petak
                            if hall && d.0 != 0 {
                                continue;
                            }
                            if hall && (-2..=2).any(|o| (rc.y0..=rc.y1).any(|yy| used[f].contains(&(x + o, yy)))) {
                                continue;
                            }
                            cands.push((x, y, d));
                        }
                    }
                }
            }
            if cands.is_empty() {
                continue;
            }
            r.shuffle(&mut cands);
            // pilih letak yang tidak memutus ruangan menjadi bagian-bagian yang terpisah
            let mut pick: Option<(i32, i32, (i32, i32))> = None;
            for &(x, y, d) in &cands {
                let mut probe = used[f].clone();
                probe.insert((x, y));
                if room_connected(&maps[f], &rc, &probe) {
                    pick = Some((x, y, d));
                    break;
                }
            }
            let Some((x, y, d)) = pick else { continue };
            let mut fu = Furn::new(kind, f, x, y, d);
            if kind == Plant {
                fu.shift = 0.0;
            }
            furn.push(fu);
            used[f].insert((x, y));
            if kind == Bed && bed.is_none() && f == 1 {
                bed = Some((f, x, y));
            }
            // meja samping di sisi kasur
            if kind == Bed {
                for _ in 0..2 {
                    let along = (d.1.abs(), d.0.abs());
                    for sgn in [-1, 1] {
                        let (nx, ny) = (x + along.0 * sgn, y + along.1 * sgn);
                        if free(nx, ny, &used[f]) && maps[f][(ny + d.1) as usize][(nx + d.0) as usize] == b'#' {
                            let mut ns = Furn::new(Nightstand, f, nx, ny, d);
                            ns.side = 0.0;
                            furn.push(ns);
                            used[f].insert((nx, ny));
                            break;
                        }
                    }
                    break;
                }
            }
        }
        if matches!(rc.kind, RoomKind::Living | RoomKind::Bedroom) && rc.x1 - rc.x0 >= 2 && rc.y1 - rc.y0 >= 2 {
            let (cx, cy) = ((rc.x0 + rc.x1) / 2, (rc.y0 + rc.y1) / 2);
            if thick(cx, cy) {
                let tone = [[0.45, 0.16, 0.14], [0.2, 0.3, 0.4], [0.35, 0.3, 0.18]][r.below(3)];
                rugs.push((f, cx, cy, 1.5, 1.1, tone));
            }
        }
    }
    let spawn_f = spawn.clone();
    Some(Plan {
        seed,
        maps,
        xs,
        ys,
        stair: (sx0, sx1, sy),
        door_tiles,
        windows,
        lamps,
        rugs,
        tables,
        rooms: rects,
        furn,
        front: ((MW - 1) as i32, fr),
        spawn: spawn_f,
        host_start: (1, host_cell.0, host_cell.1),
        bed,
    })
}

/// Semua petak lantai terbuka di dalam ruangan (yang belum terisi) harus tetap saling tersambung.
fn room_connected(map: &[[u8; MW]; MH], rc: &RoomRect, used: &HashSet<(i32, i32)>) -> bool {
    let open = |x: i32, y: i32| x >= rc.x0 && x <= rc.x1 && y >= rc.y0 && y <= rc.y1 && map[y as usize][x as usize] == b'.' && !used.contains(&(x, y));
    let mut total = 0;
    let mut start = None;
    for y in rc.y0..=rc.y1 {
        for x in rc.x0..=rc.x1 {
            if open(x, y) {
                total += 1;
                if start.is_none() {
                    start = Some((x, y));
                }
            }
        }
    }
    let Some(st) = start else { return true };
    let mut seen: HashSet<(i32, i32)> = HashSet::new();
    let mut stack = vec![st];
    seen.insert(st);
    while let Some((x, y)) = stack.pop() {
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let n = (x + dx, y + dy);
            if open(n.0, n.1) && seen.insert(n) {
                stack.push(n);
            }
        }
    }
    seen.len() == total
}

/// Semua petak penting harus terjangkau dari titik awal pencuri: pintu, tangga, perabot, titik tuan rumah, kasur.
pub fn plan_valid(p: &Plan) -> bool {
    plan_check(p).is_ok()
}

pub fn plan_check(p: &Plan) -> Result<(), String> {
    let world = World::from_plan(p);
    let (sx, sy) = p.spawn[0];
    let field = dist_field(&world, 0, sx, sy);
    let reach = |f: usize, x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < MW && (y as usize) < MH && field[nid(f, x, y)] >= 0;
    for &(x, y) in &p.spawn {
        if !reach(0, x, y) {
            return Err(format!("spawn ({},{}) tak terjangkau", x, y));
        }
    }
    let places: usize = p.furn.iter().map(|f| f.kind.slots().len()).sum::<usize>() + p.tables.len();
    if places < 20 {
        return Err("tempat barang kurang".into());
    }
    // ruang depan pintu depan
    if !reach(0, p.front.0 - 1, p.front.1) {
        return Err("depan pintu".into());
    }
    // semua ruangan: ada petak terbuka yang terjangkau di tiap lantai
    for rc in &p.rooms {
        let mut ok = false;
        for y in rc.y0..=rc.y1 {
            for x in rc.x0..=rc.x1 {
                if world.walkable(rc.floor, x, y) && reach(rc.floor, x, y) {
                    ok = true;
                }
            }
        }
        if !ok {
            return Err(format!("ruangan {:?} lantai {} tak terjangkau", rc.kind, rc.floor));
        }
    }
    // perabot: setidaknya satu petak tetangga yang bisa dilalui dan terjangkau
    for fu in p.furn.iter().filter(|f| f.kind.surface().is_some()) {
        let mut ok = false;
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (nx, ny) = (fu.tx + dx, fu.ty + dy);
                if world.walkable(fu.floor, nx, ny) && reach(fu.floor, nx, ny) {
                    ok = true;
                }
            }
        }
        if !ok {
            return Err(format!("perabot {:?} ({},{}) lantai {} tak terjangkau", fu.kind, fu.tx, fu.ty, fu.floor));
        }
    }
    // tangga: ujung bawah di lantai 1 dan ujung atas di lantai 2
    if !reach(1, p.stair.1 + 1, p.stair.2) {
        return Err("ujung atas tangga".into());
    }
    if !reach(1, p.host_start.1, p.host_start.2) {
        return Err("titik tuan rumah".into());
    }
    Ok(())
}
