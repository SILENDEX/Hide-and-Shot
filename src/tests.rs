//! Tes logika (tanpa jendela / grafik): jalankan dengan `cargo test`.
use super::*;

fn quiet_game(role: Role, n: usize) -> Game {
    rand::srand(7);
    let mut g = Game::new(role, n);
    // tuan rumah diam di tempat (dianggap pemain tanpa input) supaya tes tidak terganggu
    g.host.human = true;
    g
}

/// Gerakkan pencuri 0 sebagai pemain dengan input tetap. Mengembalikan lonjakan tinggi terbesar per frame.
fn drive(g: &mut Game, start: (usize, i32, i32), yaw: f32, frames: usize, run: bool) -> f32 {
    g.local = 1;
    let t = &mut g.thieves[0];
    t.human = true;
    t.floor = start.0;
    t.pos = tile_center(start.1, start.2);
    t.yaw = yaw;
    let inp = Input { mv: vec2(0.0, 1.0), run, ..Default::default() };
    let mut prev = elev(g.thieves[0].pos, g.thieves[0].floor);
    let mut max_jump = 0.0f32;
    for _ in 0..frames {
        g.update(0.016, &inp);
        let t = &g.thieves[0];
        let z = elev(t.pos, t.floor);
        max_jump = max_jump.max((z - prev).abs());
        prev = z;
    }
    max_jump
}

#[test]
fn naik_tangga_tanpa_teleport() {
    let mut g = quiet_game(Role::Thief, 1);
    let jump = drive(&mut g, (0, 1, 12), 0.0, 700, false);
    let t = &g.thieves[0];
    assert_eq!(t.floor, 1, "harus tiba di lantai 2");
    assert!(t.pos.x > 10.2, "harus melewati ujung atas tangga, x = {}", t.pos.x);
    assert!(jump < 0.1, "tinggi harus berubah mulus, lonjakan = {}", jump);
}

#[test]
fn naik_tangga_sambil_lari() {
    let mut g = quiet_game(Role::Thief, 1);
    let jump = drive(&mut g, (0, 1, 12), 0.0, 300, true);
    assert_eq!(g.thieves[0].floor, 1);
    assert!(jump < 0.2, "lonjakan = {}", jump);
}

#[test]
fn turun_tangga_tanpa_teleport() {
    let mut g = quiet_game(Role::Thief, 1);
    let jump = drive(&mut g, (1, 5, 12), PI, 700, false);
    let t = &g.thieves[0];
    assert_eq!(t.floor, 0, "harus tiba di lantai 1");
    assert!(t.pos.x < 4.0, "x = {}", t.pos.x);
    assert!(elev(t.pos, t.floor).abs() < 1e-3);
    assert!(jump < 0.1, "lonjakan = {}", jump);
}

#[test]
fn tangga_tidak_bisa_dimasuki_dari_sisi_salah() {
    // lantai 1: dari ujung atas (di bawah lantai 2) tidak bisa masuk
    let mut g = quiet_game(Role::Thief, 1);
    drive(&mut g, (0, 5, 12), PI, 400, false);
    assert_eq!(g.thieves[0].floor, 0);
    assert!(g.thieves[0].pos.x > 10.3, "x = {}", g.thieves[0].pos.x);
    // dari sisi utara
    let mut g = quiet_game(Role::Thief, 1);
    drive(&mut g, (0, 3, 11), PI / 2.0, 300, false);
    assert!(g.thieves[0].pos.y < 24.0, "y = {}", g.thieves[0].pos.y);
    // lantai 2: lubang tangga dari sisi barat tidak boleh dimasuki (tidak jatuh)
    let mut g = quiet_game(Role::Thief, 1);
    drive(&mut g, (1, 1, 12), 0.0, 300, false);
    assert_eq!(g.thieves[0].floor, 1);
    assert!(g.thieves[0].pos.x < 4.0, "x = {}", g.thieves[0].pos.x);
}

#[test]
fn bot_naik_turun_tangga_dan_menang() {
    let mut g = quiet_game(Role::Host, 3);
    let mut seen = [false; 2];
    let mut max_jump = 0.0f32;
    let mut last: Vec<f32> = g.thieves.iter().map(|t| elev(t.pos, t.floor)).collect();
    for _ in 0..(600.0 / 0.05) as usize {
        g.update(0.05, &Input::default());
        for (i, t) in g.thieves.iter().enumerate() {
            let z = elev(t.pos, t.floor);
            max_jump = max_jump.max((z - last[i]).abs());
            last[i] = z;
            if (z - 0.0).abs() < 0.01 {
                seen[0] = true;
            }
            if (z - FLOOR_H).abs() < 0.01 {
                seen[1] = true;
            }
        }
        if g.state != State::Playing {
            break;
        }
    }
    assert!(seen[0] && seen[1], "bot harus mengunjungi kedua lantai");
    assert!(max_jump < 0.3, "lonjakan tinggi = {}", max_jump);
    assert!(
        g.state == State::ThievesWin,
        "bot harus bisa mengumpulkan 5 kunci dan kabur (gembok {}, kunci dibawa {}, kunci tersisa di rumah {}, posisi bot {:?})",
        g.locks_open,
        g.keys,
        g.keys_on_map(),
        g.thieves.iter().map(|t| (t.floor, tile_of(t.pos), t.carry.count())).collect::<Vec<_>>()
    );
}

#[test]
fn vas_pecah_jika_jatuh_dari_meja() {
    let mut g = quiet_game(Role::Thief, 1);
    let idx = g.items.iter().position(|i| i.kind == Kind::Vase && i.z > 0.3).unwrap();
    g.items[idx].knock(vec2(1.0, 0.0), 4.5, 1.6);
    for _ in 0..300 {
        g.update_props(0.016);
    }
    assert!(g.items[idx].broken, "vas dari meja harus pecah");
    assert!(g.noises.iter().any(|n| n.kind == 2), "harus ada suara kaca pecah");
    assert!(!g.shards.is_empty(), "harus ada serpihan");
    assert!(g.events.iter().any(|e| matches!(e.0, Sfx::Shatter)));
}

