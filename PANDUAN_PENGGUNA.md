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
- Sebelum menghapus kode, folder, atau anotasi, NFreeVo membuat cadangan `nama.qdaproj.<waktu>.bak` di folder yang sama. Hanya 20 yang terbaru disimpan. Untuk memulihkan, ganti nama cadangan menjadi `.qdaproj`.
- Saat proyek dibuka ada berkas `nama.qdaproj.lock`. Jika NFreeVo tertutup paksa dan proyek menolak dibuka, pastikan tidak ada jendela NFreeVo lain, lalu hapus berkas `.lock` itu.
- Salin berkas `.qdaproj` ke tempat lain secara berkala. Itu satu-satunya berkas data.
