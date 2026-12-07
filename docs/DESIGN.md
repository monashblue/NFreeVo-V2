# NFreeVo — Design Document

**Dokumen:** DESIGN.md  
**Status:** Baseline pengembangan  
**Versi dokumen:** 1.0  
**Produk:** NFreeVo  
**Platform utama:** Windows Desktop  
**Arsitektur:** Rust + Tauri + SQLite + HTML/CSS/JavaScript

---

# 1. Identitas Produk

## 1.1 Deskripsi

NFreeVo adalah aplikasi desktop untuk analisis data kualitatif yang dirancang
sebagai lingkungan kerja lokal, privat, dan terstruktur.

Aplikasi membantu peneliti mengelola dokumen, melakukan coding, membangun
kategori, menelusuri hubungan antardata, menyusun memo analitis, dan
menghasilkan keluaran penelitian.

NFreeVo dikembangkan sebagai alternatif perangkat lunak analisis kualitatif
yang mengutamakan kendali pengguna atas data penelitian.

## 1.2 Prinsip Produk

1. Offline-first.
2. Local-first.
3. Privacy-first.
4. Data penelitian dimiliki dan dikendalikan pengguna.
5. Tidak memerlukan akun cloud.
6. Tidak mengirim data penelitian ke server eksternal.
7. Antarmuka harus konsisten dan dapat dipahami.
8. Setiap perubahan data harus dapat dipertanggungjawabkan.
9. Integritas proyek lebih penting daripada penambahan fitur.
10. Fitur harus diuji sebelum dinyatakan selesai.

## 1.3 Batasan Produk

Dalam baseline pengembangan ini:

- Tidak ada AI cloud.
- Tidak ada AI lokal.
- Tidak ada sinkronisasi cloud.
- Tidak ada telemetri yang mengirim konten penelitian.
- Tidak ada sistem akun daring.
- Tidak ada fitur yang diam-diam mengirim dokumen keluar dari komputer.

Fitur yang membutuhkan layanan eksternal harus melalui perubahan persyaratan
dan persetujuan eksplisit.

---

# 2. Sasaran Pengguna

NFreeVo ditujukan untuk:

- Mahasiswa.
- Peneliti kualitatif.
- Dosen dan akademisi.
- Peneliti sosial dan humaniora.
- Tim penelitian skala kecil.

## 2.1 Kebutuhan Pengguna

Pengguna harus dapat:

1. Membuat dan membuka proyek penelitian.
2. Mengimpor dokumen.
3. Mengelola sumber data.
4. Memberi kode pada bagian teks.
5. Mengelola kode dan subkode.
6. Melihat coding dalam konteks dokumen.
7. Menulis memo dan anotasi.
8. Mengelola kasus dan atribut.
9. Menelusuri data berdasarkan kode.
10. Membandingkan temuan.
11. Menghasilkan laporan.
12. Membuat dan memulihkan cadangan proyek.

---

# 3. Arsitektur Teknologi

## 3.1 Stack Teknologi

| Lapisan | Teknologi |
|---|---|
| Desktop runtime | Tauri |
| Backend | Rust |
| Database | SQLite |
| Frontend | HTML |
| Styling | CSS |
| Interaksi | JavaScript |
| Build | Cargo dan Tauri CLI |
| Installer Windows | Windows installer |

Versi dependency harus dikunci dan diperbarui secara terkontrol.

## 3.2 Struktur Arsitektur

Arsitektur dibagi menjadi tiga lapisan utama:

### Frontend

Bertanggung jawab atas:

- Rendering antarmuka.
- Interaksi pengguna.
- Navigasi.
- Validasi input dasar.
- Presentasi data.
- Visualisasi coding.
- Pengelolaan state antarmuka.

Frontend tidak boleh mengakses SQLite secara langsung.

### Backend Rust

Bertanggung jawab atas:

- Business logic.
- Validasi data.
- Operasi database.
- Transaksi.
- Impor dan ekspor.
- Backup dan recovery.
- Pengelolaan file.
- Pemeriksaan integritas proyek.

### Database

Bertanggung jawab atas:

- Persistensi data.
- Relasi antartabel.
- Constraint.
- Index.
- Migrasi skema.
- Integritas referensial.

## 3.3 Aturan Komunikasi

Frontend berkomunikasi dengan backend melalui command Tauri yang terdefinisi.

Setiap command harus:

1. Memiliki tanggung jawab spesifik.
2. Memvalidasi input.
3. Mengembalikan struktur hasil yang konsisten.
4. Menggunakan error handling yang jelas.
5. Tidak mengekspos detail internal yang sensitif.
6. Memiliki pengujian sesuai risiko.

---

# 4. Struktur Direktori

Struktur berikut merupakan target organisasi kode.
Sesuaikan dengan workspace aktual tanpa melakukan pemindahan massal
yang berisiko sebelum audit M0.

```text
NFreeVo/
├── app/
│   ├── src-tauri/
│   │   ├── src/
│   │   ├── migrations/
│   │   ├── capabilities/
│   │   ├── icons/
│   │   ├── Cargo.toml
│   │   └── tauri.conf.json
│   └── ui/
│       ├── index.html
│       ├── assets/
│       ├── styles/
│       ├── scripts/
│       └── components/
│
├── crates/
│   ├── nfreevo-core/
│   └── nfreevo-store/
│
├── tests/
├── docs/
│   ├── DESIGN.md
│   ├── README.md
│   └── USER_GUIDE.md
│
├── packaging/
├── Cargo.toml
└── README.md
```

Ketentuan:

- `nfreevo-core` berisi aturan domain dan business logic.
- `nfreevo-store` berisi akses dan persistensi data.
- `src-tauri` menjadi penghubung aplikasi desktop.
- `ui` menangani presentasi dan interaksi.
- `tests` menyimpan pengujian lintas modul.
- `packaging` menyimpan konfigurasi distribusi.

Struktur aktual harus diverifikasi pada M0 sebelum refactoring.

---

# 5. Desain Database

## 5.1 Prinsip

Database menggunakan SQLite.

Persyaratan:

- Foreign key aktif.
- Operasi penting menggunakan transaksi.
- Migrasi bersifat berurutan.
- Perubahan skema dapat diuji.
- Data tidak boleh hilang akibat migrasi gagal.
- Penghapusan data harus memiliki perilaku yang eksplisit.
- Backup harus dapat dipulihkan.

## 5.2 Entitas Domain

Entitas utama meliputi:

- Project.
- Document.
- Code.
- Coding.
- Annotation.
- Memo.
- Case.
- Attribute.
- CaseDocument.
- CaseAttribute.
- Stopword.
- Query.
- Analysis result.

Daftar ini adalah model konseptual. Nama tabel dan relasi final harus
mengikuti audit skema aktual.

## 5.3 Migrasi

Setiap perubahan skema harus:

1. Menggunakan migration baru.
2. Tidak mengubah migration lama yang sudah dirilis.
3. Memiliki pengujian migrasi.
4. Memiliki skenario kegagalan.
5. Memastikan data lama tetap dapat dibaca.
6. Memiliki strategi rollback atau pemulihan yang jelas.

## 5.4 Integritas Data

Operasi yang mengubah beberapa entitas terkait harus dilakukan dalam
transaksi.

Jika operasi gagal, perubahan parsial tidak boleh tertinggal.

---

# 6. Kontrak Unicode dan Posisi Teks

Ini merupakan bagian kritis untuk fitur coding.

Posisi teks harus memiliki kontrak yang konsisten antara Rust, SQLite,
JavaScript, dan DOM.

## 6.1 Masalah

Rust dan SQLite dapat menggunakan indeks byte atau representasi karakter
tertentu, sedangkan JavaScript menggunakan UTF-16 code units untuk
indeks string.

