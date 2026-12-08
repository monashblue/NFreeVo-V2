# M4 Framework Matrix

Status: selesai dikompilasi dan diuji di Windows (termasuk shell Tauri `app/src-tauri/src/main.rs` dan pengukuran langsung di WebView2).

## Spesifikasi (M4.1)

- Baris: kasus. Satu baris tambahan `(Tanpa kasus)` memuat dokumen yang belum masuk kasus.
- Kolom: kode yang dipilih pengguna. Opsi "sertakan sub-kode" membuat kolom induk memuat kutipan semua turunannya.
- Isi sel: daftar kutipan asli dari semua dokumen milik kasus itu. Sel satu kasus dan satu kode dapat berisi banyak kutipan.
- Filter: pilihan kode, pilihan kasus (kosong berarti semua), kategori kasus (termasuk subkategori), baris tanpa kasus.
- Urutan baris: nama kasus, atau jumlah kutipan terbanyak. Baris `(Tanpa kasus)` selalu di akhir.
- Filter kasus atau kategori aktif: baris `(Tanpa kasus)` disembunyikan, karena filter itu hanya menyebut kasus.

## Status sel (M4.4)

| Status | Arti | Tampilan |
|---|---|---|
| `noDocuments` | Kasus belum punya dokumen | teks "tanpa dok." |
| `empty` | Ada dokumen, tidak ada kutipan | angka 0, tombol nonaktif |
| `filled` | Ada kutipan | angka, klik untuk daftar kutipan |

Klik kutipan di daftar membuka dokumen sumber pada rentang yang dikodekan.

## Query dan agregasi (M4.2)

Satu query mengambil semua coding dari kode yang dipilih, digabung ke dokumen dan `case_document`. `case_document` berkunci pada `document_id`, jadi satu dokumen hanya punya satu kasus dan join tidak menggandakan kutipan. Teks kutipan diambil dengan `substr` pada isi dokumen, lalu panjangnya dicocokkan dengan `end - start`. Rentang yang tidak cocok menghentikan perhitungan dengan pesan galat, tidak dilewati diam-diam.

Satu coding bisa muncul di dua kolom hanya jika induk dan turunannya sama-sama dipilih dengan sub-kode aktif. Kolom `Total` menghitung coding unik per baris, sehingga bisa lebih kecil dari jumlah angka di sel.

## Ekspor (M4.5)

CSV dan XLSX: kolom `Kasus`, `Dokumen`, satu kolom per kode, `Total kutipan`. Isi sel berupa kutipan, masing-masing diikuti `[nama dokumen, karakter mulai-selesai]`, dipisah baris baru. Sel tanpa dokumen berisi `[tanpa dokumen]`. Setelah satu baris kosong, filter yang berlaku ditulis sebagai catatan. Pembela rumus CSV dan batas 32.767 karakter per sel XLSX memakai kode yang sudah ada. Ekspor memakai permintaan yang sama dengan tabel di layar.

## File yang berubah

Baru: `crates/nfreevo-store/src/framework.rs`, `crates/nfreevo-store/tests/framework.rs`, `app/ui/framework.js`, `app/tests/e2e_tauri.mjs`, `docs/M4_FRAMEWORK_MATRIX.md`.
Diubah: `store/src/lib.rs`, `store/src/view.rs`, `store/src/export.rs` (tambahan di akhir), `app/src-tauri/src/main.rs` (tiga perintah: `framework`, `framework_cell`, `export_framework`), `app/ui/index.html`, `app/ui/analysis.js` (satu nama tab), `app/ui/style.css`, `app/tests/mock_tauri.js`, `app/tests/ui_test.py`, `app/tests/perf_framework.py`, `tools/verify_upgrade_v5.py`, `README.md`, `PANDUAN_PENGGUNA.md`.
Tidak ada perubahan pada migration 001 sampai 005 dan tidak ada dependency baru. Format proyek tidak berubah.

## Tes (M4.6)