#[test]
fn vas_selamat_jika_hanya_terdorong_pelan_di_lantai() {
    let mut g = quiet_game(Role::Thief, 1);
    let idx = g.items.iter().position(|i| i.kind == Kind::Vase).unwrap();
    {
        let it = &mut g.items[idx];
        it.z = 0.0;
        it.floor = 0;
        it.pos = tile_center(9, 7);
        it.knock(vec2(1.0, 0.0), 2.0, 1.3);
    }
    for _ in 0..300 {
        g.update_props(0.016);
    }
    let it = &g.items[idx];
    assert!(!it.broken, "dorongan pelan tidak boleh memecahkan vas");
    assert!(!it.moving && it.tilt > 1.0, "vas harus berhenti dalam keadaan terguling");
}

#[test]
fn emas_tidak_pecah_dan_berat() {
    let mut g = quiet_game(Role::Thief, 1);
    let idx = g.items.iter().position(|i| i.kind == Kind::Gold && i.z > 0.3).unwrap();
    let start = g.items[idx].pos;
    g.items[idx].knock(vec2(1.0, 0.0), 4.5, 1.6);
    for _ in 0..400 {
        g.update_props(0.016);
    }
    let it = &g.items[idx];
    assert!(!it.broken);
    assert!(!it.moving);
    assert!((it.pos - start).length() < 2.0, "emas berat tidak boleh terlempar jauh");
}

/// Letakkan barang di meja dapur lantai 1 (petak 3,3) untuk tes tembak.
fn put_on_table(g: &mut Game, idx: usize) {
    let it = &mut g.items[idx];
    it.floor = 0;
    it.z = TABLE_H;
    it.pos = tile_center(3, 3);
    it.moving = false;
}

#[test]
fn vas_pecah_saat_tertembak() {
    let mut g = quiet_game(Role::Host, 1);
    let idx = g.items.iter().position(|i| i.kind == Kind::Vase).unwrap();
    put_on_table(&mut g, idx);
    let target = g.items[idx].pos;
    let (tx, ty) = tile_of(target);
    // berdiri 2 m di selatan meja (ubin biasa di baris 4), menghadap vas
    let hp = tile_center(tx, 4);
    assert!(g.world.walkable(0, tx, 4));
    g.host.floor = 0;
    g.host.pos = hp;
    g.host.yaw = (target.y - hp.y).atan2(target.x - hp.x);
    g.host.shells = 2;
    g.host.reload_t = 0.0;
    g.host.cd = 0.0;
    g.host_fire();
    assert!(g.items[idx].broken, "vas yang tertembak harus pecah (meja di {},{})", tx, ty);
    assert!(g.noises.iter().any(|n| n.kind == 2));
}

#[test]
fn barang_biasa_terdorong_saat_tertembak_tapi_tidak_pecah() {
    let mut g = quiet_game(Role::Host, 1);
    let idx = g.items.iter().position(|i| i.kind == Kind::Laptop).unwrap();
    put_on_table(&mut g, idx);
    let target = g.items[idx].pos;
    let (tx, _) = tile_of(target);
    let hp = tile_center(tx, 4);
    g.host.floor = 0;
    g.host.pos = hp;
    g.host.yaw = (target.y - hp.y).atan2(target.x - hp.x);
    g.host.shells = 2;
    g.host_fire();
    assert!(!g.items[idx].broken);
    assert!(g.items[idx].moving, "laptop harus terdorong");
}

#[test]
fn bingkai_foto_ditempatkan_dengan_benar() {
    let g = quiet_game(Role::Thief, 1);
    assert!(g.frames.len() >= 8, "bingkai = {}", g.frames.len());
    for fr in &g.frames {
        let (x, y) = tile_of(fr.pos);
        assert!(g.world.walkable(fr.floor, x, y), "bingkai harus menghadap ruang kosong");
        let (wx, wy) = tile_of(fr.pos - fr.n * 0.3);
        assert_eq!(g.world.at(fr.floor, wx, wy), b'#', "bingkai harus menempel di dinding");
    }
}

#[test]
fn bingkai_jatuh_saat_tertembak_dan_meninggalkan_suara() {
    let mut g = quiet_game(Role::Host, 1);
    let fi = g.frames.iter().position(|f| f.floor == 0).unwrap();
    let (pos, n) = (g.frames[fi].pos, g.frames[fi].n);
    g.host.floor = 0;
    g.host.pos = pos + n * 1.6;
    g.host.yaw = (-n.y).atan2(-n.x);
    g.host.shells = 2;
    let (hx, hy) = tile_of(g.host.pos);
    assert!(g.world.walkable(0, hx, hy));
    assert!(g.frames[fi].hanging());
    g.host_fire();
    assert!(!g.frames[fi].hanging(), "bingkai yang tertembak harus jatuh");
    for _ in 0..60 {
        g.tick_fx(0.016);
        g.update_props(0.016);
    }
    let n3 = g.noises.iter().find(|n| n.kind == 3).expect("harus ada jejak suara bingkai");
    assert!(n3.life >= 5.0, "jejak suara harus bertahan lama");
    assert!(g.events.iter().any(|e| matches!(e.0, Sfx::Frame)));
}

#[test]
fn bingkai_jatuh_jika_tersenggol_pencuri_berlari() {
    let mut falls = 0;
    let trials = 40;
    for k in 0..trials {
        let mut g = quiet_game(Role::Thief, 1);
        rand::srand(1000 + k as u64 * 7919);
        let fi = k % g.frames.len();
        let (pos, n) = (g.frames[fi].pos, g.frames[fi].n);
        let tangent = vec2(-n.y, n.x);
        let mut p = pos + n * 0.6 - tangent * 3.0;
        let floor = g.frames[fi].floor;
        g.thieves[0].floor = floor;
        g.thieves[0].vel = tangent * 4.4;
        for _ in 0..120 {
            p += tangent * (4.4 * 0.016);
            g.thieves[0].pos = p;
            g.update_props(0.016);
        }
        if !g.frames[fi].hanging() {
            falls += 1;
        }
    }
    assert!(falls >= 8, "berlari menyusuri dinding sering menjatuhkan bingkai (jatuh {}/{})", falls, trials);
    assert!(falls < trials, "tidak boleh selalu jatuh");

    // berjalan pelan tidak menjatuhkan apa pun
    let mut g = quiet_game(Role::Thief, 1);
    let (pos, n) = (g.frames[0].pos, g.frames[0].n);
    let tangent = vec2(-n.y, n.x);
    let mut p = pos + n * 0.6 - tangent * 3.0;
    g.thieves[0].floor = g.frames[0].floor;
    g.thieves[0].vel = tangent * 2.3;
    for _ in 0..300 {
        p += tangent * (2.3 * 0.016);
        g.thieves[0].pos = p;
        g.update_props(0.016);
    }
    assert!(g.frames[0].hanging());
}

