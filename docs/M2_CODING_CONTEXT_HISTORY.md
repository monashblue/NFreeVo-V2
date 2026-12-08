# M2 Coding Context dan Research History

Status: implementasi selesai. Tes UI dan uji skema SQL sudah dijalankan. Tes Rust belum dikompilasi atau dijalankan karena lingkungan penulisan tidak memiliki Cargo. Jalankan `cargo test` di Windows sebelum M2 dinyatakan lulus.

## Tujuan

Peneliti dapat menelusuri alasan dan perubahan keputusan coding. Setiap kutipan dapat dilihat bersama teks sekitarnya, sumbernya, dan catatan terkait. Setiap perubahan data yang berhasil tersimpan tercatat dalam riwayat yang tidak dapat diubah.

## M2.1 Panel konteks coding

Panel Konteks kutipan berada di sidebar kanan di bawah daftar Kutipan. Panel menampilkan:

- Sumber: folder, nama dokumen, format, nama berkas asal, dan kasus yang memuat dokumen.
- Kutipan dengan 200 karakter di sisi kiri dan kanan. Kutipan lebih dari 2000 karakter dipersingkat dan ditandai.
- Semua kode yang beririsan dengan rentang, lengkap dengan hierarki dan warna. Kode asal navigasi ditandai.
- Anotasi yang beririsan dengan rentang, termasuk isinya.
- Memo yang terkait dengan dokumen atau kode asal. Hanya judul yang ditampilkan.

Kontrak data: perintah `coding_context(documentId, start, end, codeId?)`. Offset masuk dan keluar berupa UTF-16. Backend mengubahnya ke code point melalui `OffsetMap`.

## M2.2 Navigasi

- Daftar kode ke kutipan: klik kutipan membuka dokumen, menyorot rentang, dan memuat konteks.
- Stripe ke kutipan: klik stripe memuat konteks kode tersebut.
- Konteks ke kode: klik nama kode memfokuskan kode itu.
- Konteks ke anotasi: klik anotasi menyorot rentangnya.
- Riwayat ke objek: tombol Buka kutipan, Buka dokumen, dan Buka kode muncul hanya jika objeknya masih ada.

Isi dokumen tidak dapat diubah (trigger `document_content_locked`), sehingga offset yang tersimpan di riwayat tetap menunjuk teks yang sama.

Memo belum dapat dibuka langsung dari konteks. Memo hanya ditampilkan sebagai judul.

## M2.3 Spesifikasi event history

Aktivitas yang dicatat:

| Kelompok | Jenis |
|---|---|
| Proyek | `history.start` |
| Kode | `code.create`, `code.update`, `code.delete` |
| Coding | `coding.add`, `coding.remove`, `coding.undo` |
| Memo | `memo.create`, `memo.update`, `memo.delete` |
| Anotasi | `annotation.create`, `annotation.update`, `annotation.delete` |
| Kasus | `case.create`, `case.update`, `case.delete`, `case.assign`, `case.unassign` |
| Dokumen | `document.import`, `document.rename`, `document.delete` |

Setiap event menyimpan waktu UTC (milidetik), jenis, tipe objek, id objek, label objek saat itu, id dokumen dan kode terkait, rentang (code point) bila ada, dan ringkasan satu kalimat.

Kebijakan:

- Append-only. Trigger `history_no_update` dan `history_no_delete` menolak perubahan dan penghapusan dari SQL mana pun.
- Privasi. Isi dokumen, isi memo, dan isi anotasi tidak disalin. Yang tersimpan hanya nama, judul, jumlah, dan rentang.
- Retensi. Tidak ada penghapusan otomatis. Riwayat berada di dalam berkas proyek dan ikut tercadangkan bersamanya.
- Tidak ada tabel yang menunjuk balik ke objek lewat foreign key. Event tetap ada setelah objeknya dihapus.
- Perubahan yang tidak mengubah apa pun tidak dicatat. Contohnya memberi kode pada teks yang sudah dikodekan dengan kode yang sama, atau menyimpan memo tanpa perubahan.
- Penghapusan dokumen mencatat satu event dokumen. Anotasi yang ikut terhapus tidak dicatat terpisah, tetapi jumlahnya ada di ringkasan.
- Penghapusan kode mencatat satu event per kode (induk dan subkode) dengan jumlah rentang coding yang ikut hilang. Memo yang terkait ke kode itu kehilangan tautannya dan itu tercatat sebagai `memo.update`.

