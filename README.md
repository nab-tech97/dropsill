# Widget File

Seret PDF atau gambar ke tepi kanan layar, pilih tingkatnya, ambil hasilnya. Semuanya diproses di komputer sendiri, tanpa internet.

*A small Windows widget that compresses and merges PDFs and shrinks images when you drag them to the screen edge. Everything runs locally.*

> Masih dalam pengembangan. Yang sudah ada: kompres PDF, kompres gambar (JPG, PNG, WebP), dan gabung PDF di Windows.

## Cara pakai

1. Mulai menyeret file PDF atau gambar. Tab kecil muncul di tepi kanan layar.
2. Dekatkan filenya ke tab, lalu lepas di salah satu kotak:
   - **Paling kecil**, **Seimbang**, atau **Paling tajam**
   - **Batas ukuran**, kalau hasilnya harus di bawah angka tertentu, misalnya 1 MB
3. Seret hasilnya ke mana saja. Salinannya juga tersimpan di samping file asli.

File asli tidak pernah diubah. Yang dikecilkan hanya gambar di dalam PDF, jadi teks tetap tajam dan bisa disalin.

Untuk menggabung, lepaskan PDF di kotak Gabung, geser barisnya untuk mengatur urutan, lalu klik Gabungkan. Tautan, daftar isi, dan isian formulir tetap berfungsi. Tanda tangan digital tidak berlaku lagi di PDF gabungan.

Untuk gambar, data lokasi dan kamera tidak ikut ke salinan. Foto yang tersimpan sebagai PNG disimpan sebagai JPG supaya jauh lebih kecil; logo, tangkapan layar berisi tulisan, dan gambar transparan tetap PNG.

## Isi repo

| Folder | Isi |
|---|---|
| `mesin/` | Mesin kompres (Rust), bisa dipakai di sistem lain |
| `aplikasi/` | Aplikasi Windows (Tauri) dan robot ujinya |
| `uji/` | Percobaan awal yang mendasari rancangan |

Membuat sendiri: pasang Rust, lalu jalankan `npx @tauri-apps/cli@2 build` di folder `aplikasi`.

## Lisensi

MIT. Memakai [qpdf](https://github.com/qpdf/qpdf) (Apache-2.0), rumus warna cetak dari [pdf.js](https://github.com/mozilla/pdf.js) (Apache-2.0), [Tauri](https://github.com/tauri-apps/tauri) (MIT/Apache-2.0), [libwebp](https://chromium.googlesource.com/webm/libwebp) (BSD-3-Clause), dan [oxipng](https://github.com/oxipng/oxipng) (MIT).