`cargo test --workspace`: **143 lulus, 0 gagal** (54 tes `nfreevo-core` + 89 tes `nfreevo-store`, termasuk 9 tes `framework.rs` beserta tes baru `cell_detail_handles_subcodes_utf16_emoji_summaries_and_unassigned_row`, 5 tes `m4_followup.rs` termasuk `a_version_4_project_keeps_its_history_ids_on_upgrade`, dan 7 tes M3 `classification.rs`). `cargo tauri dev` dan `cargo tauri build --no-bundle` di Windows berhasil tanpa galat kompilasi. `node app/ui/logic.test.js`, `python app/tests/ui_test.py` (light dan dark, termasuk navigasi keyboard pada matriks ber-windowing 253 baris), dan `node app/tests/e2e_tauri.mjs` (aplikasi Tauri nyata di WebView2) seluruhnya lulus tanpa galat konsol.

Kasus yang diuji: kasus tanpa dokumen, kasus dengan beberapa dokumen, kode tanpa kutipan, banyak kutipan dalam satu sel, kutipan yang sama di dua kode, sub-kode (`framework` dan `framework_cell`), filter kasus, filter kategori, urutan, permintaan salah, offset UTF-16 dengan emoji (`framework_cell`), sel pada baris `(Tanpa kasus)`, kecocokan CSV dan XLSX dengan matriks, formula dan tanda kutip di CSV, navigasi keyboard melintasi batas windowing, alur nyata aplikasi tanpa mock backend, dan matriks 300 kasus x 40 kode (301 baris, selesai di bawah batas 5 detik yang dipasang di tes).

## Keterbatasan

- **Windowing dan performa render (status: selesai diukur di WebView2 Windows & navigasi keyboard diperbaiki)**:
  - Matriks sampai 200 baris dirender penuh; matriks lebih besar memakai windowing dengan tinggi baris tetap dan baris pengisi (`spacer`).
  - Perbandingan acuan Chromium (data mock) dengan WebView2 Windows nyata:
    - Acuan Chromium sebelumnya (payload lama ~41 MB, catatan awal M4): 1000 x 60 CPU 1x tabel pertama 38 ms, lompat gulir rata-rata 59 ms, 2.614 node DOM; CPU 6x: 189 ms dan 315 ms; tanpa windowing: 2.355 ms dan 124.133 node DOM.
    - Acuan Chromium terbaru (`python app/tests/perf_framework.py`, payload baru 3,3 MB, setelah perbaikan navigasi keyboard): CPU 1x tabel pertama **161 ms**, lompat gulir rata-rata **68 ms** (terlama **84 ms**), **2.614 node DOM**; CPU 4x: **371 ms**, rata-rata **296 ms** (terlama **464 ms**); CPU 6x: **417 ms**, rata-rata **454 ms** (terlama **674 ms**).
    - WebView2 Windows nyata pada data sungguhan SAGITA (1 baris `(Tanpa kasus)` x 45 kode = 48 kolom, tidak perlu gulir karena `maxScroll = 0`): tabel pertama **137,4 ms**, **147 node DOM**, klik sel lancar, 0 galat.
    - WebView2 Windows nyata pada data sintetis 1000 kasus x 60 kode (1.001 baris x 63 kolom, ~90.000 coding di SQLite, termasuk query Rust + IPC Tauri + render): tabel pertama **555,9 ms**, lompat gulir rata-rata **66,4 ms** (terlama **111,3 ms**), **21 baris** / **2.614 node DOM**, 0 galat.
  - Navigasi keyboard pada tabel ber-windowing (diperbaiki): tombol `ArrowUp`, `ArrowDown`, `PageUp`, `PageDown`, `Home`, `End`, `Ctrl+Home`, `Ctrl+End`, `ArrowLeft`, dan `ArrowRight` pada tabel menggulir area tampil secara sinkron di bawah header lengket, merender baris target ke DOM, dan memindahkan fokus ke sel atau header baris di seluruh baris `0..n-1` (termasuk baris `tanpa dok.` dan `(Tanpa kasus)`), sementara `Tab` tetap keluar dari grid menuju panel rincian. Pembaca layar dibantu `aria-rowcount` dan `aria-rowindex`.