## M2.4 Penyimpanan dan transaksi

Migrasi `003_history.sql` membuat tabel `history_event` dan menaikkan `user_version` ke 3.

- Event untuk kode, memo, anotasi, kasus, dan dokumen ditulis oleh trigger SQL. Trigger berjalan dalam pernyataan yang sama dengan perubahan datanya, sehingga keduanya tersimpan bersama atau dibatalkan bersama.
- Event coding ditulis oleh `history::record_coding` di dalam transaksi `replace_ranges`. Penulisan ulang rentang coding membongkar dan membuat ulang baris, sehingga trigger akan menghasilkan banyak event palsu.
- Event undo ditulis di dalam transaksi pemulihan snapshot.
- Operasi yang gagal (validasi, constraint, kegagalan commit) tidak meninggalkan event.

Proyek lama: `upgrade_project` membuat cadangan, lalu menjalankan migrasi 002 dan 003 yang belum terpasang. Migrasi menambahkan satu event `history.start` dengan keterangan bahwa aktivitas sebelumnya tidak tercatat. Tidak ada riwayat yang direkonstruksi.

Perubahan perilaku yang disengaja: `add_coding` dan `uncode` tidak lagi menulis ulang baris coding bila hasilnya sama dengan keadaan sebelumnya. Id coding tidak berubah pada operasi seperti itu.

## M2.5 Tampilan riwayat

Tombol Riwayat membuka dialog dengan daftar dari yang terbaru. Filter: objek, aktivitas (mengikuti objek), dan teks pada label atau ringkasan. Halaman berisi 100 event dan tombol Muat yang lebih lama memakai kursor `beforeId`. Pencarian teks tidak membedakan huruf besar dan kecil hanya untuk huruf ASCII.

Kontrak data: perintah `history_list(filter)` dengan `objectType`, `kind`, `documentId`, `codeId`, `text`, `beforeId`, dan `limit`. Hasilnya `{events, hasMore}`. Setiap event membawa `documentExists` dan `codeExists` untuk menentukan tombol navigasi.

## M2.6 Pengujian

Sudah dijalankan:

- Uji skema SQL pada SQLite untuk migrasi 001 sampai 003: event per jenis operasi, perubahan tanpa efek tidak dicatat, penghapusan berantai, penolakan UPDATE dan DELETE pada riwayat, dan tidak ada event saat constraint gagal.
- Tes UI (Playwright, tema terang dan gelap): konteks dari klik stripe, isi anotasi pada konteks, coding tidak berubah setelah navigasi, dialog riwayat, filter, pencarian kosong, objek terhapus tanpa tombol navigasi, dan navigasi dari riwayat ke kutipan.
- Tes logika frontend (`node app/ui/logic.test.js`).

Ditulis tetapi belum dikompilasi dan belum dijalankan: `crates/nfreevo-store/tests/history.rs`.

- Marker riwayat pada proyek baru dan urutan event antarentitas.
- Isi memo dan anotasi tidak masuk riwayat.
- Coding, uncoding, dan undo meninggalkan satu event dengan rentang yang benar.
- Coding tanpa perubahan dan operasi gagal tidak meninggalkan event.
- Rollback transaksi menghapus event.
- Riwayat append-only.
- Objek terhapus mempertahankan event dan kehilangan navigasi.
- Filter dan paging, offset UTF-16 dengan emoji.
- Konteks kutipan: kutipan, sekitar, sumber, kode, anotasi, memo, dan rentang tidak valid.
- Proyek lama versi 1 naik ke versi 3 dengan satu `history.start`.

## Batasan dan risiko

- Tes Rust belum pernah dikompilasi. Kemungkinan ada kesalahan kompilasi kecil yang baru terlihat di mesin dengan Cargo.
- Riwayat tidak mencatat perubahan properti proyek, folder, atribut kasus (definisi atribut), dan stopword.
- Pengubahan nilai atribut kasus dicatat sebagai `case.update` tanpa nilai lama dan baru.
- Operasi `code_delete` membuat cadangan otomatis, tetapi riwayat tidak membatalkan atau memulihkan apa pun. Riwayat hanya catatan.
- Konteks memuat seluruh teks dokumen ke memori untuk satu permintaan. Dokumen berukuran puluhan megabita belum diukur.
- Validasi di WebView2 Windows belum dilakukan.