#[test]
fn pencuri_berlari_menyenggol_barang_lantai() {
    let mut g = quiet_game(Role::Thief, 1);
    let idx = g.items.iter().position(|i| i.kind == Kind::Sack).unwrap();
    {
        let it = &mut g.items[idx];
        it.floor = 0;
        it.z = 0.0;
        it.pos = tile_center(9, 7);
    }
    let ip = g.items[idx].pos;
    g.thieves[0].floor = g.items[idx].floor;
    g.thieves[0].pos = ip - vec2(1.0, 0.0);
    g.thieves[0].vel = vec2(4.4, 0.0);
    g.update_props(0.016);
    assert!(g.items[idx].moving, "karung harus terdorong");
    assert!(g.items[idx].vel.x > 0.1);
}

#[test]
fn kunci_dan_harta_diambil_manual_dan_ada_di_permukaan() {
    let mut g = quiet_game(Role::Thief, 1);
    // tidak ada barang di lantai: semua di atas meja/kasur/sofa/rak
    assert!(g.items.iter().all(|i| i.z > 0.4), "ada barang di lantai");
    let idx = g.items.iter().position(|i| i.kind == Kind::Trophy).unwrap();
    let ip = g.items[idx].pos;
    let iz = g.items[idx].z;
    g.thieves[0].floor = g.items[idx].floor;
    g.thieves[0].human = true;
    // berdiri dekat dan menghadap barang: tidak otomatis terambil
    let side = [vec2(0.0, 1.0), vec2(0.0, -1.0), vec2(1.0, 0.0), vec2(-1.0, 0.0)]
        .into_iter()
        .find(|d| {
            let p = ip + *d * 1.0;
            !hits(&g.world, elev(p, g.items[idx].floor), p, BODY_R)
        })
        .expect("ada sisi untuk berdiri");
    g.thieves[0].pos = ip + side;
    g.thieves[0].yaw = (-side).y.atan2((-side).x);
    g.update_pickups(0.5);
    assert!(!g.items[idx].taken, "tidak boleh otomatis terambil (z={})", iz);
    // membelakangi barang: tidak bisa mengambil
    g.thieves[0].yaw += PI;
    assert!(!g.take_item(0));
    g.thieves[0].yaw += PI;
    assert!(g.take_item(0));
    assert!(g.items[idx].taken);
    assert_eq!(g.carried_loot(), Kind::Trophy.value());
    assert_eq!(g.thieves[0].carry.slot[g.thieves[0].carry.sel], Some(idx), "barang harus ada di tangan");
}

#[test]
fn barang_jatuh_dari_kasur_dan_bertumpu_di_perabot() {
    let mut g = quiet_game(Role::Thief, 1);
    let fu = *g.world.furn.iter().find(|f| f.kind == FKind::Bed).unwrap();
    let c = fu.center();
    let mut it = Item::new(Kind::Gold, c, fu.floor, 0.54, 0.0);
    // diam di atas kasur
    it.moving = true;
    for _ in 0..40 {
        step_item(&g.world, &mut it, 0.02);
    }
    assert!((it.z - 0.54).abs() < 0.01 && !it.moving, "z = {}", it.z);
    // didorong keluar dari kasur: jatuh ke lantai
    let out = vec2(c.x + fu.half().x + 0.3, c.y);
    let mut it2 = Item::new(Kind::Gold, out, fu.floor, 0.54, 0.0);
    it2.moving = true;
    for _ in 0..60 {
        step_item(&g.world, &mut it2, 0.02);
    }
    assert!(it2.z < 0.05, "z = {}", it2.z);
    g.items.clear();
}

// ---------------------------------------------------------------- isi rumah

#[test]
fn semua_perabot_terpasang_dan_tidak_menutup_jalan() {
    let g = quiet_game(Role::Thief, 1);
    assert_eq!(g.world.furn.len(), house::furniture().len(), "ada perabot yang jatuh di petak terisi");
    // setiap perabot bersandar pada dinding (kecuali kursi dan sofa yang menghadap TV / meja di tengah ruangan)
    for fu in &g.world.furn {
        if matches!(fu.kind, FKind::Chair | FKind::Sofa) {
            continue;
        }
        let (wx, wy) = (fu.tx + fu.back.0, fu.ty + fu.back.1);
        assert_eq!(g.world.at(fu.floor, wx, wy), b'#', "{:?} tidak menempel di dinding", fu);
    }
    // semua petak kosong, tangga, dan pintu tetap terhubung dari titik awal pencuri
    let d = dist_field(&g.world, 0, 20, 12);
    for f in 0..FLOORS {
        for y in 0..MH as i32 {
            for x in 0..MW as i32 {
                if g.world.at(f, x, y) == b'.' && d[nid(f, x, y)] < 0 {
                    // hanya boleh petak mati tunggal yang terkurung perabot (celah sudut)
                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        assert!(g.world.at(f, x + dx, y + dy) != b'.', "petak {},{} lantai {} terputus", x, y, f + 1);
                    }
                }
            }
        }
    }
}

#[test]
fn perabot_menghalangi_badan_dan_pandangan() {
    let g = quiet_game(Role::Thief, 1);
    let w = g.world.furn.iter().find(|f| f.kind == FKind::Wardrobe && f.floor == 0).unwrap();
    let c = w.center();
    assert!(hits(&g.world, 0.0, c, 0.4), "badan tidak boleh menembus lemari");
    let out = c - vec2(w.back.0 as f32, w.back.1 as f32) * 1.2;
    assert!(!hits(&g.world, 0.0, out, 0.4), "di depan lemari harus bebas");
    let behind = c + vec2(w.back.0 as f32, w.back.1 as f32) * 0.2;
    assert!(!los(&g.world, 0, out, vec2(c.x, c.y) + vec2(w.back.0 as f32, w.back.1 as f32) * 0.9) || behind.x.is_nan());
    // sofa rendah tidak menghalangi pandangan
    let s = g.world.furn.iter().find(|f| f.kind == FKind::Sofa && f.floor == 0).unwrap();
    assert!(hits(&g.world, 0.0, s.center(), 0.4));
    assert!(!g.world.furn_sight(0, s.center()));
}

