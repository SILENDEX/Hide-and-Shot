# HIDE AND SHOT

Game 3D (Rust + macroquad) untuk PC (Windows/Linux) dan Android.

## Cerita
Pencuri (1-10) masuk ke rumah 2 lantai, lalu pintu utama langsung terkunci.
Tuan rumah (1) buta, tapi bisa meraba dinding, punya pendengaran tajam, dan
shotgun 2 peluru (reload 3 detik).

- **Pencuri**: lihat normal. Cari **5 kunci** + harta, lalu kabur lewat pintu utama
  (pintu oranye di sisi timur lantai 1). Berlari = berisik. Barang yang tersenggol
  saat berlari akan jatuh dan berbunyi.
- **Tuan rumah**: layar gelap. Dinding hanya terasa dalam jarak dekat (tahan RABA
  untuk jangkauan lebih jauh, jalan jadi lambat). Suara pencuri muncul sebagai
  siluet merah samar yang berkedip lambat + titik merah penunjuk arah.
- Tangga: injak kotak oranye (naik) / biru (turun).

## Kontrol
PC: WASD gerak, mouse atau panah = lihat, Shift = lari, klik kiri/Spasi = tembak,
R = reload, E / klik kanan = raba, Esc = menu.
Android: joystick kiri, geser kanan untuk melihat, tombol di kanan bawah.

## Mode
Satu pemain vs bot, atau **LAN** (WiFi/hotspot yang sama): pilih peran dan jumlah
pencuri, tekan LAN > BUAT GAME; pemain lain tekan LAN > GABUNG, lalu MULAI.
Kursi kosong diisi bot. Port UDP 47777 (izinkan di firewall). Pilih peran dan jumlah
pencuri 1-10 di menu; sisanya dikendalikan bot.

## Build
Lokal: `cargo run --release`
GitHub: lihat `.github/workflows/build.yml` (Linux, Windows .exe, Android .apk).

## Animasi & sudut pandang
Sudut pandang orang pertama: tangan/shotgun terlihat (recoil, reload, pump, meraba),
kamera bergoyang saat berjalan/berlari. Tuan rumah dan pencuri berkerangka
(kaki/lengan berayun, badan condong saat lari, napas saat diam, jatuh saat tertembak).
