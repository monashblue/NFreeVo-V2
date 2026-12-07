# M1 — Coding Stripes

Status: Implementasi selesai; validasi Windows dan test suite penuh masih tertunda.

## Tujuan

Menampilkan distribusi kode di sisi kiri dokumen dan menghubungkan setiap
stripe dengan rentang teks sumber secara akurat.

## Keputusan interaksi

- Stripe berada di sisi kiri area pembaca.
- Satu lajur vertikal mewakili satu kode yang dipakai pada dokumen aktif.
- Urutan lajur mengikuti hierarki kode (induk sebelum subkode).
- Nama kode ditampilkan pada kontrol filter di atas dokumen.
- Filter kode tunggal menampilkan hanya stripe kode tersebut; Semua kode
  mengembalikan seluruh stripe.
- Klik stripe memfokuskan kode dan memilih kutipan pada dokumen.
- Stripe dan teks berada pada kontainer scroll yang sama.
- Rentang multiline menghasilkan segmen pada setiap baris yang dilalui.
- Tumpang tindih ditampilkan sebagai lajur terpisah, sementara highlight
  teks tetap menunjukkan bahwa beberapa kode melekat pada rentang yang sama.
- Dokumen tanpa coding menampilkan pesan kosong, bukan area stripe kosong.

## Kontrak data

`document_view` mengembalikan daftar `codings` dengan properti:

- `id`
- `codeId`
- `start` dan `end` (UTF-16 code units untuk frontend)
- `codeName`
- `color`
- `parentId`

Backend mengambil data tersebut dengan satu query JOIN antara `coding`
dan `code`. Konversi offset database ke UTF-16 tetap menggunakan
`OffsetMap`; tidak ada perubahan skema atau kontrak penyimpanan.

## Pemetaan visual

Frontend membangun DOM Range dari offset UTF-16 dan menggunakan
`Range.getClientRects()` untuk memperoleh posisi baris aktual. Koordinat
stripe dihitung relatif terhadap gutter yang berbagi kontainer scroll dengan
pembaca. ResizeObserver menghitung ulang posisi ketika ukuran atau
pembungkusan baris berubah.

## Kinerja

Pemecahan rentang highlight menggunakan sweep-line sehingga tidak memindai
seluruh daftar coding untuk setiap batas rentang. Locator offset node teks
menggunakan pencarian biner dengan indeks kumulatif. Rendering stripe tetap
proporsional terhadap jumlah rentang coding dan jumlah baris visual yang
disentuh rentang tersebut.

## Test plan

- Tidak ada coding.
- Satu coding.
- Beberapa kode pada rentang yang sama.
- Rentang yang beririsan dan bersarang.
- Kode induk dan subkode.
- Kode dengan warna sama.
- Dokumen panjang dan banyak coding.
- Unicode: emoji, karakter gabungan, CJK, dan teks campuran.
- Rentang multiline.
- Resize jendela dan scroll.
- Klik stripe menuju kutipan yang tepat.
- Navigasi stripe tidak mengubah jumlah atau rentang coding.

## Risiko yang perlu divalidasi

- Pengukuran DOM harus diuji di WebView2 Windows, khususnya saat zoom atau
  perubahan font sistem.
- Dataset ekstrem dengan rentang sangat banyak memerlukan pengukuran
  performa pada perangkat Windows sasaran.

## Validasi lokal pada lingkungan pengembangan

Status berikut mencerminkan pemeriksaan yang benar-benar dapat dijalankan di
lingkungan ini; bukan klaim bahwa seluruh pengujian M1 telah lulus.

- Lulus: `node app/ui/logic.test.js`.
- Lulus: pemeriksaan sintaks JavaScript (`node --check`) untuk frontend dan
  mock Tauri.
- Lulus: kompilasi sintaks Python untuk skrip UI test.
- Lulus: Playwright UI test pada Chromium 144, tema light dan dark, tanpa
  error konsol. Skenario mencakup overlap, filter, navigasi tanpa mutasi,
  Unicode combining/CJK/emoji, rentang multiline, warna kosong, resize,
  alignment DOM, dan dokumen tanpa coding.
- Lulus: parse HTML (ID unik) dan CSS.
- Lulus: uji acak pembanding algoritma interval dan locator offset.
- Lulus: benchmark helper interval pada 50.000 rentang terpisah sekitar
  242 ms di Node.js 22 pada lingkungan ini; bukan benchmark WebView2.
- Lulus: SQL JOIN stripe dieksekusi terhadap skema SQLite hasil migration.
- Belum dijalankan: `cargo test --workspace`, karena toolchain Cargo/Rust
  tidak tersedia di lingkungan ini.
- Belum dijalankan: `cargo test --workspace`, karena toolchain Cargo/Rust
  tidak tersedia di lingkungan ini.

Pengujian Rust penuh dan smoke test aplikasi melalui Tauri/WebView2 tetap
harus dijalankan pada lingkungan Windows pengembangan sebelum M1 ditutup.