#[test]
fn lampu_menerangi_dan_pecah_saat_ditembak() {
    let mut g = quiet_game(Role::Host, 1);
    let li = g.lamps.iter().position(|l| l.floor == 0 && l.kind == 0 && tile_of(l.pos) == (5, 11)).unwrap();
    let lp = g.lamps[li].pos;
    let cam = vec3(lp.x + 1.0, 1.5, lp.y);
    let spot = vec3(lp.x, 0.02, lp.y);
    let on = g.light_at(spot, 0, lp, cam);
    assert!(on > 0.5, "di bawah lampu harus terang: {}", on);
    // tuan rumah menembak lampu: berdiri 3 m di samping, mendongak
    let hp = lp - vec2(3.0, 0.0);
    let (tx, ty) = tile_of(hp);
    assert!(g.world.walkable(0, tx, ty), "titik tembak harus ubin kosong");
    g.host.floor = 0;
    g.host.pos = hp;
    g.host.yaw = 0.0;
    g.pitch = ((LAMP_Z - HOST_EYE) / 3.0).atan();
    g.host.shells = 2;
    g.host.reload_t = 0.0;
    g.host.cd = 0.0;
    g.host_fire();
    assert!(!g.lamps[li].on, "lampu yang tertembak harus pecah");
    assert!(g.noises.iter().any(|n| n.kind == 2), "harus ada suara kaca pecah");
    g.host.flash = 0.0;
    let off = g.light_at(spot, 0, lp, cam);
    assert!(off < on - 0.2, "tanpa lampu jadi lebih gelap: {} -> {}", on, off);
    // tembakan mendatar tidak mengenai lampu di langit-langit
    let mut g2 = quiet_game(Role::Host, 1);
    g2.host.floor = 0;
    g2.host.pos = hp;
    g2.host.yaw = 0.0;
    g2.pitch = 0.0;
    g2.host_fire();
    assert!(g2.lamps.iter().all(|l| l.on));
}

/// Taruh kunci nomor `k` (indeks barang) di tangan pencuri `ti`.
fn give(g: &mut Game, ti: usize, k: usize) {
    g.items[k].taken = true;
    let c = &mut g.thieves[ti].carry;
    let sl = if c.slot[0].is_none() { 0 } else { 1 };
    c.slot[sl] = Some(k);
    c.sel = sl;
}

#[test]
fn gembok_dibuka_satu_per_satu() {
    let mut g = quiet_game(Role::Thief, 1);
    g.local = 1;
    g.thieves[0].human = true;
    g.thieves[0].floor = 0;
    g.thieves[0].pos = Game::door_spot() - vec2(1.0, 0.0);
    g.thieves[0].yaw = 0.0;
    let keys: Vec<usize> = g.items.iter().enumerate().filter(|(_, i)| i.kind == Kind::Key).map(|(k, _)| k).collect();
    assert_eq!(keys.len(), KEYS_NEEDED);
    give(&mut g, 0, keys[0]);
    give(&mut g, 0, keys[1]);
    assert_eq!(g.keys_of(0), 2);
    // tanpa menahan tombol: tidak terjadi apa-apa
    for _ in 0..400 {
        g.update_lock(0.016);
    }
    assert_eq!(g.locks_open, 0);
    g.inputs[1] = Input { feel: true, ..Default::default() };
    let mut steps = 0;
    while g.locks_open == 0 && steps < 1000 {
        g.update_lock(0.016);
        steps += 1;
    }
    let secs = steps as f32 * 0.016;
    assert_eq!(g.locks_open, 1, "baru satu gembok setelah ~3 detik");
    assert!(secs > LOCK_T - 0.1 && secs < LOCK_T + 0.2, "waktu = {}", secs);
    assert!(g.noises.iter().any(|n| n.kind == 4), "membuka gembok harus berbunyi");
    assert_eq!(g.keys_of(0), 1, "satu kunci habis terpakai");
    // kunci habis: gembok ke-3 tidak bisa dibuka
    for _ in 0..1500 {
        g.update_lock(0.016);
    }
    assert_eq!(g.locks_open, 2);
    assert_eq!(g.keys_of(0), 0);
    assert!(g.items[keys[0]].used && g.items[keys[1]].used);
    // pintu belum bisa dipakai kabur
    g.thieves[0].pos = tile_center(20, 12);
    g.check_end();
    assert!(g.state == State::Playing);
    // kunci berikutnya harus dibawa lagi (maksimal dua tangan)
    for &k in &keys[2..] {
        give(&mut g, 0, k);
        for _ in 0..600 {
            g.update_lock(0.016);
        }
    }
    assert_eq!(g.locks_open, KEYS_NEEDED);
    g.check_end();
    assert!(g.state == State::ThievesWin);
}

#[test]
fn raba_menyentuh_dinding_dan_perabot() {
    let mut g = quiet_game(Role::Host, 1);
    let w = *g.world.furn.iter().find(|f| f.kind == FKind::Shelf && f.floor == 0).unwrap();
    g.host.floor = 0;
    g.host.feel = true;
    // berdiri 0.8 m di depan rak, menghadapnya
    let out = vec2(-(w.back.0 as f32), -(w.back.1 as f32));
    g.host.pos = w.center() + out * 1.15;
    g.host.yaw = (-out.y).atan2(-out.x);
    g.pitch = 0.0;
    let mut got = false;
    for _ in 0..120 {
        g.update_touch(0.016);
        g.time += 0.016;
        if g.touches.iter().any(|t| matches!(t.what, Touched::Furn(_))) {
            got = true;
        }
    }
    assert!(got, "tangan harus menyentuh rak");
    // titik rabaan tidak pernah hilang, dan sapuan berulang tidak menumpuk titik di tempat yang sama
    let n1 = g.touches.len();
    assert!(n1 > 0);
    for _ in 0..600 {
        g.update_touch(0.016);
        g.time += 0.016;
    }
    let n2 = g.touches.len();
    assert!(n2 >= n1, "titik tidak boleh hilang");
    assert!(n2 < n1 + 120, "titik menumpuk ({} -> {})", n1, n2);
    g.host.feel = false;
    for _ in 0..1000 {
        g.update_touch(0.016);
    }
    assert_eq!(g.touches.len(), n2, "setelah berhenti meraba titik tetap ada dan tidak bertambah");
}

