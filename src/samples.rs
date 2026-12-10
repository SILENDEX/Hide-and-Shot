// Rekaman asli (Kenney "Impact Sounds", lisensi CC0 1.0, lihat assets/snd/LICENSE-kenney-CC0.txt),
// disematkan ke dalam program dan dipakai sebagai lapisan utama suara.

const FILES: &[(&str, &[u8])] = &[
    ("ceramic_0", include_bytes!("../assets/snd/ceramic_0.wav")),
    ("ceramic_1", include_bytes!("../assets/snd/ceramic_1.wav")),
    ("ceramic_2", include_bytes!("../assets/snd/ceramic_2.wav")),
    ("glass_0", include_bytes!("../assets/snd/glass_0.wav")),
    ("glass_1", include_bytes!("../assets/snd/glass_1.wav")),
    ("hard_0", include_bytes!("../assets/snd/hard_0.wav")),
    ("hard_1", include_bytes!("../assets/snd/hard_1.wav")),
    ("hard_2", include_bytes!("../assets/snd/hard_2.wav")),
    ("metal_0", include_bytes!("../assets/snd/metal_0.wav")),
    ("metal_1", include_bytes!("../assets/snd/metal_1.wav")),
    ("metal_2", include_bytes!("../assets/snd/metal_2.wav")),
    ("metal_heavy_0", include_bytes!("../assets/snd/metal_heavy_0.wav")),
    ("metal_light_0", include_bytes!("../assets/snd/metal_light_0.wav")),
    ("metal_light_1", include_bytes!("../assets/snd/metal_light_1.wav")),
    ("metal_light_2", include_bytes!("../assets/snd/metal_light_2.wav")),
    ("soft_0", include_bytes!("../assets/snd/soft_0.wav")),
    ("soft_1", include_bytes!("../assets/snd/soft_1.wav")),
    ("soft_2", include_bytes!("../assets/snd/soft_2.wav")),
    ("step_tile_0", include_bytes!("../assets/snd/step_tile_0.wav")),
    ("step_tile_1", include_bytes!("../assets/snd/step_tile_1.wav")),
    ("step_tile_2", include_bytes!("../assets/snd/step_tile_2.wav")),
    ("step_tile_3", include_bytes!("../assets/snd/step_tile_3.wav")),
    ("step_tile_4", include_bytes!("../assets/snd/step_tile_4.wav")),
    ("step_wood_0", include_bytes!("../assets/snd/step_wood_0.wav")),
    ("step_wood_1", include_bytes!("../assets/snd/step_wood_1.wav")),
    ("step_wood_2", include_bytes!("../assets/snd/step_wood_2.wav")),
    ("step_wood_3", include_bytes!("../assets/snd/step_wood_3.wav")),
    ("step_wood_4", include_bytes!("../assets/snd/step_wood_4.wav")),
    ("wood_heavy_0", include_bytes!("../assets/snd/wood_heavy_0.wav")),
    ("wood_heavy_1", include_bytes!("../assets/snd/wood_heavy_1.wav")),
];

/// Baca WAV 16-bit mono (hasil konversi) menjadi sampel f32.
pub fn get(name: &str) -> Vec<f32> {
    let Some((_, b)) = FILES.iter().find(|(n, _)| *n == name) else { return Vec::new() };
    let mut i = 12;
    while i + 8 <= b.len() {
        let len = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        if &b[i..i + 4] == b"data" {
            let end = (i + 8 + len).min(b.len());
            return b[i + 8..end].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
        }
        i += 8 + len + (len & 1);
    }
    Vec::new()
}