- **Ukuran data dari backend (status: selesai dikurangi)**:
  - Perintah `framework` sekarang hanya mengirim `state`, `count`, dan `hasSummary` per sel (`framework_overview` di `crates/nfreevo-store/src/framework.rs`), sehingga JSON sintetis 1000 kasus x 60 kode turun dari ~41 MB menjadi **3,3 MB**.
  - Saat sel diklik, perintah baru `framework_cell` mengambil daftar kutipan lengkap dan isi ringkasan untuk satu sel saja (termasuk sub-kode bila aktif, offset UTF-16 dengan emoji, serta baris `(Tanpa kasus)`). Ekspor CSV dan XLSX tetap memakai permintaan yang sama dan memuat isi kutipan lengkap lewat `framework_matrix`.
- **Ringkasan sel**: hanya ada untuk kasus nyata. Baris `(Tanpa kasus)` tidak bisa diberi ringkasan. Menghapus kode atau kasus ikut menghapus ringkasannya (`ON DELETE CASCADE`), dan tercatat di Riwayat hanya sebagai peristiwa kode atau kasus yang dihapus, bukan isi ringkasan.
- **Kolom**: berupa kode saja. Kategori sebagai kolom belum didukung; kategori dipakai sebagai filter baris.
- **Pengujian alur nyata tanpa mock (status: selesai ditambahkan)**:
  - Selain `app/tests/ui_test.py` (mock Tauri), kini tersedia uji end-to-end nyata `node app/tests/e2e_tauri.mjs` yang menggerakkan biner `nfreevo-app.exe` di WebView2 Windows terhadap perintah Rust/SQLite asli, serta skenario uji manual tertulis di bawah.

## Status empat pekerjaan lanjutan

1. **Reduksi payload perintah `framework` dan pemuatan kutipan per sel**: selesai.
2. **Uji `cargo test --workspace`, tambah tes `framework_cell`, dan kompilasi shell Tauri di Windows**: selesai (143 tes Rust lulus; `cargo tauri dev` dan `cargo tauri build --no-bundle` kompilasi bersih tanpa galat).
3. **Uji upgrade v5 pada proyek SAGITA asli (memakai salinan)**: selesai. Berkas `SAGITA.qdaproj` asli sudah berada pada skema v5, sehingga pengujian upgrade dilakukan pada salinan berkas cadangan v4 (`SAGITA.qdaproj.1796690070-274939100.bak`: 4 dokumen, 45 kode, 65 coding, 0 kasus, 1 baris riwayat). `tools/verify_upgrade_v5.py` awalnya gagal karena mengasumsikan `research_case` tidak kosong dan `min(id)` pada `code` tidak punya sub-kode; setelah diperbaiki, seluruh pemeriksaan lulus. Uji alur nyata `upgrade_project` di `nfreevo-app.exe` menghasilkan `.bak` valid berversi 4 (`integrity_check = ok`), mempertahankan 1 baris riwayat sebelum dan sesudah (`id = 1`, `history.start`), serta membuka tab Riwayat dan Framework Matrix (1 baris `(Tanpa kasus)`, 48 kolom, 32 sel terisi) tanpa galat konsol.
4. **Pengukuran WebView2, perbaikan navigasi keyboard windowing, uji alur nyata, dan pembaruan dokumen**: selesai.

## Skenario uji manual tertulis (aplikasi nyata & navigasi keyboard)

1. **Alur nyata aplikasi (tanpa mock)**:
   - Jalankan `cargo tauri dev` di `app/` (atau buka `nfreevo-app.exe`).
   - Buat proyek baru atau buka salinan proyek v4; pastikan banner pembaruan muncul beserta jalur berkas `.bak`, lalu cek berkas `.bak` dapat dibuka dan berversi 4.
   - Impor dokumen berisi emoji, buat kode induk dan sub-kode, beri coding di pembaca, buat kasus, dan kaitkan dokumen ke kasus.
   - Buka **Riwayat**: pastikan daftar peristiwa tampil tanpa galat dan tombol navigasi kutipan melompat ke rentang teks yang benar.
   - Buka **Analisis -> Framework Matrix**, centang kode dan `Sertakan sub-kode`, klik **Tampilkan**, klik sel terisi, tulis dan simpan ringkasan (pastikan garis bawah tebal `.has-sum` muncul), lalu klik **Ekspor CSV** dan **Ekspor XLSX** dan pastikan isi kutipan lengkap serta `[Ringkasan]` tercatat.