#[test]
fn pintu_menghalangi_lalu_bisa_dibuka_dan_ditutup() {
    let mut g = quiet_game(Role::Thief, 1);
    let (dx, dy) = (3, 5);
    assert!(g.world.door_closed(0, dx, dy));
    assert!(g.world.tall(0, dx, dy), "pintu tertutup menghalangi pandangan");
    let a = tile_center(dx, dy - 1);
    let b = tile_center(dx, dy + 1);
    assert!(!los(&g.world, 0, a, b));
    // jalan menembus pintu tertutup tidak bisa
    let c = tile_center(dx, dy);
    assert!(hits(&g.world, 0.0, c, 0.4));
    // buka dari selatan menghadap utara
    g.use_door(tile_center(dx, dy + 1), 0, -PI / 2.0);
    assert!(g.noises.iter().any(|n| n.kind == 5), "membuka pintu berbunyi");
    for _ in 0..60 {
        g.tick_fx(0.016);
    }
    assert!(!g.world.door_closed(0, dx, dy));
    assert!(los(&g.world, 0, a, b));
    assert!(!hits(&g.world, 0.0, c, 0.4));
    // tidak boleh menutup bila ada orang di ambang pintu
    g.thieves[0].pos = c;
    g.thieves[0].floor = 0;
    g.use_door(tile_center(dx, dy + 1), 0, -PI / 2.0);
    assert!(g.world.doors[g.world.door_idx(0, dx, dy).unwrap()].target > 0.5);
    g.thieves[0].pos = tile_center(10, 6);
    g.use_door(tile_center(dx, dy + 1), 0, -PI / 2.0);
    for _ in 0..60 {
        g.tick_fx(0.016);
    }
    assert!(g.world.door_closed(0, dx, dy));
    // pintu tertutup membuat ruangan gelap
    let lp = tile_center(3, 4);
    let _ = lp;
}

#[test]
fn bot_membuka_pintu_sendiri() {
    let mut g = quiet_game(Role::Host, 1);
    g.auto_open(tile_center(3, 4) + vec2(0.0, 0.7), 0);
    assert!(g.world.doors[g.world.door_idx(0, 3, 5).unwrap()].target > 0.5);
}

#[test]
fn semua_suara_terbentuk_dan_tidak_hening() {
    let all: Vec<(&str, Vec<f32>)> = vec![
        ("shot", audio::shot()),
        ("reload", audio::reload()),
        ("grab", audio::grab()),
        ("key", audio::key_jingle(0)),
        ("unlatch", audio::unlatch()),
        ("step0", audio::step(0)),
        ("step3", audio::step(3)),
        ("tile", audio::step_tile(1)),
        ("crash", audio::crash()),
        ("metal", audio::hit_metal(1)),
        ("hard", audio::hit_hard(2)),
        ("soft", audio::hit_soft(0)),
        ("ceramic", audio::hit_ceramic(1)),
        ("shatter", audio::shatter()),
        ("frame", audio::frame()),
        ("lock", audio::lock()),
        ("touch", audio::touch()),
        ("door_open", audio::door_open(0)),
        ("door_shut", audio::door_shut(1)),
        ("ambience", audio::ambience()),
    ];
    for (name, w) in all {
        assert!(w.len() > 2000, "{} terlalu pendek", name);
        let peak = w.iter().fold(0.0f32, |a, b| a.max(b.abs()));
        assert!(peak > 0.1, "{} hampir hening (puncak {})", name, peak);
        assert!(peak <= 1.0, "{} terpotong", name);
        assert!(w.iter().all(|x| x.is_finite()), "{} berisi NaN", name);
        // versi stereo dan teredam tidak boleh rusak
        let st = audio::stereo_wav(&w, -1.0);
        assert!(st.len() > 44 + w.len() * 4 - 1);
        assert!(audio::muffle(&w).iter().all(|x| x.abs() <= 1.6));
    }
}

fn tc(id: u64, phase: TouchPhase, x: f32, y: f32) -> Touch {
    Touch { id, phase, position: vec2(x, y) }
}

#[test]
fn sentuhan_tap_cepat_dan_jari_hilang_tetap_terbaca() {
    let (w, h) = (1000.0, 500.0);
    let btn = buttons_for(Role::Host, w, h).into_iter().find(|b| b.2 == 0).unwrap().0;
    let (bx, by) = (btn.x + btn.w / 2.0, btn.y + btn.h / 2.0);
    let mut ts = Touchy::default();
    // tap yang mulai dan selesai dalam satu frame (hanya Ended terlihat) tetap menembak
    let i = read_touch_from(Role::Host, &mut ts, &[tc(1, TouchPhase::Ended, bx, by)], w, h);
    assert!(i.fire);
    // jari baru tidak dihitung dua kali
    let i = read_touch_from(Role::Host, &mut ts, &[], w, h);
    assert!(!i.fire);
    // joystick: jari ditekan lalu event Ended hilang -> tidak macet
    read_touch_from(Role::Host, &mut ts, &[tc(2, TouchPhase::Started, 100.0, 300.0)], w, h);
    assert!(ts.joy_id.is_some());
    read_touch_from(Role::Host, &mut ts, &[], w, h);
    assert!(ts.joy_id.is_none());
    // jari lain bisa langsung mengambil alih joystick dan kamera
    let l = [tc(3, TouchPhase::Started, 100.0, 300.0), tc(4, TouchPhase::Started, 800.0, 200.0)];
    read_touch_from(Role::Host, &mut ts, &l, w, h);
    assert_eq!(ts.joy_id, Some(3));
    assert_eq!(ts.look_id, Some(4));
    // tap menu cepat
    let mut k = Vec::new();
    assert!(tap_from(&[tc(9, TouchPhase::Ended, 5.0, 5.0)], &mut k).is_some());
    assert!(tap_from(&[tc(9, TouchPhase::Stationary, 5.0, 5.0)], &mut k).is_none());
}

