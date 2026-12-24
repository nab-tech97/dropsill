# Widget File

Seret PDF ke tepi kanan layar, pilih tingkatnya, ambil hasilnya. Semuanya diproses di komputer sendiri, tanpa internet.

*A small Windows widget that compresses PDFs when you drag them to the screen edge. Everything runs locally.*

> Masih dalam pengembangan. Yang sudah ada: kompres PDF di Windows.

## Cara pakai

1. Mulai menyeret file PDF. Tab kecil muncul di tepi kanan layar.
2. Dekatkan filenya ke tab, lalu lepas di salah satu kotak:
   - **Paling kecil**, **Seimbang**, atau **Paling tajam**
   - **Batas ukuran**, kalau hasilnya harus di bawah angka tertentu, misalnya 1 MB
3. Seret hasilnya ke mana saja. Salinannya juga tersimpan di samping file asli.

File asli tidak pernah diubah. Yang dikecilkan hanya gambar di dalam PDF, jadi teks tetap tajam dan bisa disalin.

## Isi repo

| Folder | Isi |
|---|---|
| `mesin/` | Mesin kompres (Rust), bisa dipakai di sistem lain |
| `aplikasi/` | Aplikasi Windows (Tauri) dan robot ujinya |
| `uji/` | Percobaan awal yang mendasari rancangan |

Membuat sendiri: pasang Rust, lalu jalankan `npx @tauri-apps/cli@2 build` di folder `aplikasi`.

## Lisensi

MIT. Memakai [qpdf](https://github.com/qpdf/qpdf) (Apache-2.0), rumus warna cetak dari [pdf.js](https://github.com/mozilla/pdf.js) (Apache-2.0), dan [Tauri](https://github.com/tauri-apps/tauri) (MIT/Apache-2.0).
