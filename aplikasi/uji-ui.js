// Uji antarmuka di Chromium dengan jembatan tiruan: node uji-ui.js KELUARAN
const { chromium } = require('playwright'), path = require('path'), OUT = process.argv[2];
(async () => {
  const b = await chromium.launch(); let gagal = 0;
  const cek = (n, ok, x = '') => { if (!ok) gagal++; console.log(ok ? 'LULUS' : 'GAGAL', n, x); };
  await Promise.all(['dark', 'light'].map(async tema => {
    const p = await b.newPage({ viewport: { width: 384, height: 560 }, deviceScaleFactor: 2, colorScheme: tema });
    p.on('pageerror', e => cek('galat halaman', false, e.message));
    await p.addInitScript(() => {
      const L = {}; window.P = []; window.kirim = (n, d) => L[n]({ payload: d }); window.jawab = {};
      window.__TAURI__ = { core: { invoke: async (n, a) => { P.push([n, a]); const j = jawab[n]; if (j === undefined) return; const v = typeof j === 'function' ? await j(a) : j; if (v?.galat) throw v.galat; return v; } },
        event: { listen: (n, f) => { L[n] = f; } } };
    });
    await p.goto('file://' + path.resolve(__dirname, 'ui/index.html'));
    const latar = tema === 'dark' ? 'linear-gradient(120deg,#16204A,#4A6BE0,#3B2A5C)' : 'repeating-linear-gradient(0deg,#fff 0 20px,#bcc4d6 20px 26px)';
    await p.addStyleTag({ content: `html{background:${latar}!important}` });
    const foto = async n => { await p.waitForTimeout(350); await p.screenshot({ path: `${OUT}/${n}-${tema}.png` }); };
    const k = (f, a) => p.evaluate(f, a), klik = s => p.click(s);
    const gambar = await k(() => { const c = document.createElement('canvas'); c.width = 48; c.height = 70; const g = c.getContext('2d'); g.fillStyle = '#4A6BE0'; g.fillRect(0, 0, 48, 70); g.fillStyle = '#E4775F'; g.fillRect(20, 30, 28, 20); return c.toDataURL(); });
    const S = { jalur: ['C:\\a\\Berkas-lamaran.pdf'], nama: 'Berkas-lamaran', total: 8.4e6, jenis: 'pdf', gambar, polos: false };
    const mulai = () => k(s => kirim('seret-mulai', s), S), dd = (type, x, y) => k(d => kirim('seret-gerak', d), { type, position: { x: x * 2, y: y * 2 } });
    await k(() => { jawab.buka = async a => { for (const [m, u] of [['kecil', 7e5], ['seimbang', 1.6e6], ['tajam', 4.2e6]]) kirim('taksir', { giliran: a.giliran, mode: m, ukuran: u }); return { n: 1, nama: 'Berkas-lamaran', total: 8.4e6, jenis: 'pdf', siap: true }; };
      jawab.kompres = () => new Promise(r => { window.jadi = r; }); });
    await mulai(); await foto('1-tab');
    await dd('over', 350, 280); await foto('2-pilih'); cek('taksiran tampil', (await p.innerText('[data-mode=kecil]')).includes('sekitar 700 KB'));
    const r = await p.locator('[data-mode=kecil]').boundingBox(); await dd('over', r.x + 40, r.y + 40); await foto('3-sorot');
    cek('sorotan ikut kursor', await p.locator('.kotak.aktif').getAttribute('data-mode') === 'kecil');
    await dd('leave', 0, 0); await p.waitForTimeout(250); cek('kembali ke tab saat menjauh', await p.isVisible('#tab'));
    await dd('over', 350, 280); await dd('drop', r.x + 40, r.y + 40); await k(() => { kirim('seret-selesai'); kirim('progres', .6); }); await foto('4-proses');
    cek('lepas di kotak langsung bekerja', await k(() => P.some(x => x[0] === 'kompres' && x[1].mode === 'kecil')));
    await k(() => jadi({ status: 'hasil', baru: 962000, lama: 8.4e6, file: ['Berkas-lamaran kecil.pdf'] })); await foto('5-hasil');
    await p.waitForTimeout(400); cek('hasil tidak ikut tertutup', await p.isVisible('#keluar'));
    await p.hover('#keluar'); await p.mouse.down(); await p.mouse.move(100, 200, { steps: 4 }); await p.mouse.up(); cek('seret keluar terpanggil sekali', await k(() => P.filter(x => x[0] === 'seret_keluar').length === 1));
    await klik('[data-aksi=ulangi]'); await klik('[data-mode=batas]'); await foto('6-batas');
    cek('izin mengetik dinyalakan', await k(() => P.filter(x => x[0] === 'ketik').at(-1)[1].boleh));
    await p.fill('#lain', '200'); await p.keyboard.press('Enter'); cek('ketikan dipakai', await k(() => P.at(-1)[1].kb === 200 || P.some(x => x[1]?.kb === 200)));
    await k(g => jadi({ status: 'sulit', baru: 195000, lama: 8.4e6, file: [], saran: 1e6, contoh: g }), gambar); await foto('7-sulit');
    await klik('.utama'); cek('saran dipakai', await k(() => P.filter(x => x[0] === 'kompres').at(-1)[1].kb === 1000));
    await k(() => jadi({ status: 'mentok', baru: 306000, lama: 8.4e6, file: [], berubah: true })); await foto('8-mentok');
    await k(() => { jawab.simpan = { status: 'hasil', baru: 306000, lama: 8.4e6, file: ['x.pdf'] }; }); await klik('.utama'); cek('simpan', await p.isVisible('#keluar'));
    await klik('.tutup'); cek('tutup', await p.isHidden('#panel'));
    // batal di tengah jalan, lalu jawaban lama tidak boleh muncul
    await mulai(); await dd('drop', 350, 280); await klik('[data-mode=tajam]'); await klik('[data-aksi=batal]'); await k(() => jadi({ status: 'hasil', baru: 1, lama: 2, file: ['y'] })); await p.waitForTimeout(50);
    cek('batal kembali ke pilihan', await p.isVisible('[data-mode=tajam]')); await klik('.tutup');
    await mulai(); await k(() => kirim('seret-selesai')); await p.waitForTimeout(650); cek('tab hilang kalau dilepas di tempat lain', await p.isHidden('#tab'));
    await k(() => { jawab.buka = { galat: 'sandi' }; }); await mulai(); await dd('over', 350, 280); await p.waitForTimeout(50); await dd('drop', 350, 280); await foto('9-sandi'); cek('PDF terkunci dijelaskan', (await p.innerText('#badan')).includes('dikunci'));
    // file besar: dilepas sebelum selesai dibaca
    await klik('.tutup'); await k(() => { jawab.buka = () => new Promise(r => { window.dibuka = r; }); }); await mulai(); await dd('over', 350, 280); await dd('drop', r.x + 40, r.y + 40); const n = await k(() => P.filter(x => x[0] === 'kompres').length);
    await k(() => dibuka({ n: 1, nama: 'Besar', total: 9e8, siap: true })); await p.waitForTimeout(50); cek('menunggu file besar lalu jalan', await k(n => P.filter(x => x[0] === 'kompres').length === n + 1, n)); await klik('[data-aksi=batal]'); await klik('.tutup');
    await k(g => kirim('awal', { otomatis: false, gambar: g }), gambar); await foto('10-awal');
    await klik('.tutup'); await k(s => kirim('dipilih', { ...s, nama: 'Nama file yang sangat panjang sekali untuk panel kecil.<b>', polos: true }), S); await foto('11-panjang');
    cek('nama panjang tidak melebar', await k(() => badan.scrollWidth <= badan.clientWidth));
    // Gambar
    await klik('.tutup'); await k(g => { jawab.buka = async a => { for (const [m, u] of [['kecil', 183e3], ['seimbang', 505e3], ['tajam', 5.2e6]]) kirim('taksir', { giliran: a.giliran, mode: m, ukuran: u }); return { n: 1, nama: 'IMG_2041', total: 5.2e6, jenis: 'gambar', mini: g, siap: true }; }; }, gambar);
    await k(s => kirim('dipilih', { ...s, jalur: ['C:\\a\\IMG_2041.png'], nama: 'IMG_2041', total: 5.2e6, jenis: 'gambar' }), S); await foto('12-foto'); cek('tingkat yang percuma ditandai', (await p.innerText('[data-mode=tajam]')).includes('tidak mengecil'));
    await klik('[data-mode=batas]'); await foto('13-batas-foto'); cek('batas untuk gambar', await p.isVisible('[data-kb="100"]')); await klik('[data-kb="100"]');
    await k(g => jadi({ status: 'sulit', baru: 98000, lama: 5.2e6, file: [], saran: 15e4, contoh: g }), gambar); await foto('14-buram'); cek('peringatan gambar', (await p.innerText('#badan')).includes('buram'));
    await klik('.utama'); await k(() => jadi({ status: 'hasil', baru: 183000, lama: 5.2e6, file: ['IMG_2041 kecil.jpg'], catatan: 'Foto PNG disimpan sebagai JPG supaya jauh lebih kecil.' })); await foto('15-hasil-foto'); await klik('.tutup');
    await k(() => { jawab.buka = { galat: 'animasi' }; }); await k(s => kirim('dipilih', { ...s, jenis: 'campur', jalur: ['a', 'b'] }), S); await foto('16-animasi'); cek('gambar bergerak dijelaskan', (await p.innerText('#badan')).includes('bergerak'));
    // Gabung PDF
    await klik('.tutup'); const D = { 'C:\\a\\2 Ijazah.pdf': 2, 'C:\\a\\10 Sertifikat.pdf': 4, 'C:\\a\\1 Surat lamaran kerja yang namanya panjang.pdf': 1, 'C:\\b\\KTP.pdf': 1 };
    await k(D => { jawab.buka = async () => ({ n: 3, total: 4.1e6, jenis: 'pdf', siap: true }); jawab.daftar = async a => a.jalur.map(j => ({ jalur: j, nama: j.split('\\').pop().replace('.pdf', ''), ...(D[j] ? { hal: D[j] } : { galat: 'sandi' }) })); jawab.gabung = () => new Promise(r => { window.jadi = r; }); }, D);
    const J = Object.keys(D), nama = () => p.locator('.baris .nama').allInnerTexts(), pendek = async () => (await nama()).map(s => s.split(' ')[0]).join();
    await k(s => kirim('seret-mulai', s), { ...S, jalur: J.slice(0, 3), total: 4.1e6 }); await dd('over', 350, 280); await p.waitForTimeout(250);
    const q = await p.locator('[data-mode=gabung]').boundingBox(); await dd('over', q.x + 50, q.y + 20); await foto('20-pilih-gabung'); cek('kotak Gabung tersorot', await p.locator('.kotak.aktif').getAttribute('data-mode') === 'gabung');
    await dd('drop', q.x + 50, q.y + 20); await k(() => kirim('seret-selesai')); await foto('21-daftar'); cek('urut menurut nama, angka benar', await pendek() === '1,2,10', await pendek());
    await p.waitForTimeout(400); cek('daftar tetap terbuka', await p.isVisible('.daftar'));
    const br = n => p.locator('.baris').nth(n).boundingBox(); let x = await br(2);
    await p.mouse.move(x.x + 20, x.y + 25); await p.mouse.down(); await p.mouse.move(x.x + 22, x.y - 85, { steps: 8 }); await foto('22-memindah'); await p.mouse.up(); cek('geser baris ke atas', await pendek() === '10,1,2', await pendek());
    await p.focus('.baris[data-i="0"]'); await p.keyboard.press('ArrowDown'); cek('pindah dengan panah', await pendek() === '1,10,2', await pendek());
    await k(j => kirim('seret-tambah', { jalur: j }), ['C:\\b\\foto.jpg']); await dd('over', 250, 300); await dd('drop', 250, 300); cek('gambar tidak masuk daftar', (await nama()).length === 3);
    await k(j => kirim('seret-tambah', { jalur: j }), ['C:\\b\\Rahasia.pdf', J[3]]); await dd('over', 250, 300); await foto('23-menambah'); await dd('drop', 250, 300); await k(() => kirim('seret-selesai')); await foto('24-bertambah');
    cek('tambahan di bawah, yang terkunci disebut', await pendek() === '1,10,2,KTP' && (await p.innerText('#badan')).includes('Rahasia dilewati karena dikunci'), await pendek());
    await p.waitForTimeout(400); await p.hover('.baris[data-i="1"]'); await foto('25-keluarkan'); await klik('[data-buang="1"]'); cek('keluarkan satu file', await pendek() === '1,2,KTP');
    await klik('[data-aksi=gabungkan]'); await k(() => kirim('progres', .4)); await foto('26-proses'); cek('urutan dikirim', await k(() => P.filter(x => x[0] === 'gabung').at(-1)[1].jalur.map(s => s.split('\\').pop()[0]).join('')) === '12K');
    await klik('[data-aksi=batal]'); cek('batal kembali ke daftar', (await nama()).length === 3); await klik('[data-aksi=gabungkan]');
    await k(() => jadi({ status: 'hasil', baru: 1.23e6, lama: 1.4e6, halaman: 4, file: ['1 Surat lamaran kerja yang namanya panjang gabungan.pdf'] })); await foto('27-hasil'); await klik('[data-aksi=ulangi]'); cek('Ulangi kembali ke daftar', (await nama()).length === 3);
    await k(j => kirim('tambah', j), [...J, ...J]); await k(() => { k.daftar[0].tanda = true; k.info = 'Nama file yang agak panjang sekali untuk satu baris dilewati karena dikunci kata sandi.'; tampil('gabung'); }); await foto('28-banyak'); cek('daftar panjang muat', await k(() => panel.offsetHeight <= innerHeight - 16), await k(() => panel.offsetHeight)); await klik('.tutup');
    await k(() => { jawab.daftar = async a => a.jalur.map(j => ({ jalur: j, nama: 'Berkas-lamaran', hal: 12 })); }); await k(s => kirim('dipilih', s), S); await k(() => { jawab.buka = async () => ({ n: 1, nama: 'Berkas', total: 9e5, jenis: 'pdf', siap: true }); }); await klik('[data-mode=gabung]'); await foto('29-satu'); cek('satu PDF: tombol menunggu', await p.isDisabled('[data-aksi=gabungkan]')); await klik('.tutup');
  }));
  await b.close(); process.exit(gagal ? 1 : 0);
})();
