# HIDE AND SHOT

Game 3D (Rust + macroquad) untuk PC (Windows/Linux) dan Android.

## Cerita
Pencuri (1-10) masuk ke rumah 2 lantai, lalu pintu utama langsung digembok (5 gembok).
Tuan rumah (1) buta, tapi bisa meraba dinding, punya pendengaran tajam, dan
shotgun 2 peluru (reload 3 detik).

- **Pencuri**: cari **5 kunci** (tersembunyi di laci, meja kerja, rak) + harta. Hanya **dua tangan = dua barang**; kunci ikut dihitung dan harus dibawa sendiri ke pintu depan. Di pintu utama, tahan E / tombol kunci untuk membuka gembok
  **satu per satu** (tiap gembok 1 kunci + 3 detik, dan berbunyi logam yang terdengar tuan rumah). Setelah 5 gembok terbuka, kabur lewat pintu utama
  (pintu oranye di sisi timur lantai 1). Berlari = berisik. Barang yang tersenggol
  saat berlari akan terlempar, jatuh dan berbunyi.
- **Tuan rumah**: layar gelap. Dinding hanya terasa dalam jarak dekat (tahan RABA
  untuk jangkauan lebih jauh, jalan jadi lambat). Suara pencuri muncul sebagai
  siluet merah samar yang berkedip lambat + titik merah penunjuk arah.
- Tangga: tangga fisik di ruang kiri bawah (3 petak, menanjak ke timur). Jalan biasa,
  tidak ada teleport; tangga hanya bisa dimasuki dari ujung bawah atau ujung atas.

## Kontrol
PC: WASD gerak, mouse atau panah = lihat, Shift = lari, klik kiri/Spasi = tembak,
R = reload, E / klik kanan = raba, F = pintu, G = buang barang, Q = ganti tangan, Esc = menu.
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

## Barang, fisika & bingkai foto
- Setiap barang punya bentuk 3D, massa dan gesekan sendiri (emas berat hampir tak bergerak,
  vas/piala terguling dan menggelinding). 8 harta ada di atas meja, sisanya di lantai.
- **Mudah pecah** (mahal): vas porselen (2500) dan bola kristal (1800). Pecah bila tertembak,
  jatuh dari meja, atau terlempar keras ke dinding; nilainya hilang dan terdengar kaca pecah.
- Orang yang bergerak cepat (pencuri berlari, tuan rumah berjalan) menyenggol barang dan bingkai.
  Tembakan mendorong barang biasa, memecahkan barang mudah pecah.
- **Bingkai foto** menempel di dinding; jatuh bila tersenggol atau tertembak dan meninggalkan
  jejak suara (cincin merah di layar tuan rumah, bertahan 6 detik).

## Tes
`cargo test` menjalankan tes logika (tangga, pecah, bingkai, bot, sinkronisasi LAN) tanpa jendela.

## Isi rumah, lampu, raba
- **Perabot**: lemari, rak buku, kasur (kamar tidur lantai 2), sofa; semua bersandar di dinding, punya tabrakan
  kotak yang pas. Lemari dan rak buku menghalangi pandangan dan peluru.
- **Lampu gantung** menerangi ruangan secara nyata (terang menurun dengan jarak, terhalang dinding, tidak
  tembus ke ruang lain). Tembak lampu sambil mendongak: lampu pecah, kaca berjatuhan, percikan listrik, dan
  ruangan jadi gelap permanen. Kilatan shotgun sesaat menerangi sekitar.
- **Tuan rumah**: badan besar, botak, alis lebat menutupi mata, hidung besar, kumis tebal menjuntai.
- **Raba (E / klik kanan)**: tangan menyapu kiri-kanan sejauh ~1,2 m. Hanya benda yang benar-benar tersentuh
  muncul sebagai bidang tangan yang memudar 7 detik (dinding biru, perabot oranye, meja hijau, barang kuning).
  Menyentuh barang di meja bisa menggesernya atau menjatuhkannya.

## Pintu, suara, tekstur
- **Pintu**: bisa dibuka/ditutup dengan tombol `F` (PC) atau tombol PINTU (layar sentuh). Pintu tertutup menghalangi badan, pandangan, dan peluru; bot membuka pintu sendiri. Pintu tidak menutup jika ada orang di ambangnya. Bunyi buka/tutup ikut terdengar tuan rumah.
- **Suara**: semua efek dibuat secara prosedural (audio.rs) dengan gema ruangan: tembakan, isi ulang, langkah, pecah, gembok, pintu, dan suara latar rumah.
- **Tekstur**: dibuat prosedural saat start (tex.rs): plester dinding (warna beda tiap area), papan lantai, serat kayu untuk perabot/pintu/tangga, dan anyaman kain untuk sofa dan kasur.

