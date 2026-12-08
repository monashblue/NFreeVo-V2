# M6 — Visualization

## Cakupan implementasi

- Menambahkan grafik batang horizontal pada hasil Pola Kode.
- Menampilkan jumlah rujukan per kode berdasarkan hasil `pattern_run` dari backend.
- Mengurutkan batang berdasarkan jumlah rujukan secara menurun.
- Tombol nilai pada setiap batang menjalankan `expression_run` untuk kode terkait dengan filter cakupan yang sama, lalu menampilkan kutipan sumber.
- Label teks dan tombol tetap tersedia sehingga informasi tidak bergantung pada warna atau hover; interaksi dapat dilakukan dengan keyboard.
- Tabel hasil Pola Kode tetap dipertahankan sebagai representasi data alternatif.

## File perubahan

- `app/ui/advanced.js` — render grafik dan interaksi menuju kutipan.
- `app/ui/style.css` — tata letak grafik responsif dengan token tema yang sudah ada.
- `app/tests/ui_test.py` — pemeriksaan grafik, jumlah bar, dan navigasi kutipan.
- `docs/DESIGN.md` — catatan implementasi M6.

## Pengujian
- Perhitungan rujukan, urutan batang, filter, dan kutipan ditangani oleh backend serta komponen UI yang konsisten.
- Klik nilai grafik meneruskan opsi `Sertakan sub-kode` yang dipakai saat grafik dihitung.

## Batasan

Grafik ini memvisualisasikan jumlah rujukan, bukan ukuran signifikansi atau kekuatan hubungan antarkode. Interpretasi tetap perlu mempertimbangkan konteks kutipan dan desain penelitian.