Karena itu, indeks tidak boleh dipertukarkan tanpa konversi.

## 6.2 Persyaratan

- Tentukan satu format offset kanonis untuk penyimpanan.
- Dokumentasikan apakah offset menggunakan Unicode code point,
  UTF-8 byte, atau UTF-16 code unit.
- Konversi harus dilakukan pada batas sistem.
- Rentang coding harus menggunakan definisi awal dan akhir yang konsisten.
- Pengujian harus mencakup emoji.
- Pengujian harus mencakup karakter gabungan.
- Pengujian harus mencakup teks multibahasa.
- Pengujian harus mencakup karakter non-Latin.
- Pengujian harus mencakup teks kosong dan batas dokumen.

Jangan mengubah kontrak offset sebelum audit data dan pengujian kompatibilitas.

---

# 7. Modul Fungsional

## 7.1 Project Management

Fitur:

- Membuat proyek.
- Membuka proyek.
- Menutup proyek.
- Mengganti nama proyek.
- Menampilkan metadata proyek.
- Mengelola lokasi penyimpanan.
- Validasi file proyek.

## 7.2 Document Management

Fitur:

- Impor TXT.
- Impor DOCX.
- Impor PDF.
- Daftar dokumen.
- Informasi sumber.
- Pencarian dokumen.
- Pengelompokan dokumen.
- Penghapusan dokumen dengan validasi relasi.

Dokumen asli harus dipertahankan jika desain impor memang mensyaratkannya.
Perubahan isi hasil ekstraksi tidak boleh dilakukan secara diam-diam.

## 7.3 Coding

Fitur:

- Membuat kode.
- Mengubah nama kode.
- Menghapus kode.
- Membuat subkode.
- Memilih rentang teks.
- Menetapkan kode.
- Menghapus coding.
- Melihat coding berdasarkan dokumen.
- Melihat kutipan berdasarkan kode.

Semua operasi coding harus mempertahankan hubungan yang benar antara
dokumen, kode, dan rentang teks.

## 7.4 Coding Stripes

Coding Stripes menampilkan distribusi kode pada lajur di sisi kiri teks
dokumen. Setiap kode yang digunakan dalam dokumen memperoleh lajur
tersendiri dan diurutkan mengikuti hierarki kode.

Perilaku:

- Rentang dipetakan ke baris visual menggunakan DOM Range, bukan estimasi
  proporsional berdasarkan panjang teks.
- Lajur stripe dan pembaca berbagi kontainer scroll agar posisi vertikal
  tetap sinkron.
- Setiap rentang multiline menghasilkan segmen stripe pada baris yang
  benar-benar disentuh rentang tersebut.
- Beberapa kode pada rentang yang sama ditampilkan pada lajur berbeda.
- Nama kode tersedia sebagai filter/legenda; warna bukan satu-satunya
  pembeda.
- Memilih kode memfilter stripe. Filter Semua kode mengembalikan tampilan
  seluruh kode.
- Klik stripe memilih kode terkait dan menavigasi ke rentang kutipan.
- Navigasi stripe tidak mengubah data coding.
- Perubahan ukuran jendela dan pembungkusan baris memicu pemetaan ulang.
- Dokumen tanpa coding menampilkan keadaan kosong yang informatif.

Kontrak data berasal dari satu query coding yang di-join dengan tabel kode
untuk mengambil ID, rentang UTF-16, nama, warna, dan parent_id. Offset yang
tersimpan tidak diubah; konversi dari offset database ke UTF-16 tetap
berlangsung pada batas backend sebagaimana ditetapkan pada M0.

## 7.5 Annotation

Pengguna dapat menambahkan anotasi pada konteks data.

Anotasi harus memiliki relasi yang jelas dengan dokumen atau objek terkait.

## 7.6 Memo

Memo digunakan untuk mencatat refleksi dan interpretasi penelitian.

Persyaratan:

- Membuat memo.
- Mengedit memo.
- Menghapus memo.
- Menyimpan perubahan.
- Menampilkan tanggal pembuatan dan perubahan.
- Menautkan memo ke objek penelitian jika didukung model domain.

Status tersimpan harus jelas bagi pengguna.

## 7.7 Case dan Attribute

Pengguna dapat mengelompokkan unit analisis dan memberikan atribut.

Sistem harus memvalidasi tipe data, relasi, dan konsistensi nilai.

## 7.8 Search

Pencarian harus mendukung:

- Pencarian teks.
- Pencarian dokumen.
- Pencarian kode.
- Pencarian kutipan.
- Filter yang relevan.
- Hasil yang dapat dinavigasi ke sumber.

## 7.9 Analysis

Modul analisis dapat mencakup:

- Code frequency.
- Code comparison.
- Matrix query.
- Word tree.
- Framework matrix.
- Analisis hubungan.
- Saved queries.

Setiap hasil analisis harus memiliki definisi perhitungan yang jelas.

## 7.10 Export

Format ekspor dapat meliputi:

- CSV.
- XLSX.
- DOCX.

Ekspor harus mempertahankan struktur data dan menyediakan informasi
sumber yang cukup untuk interpretasi.

## 7.11 Backup dan Recovery

Persyaratan:

- Membuat backup.
- Memvalidasi backup.
- Memulihkan backup.
- Mencegah overwrite yang tidak disengaja.
- Menangani kegagalan operasi.
- Memastikan database hasil pemulihan dapat dibuka.

---

# 8. Desain Antarmuka

## 8.1 Prinsip Visual

Antarmuka harus:

- Bersih.
- Konsisten.
- Fungsional.
- Tidak berlebihan.
- Memprioritaskan keterbacaan.
- Menghindari elemen dekoratif yang tidak memiliki fungsi.
- Menggunakan hierarki visual yang jelas.

Hindari:

- Gradient dekoratif berlebihan.
- Glassmorphism yang mengganggu keterbacaan.
- Animasi tanpa fungsi.
- Ikon tanpa makna yang jelas.
- Panel yang terlalu padat.
- Modal untuk setiap tindakan sederhana.

## 8.2 Layout Utama

Layout utama secara konseptual terdiri atas:

1. Application header.
2. Navigation sidebar.
3. Workspace.
4. Context panel.
5. Status area.

Komposisi aktual harus mengikuti hasil evaluasi usability.

## 8.3 Navigasi

Navigasi harus:

- Konsisten.
- Mudah diprediksi.
- Menunjukkan lokasi pengguna.
- Mendukung perpindahan antarmodul.
- Tidak menghilangkan konteks pekerjaan.

## 8.4 Feedback

Setiap tindakan penting harus memberikan feedback.

Contoh:

- Data berhasil disimpan.
- Impor berhasil.
- Impor gagal.
- Proyek tidak dapat dibuka.
- Backup selesai.
- Pemulihan gagal.

Feedback harus spesifik dan tidak menyalahkan pengguna.

## 8.5 Accessibility

Perhatikan:

- Kontras teks.
- Ukuran font.
- Navigasi keyboard.
- Focus state.
- Label kontrol.
- Pesan error yang dapat dipahami.
- Informasi yang tidak hanya disampaikan melalui warna.

---

# 9. Keamanan dan Privasi

NFreeVo menerapkan prinsip local-first.

Persyaratan:

- Tidak mengirim isi dokumen ke server eksternal.
- Tidak mengunggah database tanpa persetujuan.
- Tidak menyimpan kredensial sensitif secara sembarangan.
- Memvalidasi path file.
- Membatasi akses filesystem melalui capability Tauri.
- Menghindari command injection.
- Memvalidasi input frontend di backend.
- Tidak menampilkan stack trace internal kepada pengguna umum.
- Tidak mencatat isi penelitian ke log secara tidak perlu.

Semua perubahan terhadap izin akses harus melalui pemeriksaan keamanan.

---