## Perbaikan sentuhan
Tap yang sangat cepat (mulai dan lepas dalam satu frame) kini tetap terbaca, dan joystick/kamera tidak lagi macet bila event lepas jari terlewat.

## Pembaruan: tangga, pintu, barang, indra tuan rumah
- **Tangga**: lantai bawah/atas tetap digambar (perabot, lampu, orang) selama berada dekat tangga, jadi tidak lagi "lenyap" saat naik atau turun.
- **Pintu**: celah 1,2 m di petak 2 m dengan tiang dinding di kiri-kanan, daun pintu tipis (1,15 m) berengsel di tiang barat. Daun berayun menjauhi orang yang membukanya, mendorong orang yang berdiri di jalurnya, dan tidak menghalangi dari jauh. Tidak bisa ditutup bila ada orang di ambangnya.
- **Barang**: kunci dan harta kini diletakkan di meja, kasur, dudukan sofa, dan papan rak (tidak di lantai). Barang berfisika di permukaan itu (bisa tersenggol, jatuh, pecah). Diambil manual: tombol AMBIL (layar sentuh) atau klik/Spasi (PC) sambil menghadap barang; bot mengambil setelah berdiri dekat sebentar.
- **Tuan rumah**: tubuh lebih gemuk (perut bulat, anggota badan tebal, pipi), tampil lebih muda, kumis hitam.
- **Indra tuan rumah**: merasakan pencuri yang menempel (<1,1 m) dan yang tepat di depan (<3,3 m, kerucut sekitar 35 derajat) sebagai bayangan oranye, serta langkah kaki orang berjalan di dekatnya (<4,5 m) sebagai bayangan merah berdenyut. Bot tuan rumah ikut mengejar langkah dan membidik orang di depannya.
- **Tabrakan karakter**: tuan rumah dan pencuri tidak bisa saling menembus (didorong menjauh, tetap menghormati dinding).

## Pembaruan: denah rumah sungguhan, jendela malam, titik raba, dua tangan
- **Denah baru** (22x14 petak, 2 lantai): lantai 1 = dapur, ruang makan, ruang tamu, ruang kerja (atas), lorong tengah, ruang tangga, kamar mandi, ruang keluarga, ruang depan (bawah, pintu utama di timur). Lantai 2 = kamar utama + kamar mandi dalam, kamar anak, kamar tamu, ruang santai di atas tangga, ruang kerja kecil, kamar tidur ketiga, ruang baca. Tiap ruangan dibatasi dinding dengan pintu ke lorong; ada lengkung terbuka antar ruangan (mis. dapur-ruang makan-ruang tamu).
- **Perabot sesuai fungsi ruangan**: dapur (meja dapur, bak cuci, kompor, kulkas), ruang makan (meja + kursi, bufet), ruang tamu/keluarga (TV, sofa, meja kopi, rak), kamar mandi (bak, toilet, wastafel + cermin), kamar tidur (ranjang, meja samping, lemari), ruang kerja (meja tulis + kursi, rak buku), lorong (lemari konsol, tanaman), karpet per ruangan dan karpet panjang di lorong.
- **Tampilan rumah**: palet kalem (krem, abu kehijauan, cokelat kayu), bukan warna-warni. Tiap ruangan punya bahan sendiri: parket kayu, keramik (dapur, kamar mandi, ruang depan), panel kayu / keramik di bawah dinding, plint, tirai. Dinding tetap setebal 1 petak (2 m) karena sistem tabrakan berbasis petak.
- **Jendela** di dinding luar kedua lantai menampilkan malam di luar: langit, bulan, bintang berkelip, pohon, pagar, lampu jalan, dan cahaya bulan samar masuk ke dalam. (Hanya terlihat oleh pencuri; tuan rumah buta.)
- **Lampu seperti rumah asli**: satu lampu per ruangan (gantung di ruang makan/tamu/kamar, plafon datar di lorong, dapur, kamar mandi), lorong tiap ~6 m. Semua tetap bisa ditembak pecah.
- **Raba tuan rumah**: yang tersentuh tangan menjadi **titik kecil permanen** (satu sapuan = tiga baris titik, tiap kotak 12 cm hanya satu titik), sehingga letak dinding dan perabot bisa diingat. Dinding biru, perabot oranye, meja hijau, barang kuning.
- **Inventori dua tangan**: pencuri hanya membawa 2 barang sekaligus (kunci juga). Vas, emas, dan karung memakai **kedua tangan**: tidak bisa lari, tidak bisa ganti slot (Q) atau mengambil barang lain sebelum dibuang (G). Makin berat bawaan makin lambat. Barang dibuang menjadi benda berfisika (diletakkan pelan, vas tidak pecah; bila pencuri tertembak semua bawaan jatuh dari tinggi tangan dan barang rapuh bisa pecah). Kunci tidak lagi bercahaya penanda, diambil manual, dan terpakai habis saat membuka gembok (harus dibawa ke pintu, maksimal dua kunci per perjalanan). Gemerincing kunci terdengar tuan rumah. Harta dihitung dari yang sedang dibawa.
- Layar sentuh: tombol BUANG dan GANTI ditambahkan untuk pencuri.


