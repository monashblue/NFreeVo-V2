# Panduan install NFreeVo (Rust), tahap 1

## 1. Pasang alat (sekali saja, Windows)
1. Unduh dan jalankan `rustup-init.exe` dari https://rustup.rs. Pilih opsi 1 (default).
2. Jika diminta, pasang **Visual Studio Build Tools** dengan komponen "Desktop development with C++". Rust di Windows butuh ini untuk menautkan program. Crate `rusqlite` memakai fitur `bundled`, jadi SQLite ikut dikompilasi dan butuh kompiler C ini juga.
3. Tutup dan buka lagi terminal (PowerShell). Cek: `cargo --version`

## 2. Uji
```
cargo test
```
Kompilasi pertama mengunduh crate dan butuh beberapa menit. Semua tes harus lulus (`test result: ok`).

## 3. Build
```
cargo build --release
```
Hasilnya ada di `target\release\`. Tahap 1 hanya berisi pustaka (tanpa jendela), jadi belum ada .exe untuk dibuka.

## Isi
- `nfreevo-core`: offset Unicode, interval coding, pencarian, frekuensi kata, pembersihan teks, nama in vivo, decode TXT.
- `nfreevo-store`: file proyek `.qdaproj` (SQLite, skema sama dengan versi Python, jadi file lama terbaca), folder, dokumen, codebook, coding (termasuk in vivo, undo), anotasi, pencarian, frekuensi, kutipan.

## Belum dipindah
Impor DOCX/PDF, ekspor XLSX/DOCX, memo, dan seluruh UI.

## Tahap 2: aplikasi dengan jendela (Tauri)
Folder `app/` berisi aplikasi desktop: antarmuka HTML/JS di `app/ui`, jembatan Rust di `app/src-tauri`.
Yang sudah ada: buat/buka proyek, impor TXT, baca dengan sorotan kode, beri kode, kode in vivo (Ctrl+Shift+E), lepas kode, urungkan (Ctrl+Z), codebook dengan sub-kode, kutipan per kode, pencarian teks, tema terang dan gelap.

Langkah (sekali saja):
1. Pastikan `cargo test` di folder repo masih lulus (ada tes baru untuk konversi offset).
2. Pasang alat Tauri: `cargo install tauri-cli --version "^2" --locked` (lama, beberapa menit).
3. WebView2: sudah ada di Windows 11. Di Windows 10, pasang "WebView2 Runtime" dari Microsoft.

Menjalankan:
```
cd app\src-tauri
cargo tauri dev
```
Kompilasi pertama lama karena Tauri ikut dikompilasi. Jendela NFreeVo akan terbuka.

Membuat installer (terpasang per pengguna di AppData, tanpa hak admin):
```
cd app\src-tauri
cargo tauri build
```
Hasil: `app\src-tauri\target\release\bundle\nsis\NFreeVo_0.9.0_x64-setup.exe`. Karena belum ditandatangani, Windows SmartScreen akan memberi peringatan; klik "More info" lalu "Run anyway".

Catatan teknis:
- Seleksi teks di JS memakai offset UTF-16, database memakai code point. Konversinya ada di `nfreevo-store/src/view.rs` dan sudah punya tes dengan emoji.
- File proyek terkunci selama dibuka (`.qdaproj.lock`). Kalau aplikasi tertutup paksa, hapus file lock itu secara manual.
- Ikon di `app/src-tauri/icons/icon.ico` adalah ikon sementara buatan saya. Ganti dengan ikonmu lewat `cargo tauri icon gambar.png`.

## Jika `cargo test` gagal
Salin pesan error lengkapnya dan kirim ke saya. Bagian `nfreevo-store` belum pernah dikompilasi (lihat catatan di bawah).

## Status verifikasi
- `nfreevo-core` dan `nfreevo-store` (tahap 1): `cargo test` lulus di komputermu.
- `nfreevo-store/src/view.rs` dan `tests/view.rs`: baru, belum dikompilasi siapa pun. Jalankan `cargo test` lagi.
- `app/ui` (HTML/JS): diuji di Chromium dengan backend tiruan (buat proyek, impor, in vivo lewat keyboard, beri kode, urungkan, pesan error, kutipan, pencarian, offset dengan emoji, tema gelap), tanpa error di konsol. Logika murni `logic.js` punya tes sendiri.
- `app/src-tauri` (Rust): belum dikompilasi, karena Tauri tidak bisa diunduh di lingkungan saya. Jembatan Rust dan konfigurasi Tauri belum pernah dijalankan, jadi kirim pesan error kalau `cargo tauri dev` gagal.

## Tahap 3, bagian 1: folder dan kelola kode
Yang baru: folder (buat, ubah nama, pindah, hapus), pindah dokumen ke folder, kode (ubah nama dan warna, pindah, hapus). Hapus selalu menampilkan dampak dulu, lalu membuat backup `<proyek>.qdaproj.<waktu>.bak` di folder yang sama sebelum menghapus. Backup tidak dihapus otomatis.
- Hapus kode ikut menghapus sub-kode dan pemberian kodenya. Teks dokumen tidak berubah.
- Hapus folder hanya boleh jika tanpa subfolder. Dokumennya pindah ke akar proyek.
- Setelah hapus kode, riwayat Ctrl+Z dikosongkan (riwayat lama bisa menyebut kode yang sudah tidak ada).

Uji:
```
cargo test                      (di folder proyek, ada tes baru: crates/nfreevo-store/tests/manage.rs)
node app/ui/logic.test.js
python app/tests/ui_test.py     (butuh playwright dan chromium, memakai backend tiruan)
```
Status verifikasi tahap 3 bagian 1: `ui_test.py` dan `logic.test.js` lulus di lingkungan saya. Kode Rust baru (`codebook.rs`, `folders.rs`, `view.rs`, `coding.rs`, `tests/manage.rs`, `app/src-tauri/src/main.rs`) belum dikompilasi di lingkungan saya (tidak ada Rust). Satu error kompilasi sudah diperbaiki setelah laporanmu (`conn.path()` bertipe `&str`).

## Tahap 3, bagian 2: anotasi dan frekuensi kata
- Anotasi: blok teks, klik "Beri anotasi". Daftar anotasi dokumen yang terbuka ada di panel kanan (klik untuk melompat ke teksnya, Ubah, Hapus). Anotasi belum digarisbawahi di teks, hanya muncul di daftar. Hapus anotasi menampilkan konfirmasi dan membuat backup `.bak` lebih dulu.
- Frekuensi kata: panel "Frekuensi kata" di kiri (dilipat, dihitung hanya saat dibuka). Menampilkan 30 kata teratas dokumen yang terbuka. Klik kata untuk mencarinya, klik "Abaikan" untuk menjadikannya stopword.
- Stopword kustom berlaku untuk seluruh proyek, disimpan huruf kecil. Tambah beberapa sekaligus dengan spasi, koma, atau titik koma. Klik stopword (tanda x) untuk menghapusnya.

Tes baru: `crates/nfreevo-store/tests/notes.rs` (jalan lewat `cargo test`), dan `python app/tests/ui_test.py` kini mencakup anotasi dan frekuensi.
Status verifikasi: `ui_test.py` lulus di lingkungan saya. Rust baru (`analysis.rs`, `view.rs`, `tests/notes.rs`, `main.rs`) belum dikompilasi di lingkungan saya.

## Tahap 3, bagian 3: properti, peringatan cloud, backup
- Tombol "Properti" di atas: ubah judul, peneliti, deskripsi. Dialog juga menunjukkan waktu dibuat dan diubah (UTC) serta jumlah backup.
- Peringatan cloud: muncul bila nama folder proyek diawali OneDrive, Dropbox, iCloud, Google Drive, atau sama dengan Box atau Syncthing. Ini tebakan dari nama folder, bukan deteksi pasti. Google Drive yang dipasang sebagai huruf drive (mis. `G:\`) tidak terdeteksi. Peringatan bisa ditutup, dan muncul lagi saat proyek lain dibuka.
- Backup otomatis berjalan sebelum hapus kode, hapus folder, dan hapus anotasi. Backup berada di folder proyek dengan nama `<proyek>.qdaproj.<waktu>.bak`. Hanya 20 yang terbaru disimpan, yang lebih lama dihapus otomatis. Berkas `.bak` yang namanya tidak mengikuti pola itu tidak disentuh.

Tes baru: `crates/nfreevo-store/tests/project.rs`. `python app/tests/ui_test.py` kini mencakup properti dan peringatan cloud.
Status verifikasi: `ui_test.py` lulus di lingkungan saya. Rust baru (`db.rs`, `project.rs`, `view.rs`, `main.rs`, `tests/project.rs`) belum dikompilasi di lingkungan saya.

## Tahap 3, bagian 4: ikon dan installer otomatis
- Ikon baru: `app/src-tauri/icons/icon.ico` dan `icon.png` (1024 px). Ini rancangan saya (tiga baris teks, satu baris tersorot). Untuk ikon sendiri: `cargo tauri icon gambar.png` di `app\src-tauri`.
- Workflow `.github/workflows/build-rust-installer.yml` menjalankan tes, membangun installer NSIS (per pengguna, AppData), menyimpannya sebagai artifact, dan pada tag `v*` menempelkannya ke Releases.

Pemasangan di repo (sekali): repo ini berdiri sendiri, folder `.github` sudah di akar. Cukup `git push`, lalu beri tag.
4. Rilis: `git tag v0.9.0` lalu `git push origin v0.9.0`. Tanpa rilis, jalankan manual dari tab Actions (Run workflow) dan ambil installer dari Artifacts.

Catatan:
- Nomor di nama installer diambil dari `version` di `app/src-tauri/tauri.conf.json`, bukan dari nama tag. Samakan keduanya sebelum membuat tag.
- Installer belum ditandatangani, jadi SmartScreen tetap memberi peringatan.
- Status verifikasi: file workflow lolos pemeriksaan sintaks YAML di lingkungan saya, tapi belum pernah dijalankan di GitHub. Langkah `cargo install tauri-cli` memakan beberapa menit di tiap run.

## Tahap 4, bagian 1: impor DOCX dan ekspor CSV
- Tombol "Impor TXT/DOCX": DOCX dibaca per paragraf (tab dan baris baru dipertahankan, teks yang dihapus dan field diabaikan). Isi tabel muncul satu sel per baris. Gambar, header/footer, dan catatan kaki tidak ikut. PDF ditolak dengan pesan jelas, belum didukung.
- Panel kode: "Ekspor codebook (CSV)" dan "Ekspor kutipan (CSV)". Kutipan hanya untuk kode yang sedang dipilih, atau semua kode bila tidak ada yang dipilih. Offset dihitung dari 0 dalam karakter (code point).
- CSV memakai UTF-8 dengan BOM agar Excel membaca huruf dengan benar. Sel yang diawali = + - @ diberi apostrof di depan supaya tidak dijalankan sebagai rumus.

Uji:
```
cargo test                      (crate baru: zip. Tes baru: tests/import_export.rs)
python app/tests/ui_test.py
```
Status verifikasi: `docxtext.rs` dan `csvout.rs` (6 tes) lulus di lingkungan saya, dan parser DOCX saya coba pada berkas DOCX asli buatan python-docx. UI test lulus. `import.rs`, `export.rs`, `view.rs`, `main.rs`, dan `tests/import_export.rs` belum dikompilasi di lingkungan saya. Yang paling mungkin bermasalah: API crate `zip` (versi 2).


## Tahap 4 bagian 2 dan Tahap 5
- Memo (dokumen atau kode), impor PDF teks digital (crate `pdf-extract`), ekspor XLSX dan DOCX (ditulis sendiri di `ooxml.rs`, tanpa crate tambahan).
- Kasus dan atribut (migrasi `002_cases.sql`; file proyek lama terbuka dan dimigrasi, ada tesnya), matriks kode x dokumen, query gabungan, pohon kata.
- Status verifikasi menurut pengguna: `cargo test` lulus tanpa error pada tahap 5c.

## Tahap 6: penutup
- Tes ujung ke ujung: `crates/nfreevo-store/tests/e2e.rs` (impor TXT dan DOCX, in vivo, kode, memo, query, matriks, ekspor, tutup lalu buka lagi, dan kunci proyek).
- Audit UI otomatis (Chromium, terang dan gelap): semua tombol dan kolom punya nama, 60 kali Tab tanpa kehilangan cincin fokus, tidak ada teks yang kontrasnya di bawah WCAG AA, Escape menutup dialog, tanpa error konsol. Perbaikan: judul "NFreeVo" kini `h1`.
- Panduan pengguna: `PANDUAN_PENGGUNA.md`.
- Status verifikasi: audit UI, `ui_test.py`, dan tes inti std-only lulus di lingkungan saya. `tests/e2e.rs` baru ditulis dan belum dikompilasi: jalankan `cargo test`.

## Rilis installer
1. Samakan `version` di `app/src-tauri/tauri.conf.json` dan `app/src-tauri/Cargo.toml` dengan nomor tag.
2. `git add .`, `git commit -m "Rilis 0.9.0"`, `git push`.
3. `git tag v0.9.0` lalu `git push origin v0.9.0`. Workflow membangun `NFreeVo_<versi>_x64-setup.exe` dan menempelkannya ke Releases.
4. Pasang installer di komputer bersih (bukan komputer pengembangan), buat proyek, impor, beri kode, tutup, buka lagi. Workflow belum pernah dijalankan di GitHub, jadi lihat log bila gagal.
5. Installer belum ditandatangani: SmartScreen akan memberi peringatan ("More info", lalu "Run anyway"). Penandatanganan butuh sertifikat berbayar.
