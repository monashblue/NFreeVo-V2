# NFreeVo

Aplikasi desktop Windows untuk analisis data kualitatif yang berjalan sepenuhnya offline. Anda mengimpor wawancara, catatan lapangan, atau dokumen lain, memberi kode pada bagian teks, lalu menelusuri pola kode itu. Proyek disimpan sebagai satu berkas SQLite (`.qdaproj`) di komputer Anda, tanpa akun dan tanpa server.

**Versi:** 0.9.0 (kandidat rilis) · **Platform:** Windows 10/11, 64-bit · **Antarmuka:** Bahasa Indonesia

> **Status rilis.** Installer berhasil dibangun, tetapi belum diuji lewat instalasi bersih, upgrade, reinstall, atau uninstall. Suite tes UI/E2E dan fixture proyek lama tidak ikut dalam paket ini, sehingga kompatibilitas proyek lama dan pemulihan cadangan belum terbukti ujung ke ujung. Rincian ada di [Status dan batasan](#status-dan-batasan).

## Fitur

**Dokumen dan coding**
- Impor TXT, DOCX, dan PDF yang punya lapisan teks (hasil pindai tidak dibaca). Teks disalin ke proyek dan dikunci, supaya posisi kode tidak bergeser.
- Coding hierarkis dengan sub-kode, kode in vivo (`Ctrl+Shift+E`), lepas kode, dan urungkan (`Ctrl+Z`).
- Coding Stripes: lajur warna di sisi kiri dokumen, satu lajur per kode, dengan filter per kode. Klik lajur untuk melompat ke kutipan.
- Panel konteks kutipan: teks sekitar, sumber dokumen, kasus, semua kode, anotasi, dan memo pada rentang yang sama.
- Anotasi, memo, folder, kasus beserta atributnya, dan kategori untuk mengelompokkan kasus atau dokumen.
- Riwayat penelitian: catatan perubahan yang tidak dapat diubah atau dihapus dari aplikasi.
- Pencarian teks, frekuensi kata, dan stopword kustom per proyek.

**Analisis**
- Matriks kode × dokumen dan Framework Matrix (kasus × kode, dengan ringkasan per sel).
- Query lanjutan dengan operator DAN, ATAU, KECUALI, dan DEKAT, bisa disimpan dan dijalankan ulang.
- Perbandingan jumlah rujukan menurut kasus, dokumen, atau nilai atribut.
- Pola kode (kode yang muncul di dokumen yang sama) dengan grafik batang jumlah rujukan.
- Pohon kata.

Semua angka adalah jumlah rujukan coding. Angka itu bukan ukuran signifikansi atau kekuatan hubungan antarkode, jadi tafsirkan bersama konteks kutipan dan desain penelitian Anda.

**Ekspor**
- Codebook dan kutipan ke CSV dan XLSX, kutipan juga ke DOCX. Matriks ke CSV dan XLSX.
- CSV memakai UTF-8 dengan BOM agar terbaca benar di Excel. Sel yang diawali `=`, `+`, `-`, atau `@` diberi apostrof supaya tidak dijalankan sebagai rumus.

## Memasang

1. Ambil `NFreeVo_0.9.0_x64-setup.exe` (3,37 MiB) dari halaman Releases repositori ini, atau bangun sendiri (lihat di bawah).
2. Jalankan installer. Pemasangan per pengguna di folder AppData dan tidak memerlukan hak administrator.
3. Installer belum ditandatangani, jadi Windows SmartScreen akan memberi peringatan. Klik **More info**, lalu **Run anyway**.
4. Windows 11 sudah membawa WebView2. Di Windows 10, pasang "WebView2 Runtime" dari Microsoft bila aplikasi tidak mau terbuka.

Mulai dari [`PANDUAN_PENGGUNA.md`](PANDUAN_PENGGUNA.md) untuk alur kerja dasar.

## Membangun dari sumber

Prasyarat, sekali saja:
- Rust lewat `rustup-init.exe` dari https://rustup.rs (opsi default).
- Visual Studio Build Tools dengan komponen "Desktop development with C++". SQLite dikompilasi bersama aplikasi (`rusqlite` dengan fitur `bundled`), jadi kompiler C diperlukan.
- Tauri CLI: `cargo install tauri-cli --version "^2" --locked` (memakan beberapa menit).

```powershell
# Tes inti dan penyimpanan
cargo test --workspace

# Jalankan aplikasi dalam mode pengembangan
cd app\src-tauri
cargo tauri dev

# Bangun installer NSIS
cargo tauri build
```

Hasil build ada di `app\src-tauri\target\release\bundle\nsis\NFreeVo_0.9.0_x64-setup.exe`. Kompilasi pertama lama karena Tauri ikut dikompilasi.

### Rilis lewat GitHub Actions

Workflow [`build-rust-installer.yml`](.github/workflows/build-rust-installer.yml) membangun installer pada tag `v*`, atau manual dari tab Actions, lalu menempelkannya ke Releases.

1. Samakan `version` di `app/src-tauri/tauri.conf.json` dan `app/src-tauri/Cargo.toml` dengan nomor tag. Nama installer diambil dari berkas itu, bukan dari nama tag.
2. `git tag v0.9.0` lalu `git push origin v0.9.0`.

Catatan: workflow juga menjalankan `node app/ui/logic.test.js`, sedangkan berkas itu tidak ada dalam paket ini. Pulihkan berkas tersebut atau hapus langkahnya sebelum menjalankan workflow. Workflow ini belum pernah dijalankan di GitHub.

## Struktur repositori

| Jalur | Isi |
|---|---|
| `crates/nfreevo-core` | Offset Unicode, interval coding, pencarian, frekuensi kata, normalisasi teks, pembaca DOCX/PDF/TXT, pembuat CSV dan OOXML |
| `crates/nfreevo-store` | Berkas proyek SQLite, migrasi skema (`migrations/001` sampai `006`), layanan coding, kasus, kategori, query, analisis, riwayat, impor, dan ekspor |
| `app/src-tauri` | Cangkang desktop Tauri 2 dan jembatan perintah ke Rust |
| `app/ui` | Antarmuka HTML, CSS, dan JavaScript tanpa framework |
| `tools/verify_upgrade_v5.py` | Uji migrasi skema v4 ke v5 pada salinan proyek |
| `docs/` | Spesifikasi dan status per milestone (M0 sampai M7), desain, dan NRD |

Seleksi teks di antarmuka memakai offset UTF-16, sedangkan basis data memakai code point. Konversinya ada di `nfreevo-store/src/view.rs`.

## Data dan keamanan

- Berkas `.qdaproj` adalah satu-satunya berkas data. Salin ke tempat lain secara berkala.
- Hindari menyimpan proyek di folder OneDrive, Dropbox, iCloud, atau Google Drive. Sinkronisasi bisa merusak berkas yang sedang terbuka. Aplikasi memberi peringatan berdasarkan nama folder, tetapi itu tebakan, bukan deteksi pasti (drive yang dipasang sebagai huruf, misalnya `G:\`, tidak terdeteksi).
- Sebelum menghapus kode, folder, kategori, atau anotasi, aplikasi membuat cadangan `nama.qdaproj.<waktu>.bak` di folder yang sama. Hanya 20 yang terbaru disimpan.
- Selama proyek terbuka ada berkas `nama.qdaproj.lock`. Jika aplikasi tertutup paksa dan proyek menolak dibuka, pastikan tidak ada jendela NFreeVo lain, lalu hapus berkas `.lock`.
- Skema saat ini bernomor 6. Proyek NFreeVo skema 1 sampai 5 dinaikkan otomatis, dengan cadangan lebih dulu.
- Pemulihan cadangan dilakukan manual: tutup aplikasi, salin `.qdaproj.<waktu>.bak` ke berkas baru berakhiran `.qdaproj` (jangan menimpa proyek asli), lalu buka salinan itu.
- Kode sumber tidak memuat klien HTTP atau pemanggilan jaringan (pemeriksaan dengan pencarian kode, bukan analisis lalu lintas jaringan). Kebijakan keamanan konten (CSP) membatasi sumber ke aplikasi sendiri dan IPC Tauri, dan jendela utama hanya diberi izin `core:default` dan `dialog:default`. Ini hasil pemeriksaan konfigurasi, bukan audit keamanan formal.

## Status dan batasan

Hasil pemeriksaan pada paket ini (`docs/M7_STABILIZATION_RELEASE.md`):

| Area | Hasil |
|---|---|
| `cargo test --workspace` | Lulus, 55 tes `nfreevo-core`. Folder tes `nfreevo-store` tidak ada dalam paket ini. |
| Tes UI dan E2E | Tidak dapat dijalankan. `logic.test.js`, `app/tests/ui_test.py`, dan E2E tidak disertakan. |
| `cargo clippy` | Lulus dengan peringatan lama pada manifest workspace, `framework.rs`, dan `view.rs`. |
| `cargo fmt --check` | Menemukan perbedaan format di banyak berkas. Belum diformat massal. |
| Installer | Berhasil dibangun. Belum diuji pasang, upgrade, atau uninstall. |
| Performa | Dataset besar dan beban analisis belum diuji. Dokumen berukuran puluhan megabita belum diukur. |

Batasan fungsi yang tercatat:
- Dukungan membuka proyek dari versi Python v0.9.0 belum dinyatakan teruji, karena fixture proyek lama tidak tersedia.
- Impor DOCX membaca paragraf dan isi tabel. Gambar, header/footer, dan catatan kaki tidak ikut.
- Anotasi muncul di daftar panel kanan, belum digarisbawahi di teks.
- Riwayat tidak mencatat perubahan properti proyek, folder, definisi atribut kasus, dan stopword. Riwayat hanya catatan, tidak bisa membatalkan atau memulihkan perubahan.
- Integrasi filter kategori ke query gabungan, matriks, dan ekspor belum dikerjakan. Filter kategori tersedia lewat dialog Lihat dan Framework Matrix.
- Ikon aplikasi bersifat sementara. Ganti dengan `cargo tauri icon gambar.png` di `app\src-tauri`.

Daftar yang masih harus selesai sebelum rilis stabil: pulihkan suite tes store, UI, dan E2E; uji proyek lama dan proyek rusak; uji backup dan restore; uji install bersih, upgrade, reinstall, dan uninstall; ukur performa pada dataset besar; tinjau lisensi dan notices dependensi.

## Dokumentasi

- [`PANDUAN_PENGGUNA.md`](PANDUAN_PENGGUNA.md): cara memakai aplikasi
- [`PANDUAN_INSTALL.md`](PANDUAN_INSTALL.md): pasang alat, uji, dan bangun installer
- [`docs/RELEASE_NOTES_0.9.0.md`](docs/RELEASE_NOTES_0.9.0.md): catatan kandidat rilis
- [`docs/M7_STABILIZATION_RELEASE.md`](docs/M7_STABILIZATION_RELEASE.md): status stabilisasi dan daftar sebelum rilis
- [`docs/M1_CODING_STRIPES.md`](docs/M1_CODING_STRIPES.md), [`M2_CODING_CONTEXT_HISTORY.md`](docs/M2_CODING_CONTEXT_HISTORY.md), [`M3_CLASSIFICATION.md`](docs/M3_CLASSIFICATION.md), [`M4_FRAMEWORK_MATRIX.md`](docs/M4_FRAMEWORK_MATRIX.md), [`M5_ADVANCED_ANALYSIS.md`](docs/M5_ADVANCED_ANALYSIS.md), [`M6_VISUALIZATION.md`](docs/M6_VISUALIZATION.md): spesifikasi per fitur

## Lisensi

[LISENSI BELUM DITENTUKAN: tambahkan berkas `LICENSE` dan isi bagian ini.] Paket ini tidak menyertakan berkas lisensi, dan tinjauan lisensi dependensi masih ada di daftar sebelum rilis.