## Pembaruan: tangan, crosshair, fisika, suara, cahaya

- **Satu tombol tangan + crosshair (pencuri).** Titik di tengah layar membidik dengan sinar dari mata. Yang terbidik dan terjangkau
  (barang, daun pintu, gembok pintu utama) disorot dan diberi petunjuk. Klik / Spasi / E / F (PC) atau ikon tangan (HP) = ambil barang
  atau buka/tutup pintu; tahan di pintu depan = buka gembok. Dinding dan pintu tertutup menghalangi bidikan.
  Tuan rumah: tahan tombol tangan = meraba, ketuk = buka/tutup pintu di depan (tombol PINTU terpisah dihapus).
- **Tangan pencuri.** Telapak, empat jari, dan ibu jari dengan pegangan berbeda per barang (kunci dijepit, laptop/kotak/jam ditopang
  telapak, kristal digenggam dari bawah, piala dicengkeram di batangnya, vas dipegang kedua sisi, emas ditopang dari bawah, karung dipeluk).
  Tangan kosong meraih ke depan saat tombol tangan ditekan. Pemain lain ikut melihat barang yang dibawa pencuri.
- **Fisika menjatuhkan barang (G / BUANG).** Barang dilepas dari ketinggian tangan dengan kecepatan pencuri, berputar, memantul, meluncur.
  Vas/kristal pecah bila dijatuhkan sambil bergerak; bila pencuri diam, barang rapuh diturunkan pelan.
- **Suara.** Rekaman asli (Kenney Impact Sounds, CC0, folder `assets/snd`) untuk langkah kayu/keramik dan benturan logam, kayu, kain, keramik, kaca, ditambah lapisan sintesis tipis. Gema ruangan, suara menurut bahan (logam, kayu, kain/koin, keramik), langkah kayu dan keramik, gemerincing kunci, gembok,
  suasana malam (jangkrik, kulkas, angin). Suara berarah kiri-kanan (stereo) dan teredam bila terhalang dinding, jauh, atau beda lantai.
- **Android otomatis landscape** (`sensorLandscape`, boleh terbalik kiri/kanan mengikuti sensor) lewat `Cargo.toml`.
- **Cahaya.** Warna hangat di dekat lampu dan kebiruan di tepi gelap, kurva gamma, dan sisi benda yang menghadap lampu lebih terang.

## Pembaruan: dinding setipis dinding rumah

- Dulu satu dinding = satu petak penuh 2 m, jadi antar ruangan terasa seperti terowongan dan pintu sedalam 2 m.
  Sekarang kolom dan baris peta yang berisi dinding hanya setebal **0,2 m** (`THIN`, daftar `THIN_COLS` dan `THIN_ROWS` di `main.rs`),
  sedangkan ruangan tetap 2 m per petak. Semua posisi dihitung lewat `XS` / `YS` (batas tiap kolom dan baris),
  `tile_of`, `tile_center`, `tile_size`, jadi data peta, perabot, dan tabrakan tetap berbasis petak.
- Aturan peta baru: setiap petak `#` harus berada di salah satu kolom/baris tipis (diperiksa tes `dinding_setipis_dinding_nyata`).
  Perabot tidak boleh berdiri di petak tipis (kecuali kursi di sekitar meja makan).
- Denah disesuaikan: sekat di baris lorong kedua dihapus, dinding kanan ruang bawah digeser satu petak, pintu kamar tangga
  pindah ke kolom 6, jendela kamar utama lantai 2 ke kolom 4, dan beberapa perabot digeser ke petak yang benar.
- Bot melewati daun pintu terbuka tanpa tersangkut dan menutup pintu yang menjepit mereka.

## Pembaruan: misi bergaya Lethal Company