2. **Navigasi keyboard pada tabel ber-windowing (>200 baris)**:
   - Buka proyek dengan lebih dari 200 kasus (misalnya `synthetic_1000x60.qdaproj` atau hasil seed 250+ kasus), tampilkan Framework Matrix.
   - Fokuskan sel pertama pada baris ke-1 (`data-r="0"`), tekan `PageDown` dan `ArrowDown` berulang kali melewati batas render awal (~21 baris) dan pastikan tabel menggulir otomatis di bawah header lengket serta fokus tetap berada di baris target.
   - Tekan `Ctrl+End` untuk melompat langsung ke baris terakhir (`(Tanpa kasus)` atau kasus terakhir), tekan `ArrowUp` untuk naik satu baris, lalu tekan `Enter` pada sel berangka untuk memuat daftar kutipan di panel rincian; tekan `Ctrl+Home` untuk kembali ke baris pertama.

## Tindak lanjut: Riwayat kategori dan ringkasan sel (migration 005, SCHEMA_VERSION 5)

Disetujui pengguna pada 2026-12-08.

- `history_event` dibuat ulang karena CHECK pada `object_type` tidak bisa diperlebar di tempat. Semua baris disalin dengan id yang sama, indeks dan dua trigger append-only dipasang lagi, dan migration 003 tidak diubah. Tes `a_version_4_project_keeps_its_history_ids_on_upgrade` membandingkan isi riwayat sebelum dan sesudah upgrade. Proyek lama dicadangkan lebih dulu oleh `upgrade_project`.
- Peristiwa baru: `category.create`, `category.update`, `category.delete`, `category.assign`, `category.unassign`, dan `case.summary`. Semuanya ditulis trigger dalam transaksi yang sama dengan perubahannya.
- Hapus berantai (kategori atau kasus yang dihapus) tidak menulis peristiwa `unassign` per relasi, karena peristiwa hapus objek induk sudah mencatatnya.
- `set_case_categories` dan `set_document_categories` sekarang hanya menghapus keanggotaan yang benar-benar dilepas. Menyimpan daftar yang sama tidak menulis peristiwa apa pun.
- Tabel `framework_summary(case_id, code_id, body)`, satu ringkasan per sel, maksimal 5000 karakter, teks kosong menghapusnya. Ringkasan tampil di atas kutipan dan tidak pernah menggantikannya. Ekspor menulisnya sebagai `[Ringkasan] ...` sebelum kutipan. Isi ringkasan tidak disalin ke Riwayat.
- Antarmuka: klik sel (juga sel 0 pada kasus nyata) untuk menulis ringkasan. Sel berringkasan bergaris bawah tebal. Filter jenis objek "Kategori" ditambahkan di Riwayat.

## Pengujian upgrade ke v5

`python tools/verify_upgrade_v5.py` membangun proyek v4 sintetis bentuk SAGITA (30 dokumen berisi emoji, 8 kasus, kode, kategori, 71 peristiwa riwayat), menerapkan migration 005 dengan pengaturan koneksi yang sama dengan aplikasi, lalu memeriksa isi riwayat identik dengan id sama, integrity_check, foreign_key_check, trigger dan indeks, sifat append-only, kelanjutan id, serta hapus berantai ringkasan. Semua lulus pada SQLite 3.45.1. Untuk proyek SAGITA asli, jalankan `python tools/verify_upgrade_v5.py PROYEK` pada salinan. Skrip hanya membaca salinan itu dan tidak menyentuh berkas asli.
