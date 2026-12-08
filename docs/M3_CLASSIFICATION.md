# M3 Classification

Status: implementasi selesai. Tes UI lama dan tes logika JS lulus. Tes Rust (`crates/nfreevo-store/tests/classification.rs`) belum dikompilasi karena lingkungan penulisan tidak memiliki Cargo. Jalankan `cargo test` di Windows sebelum M3 dinyatakan lulus. SQL migration sudah diuji dengan SQLite.

## Model konseptual (M3.1)

Kategori mengelompokkan kasus dan dokumen. Kategori tidak menunjuk rentang teks, sehingga berbeda dari kode tematik. Hierarki memakai satu induk per kategori. Satu kasus atau dokumen boleh masuk ke banyak kategori.

## Skema (M3.2, migration 004)

- `category(id, name, description, parent_id, created_at)`. Nama unik di antara kategori sejenis tingkat, tanpa membedakan huruf besar kecil.
- `category_case` dan `category_document`. Kunci utama gabungan mencegah relasi ganda. Kunci asing `ON DELETE CASCADE` mencegah relasi yatim.
- Trigger `category_no_cycle_insert` dan `category_no_cycle_update` menolak siklus. Kode Rust memeriksa lebih dulu agar pesan lebih jelas.
- `SCHEMA_VERSION` menjadi 4. Proyek lama dicadangkan lalu ditingkatkan oleh `upgrade_project`.

## Kebijakan penghapusan (M3.3)

Subkategori naik ke induk kategori yang dihapus. Hubungan ke kasus dan dokumen ikut terhapus, kasus dan dokumen tetap ada. Jika naiknya subkategori menimbulkan nama ganda, penghapusan dibatalkan seluruhnya. Backup dibuat otomatis sebelum hapus.

## Penerapan dan filter (M3.4)

Perintah: `category_new`, `category_update`, `category_move`, `category_delete`, `category_set_case`, `category_set_document`, `category_filter`. Filter dapat menyertakan subkategori. Snapshot memuat `categories` dengan daftar `caseIds` dan `documentIds`.

## Keterbatasan

- Peristiwa kategori masuk Riwayat sejak migration 005 (lihat docs/M4_FRAMEWORK_MATRIX.md).
- Integrasi ke query gabungan, matriks, dan ekspor (M3.5) belum dikerjakan. Filter kategori baru tersedia lewat perintah dan dialog Lihat.
- Penugasan anggota memakai satu pilihan Ya atau Tidak per objek. Cocok untuk proyek kecil dan perlu diganti jika jumlah kasus besar.
- Antarmuka kategori belum punya tes browser khusus.