- **Tanpa gembok dan kunci.** Pintu depan cukup dibuka dengan tombol tangan (bidik pintunya). Di luar ada halaman berpagar dan **mobil**
  pelarian; rumah terlihat dari luar dan tidak ada teleport.
- **Kuota.** Bawa harta ke dekat mobil (otomatis disetor). Mobil hanya bisa dinyalakan bila harta yang disetor mencapai kuota level
  (`quota_for`, naik tiap level). Setelah mesin menyala, kamu harus ada di dekat mobil saat ia berangkat. Panah di layar menunjuk mobil.
- **Rumah berganti tiap misi.** Level 1 memakai denah rancangan tangan; level berikutnya memakai denah acak (`plan_gen.rs`) dari benih
  yang sama di semua pemain LAN. Menang = level berikutnya (kuota naik), kalah = level yang sama; di keduanya rumah dan tuan rumah diacak ulang.
  Aturan denah acak diperiksa lewat tes (dinding tipis, semua ruangan dan perabot terjangkau, tangga punya ruang masuk-keluar).
- **Tuan rumah diacak tiap babak** (`hosts.rs`):
  - Pemburu: senapan, peka suara (seperti sebelumnya).
  - Warga: menelepon polisi begitu melihat atau mendengar maling; polisi tiba 30 detik kemudian dan berjaga (lihat di bawah), lalu ia lari ke kamar dan mengunci pintunya.
  - Nenek: mengejar dan memukul dengan sapu (3 pukulan), tapi pelupa: ingatannya cepat hilang, lalu ia bingung sebentar.
  - Bob: tidur di kasur; bila rumah berisik (ada bar kebisingan di layar) ia bangun, berlari sangat cepat berkeliling rumah, mendobrak
    pintu tertutup sampai terlempar, dan sekali tabrak pencuri tewas. Setelah lama tak ada suara ia tidur lagi.
  Tuan rumah yang dimainkan manusia memakai tombol aksi tokohnya (tembak, telepon / kunci kamar, ayun sapu, bangun).

## Pembaruan: ruang tunggu mobil, bos, polisi, dan kinerja

- **Ruang tunggu LAN di dalam van.** Setelah BUAT GAME (atau tersambung lewat GABUNG) kamu duduk di van hitam bos yang melaju malam hari.
  Geser layar / tahan klik untuk melihat sekeliling. Pembuat game menekan MULAI.
- **Telat bergabung** (game sudah berjalan): tewas, hanya menonton, lalu hidup di stage berikutnya. Kursinya tetap dimainkan bot
  sampai stage itu selesai. Semua perangkat harus memakai versi game yang sama.
- **Bos**: siluet hitam bertopi koboi dengan mata merah, duduk di balik setir van hitam pelarian.
- **Polisi** (stage tuan rumah Warga): waktu habis tidak langsung kalah. Polisi masuk dan mengejar pencuri selama 45 detik,
  bos pergi (harta tidak bisa disetor dan mobil tidak bisa dipakai), lalu kembali setelah polisi pergi.
- **Acak tiap babak**: denah (termasuk dicerminkan utara-selatan) dan tuan rumah, juga setelah kalah.
- **Perbaikan**: dinding timur yang berlubang di peta awal, celah di atas pintu depan, dan celah antara dinding dan lantai atas.
- **Kinerja**: kotak digambar per kelompok tekstur (`render.rs`), hanya yang ada dalam pandangan kamera yang digambar,
  dan cahaya diam disimpan agar tidak dihitung ulang tiap frame.

## Pembaruan: cahaya halus, Bob, dan tiga penjaga baru

- **Cahaya** (`light.rs`): dinding, lantai, dan plafon diterangi per titik sehingga gradasinya halus, bayangannya lunak, dan sudut
  ruangan sedikit lebih gelap. Lantai tidak lagi bermotif papan catur. Hasilnya disimpan; dihitung ulang hanya di sekitar lampu yang
  pecah atau pintu yang dibuka/ditutup.
- **Bob**: model sendiri (piyama bergaris, topi tidur), turun dari kasur dengan benar, lebih peka suara, dan bar kebisingannya
  turun sangat lambat.
- **Anjing**: keluar dari rumah anjing di dalam rumah, larinya cepat (lebih cepat dari pencuri), dua gigitan tewas.
- **Hantu**: hitam bermata merah. Saat muncul (sekitar 22 detik) seluruh rumah padam; menembus dinding, sentuhannya mematikan.
- **Boneka**: diam tergeletak selama dilihat; saat tidak dilihat berlari kencang dan mematahkan leher.
- Tuan rumah sekarang diacak dari 7 jenis. Semua perangkat LAN harus memakai versi yang sama.
