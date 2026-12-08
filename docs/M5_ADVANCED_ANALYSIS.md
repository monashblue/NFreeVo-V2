# M5 Advanced Analysis

Status: terkompilasi dan diuji pada lingkungan Windows ini:
- `cargo test --workspace`: lulus (55 tes unit `nfreevo-core` termasuk `either`, 11 tes `advanced.rs` termasuk uji upgrade v5 ke v6 pada salinan proyek, dan seluruh 89 tes integrasi `nfreevo-store` sebelumnya; total 155 tes).
- `cargo clippy --workspace --all-targets` dan `cargo clippy --all-targets` di `app/src-tauri`: 0 error (peringatan clippy pada `advanced.rs` dan `view.rs` telah dibersihkan).
- `node app/ui/logic.test.js`: lulus (5 bagian uji).
- `python tools/verify_upgrade_v5.py`: lulus (14/14 pemeriksaan).
- `cargo tauri build --no-bundle`: lulus tanpa error.
- `node app/tests/e2e_tauri.mjs` serta uji WebView2 interaktif nyata pada `nfreevo-app.exe` (query DAN/ATAU/KECUALI/DEKAT, query tersimpan + kode dihapus, Perbandingan + lompat kutipan pada dokumen emoji UTF-16, dan Pola kode): lulus tanpa error konsol/runtime.
- `python app/tests/ui_test.py`: belum dapat dijalankan di lingkungan ini karena modul Python `playwright` tidak terpasang (sebelumnya dinyatakan lulus di lingkungan penulisan). `cargo tauri dev` interaktif manual oleh pengguna juga tidak dijalankan langsung; verifikasi UI nyata dijalankan melalui binary `nfreevo-app.exe` via WebView2 CDP.

## M5.1 Inventarisasi

Sudah ada sebelum M5: matriks kode x dokumen, query dua kode (DAN, DEKAT, TANPA), pohon kata, Framework Matrix (kasus x kode). Kekurangan yang ditutup M5, urut menurut nilai penelitian dibanding kerumitan:

1. Query yang bisa digabung bertingkat dan punya ATAU. Filter atribut kasus.
2. Perbandingan coding menurut kelompok atribut, kasus, atau dokumen, dengan jalur ke kutipan.
3. Kemunculan bersama kode (co-occurrence).
4. Query tersimpan.

Tidak dikerjakan: pencarian pola kata dan konteks baru (pencarian teks dan pohon kata yang ada tetap dipakai), distribusi kode sebagai fitur terpisah (kolom perbandingan per dokumen sudah memberi distribusi).

## M5.2 Semantik query

Operan adalah kode, selalu bersama sub-kodenya. Semua operasi bekerja di dalam satu dokumen. Rentang adalah titik kode (code point), setengah terbuka.

| Operasi | Hasil |
|---|---|
| A DAN B | potongan teks yang dikode A dan B sekaligus (rentang irisan) |
| A ATAU B | potongan teks yang dikode salah satunya, rentang yang bersentuhan digabung |
| A KECUALI B | rentang A utuh yang tidak berbagi satu karakter pun dengan B |
| A DEKAT B | rentang A utuh yang jaraknya ke suatu rentang B paling jauh `jarak` karakter |

Jarak adalah jumlah karakter di antara dua rentang. 0 berarti beririsan atau bersentuhan. Batas 0 sampai 100000. DAN dan ATAU memberi rentang baru, KECUALI dan DEKAT memberi rentang A apa adanya. Pembangun di UI merangkai langkah dari atas ke bawah ke kiri: `((A op B) op C)`. Mesin menerima pohon bebas sampai 8 tingkat dan 12 kode. Ringkasan query ditampilkan di atas hasil.

Cakupan (opsional): filter atribut kasus (satu atribut dan satu nilai, dibandingkan setelah dipangkas dan tanpa beda huruf besar kecil untuk huruf ASCII) dan satu dokumen. Beberapa filter beririsan. Hasil dibatasi 500 kutipan, `total` tetap menghitung semuanya.