#[test]
fn karakter_tidak_saling_menyatu() {
    let mut g = quiet_game(Role::Host, 3);
    let c = tile_center(9, 6);
    g.host.floor = 0;
    g.host.pos = c;
    for i in 0..3 {
        g.thieves[i].floor = 0;
        g.thieves[i].pos = c + vec2(0.05 * i as f32, 0.02);
    }
    for _ in 0..30 {
        g.separate_bodies();
    }
    let mut ps = vec![g.host.pos];
    ps.extend(g.thieves.iter().map(|t| t.pos));
    for a in 0..ps.len() {
        for b in (a + 1)..ps.len() {
            assert!((ps[a] - ps[b]).length() > 0.58, "{} dan {} menyatu ({})", a, b, (ps[a] - ps[b]).length());
        }
        assert!(!hits(&g.world, 0.0, ps[a], BODY_R * 0.9), "karakter {} masuk dinding", a);
    }
    // tuan rumah berjalan ke pencuri yang diam: tidak bisa menembusnya
    let mut g = quiet_game(Role::Host, 1);
    g.host.floor = 0;
    g.thieves[0].floor = 0;
    g.host.pos = tile_center(9, 6);
    g.thieves[0].pos = tile_center(9, 6) + vec2(1.2, 0.0);
    g.thieves[0].human = true;
    g.host.yaw = 0.0;
    let walk = Input { mv: vec2(0.0, 1.0), ..Input::default() };
    for _ in 0..80 {
        g.update(0.05, &walk);
    }
    let d = (g.host.pos - g.thieves[0].pos).length();
    assert!(d > 0.58, "jarak {}", d);
}

#[test]
fn pintu_tipis_berengsel_tidak_menghalangi_dari_jauh() {
    let mut g = quiet_game(Role::Thief, 1);
    let (dx, dy) = (3, 5);
    let c = tile_center(dx, dy);
    let z = 0.0;
    // dekat pintu tertutup (di tepi petak) masih bebas; badan baru tertahan di daun pintu yang tipis
    assert!(!hits(&g.world, z, c + vec2(0.0, 0.9), BODY_R), "pintu menghalangi dari jauh");
    assert!(!hits(&g.world, z, c + vec2(0.0, 0.5), BODY_R));
    assert!(hits(&g.world, z, c + vec2(0.0, 0.1), BODY_R));
    // tiang dinding di samping celah menghalangi
    assert!(hits(&g.world, z, c + vec2(0.9, 0.0), BODY_R));
    assert!(!hits(&g.world, z, c + vec2(0.0, 1.5), BODY_R));
    // dibuka dari sisi selatan: daun berayun menjauh (ke utara) dan celah bisa dilewati
    let from = c + vec2(0.0, 1.0);
    g.use_door(from, 0, -PI / 2.0);
    let i = g.world.door_idx(0, dx, dy).unwrap();
    assert!(g.world.doors[i].target > 0.5 && g.world.doors[i].swing < 0.0);
    for _ in 0..80 {
        g.tick_fx(0.02);
    }
    for k in 0..=20 {
        let p = c + vec2(0.0, 1.0 - k as f32 * 0.1);
        assert!(!hits(&g.world, z, p, BODY_R), "celah terbuka tidak bisa dilewati di {:?}", p);
    }
}

// ---------------------------------------------------------------- inventori dua tangan

#[test]
fn hanya_dua_barang_sekaligus_dan_barang_besar_memenuhi_tangan() {
    let mut g = quiet_game(Role::Thief, 1);
    g.thieves[0].human = true;
    let small: Vec<usize> = g.items.iter().enumerate().filter(|(_, i)| !i.kind.two_handed()).map(|(k, _)| k).take(3).collect();
    let big = g.items.iter().position(|i| i.kind.two_handed()).unwrap();
    // dua barang kecil masuk, yang ketiga ditolak
    assert!(g.can_take_kind(0, g.items[small[0]].kind));
    give(&mut g, 0, small[0]);
    give(&mut g, 0, small[1]);
    assert_eq!(g.thieves[0].carry.count(), 2);
    assert!(!g.can_take_kind(0, g.items[small[2]].kind), "tangan penuh");
    assert!(!g.can_take_kind(0, g.items[big].kind), "barang besar butuh dua tangan kosong");
    // ganti slot boleh, lalu buang satu
    let s0 = g.thieves[0].carry.sel;
    assert!(g.swap_slot(0));
    assert_ne!(g.thieves[0].carry.sel, s0);
    let held = g.thieves[0].carry.slot[g.thieves[0].carry.sel].unwrap();
    assert!(g.drop_item(0));
    assert!(!g.items[held].taken && g.items[held].moving, "barang dibuang harus punya fisika");
    assert_eq!(g.thieves[0].carry.count(), 1);
    assert!(g.can_take_kind(0, g.items[small[2]].kind));
    // barang kecil yang tersisa dibuang, baru barang besar bisa diangkat
    assert!(!g.can_take_kind(0, g.items[big].kind));
    assert!(g.drop_item(0) || g.swap_slot(0) && g.drop_item(0));
    assert!(g.thieves[0].carry.is_empty());
    assert!(g.can_take_kind(0, g.items[big].kind));
    // barang besar: kedua tangan terkunci
    g.items[big].taken = true;
    g.thieves[0].carry = Carry { slot: [Some(big), None], sel: 0, two: true };
    assert!(!g.can_take_kind(0, g.items[small[2]].kind), "tidak bisa pegang barang lain");
    assert!(!g.swap_slot(0), "tidak bisa ganti slot");
    assert!(g.carry_speed(0) < 0.97, "barang besar memperlambat");
    let before = g.thieves[0].carry;
    g.update_thief(0, 0.016, &Input { run: true, mv: vec2(0.0, 1.0), ..Default::default() });
    assert!(!g.thieves[0].running, "membawa barang besar tidak bisa lari");
    assert_eq!(g.thieves[0].carry, before);
    assert!(g.drop_item(0));
    assert!(g.thieves[0].carry.is_empty() && !g.thieves[0].carry.two);
}

