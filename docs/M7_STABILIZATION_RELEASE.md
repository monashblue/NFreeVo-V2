# M7 — Stabilization and Release

## Status

**Belum siap rilis.** Paket sumber dibangun dan sebagian diuji, tetapi artefak ini tidak menyertakan pengujian UI/E2E atau fixture proyek lama. Instalasi, peningkatan dari versi sebelumnya, uninstall, dan pemulihan cadangan pada sistem bersih belum diverifikasi.

## Hasil pemeriksaan

| Area | Hasil |
|---|---|
| Regression | `cargo test --workspace`: lulus, 55 tes `nfreevo-core`; `nfreevo-store` tidak memiliki tes unit/integrasi dalam paket ini. |
| UI | `node app/ui/logic.test.js` tidak dapat dijalankan: berkas tidak ada. `app/tests/ui_test.py` dan E2E juga tidak disertakan. |
| Lint | `cargo clippy --workspace --all-targets` lulus dengan peringatan yang sudah ada pada manifest workspace, `framework.rs`, dan `view.rs`. |
| Format | `cargo fmt --all -- --check` menemukan perbedaan format pada banyak berkas; tidak dilakukan pemformatan massal agar perubahan tetap sempit. |
| Installer | `cargo tauri build` berhasil menghasilkan `NFreeVo_0.9.0_x64-setup.exe` (3.37 MiB). Installer belum dipasang, di-upgrade, atau di-uninstall untuk uji perilaku. |
| Keamanan | Pemeriksaan konfigurasi statis: CSP membatasi sumber ke diri sendiri dan IPC Tauri; capability hanya memberi `core:default` dan `dialog:default` pada jendela utama. Ini bukan audit keamanan formal. |
| Performa | Dataset besar dan beban analisis belum diuji. |

## Kompatibilitas dan pemulihan

Skema SQLite saat ini bernomor 6. Kode migrasi menaikkan skema yang lebih lama dan membuat cadangan sebelum perubahan. Belum tersedia fixture proyek Python v0.9.0, proyek rusak, atau cadangan lama untuk membuktikan kompatibilitas dan pemulihan ujung-ke-ujung.

Panduan pemulihan pengguna ada di `PANDUAN_PENGGUNA.md`. Pemulihan bersifat manual dengan membuka salinan cadangan berakhiran `.qdaproj`; proyek asli sebaiknya tidak ditimpa.

## Daftar sebelum rilis

- [ ] Pulihkan/sertakan suite tes store, UI, dan E2E lalu jalankan semuanya.
- [ ] Uji proyek Python v0.9.0 serta fixture proyek lama dan rusak.
- [ ] Uji backup dan restore pada salinan proyek.
- [ ] Uji install bersih, upgrade, reinstall, dan uninstall; pastikan data pengguna tetap ada.
- [ ] Ukur performa pada dataset representatif dan besar.
- [ ] Tinjau lisensi/notices dependensi dan metadata installer.
- [ ] Finalisasi catatan rilis setelah tes instalasi dan kompatibilitas selesai.
