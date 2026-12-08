# Panduan singkat NFreeVo

NFreeVo membantu mengkode teks wawancara, catatan lapangan, atau dokumen lain, lalu melihat pola kodenya. Semua data tetap di komputermu.

## Mulai
1. **Proyek baru**: pilih nama dan lokasi berkas `.qdaproj`. Hindari folder OneDrive, Dropbox, atau Google Drive: sinkronisasi bisa merusak berkas saat dibuka.
2. **Impor TXT/DOCX/PDF**: pilih dokumen. Teksnya disalin ke proyek dan tidak bisa diubah, supaya posisi kode tetap tepat. PDF hanya yang berisi teks, bukan hasil pindai.
3. Klik nama dokumen di kiri untuk membacanya.

## Memberi kode
- **Kode in vivo**: blok kata atau kalimat, tekan `Ctrl+Shift+E`. Nama kode diambil dari teks yang diblok.
- **Kode sendiri**: tulis nama di panel Kode, klik Tambah, pilih kode itu, blok teks, klik "Beri kode".
- **Lepas kode** menghapus kode dari bagian yang diblok. **Urungkan** (`Ctrl+Z`) membatalkan aksi coding terakhir.
- Sub-kode: centang "Jadikan sub-kode dari kode terpilih" sebelum menambah.
- Klik kode untuk melihat semua kutipannya. Klik kutipan untuk melompat ke teksnya.

## Coding Stripes
- Saat dokumen dibuka, lajur **Coding Stripes** muncul di sisi kiri teks. Setiap lajur warna mewakili satu kode yang digunakan pada dokumen tersebut.
- Jika satu bagian teks memiliki beberapa kode, setiap kode mendapat lajur tersendiri; teks juga tetap diberi penanda multi-kode. Nama kode ditampilkan pada tombol filter di atas dokumen, jadi warna bukan satu-satunya pembeda.
- Pilih nama kode pada filter untuk menampilkan stripe kode tersebut saja. Pilih **Semua kode** untuk kembali menampilkan seluruh stripe.
- Klik stripe untuk memilih kode terkait dan menavigasi ke kutipan. Tindakan ini hanya navigasi; tidak menambah, menghapus, atau mengubah coding.
- Posisi stripe mengikuti baris teks dan menyesuaikan saat ukuran jendela berubah atau dokumen digulir.

## Konteks kutipan
Klik kutipan di daftar Kutipan atau klik stripe untuk melihat konteksnya di panel Konteks kutipan. Panel menampilkan kutipan dengan teks di sekitarnya, sumber dokumen, kasus, semua kode pada rentang itu, anotasi pada rentang itu, dan memo terkait. Klik nama kode untuk memfokuskannya, atau klik Tampilkan di dokumen untuk menyorot kutipan.

## Riwayat penelitian
Tombol Riwayat di bagian atas membuka daftar perubahan yang berhasil disimpan, dari yang terbaru. Filter objek, filter aktivitas, dan kolom cari membantu menyempitkan daftar. Tombol Buka kutipan, Buka dokumen, dan Buka kode membawa Anda ke objek terkait selama objek itu masih ada. Riwayat tidak dapat diubah atau dihapus dari aplikasi, dan tidak menyalin isi dokumen, memo, atau anotasi. Proyek lama mulai tercatat sejak dibuka di versi ini.

## Mengelola
- **Folder dan kasus**: kelompokkan dokumen. Satu dokumen bisa dimasukkan ke satu kasus (mis. satu narasumber) dengan atribut seperti usia atau kelas.
- **Anotasi**: komentar pada bagian teks. **Memo**: catatan bebas, bisa dikaitkan ke dokumen atau kode.
- **Cari teks** dan **Frekuensi kata**. Kata umum bisa diabaikan lewat stopword.
- **Properti**: judul, peneliti, deskripsi proyek.

## Analisis
Tombol **Analisis** membuka tiga alat:
- **Matriks**: jumlah kutipan tiap kode di tiap dokumen.
- **Query gabungan**: teks yang dikode A dan B sekaligus, A di dekat B, atau A tanpa B.
- **Pohon kata**: kata yang sering muncul sesudah kata tertentu.

## Ekspor
Codebook dan kutipan bisa diekspor ke CSV dan XLSX. Kutipan juga ke laporan DOCX. Matriks ke CSV dan XLSX. Buka CSV di Excel lewat Data, From Text/CSV, bila hurufnya tampak aneh.

## Keamanan data
- Sebelum menghapus kode, folder, atau anotasi, NFreeVo membuat cadangan `nama.qdaproj.<waktu>.bak` di folder yang sama. Hanya 20 yang terbaru disimpan.
- Saat proyek dibuka ada berkas `nama.qdaproj.lock`. Jika NFreeVo tertutup paksa dan proyek menolak dibuka, pastikan tidak ada jendela NFreeVo lain, lalu hapus berkas `.lock` itu.
- Salin berkas `.qdaproj` ke tempat lain secara berkala. Itu satu-satunya berkas data.
- Proyek adalah basis data SQLite lokal. Saat proyek lama ditingkatkan, aplikasi membuat cadangan sebelum migrasi skema.
- Untuk memulihkan cadangan, tutup aplikasi, salin berkas `.qdaproj.<waktu>.bak` ke berkas baru dengan akhiran `.qdaproj` (jangan menimpa proyek asli), lalu buka salinan itu dari aplikasi.
- Migrasi otomatis mencakup skema proyek NFreeVo versi 1 sampai 6. Dukungan proyek Python v0.9.0 belum dinyatakan teruji tanpa fixture proyek lama.

## Framework Matrix

Buka Analisis, lalu tab Framework Matrix. Centang kode yang jadi kolom. Kosongkan pilihan kasus untuk memakai semua kasus, atau batasi dengan kategori. Klik Tampilkan.

Setiap sel berisi jumlah kutipan dari semua dokumen milik kasus itu. Klik angka untuk melihat kutipannya, lalu klik kutipan untuk membuka dokumen sumber. "tanpa dok." berarti kasus belum punya dokumen. Angka 0 berarti ada dokumen tetapi tidak ada kutipan. Ekspor XLSX atau CSV menyimpan isi kutipan beserta nama dokumen dan posisinya, dan filter yang dipakai ditulis di bawah tabel.

Untuk menulis ringkasan sebuah sel, klik angkanya, tulis di kotak Ringkasan, lalu Simpan ringkasan. Kutipan asli tetap ada di bawahnya. Sel berringkasan bergaris bawah tebal, dan ringkasan ikut diekspor.

## Analisis lanjutan (M5)

Buka Analisis, lalu pilih tab:

- **Query lanjutan**: pilih kode awal, tambahkan langkah (DAN, ATAU, KECUALI, DEKAT), lalu Jalankan. Langkah dihitung dari atas ke bawah. Isi nama dan Simpan query untuk menyimpan definisinya. Hasil tidak disimpan, query dijalankan ulang terhadap coding terbaru. Jika kode di dalam query dihapus, daftar query tersimpan menandainya.
- **Perbandingan**: bandingkan jumlah rujukan coding menurut kasus, dokumen, atau nilai atribut kasus. Klik angka untuk melihat kutipannya.
- **Pola kode**: lihat pasangan kode yang muncul di dokumen yang sama. Angkanya menghitung kemunculan, bukan kekuatan hubungan.

Filter atribut dan filter dokumen membatasi ketiga tab itu. Definisi lengkap ada di `docs/M5_ADVANCED_ANALYSIS.md`.