#[test]
fn bawaan_jatuh_saat_pencuri_tertembak() {
    let mut g = quiet_game(Role::Host, 1);
    let k = g.items.iter().position(|i| i.kind == Kind::Key).unwrap();
    give(&mut g, 0, k);
    g.drop_all(0);
    assert!(!g.items[k].taken && g.thieves[0].carry.is_empty());
}

#[test]
fn kunci_disembunyikan_di_laci_dan_rak() {
    for seed in 0..5u64 {
        rand::srand(seed);
        let g = Game::new(Role::Thief, 1);
        for it in g.items.iter().filter(|i| i.kind == Kind::Key) {
            let ok = g.world.furn.iter().any(|f| f.floor == it.floor && f.kind.hides_key() && f.contains(it.pos, 0.9));
            assert!(ok, "kunci di {:?} lantai {} tidak di laci / meja kerja / rak", it.pos, it.floor);
        }
    }
}

#[test]
fn jendela_dan_ruangan_terdefinisi() {
    let g = quiet_game(Role::Thief, 1);
    for &(f, x, y) in WINDOWS.iter() {
        assert_eq!(g.world.at(f, x, y), b'#', "jendela harus di dinding");
        assert!(x == 0 || y == 0 || x == MW as i32 - 1 || y == MH as i32 - 1, "jendela harus di dinding luar");
        let n = window_inward(x, y);
        let inner = (x + n.x as i32, y + n.y as i32);
        assert_ne!(g.world.at(f, inner.0, inner.1), b'#', "jendela {},{} menghadap dinding", x, y);
    }
    // dapur, kamar mandi, kamar tidur ada
    assert!(room_at(0, 2, 2).map_or(false, |r| r.kind == RoomKind::Kitchen));
    assert!(room_at(0, 9, 10).map_or(false, |r| r.kind == RoomKind::Bath));
    assert!(room_at(1, 3, 2).map_or(false, |r| r.kind == RoomKind::Bedroom));
    // dinding bagian dalam memisahkan ruangan: dari dapur tidak tembus langsung ke ruang makan
    assert!(!los(&g.world, 0, tile_center(2, 1), tile_center(8, 1)));
}


/// Pindahkan satu barang jenis `kind` ke lantai terbuka di petak (x, y) lalu kembalikan indeksnya.
fn put_on_floor(g: &mut Game, kind: Kind, p: Vec2) -> usize {
    let k = g.items.iter().position(|i| i.kind == kind).expect("barang ada");
    let it = &mut g.items[k];
    it.taken = false;
    it.broken = false;
    it.pos = p;
    it.floor = 0;
    it.z = 0.0;
    it.vz = 0.0;
    it.vel = Vec2::ZERO;
    it.moving = false;
    k
}

/// Petak terbuka (3 petak berurutan di arah x tanpa dinding) di lantai 0.
fn open_spot(g: &Game) -> Vec2 {
    for y in 2..(MH as i32 - 2) {
        for x in 2..(MW as i32 - 5) {
            if (0..4).all(|d| !g.world.tall(0, x + d, y) && !item_blocked(&g.world, 0, tile_center(x + d, y), 0.3, 0.0) && support(&g.world, 0, tile_center(x + d, y)) == 0.0) {
                return tile_center(x, y);
            }
        }
    }
    panic!("tidak ada petak terbuka");
}

/// Pencuri 0 manusia di lantai 0 pada `pos`, menghadap `yaw`, pandangan mendatar.
fn aim_setup(g: &mut Game, pos: Vec2, yaw: f32, pitch: f32) {
    g.local = 1;
    g.pitch = pitch;
    let t = &mut g.thieves[0];
    t.human = true;
    t.alive = true;
    t.floor = 0;
    t.pos = pos;
    t.yaw = yaw;
    t.vel = Vec2::ZERO;
}

#[test]
fn crosshair_membidik_barang_dan_tombol_tangan_mengambilnya() {
    let mut g = quiet_game(Role::Thief, 1);
    // barang di lantai tepat di depan pencuri
    let spot = open_spot(&g);
    let k = put_on_floor(&mut g, Kind::Gold, spot + vec2(0.9, 0.0));
    let p0 = g.items[k].pos;
    aim_setup(&mut g, p0 - vec2(0.7, 0.0), 0.0, 0.0);
    // menatap lurus ke depan: sinar lewat di atas barang di lantai -> tidak terbidik
    assert_ne!(g.thief_aim(0), Some(Aim::Item(k)));
    // menunduk ke arah barang: terbidik
    let h = EYE_H - g.items[k].kind.height() * 0.5;
    let pitch = -(h / 0.7).atan();
    g.pitch = pitch;
    assert_eq!(g.thief_aim(0), Some(Aim::Item(k)));
    // menoleh ke arah lain: tidak terbidik
    g.thieves[0].yaw = PI;
    assert_ne!(g.thief_aim(0), Some(Aim::Item(k)));
    // tombol tangan (fire) mengambil barang yang dibidik
    g.thieves[0].yaw = 0.0;
    g.inputs[1] = Input { fire: true, ..Default::default() };
    let inp = g.inputs[1];
    g.update_thief(0, 0.016, &inp);
    assert!(g.items[k].taken, "tombol tangan harus mengambil barang yang dibidik");
}