# 10. Kompatibilitas Proyek Python v0.9.0

Kompatibilitas proyek lama merupakan persyaratan wajib.

NFreeVo versi baru harus menyediakan mekanisme impor atau migrasi
untuk proyek Python v0.9.0.

## 10.1 Persyaratan

- Mengidentifikasi format proyek lama.
- Membaca struktur database lama.
- Memetakan entitas lama ke model baru.
- Mempertahankan dokumen.
- Mempertahankan kode dan subkode.
- Mempertahankan coding.
- Mempertahankan anotasi dan memo.
- Mempertahankan kasus dan atribut jika tersedia.
- Melaporkan data yang tidak dapat dikonversi.
- Tidak mengubah file sumber lama.
- Menyediakan laporan hasil migrasi.

## 10.2 Keselamatan Migrasi

Migrasi harus dilakukan pada salinan atau menghasilkan proyek baru.

Proyek lama tidak boleh ditimpa secara otomatis.

Sebelum migrasi:

1. Validasi file.
2. Buat backup.
3. Periksa struktur database.
4. Periksa integritas relasi.
5. Tampilkan ringkasan data yang akan dipindahkan.

Setelah migrasi:

1. Validasi jumlah entitas.
2. Validasi relasi.
3. Validasi rentang coding.
4. Validasi memo dan anotasi.
5. Jalankan pemeriksaan integritas database.
6. Buat laporan migrasi.

---

# 11. Distribusi Aplikasi

## 11.1 Platform

Target distribusi utama adalah Windows.

## 11.2 Installer

Distribusi menggunakan installer saja.

Tidak ada target portable build terpisah.

## 11.3 Lokasi Instalasi

Installer dipasang per pengguna pada:

`%LOCALAPPDATA%\Programs\NFreeVo`

Installer tidak boleh mewajibkan hak Administrator.

## 11.4 Data Pengguna

Konfigurasi dan cache aplikasi disimpan di lokasi AppData yang sesuai.

File proyek tetap berada pada lokasi yang dipilih pengguna.

Uninstaller tidak boleh menghapus proyek penelitian pengguna secara otomatis.

---

# 12. Standar Pengujian

Pengujian wajib dilakukan pada beberapa tingkat:

## 12.1 Unit Test

Untuk:

- Business logic.
- Validasi.
- Transformasi data.
- Konversi offset.
- Query dan agregasi.

## 12.2 Integration Test

Untuk:

- Database.
- Migrasi.
- Command Tauri.
- Operasi file.
- Impor dan ekspor.
- Backup dan recovery.

## 12.3 Regression Test

Setiap perbaikan bug harus memiliki pengujian yang mencegah
bug yang sama muncul kembali.

## 12.4 End-to-End Test

Skenario minimal:

1. Membuat proyek.
2. Mengimpor dokumen.
3. Membuat kode.
4. Melakukan coding.
5. Melihat coding stripes.
6. Membuat memo.
7. Melakukan pencarian.
8. Menjalankan analisis.
9. Mengekspor hasil.
10. Membuat backup.
11. Memulihkan backup.
12. Membuka kembali proyek.

## 12.5 Kriteria Kelulusan

Fitur tidak boleh dianggap selesai hanya karena berhasil dijalankan
sekali secara manual.

Kriteria selesai harus mencakup:

- Pengujian berhasil.
- Tidak ada regresi kritis.
- Data tetap konsisten.
- Error ditangani.
- Dokumentasi diperbarui.
- Acceptance criteria terpenuhi.

---

# 13. Roadmap Pengembangan

Roadmap pengembangan dibagi menjadi M0 sampai M7.

## M0 — Audit dan Stabilization

Tujuan: memahami kondisi aktual dan mengurangi risiko sebelum menambah fitur.

Pekerjaan:

1. Audit struktur repository.
2. Audit dependency.
3. Audit database.
4. Audit migration.
5. Audit coding store.
6. Audit command Tauri.
7. Audit frontend binding.
8. Audit Unicode offset.
9. Audit undo dan deletion.
10. Audit transaksi.
11. Audit backup dan recovery.
12. Audit kompatibilitas Python v0.9.0.
13. Jalankan seluruh test.
14. Audit dokumentasi.
15. Buat laporan temuan dan rencana perbaikan.

Kriteria selesai:

- Risiko integritas data diketahui.
- Kontrak offset didokumentasikan.
- Backup dan recovery diuji.
- Strategi kompatibilitas disetujui.
- Test suite dapat dijalankan.
- Tidak ada blocker kritis yang tidak ditangani.

## M1 — Coding Stripes

Tujuan: menyediakan visualisasi coding yang akurat.

Pekerjaan:

1. Definisikan kontrak stripe dari hasil coding dan metadata kode.
2. Ambil rentang dan metadata kode melalui satu query ter-join per dokumen.
3. Petakan rentang UTF-16 ke rect DOM per baris.
4. Render lajur di kiri dokumen dan legenda/filter berdasarkan hierarki.
5. Sinkronkan stripe dan teks dalam satu kontainer scroll.
6. Implementasikan navigasi kutipan dari stripe.
7. Tangani overlap, subkode, warna sama, dan kode tanpa warna valid.
8. Tangani Unicode dan perubahan layout.
9. Uji performa pada banyak coding.
10. Dokumentasikan perilaku dan keterbatasan.

Kriteria selesai:

- Stripe sesuai dengan coding dan posisi baris aktual.
- Navigasi menuju kutipan yang tepat.
- Overlap dan hierarki kode dapat dibedakan.
- Unicode aman tanpa perubahan kontrak offset.
- Resize dan scroll tidak menyebabkan pergeseran stripe.
- Navigasi tidak mengubah data coding.
- UI responsif pada dataset uji.

## M2 — Coding Context dan Research History

Pekerjaan:

1. Tampilkan konteks kutipan.
2. Tampilkan sumber dokumen.
3. Tampilkan riwayat perubahan.
4. Definisikan event history.
5. Simpan event secara konsisten.
6. Implementasikan navigasi riwayat.
7. Uji persistensi.
8. Uji integritas.

## M3 — Classification

Pekerjaan:

1. Evaluasi model kategori.
2. Definisikan relasi kategori dan kode.
3. Implementasikan klasifikasi.
4. Implementasikan pengelolaan kategori.
5. Integrasikan dengan pencarian.
6. Integrasikan dengan analisis.
7. Uji konsistensi.

## M4 — Framework Matrix

Pekerjaan:

1. Definisikan struktur matrix.
2. Definisikan baris dan kolom.
3. Definisikan query agregasi.
4. Implementasikan tampilan matrix.
5. Implementasikan navigasi sumber.
6. Implementasikan ekspor.
7. Uji hasil perhitungan.

## M5 — Advanced Analysis

Pekerjaan:

1. Inventarisasi kebutuhan analisis.
2. Definisikan query builder.
3. Definisikan semantik filter.
4. Implementasikan perbandingan.
5. Implementasikan saved queries.
6. Implementasikan hasil analisis.
7. Uji akurasi.

## M6 — Visualization

Pekerjaan:

1. Inventarisasi visualisasi.
2. Tentukan visualisasi yang benar-benar berguna.
3. Definisikan model data.
4. Implementasikan visualisasi.
5. Implementasikan interaksi.
6. Perhatikan accessibility.
7. Uji akurasi data.

## M7 — Stabilization dan Release

Pekerjaan:

1. Regression test.
2. End-to-end test.
3. Audit keamanan.
4. Audit performa.
5. Uji kompatibilitas proyek lama.
6. Uji backup dan recovery.
7. Uji installer.
8. Uji uninstall.
9. Perbarui dokumentasi.
10. Siapkan release notes.
11. Siapkan paket distribusi.

---

# 14. Aturan Pengembangan

## 14.1 Prinsip Perubahan