## M5.3 Perbandingan

Tab Perbandingan: baris adalah kasus, dokumen, atau nilai sebuah atribut kasus. Kolom adalah kode yang dipilih. Sel memuat jumlah rujukan coding dan jumlah karakter terkode. Untuk kelompok atribut, sel juga memuat berapa kasus dalam kelompok yang memakai kode itu. Klik sel membuka kutipan di balik angkanya. Dokumen tanpa kasus muncul sebagai `(Tanpa kasus)`. Pada pembanding atribut, kasus tanpa nilai masuk `(Tanpa nilai)` dan dokumen tanpa kasus tidak ikut.

Batas tafsir: angka adalah rujukan, tidak dinormalkan terhadap panjang dokumen atau jumlah pewawancara.

## M5.4 Pola

Tab Pola kode: untuk 2 sampai 30 kode, jumlah dokumen dan rujukan per kode, lalu tiap pasangan yang muncul di dokumen yang sama dengan jumlah dokumen bersama dan jumlah potongan teks yang beririsan. Tombol Lihat kutipan menjalankan query A DAN B. Antarmuka mencantumkan bahwa angka ini bukan ukuran kekuatan atau signifikansi.

## M5.5 Query tersimpan

Tabel `saved_query` (migration 006, `SCHEMA_VERSION` 6). Yang disimpan hanya definisi (pohon query dan cakupan), bukan hasil, jadi menjalankan ulang selalu memakai coding terbaru.

- Kode dirujuk lewat id. Mengganti nama kode tidak merusak query.
- Kode dihapus: query tidak dijalankan sebagian. Pesan galat menyebut id kode yang hilang, daftar menandainya, dan pengguna memuat query ke pembangun, mengganti kode, lalu menyimpan ulang.
- Dokumen atau kasus di cakupan dihapus: id yang hilang tidak cocok dengan apa pun, hasil mengecil tanpa galat.
- Nama unik tanpa membedakan huruf besar kecil, 1 sampai 120 karakter. Deskripsi sampai 2000 karakter.
- Proyek lama (v5 ke bawah) dicadangkan lalu ditingkatkan oleh `upgrade_project` seperti biasa.

## M5.6 Pengujian

`crates/nfreevo-store/tests/advanced.rs` memakai tiga dokumen dengan rentang yang bisa dihitung manual (lihat komentar di `data()`): DAN, ATAU, KECUALI, DEKAT pada batas jarak 1, 2, 3, query bersarang dan ringkasannya, sub-kode, filter atribut, kasus, dokumen dan irisannya, cakupan kosong, ekspresi tidak valid dan melewati batas, offset UTF-16 dengan emoji, perbandingan tiga dasar dengan jalur ke kutipan, co-occurrence beserta urutannya, siklus hidup query tersimpan termasuk kode dihapus, dan pemeriksaan bahwa analisis tidak mengubah tabel `coding` dan `history_event`. `crates/nfreevo-core/src/querylogic.rs` mendapat tes `either`. UI diuji dengan mock Tauri.

## Risiko dan yang belum selesai

- `cargo test` dan kompilasi Tauri untuk kode M5 belum dijalankan.
- Perubahan query tersimpan tidak masuk Riwayat. Menambahkannya perlu membuat ulang `history_event` (CHECK `object_type`), seperti migration 005.
- Hasil query, perbandingan, dan pola belum bisa diekspor.
- Uji performa dataset besar untuk fitur M5 belum ada. Query membaca isi dokumen hanya untuk dokumen yang menghasilkan kutipan, dan kutipan dibatasi 500.
- Pembangun UI hanya merangkai ke kiri. Query bertingkat lain bisa dijalankan dan disimpan lewat perintah, tetapi tidak bisa dimuat ke pembangun.
- Pembanding atribut hanya memakai satu atribut. Kategori belum jadi dasar perbandingan.
- Huruf non-ASCII pada nilai atribut dibedakan menurut huruf besar kecil.