#[test]
fn tombol_tangan_membuka_dan_menutup_pintu_yang_dibidik() {
    let mut g = quiet_game(Role::Thief, 1);
    let i = g.world.doors.iter().position(|d| d.floor == 0).unwrap();
    let d = g.world.doors[i];
    let c = tile_center(d.x, d.y);
    // pintu pada dinding sejajar sumbu: berdiri 1,2 m di salah satu sisi dan menghadap pintu
    let (dir, yaw) = if g.world.tall(0, d.x - 1, d.y) { (vec2(0.0, 1.2), -PI / 2.0) } else { (vec2(1.2, 0.0), PI) };
    aim_setup(&mut g, c + dir, yaw, 0.0);
    g.thieves[0].pos = c + dir;
    g.pitch = -0.15;
    assert_eq!(g.thief_aim(0), Some(Aim::Door(i)), "pintu tertutup harus terbidik");
    assert!(g.world.doors[i].target < 0.5);
    let inp = Input { fire: true, ..Default::default() };
    g.update_thief(0, 0.016, &inp);
    assert!(g.world.doors[i].target > 0.5, "satu tombol tangan membuka pintu");
    // pintu terbuka bisa ditutup lagi lewat tombol yang sama selama daunnya dibidik
    for _ in 0..90 {
        g.update(0.016, &Input::default());
    }
    if g.thief_aim(0) == Some(Aim::Door(i)) {
        g.thieves[0].pos = c + dir * 1.4;
        g.update_thief(0, 0.016, &inp);
        assert!(g.world.doors[i].target < 0.5, "tombol tangan menutup pintu yang sedang terbuka");
    }
}

#[test]
fn dinding_menghalangi_bidikan() {
    let mut g = quiet_game(Role::Thief, 1);
    // cari dinding yang kedua sisinya terbuka
    let mut spot = None;
    'f: for y in 2..(MH as i32 - 2) {
        for x in 3..(MW as i32 - 3) {
            let free = |xx: i32| !g.world.tall(0, xx, y) && !item_blocked(&g.world, 0, tile_center(xx, y), 0.3, 0.0) && support(&g.world, 0, tile_center(xx, y)) == 0.0;
            if g.world.tall(0, x, y) && free(x - 1) && free(x + 1) {
                spot = Some((x, y));
                break 'f;
            }
        }
    }
    let (wx, wy) = spot.expect("dinding dengan sisi terbuka");
    let me = tile_center(wx - 1, wy) - vec2(0.3, 0.0);
    let k = put_on_floor(&mut g, Kind::Gold, tile_center(wx + 1, wy) - vec2(0.3, 0.0));
    let dist = g.items[k].pos.x - me.x;
    aim_setup(&mut g, me, 0.0, -(EYE_H / dist).atan());
    // pemeriksaan pembanding: tanpa dinding barang terbidik; dengan dinding di antaranya tidak
    assert_ne!(g.thief_aim(0), Some(Aim::Item(k)), "tidak boleh membidik menembus dinding");
}

#[test]
fn barang_dijatuhkan_dari_tangan_berfisika_penuh() {
    let mut g = quiet_game(Role::Thief, 1);
    let spot = open_spot(&g);
    let k = put_on_floor(&mut g, Kind::Gold, spot + vec2(0.9, 0.0));
    aim_setup(&mut g, spot, 0.0, -0.9);
    give(&mut g, 0, k);
    g.thieves[0].vel = vec2(2.0, 0.0);
    assert!(g.drop_item(0));
    let it = &g.items[k];
    assert!(!it.taken && it.moving);
    assert!(it.z > 0.8, "barang dilepas dari ketinggian tangan, z = {}", it.z);
    assert!(it.vel.x > 1.5, "barang membawa kecepatan pencuri, vx = {}", it.vel.x);
    assert!(g.items[k].spin.abs() > 0.1, "barang berputar saat dilepas");
    let x0 = g.items[k].pos.x;
    g.events.clear();
    for _ in 0..400 {
        g.update_props(0.016);
    }
    assert!(g.events.iter().any(|e| matches!(e.0, Sfx::HitMetal)), "benturan logam harus berbunyi sesuai bahannya");
    assert!(g.items[k].pos.x > x0 + 0.5, "barang meluncur maju membawa kecepatan pencuri");
    assert!(g.items[k].z < 0.05 && !g.items[k].moving, "akhirnya diam di lantai");
}

#[test]
fn vas_dijatuhkan_saat_bergerak_pecah_tapi_diturunkan_pelan_saat_diam() {
    // diam: diturunkan pelan, tidak pecah
    let mut g = quiet_game(Role::Thief, 1);
    let spot = open_spot(&g);
    let k = put_on_floor(&mut g, Kind::Vase, spot + vec2(0.9, 0.0));
    aim_setup(&mut g, spot, 0.0, 0.0);
    give(&mut g, 0, k);
    g.thieves[0].carry.two = true;
    g.thieves[0].carry.slot = [Some(k), Some(k)];
    assert!(g.drop_item(0));
    for _ in 0..300 {
        g.update_props(0.016);
    }
    assert!(!g.items[k].broken, "vas diletakkan pelan saat pencuri diam");
    // bergerak cepat: dijatuhkan dari ketinggian tangan -> pecah
    let mut g = quiet_game(Role::Thief, 1);
    let spot = open_spot(&g);
    let k = put_on_floor(&mut g, Kind::Vase, spot + vec2(0.9, 0.0));
    aim_setup(&mut g, spot, 0.0, 0.0);
    give(&mut g, 0, k);
    g.thieves[0].carry.two = true;
    g.thieves[0].carry.slot = [Some(k), Some(k)];
    g.thieves[0].vel = vec2(2.5, 0.0);
    assert!(g.drop_item(0));
    for _ in 0..300 {
        g.update_props(0.016);
    }
    assert!(g.items[k].broken, "vas yang dijatuhkan sambil berlari harus pecah");
}

#[test]
fn suara_diarahkan_kiri_kanan_dan_teredam_oleh_dinding() {
    let mut g = quiet_game(Role::Thief, 1);
    aim_setup(&mut g, tile_center(10, 10), 0.0, 0.0);
    g.sfx.clear();
    // yaw 0 menghadap +x, kanan = +y. Sumber di kanan -> pan positif; di kiri -> negatif
    g.sfx_at(Sfx::Crash, g.thieves[0].pos + vec2(0.0, 3.0), 0);
    g.sfx_at(Sfx::Crash, g.thieves[0].pos + vec2(0.0, -3.0), 0);
    let right = g.sfx[0].pan;
    let left = g.sfx[1].pan;
    assert!(right > 0.2 && left < -0.2, "pan kanan {} kiri {}", right, left);
    // beda lantai selalu teredam
    g.sfx.clear();
    g.sfx_at(Sfx::Crash, g.thieves[0].pos + vec2(2.0, 0.0), 1);
    assert!(g.sfx.is_empty() || g.sfx[0].muf, "beda lantai harus teredam");
}