- Audit sebelum refactoring.
- Jangan mengubah banyak modul tanpa alasan.
- Jangan menghapus fitur yang sudah ada tanpa persetujuan.
- Jangan mengubah format proyek secara diam-diam.
- Jangan mengubah migration lama yang telah dirilis.
- Jangan menambah dependency tanpa alasan.
- Jangan mengklaim fitur selesai tanpa pengujian.
- Jangan mengorbankan integritas data demi kecepatan implementasi.

## 14.2 Alur Kerja

Setiap pekerjaan harus melalui:

1. Pahami persyaratan.
2. Periksa implementasi aktual.
3. Identifikasi dampak.
4. Tentukan file yang akan diubah.
5. Implementasikan perubahan minimal.
6. Jalankan test terkait.
7. Jalankan regression test.
8. Periksa hasil.
9. Perbarui dokumentasi.
10. Laporkan perubahan dan keterbatasan.

## 14.3 Pelaporan

Setiap milestone harus menghasilkan:

- Ringkasan pekerjaan.
- Daftar file yang berubah.
- Keputusan teknis.
- Test yang dijalankan.
- Hasil test.
- Risiko tersisa.
- Acceptance criteria.
- Status milestone.

---

# 15. Aturan Antislop

Semua pekerjaan harus menghindari implementasi dan dokumentasi
yang generik, berlebihan, atau tidak memiliki fungsi.

Aturan Antislop Core dan Antislop Code menjadi dokumen pendamping
yang wajib dibaca sesuai jenis pekerjaan.

Untuk perubahan komentar kode:

- Hanya komentar yang boleh diubah.
- Jangan mengubah executable code.
- Jangan mengubah identifier.
- Jangan mengubah import.
- Jangan mengubah whitespace atau formatting kode.
- Pertahankan komentar yang menjelaskan alasan teknis penting.
- Hapus komentar yang hanya mengulang kode.
- Hindari TODO yang tidak spesifik.

Untuk perubahan UI:

- Hindari elemen dekoratif tanpa fungsi.
- Hindari teks placeholder generik.
- Hindari komponen berlebihan.
- Utamakan hierarki informasi.
- Pastikan setiap kontrol memiliki fungsi nyata.

---

# 16. Definition of Done

Pekerjaan dinyatakan selesai apabila:

1. Persyaratan dipenuhi.
2. Implementasi sesuai arsitektur.
3. Data tetap konsisten.
4. Pengujian relevan berhasil.
5. Tidak ada regresi kritis.
6. Error ditangani dengan benar.
7. UI memberikan feedback yang tepat.
8. Dokumentasi diperbarui.
9. Risiko yang belum terselesaikan dilaporkan.
10. Perubahan dapat ditinjau dan direproduksi.

---

# 17. Change Control

DESIGN.md ini merupakan baseline desain NFreeVo.

Perubahan terhadap:

- Arsitektur.
- Format proyek.
- Skema database.
- Kontrak offset.
- Keamanan dan privasi.
- Distribusi aplikasi.
- Kompatibilitas proyek lama.
- Roadmap milestone.

Harus memiliki alasan, analisis dampak, dan persetujuan sebelum implementasi.

Dokumen ini harus diperbarui jika keputusan desain resmi berubah.

---

# 18. Referensi Dokumen

Dokumen pendamping:

- NRD NFreeVo.
- Antislop Core (`antislop.md`).
- Antislop Code (`antislop-code`).
- README.
- User Guide.
- Test Plan.
- Migration Specification.

Jika terdapat konflik:

1. Keputusan resmi proyek yang terbaru menjadi acuan.
2. NRD menjadi acuan kebutuhan produk.
3. DESIGN.md menjadi acuan desain dan arsitektur.
4. Dokumen Antislop menjadi acuan kualitas implementasi dan dokumentasi.

Perbedaan harus dilaporkan, bukan diselesaikan dengan asumsi.

---

**Akhir DESIGN.md**
