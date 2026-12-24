'use strict';
const T = window.__TAURI__;
const panggil = (n, a) => T.core.invoke(n, a);
const $ = s => document.querySelector(s);
const tab = $('#tab'), panel = $('#panel'), badan = $('#badan');

const ikon = (d, s = 22, w = 1.6) => `<svg aria-hidden="true" width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round">${d}</svg>`;
const FOLDER = ikon('<path d="M4 7a2 2 0 0 1 2-2h3.5l2 2.500H18a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z"/>', 18);
const ULANG = ikon('<path d="M5 12a7 7 0 1 0 2.200-5.100M5 4v4h4"/>', 18);
const AWAS = ikon('<path d="M12 4l9 16H3z"/><path d="M12 10v4M12 17h.01"/>', 24, 1.8);
const TUTUP = `<button class="tutup" data-aksi="tutup" aria-label="Tutup">${ikon('<path d="M7 7l10 10M17 7L7 17"/>', 18, 1.8)}</button>`;
const SILANG = ikon('<path d="M7 7l10 10M17 7L7 17"/>', 16, 1.8);
const kertas = (t, warna) => `<svg role="img" aria-label="${t}" width="30" height="36" viewBox="0 0 40 48" style="filter:drop-shadow(0 3px 6px rgba(0,0,0,.22))"><path d="M6 1h20l12 12v29a5 5 0 0 1-5 5H6a5 5 0 0 1-5-5V6a5 5 0 0 1 5-5z" fill="#FFF"/><path d="M26 1l12 12H30a4 4 0 0 1-4-4z" fill="#D4D8E2"/><text x="19.500" y="36" text-anchor="middle" font-size="12" font-weight="700" fill="${warna}">${t}</text></svg>`;
const PDF = kertas('PDF', '#D92D3A'), KERTAS_KECIL = PDF.replace('width="30" height="36"', 'width="20" height="24"');
const GAMBAR = '<svg role="img" aria-label="Gambar" width="30" height="36" viewBox="0 0 40 48" style="filter:drop-shadow(0 3px 6px rgba(0,0,0,.22))"><path d="M6 1h20l12 12v29a5 5 0 0 1-5 5H6a5 5 0 0 1-5-5V6a5 5 0 0 1 5-5z" fill="#FFF"/><path d="M26 1l12 12H30a4 4 0 0 1-4-4z" fill="#D4D8E2"/><circle cx="12.500" cy="21" r="3.500" fill="#F2A33A"/><path d="M6 40l9-11 6 7 4-5 8 9z" fill="#1E9E6A"/></svg>';
const lembar = (w, h) => `<svg aria-hidden="true" width="26" height="26" viewBox="0 0 26 26" fill="none"><rect x="4" y="2" width="18" height="22" rx="4" stroke="currentColor" stroke-opacity=".6" stroke-width="1.4"/><rect x="${13 - w / 2}" y="${21.5 - h}" width="${w}" height="${h}" rx="2" fill="currentColor"/></svg>`;
const UKUR = '<svg aria-hidden="true" width="26" height="26" viewBox="0 0 26 26" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"><path d="M4 8h18M4 18h18"/><circle cx="16" cy="8" r="3" fill="currentColor"/><circle cx="9" cy="18" r="3" fill="currentColor"/></svg>';
const GABUNG = ikon('<rect x="4" y="8" width="11" height="12" rx="2"/><path d="M9 8V6a2 2 0 0 1 2-2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-3"/>');
const PEGANG = `<svg aria-hidden="true" width="12" height="18" viewBox="0 0 12 18" fill="currentColor">${[3, 9, 15].map(y => `<circle cx="3" cy="${y}" r="1.5"/><circle cx="9" cy="${y}" r="1.5"/>`).join('')}</svg>`;
const TINGKAT = [['kecil', lembar(6, 8), 'Paling kecil'], ['seimbang', lembar(9, 12), 'Seimbang'], ['tajam', lembar(13, 17), 'Paling tajam'], ['batas', UKUR, 'Batas ukuran']];

const aman = s => String(s).replace(/[&<>"]/g, c => `&#${c.charCodeAt(0)};`);
/** 1 KB = 1000 byte, sama dengan yang dipakai mesin */
function ukuran(b) {
  if (b < 999500) return [String(Math.max(1, Math.round(b / 1000))), 'KB'];
  const m = b / 1e6;
  return [(m < 99.95 ? m.toFixed(1).replace('.0', '') : String(Math.round(m))).replace('.', ','), 'MB'];
}
const teksUkuran = b => ukuran(b).join(' ');

// ---------- Keadaan ----------
let k = kosong();
function kosong() {
  return { layar: 'sembunyi', menyeret: false, dilepas: false, file: null, taksir: {}, mode: null, sorot: null, hasil: null, buka: 0, daftar: null, tambah: null, info: '' };
}
let giliran = 0, tunda = 0, pintaBuka = 0;

const foto = () => k.file.jenis === 'gambar';
const lambang = () => k.file.mini ? `<span class="mini" role="img" aria-label="Gambar" style="background-image:url(${k.file.mini})"></span>` : k.file.jenis === 'pdf' ? PDF : GAMBAR;
const judul = () => k.file.n > 1 ? `${k.file.n} ${{ pdf: 'PDF', gambar: 'gambar' }[k.file.jenis] ?? 'file'}` : aman(k.file.nama);
const kepala = () => `<div class="kepala">${lambang()}<div><span class="nama">${judul()}</span><span class="redup">${teksUkuran(k.file.total)}</span></div></div>`;

const perkiraan = u => u > k.file.total * .97 ? 'tidak mengecil' : `sekitar ${teksUkuran(u)}`;

const LAYAR = {
  pilih() {
    const kotak = TINGKAT.map(([m, i, t]) => {
      const u = k.taksir[m], s = m === 'batas' ? (k.file.n > 1 ? 'tiap file' : `misalnya ${foto() ? '200 KB' : '1 MB'}`) : u ? perkiraan(u) : 'menghitung…';
      return `<button class="kotak ${(k.sorot ?? 'seimbang') === m ? 'aktif' : ''}" data-mode="${m}">${i}<span><b>${t}</b><small>${s}</small></span></button>`;
    }).join('');
    const ttd = k.file.tanda ? '<span class="redup">PDF ini bertanda tangan digital. Tanda tangannya tidak berlaku lagi di salinan yang dikecilkan.</span>' : '';
    const gabung = k.file.jenis === 'pdf' ? `<button class="kotak lebar ${k.sorot === 'gabung' ? 'aktif' : ''}" data-mode="gabung">${GABUNG}<b>${k.file.n > 1 ? 'Gabung jadi satu' : 'Gabung dengan PDF lain'}</b></button>` : '';
    return kepala() + `<div class="dua">${kotak}${gabung}</div>` + ttd;
  },
  gabung() {
    const d = k.daftar, n = d.length;
    const baris = d.map((f, i) => `<li class="baris" data-i="${i}" tabindex="0" aria-label="${aman(f.nama)}, ${f.hal} halaman, urutan ${i + 1} dari ${n}. Panah atas atau bawah untuk memindah.">${PEGANG}${KERTAS_KECIL}<span class="nama">${aman(f.nama)}</span><span class="hal">${f.hal} hal</span><button data-buang="${i}" aria-label="Keluarkan ${aman(f.nama)}">${SILANG}</button></li>`).join('');
    return `<div class="tajuk">Gabung ${n || ''} PDF</div><div class="tumpuk rapat">${n ? `<ol class="daftar ${k.info || d.some(f => f.tanda) ? 'pendek' : ''}">${baris}</ol>` : ''}<button class="taruh" data-aksi="pilihfile">${k.membaca ? 'Membaca…' : 'Lepas PDF lain di sini'}</button></div>
      ${k.info ? `<span class="redup">${aman(k.info)}</span>` : ''}${d.some(f => f.tanda) ? '<span class="redup">Tanda tangan digital tidak berlaku lagi di PDF gabungan.</span>' : ''}
      <button class="utama" data-aksi="gabungkan" ${n < 2 ? 'disabled' : ''}>${n < 2 ? 'Tambah PDF dulu' : 'Gabungkan'}</button>`;
  },
  batas() {
    const p = (foto() ? [100, 200, 500, 1000] : [200, 500, 1000, 2000]).map(v => `<button class="pil" data-kb="${v}">${teksUkuran(v * 1000)}</button>`).join('');
    return kepala() + `<div class="tumpuk" style="gap:10px"><span class="redup">${k.file.n > 1 ? 'Tiap file harus di bawah' : 'Harus di bawah'}</span><div class="dua">${p}</div>
      <label class="redup" for="lain" style="margin-top:4px">Atau ketik sendiri</label>
      <form class="isian" id="ketik"><input id="lain" inputmode="numeric" autocomplete="off" maxlength="6" placeholder="misalnya 800"><span class="redup">KB</span><button class="aktif">Kecilkan</button></form></div>`;
  },
  proses() {
    return `<div><div class="cincin"><svg width="124" height="124" role="img" aria-label="Kemajuan"><circle cx="62" cy="62" r="52"/><circle class="maju" cx="62" cy="62" r="52" stroke-dasharray="326.7" stroke-dashoffset="326.7"/></svg><span>0%</span></div>
      <div class="tengah redup" style="padding-top:14px;font-size:14px">${{ gabung: `Menggabungkan ${k.daftar?.length} PDF`, kecil: 'Mengecilkan ke ukuran paling kecil', seimbang: 'Mengecilkan dengan mutu seimbang', tajam: 'Mengecilkan, gambar tetap tajam' }[k.mode.mode] ?? `Mengecilkan ke ${teksUkuran(k.mode.kb * 1000)}`}</div></div>
      <button class="kedua" data-aksi="batal">Batal</button>`;
  },
  hasil() {
    const h = k.hasil, [a, s] = ukuran(h.baru);
    return `<div class="tengah"><div class="angka"><b>${h.halaman ?? a}</b>${h.halaman ? 'halaman' : s}</div><span class="redup" style="font-size:14px">${h.halaman ? `${k.daftar.length} PDF jadi satu, ${a} ${s}` : `dari ${teksUkuran(h.lama)}`}</span></div>
      <button class="keluar" id="keluar">${lambang()}<div><b>Seret ke mana saja</b><small>${h.file.length > 1 ? `${h.file.length} file` : aman(h.file[0])}</small></div></button>
      ${h.catatan ? `<span class="redup">${aman(h.catatan)}</span>` : ''}
      <div class="dua" style="margin:0"><button class="kedua" data-aksi="folder">${FOLDER}Folder</button><button class="kedua" data-aksi="ulangi">${ULANG}Ulangi</button></div>`;
  },
  sulit() {
    const h = k.hasil, b = teksUkuran(k.mode.kb * 1000), s = h.saran && teksUkuran(h.saran);
    return `<div class="tajuk">${AWAS}${foto() ? 'Gambar akan buram' : 'Teks akan sulit dibaca'}</div><div class="contoh" role="img" aria-label="Contoh hasil"${h.contoh ? ` style="background-image:url(${h.contoh})"` : ''}></div>
      <span class="redup">Begini hasilnya di ${b}.${s ? ` Di ${s} ${foto() ? 'gambarnya' : 'teksnya'} masih jelas.` : ''}</span>
      <div class="tumpuk">${s ? `<button class="utama" data-kb="${h.saran / 1000}">Pakai ${s}</button>` : ''}<button class="kedua" data-aksi="simpan">Tetap ${b}</button></div>`;
  },
  mentok() {
    const h = k.hasil, [a, s] = ukuran(h.baru);
    return `<div class="tajuk">${AWAS}Tidak bisa ${teksUkuran(k.mode.kb * 1000)}</div><div class="tumpuk" style="gap:6px"><div class="angka sedang"><b>${a}</b>${s}</div>
      <span class="redup">${h.berubah ? 'Ini ukuran terkecil yang isinya masih jelas dibaca.' : `File ini sudah sekecil mungkin.${foto() ? '' : ' Isinya kebanyakan teks dan huruf, bukan gambar.'}`}</span></div>
      <div class="tumpuk">${h.berubah ? `<button class="utama" data-aksi="simpan">Simpan ${a} ${s}</button>` : ''}<button class="kedua" data-aksi="ulangi">Pilih ukuran lain</button></div>`;
  },
  tetap() {
    const di = k.mode.kb ? `File ini sudah di bawah ${teksUkuran(k.mode.kb * 1000)}.` : 'File ini tidak bisa dibuat lebih kecil lagi.';
    return `<div class="tajuk" style="color:inherit">Sudah kecil</div><span class="redup">${di} Ukurannya ${teksUkuran(k.hasil.lama)}, jadi tidak ada salinan baru yang dibuat.</span><button class="kedua" data-aksi="tutup">Tutup</button>`;
  },
  galat() {
    return `<div class="tajuk">${AWAS}${aman(k.galat[0])}</div><span class="redup">${aman(k.galat[1])}</span><button class="kedua" data-aksi="tutup">Tutup</button>`;
  },
  awal() {
    return `<div class="tajuk">Seret file ke tepi kanan</div><span class="redup">Tab kecil muncul di tepi layar setiap kali Anda menyeret PDF atau gambar. Semuanya diproses di komputer ini, tanpa internet.</span>
      <button class="utama" data-aksi="pilihfile">Pilih file</button>
      <div class="saklar"><span id="ls">Nyala bersama Windows</span><button role="switch" aria-labelledby="ls" aria-checked="${!!k.otomatis}" data-aksi="otomatis"></button></div>`;
  },
};

function tampil(layar) {
  const lama = k.layar;
  k.layar = layar;
  document.body.dataset.layar = layar;
  tab.hidden = layar !== 'tab';
  panel.hidden = layar === 'sembunyi' || layar === 'tab';
  if (!panel.hidden) badan.innerHTML = LAYAR[layar]() + (k.menyeret ? '' : TUTUP);
  if (panel.hidden && layar === 'sembunyi') badan.innerHTML = '';
  potret();
  if (layar !== 'sembunyi') lapor();
  if ((layar === 'batas') !== (lama === 'batas')) panggil('ketik', { boleh: layar === 'batas' });
  if (layar === 'batas') setTimeout(() => $('#lain')?.focus(), 60);
}
/** Hanya bagian yang terlihat yang menangkap mouse; sisanya tembus ke jendela di belakang */
function lapor() {
  const layar = k.layar, r = (tab.hidden ? panel : tab), w = r.offsetWidth, h = r.offsetHeight;
  panggil('area', { x: innerWidth - w - (tab.hidden ? 16 : 0), y: (innerHeight - h) / 2, w, h, panel: tab.hidden, daftar: layar === 'gabung' || (!!k.daftar && layar === 'proses') });
}
/** Potongan gambar layar yang buram harus sejajar dengan layar aslinya */
function potret() {
  for (const e of [tab, panel]) if (!e.hidden) {
    const p = e.querySelector('.potret'), w = e.offsetWidth, h = e.offsetHeight;
    Object.assign(p.style, { width: innerWidth + 'px', height: innerHeight + 'px', left: -(innerWidth - w - (e === panel ? 16 : 0)) + 'px', top: -(innerHeight - h) / 2 + 'px' });
  }
}
function sembunyi() {
  clearTimeout(tunda);
  if (k.layar === 'proses') panggil('batal');
  k = kosong(); giliran++; pintaBuka = 0;
  tampil('sembunyi');
  panggil('sembunyi');
}

async function buka(jalur) {
  const g = ++giliran;
  pintaBuka = g;
  k.taksir = {};
  try {
    const f = await panggil('buka', { jalur, giliran: g });
    if (g !== giliran) return;
    k.file = f;
    if (k.menunggu) { const m = k.menunggu; k.menunggu = null; return mulai(m); }
    if (k.layar === 'pilih') tampil('pilih');
  } catch (e) { if (g === giliran && e !== 'batal') galat(e); }
}
function galat(e) {
  k.galat = e === 'sandi' ? ['PDF ini dikunci', 'Buka dulu kata sandinya di aplikasi PDF, simpan, lalu coba lagi.']
    : e === 'rusak' ? ['File tidak bisa dibaca', 'Isinya rusak atau tidak cocok dengan jenisnya. File asli tidak diubah.']
    : e === 'animasi' ? ['Gambar bergerak', 'Gambar bergerak belum bisa dikecilkan, karena gerakannya akan hilang.']
    : e === 'simpan' ? ['Tidak bisa menyimpan', 'Folder asal dan folder Download tidak bisa ditulisi. File asli tidak diubah.']
    : ['Terjadi masalah', String(e)];
  if (k.menyeret && !k.dilepas) return;   // tunggu sampai dilepas, jangan mengganggu seretan
  tampil('galat');
}
async function mulai(mode) {
  if (k.galat) return galat2();
  if (!k.file.siap) { k.mode = mode; k.menunggu = mode; return tampil('proses'); }
  const g = giliran;
  k.mode = mode;
  tampil('proses');
  try {
    const h = await panggil('kompres', { mode: mode.mode, kb: mode.kb ?? 0 });
    if (g !== giliran) return;
    k.hasil = h;
    tampil(h.status);
  } catch (e) { if (g === giliran && e !== 'batal') galat(e); }
}
const galat2 = () => tampil('galat');
function pilihMode(m) { m === 'gabung' ? bukaDaftar() : m === 'batas' ? tampil('batas') : mulai({ mode: m }); }

// ---------- Gabung PDF ----------
const urut = v => [...v].sort((a, b) => a.localeCompare(b, 'id', { numeric: true }));
function bukaDaftar() {
  if (k.galat && k.file.n === 1) return galat2();
  giliran++; pintaBuka = 0;
  Object.assign(k, { daftar: [], galat: null, mode: { mode: 'gabung' } });
  return tambahkan(k.jalur);
}
/** File baru selalu masuk di bawah; yang tidak bisa dipakai disebutkan namanya */
async function tambahkan(jalur) {
  const pdf = urut(jalur.filter(p => /\.pdf$/i.test(p))), g = giliran;
  if (!pdf.length) return;
  k.membaca = (k.membaca ?? 0) + 1; k.info = '';
  tampil('gabung');
  try {
    const v = await panggil('daftar', { jalur: pdf });
    if (g !== giliran) return;
    const salah = v.filter(f => f.galat);
    k.daftar.push(...v.filter(f => !f.galat));
    if (salah.length) k.info = salah.length > 1 ? `${salah.length} file dilewati karena dikunci atau rusak.` : `${salah[0].nama} dilewati karena ${salah[0].galat === 'sandi' ? 'dikunci kata sandi' : 'tidak bisa dibaca'}.`;
  } catch (e) { if (g === giliran) k.info = 'File tidak bisa dibaca.'; }
  if (g !== giliran) return;
  k.membaca--;
  if (k.layar !== 'gabung') return;
  tampil('gabung');
  const d = $('.daftar'); if (d) d.scrollTop = d.scrollHeight;
}
async function gabungkan() {
  const g = giliran;
  tampil('proses');
  try {
    const h = await panggil('gabung', { jalur: k.daftar.map(f => f.jalur) });
    if (g !== giliran) return;
    k.hasil = h;
    tampil('hasil');
  } catch (e) { if (g === giliran && e !== 'batal') galat(e); }
}
function pindahkan(dari, ke) {
  k.daftar.splice(ke, 0, ...k.daftar.splice(dari, 1));
  const y = $('.daftar').scrollTop;
  tampil('gabung');
  $('.daftar').scrollTop = y;
}
const JARAK = 60;   // tinggi baris ditambah selanya
badan.addEventListener('pointerdown', e => {
  const b = e.target.closest('.baris');
  if (!b || e.button || e.target.closest('button')) return;
  const d = b.parentElement, i = +b.dataset.i, y0 = e.clientY, s0 = d.scrollTop, lain = [...d.children];
  let y = y0, ke = i, jalan = true;
  b.setPointerCapture(e.pointerId);
  d.classList.add('memindah'); b.classList.add('diangkat');
  const gambar = () => {
    if (!jalan) return;
    const r = d.getBoundingClientRect();
    if (y < r.top + 24) d.scrollTop -= 6; else if (y > r.bottom - 24) d.scrollTop += 6;
    const batas = v => Math.max(-i * JARAK, Math.min((lain.length - 1 - i) * JARAK, v)), dy = batas(y - y0 + d.scrollTop - s0);
    ke = i + Math.round(dy / JARAK);
    b.style.transform = `translateY(${dy}px)`;
    lain.forEach((l, j) => { if (l !== b) l.style.transform = j > i && j <= ke ? `translateY(${-JARAK}px)` : j < i && j >= ke ? `translateY(${JARAK}px)` : ''; });
    requestAnimationFrame(gambar);
  };
  const gerak = m => { y = m.clientY; }, henti = m => {
    jalan = false;
    b.removeEventListener('pointermove', gerak); b.removeEventListener('pointerup', henti); b.removeEventListener('pointercancel', henti);
    if (k.layar === 'gabung' && b.isConnected) pindahkan(i, m.type === 'pointerup' ? ke : i);
  };
  b.addEventListener('pointermove', gerak); b.addEventListener('pointerup', henti); b.addEventListener('pointercancel', henti);
  requestAnimationFrame(gambar);
});
badan.addEventListener('keydown', e => {
  const b = e.target.closest('.baris'), g = { ArrowUp: -1, ArrowDown: 1 }[e.key];
  if (!b || !g) return;
  e.preventDefault();
  const i = +b.dataset.i, j = i + g;
  if (j < 0 || j >= k.daftar.length) return;
  pindahkan(i, j);
  $(`.baris[data-i="${j}"]`).focus();
});
const siapTambah = ya => $('.taruh')?.classList.toggle('aktif', ya);
function seretTambah(e) {
  if (!k.tambah) return;
  if (e.type === 'leave') return siapTambah(false);
  if (e.type !== 'drop') return siapTambah(true);
  const j = k.tambah; k.tambah = null;
  tambahkan(j);
}

// ---------- Seretan dari luar ----------
function mulaiSeret({ jalur, nama, total, jenis, gambar, polos }) {
  if (k.layar === 'proses') return;   // jangan memotong pekerjaan yang berjalan
  clearTimeout(tunda); giliran++; pintaBuka = 0;
  k = kosong();
  Object.assign(k, { menyeret: true, jalur, file: { n: jalur.length, nama, total, jenis, siap: false } });
  latar(gambar, polos);
  tampil('tab');
}
function latar(gambar, polos) {
  document.documentElement.style.setProperty('--potret', gambar ? `url(${gambar})` : 'none');
  document.body.classList.toggle('polos', polos || !gambar);
}
function selesaiSeret() {
  if (k.tambah) return void setTimeout(() => { k.tambah = null; $('.taruh')?.classList.remove('siap', 'aktif'); }, 500);
  if (!k.menyeret) return;
  k.menyeret = false;
  if (k.dilepas) return;
  clearTimeout(tunda);
  tunda = setTimeout(() => { if (!k.dilepas) sembunyi(); }, 500);
}
const kotakDi = p => document.elementFromPoint(p.x / devicePixelRatio, p.y / devicePixelRatio)?.closest('[data-mode]')?.dataset.mode ?? null;
function sorot(m) {
  if (k.sorot === m) return;
  k.sorot = m;
  for (const b of badan.querySelectorAll('[data-mode]')) b.classList.toggle('aktif', b.dataset.mode === (m ?? 'seimbang'));
}
function seret({ payload: e }) {
  if (k.layar === 'gabung') return seretTambah(e);
  if (e.type === 'enter' || e.type === 'over') {
    if (!k.menyeret && k.layar !== 'tab') return;
    clearTimeout(tunda);
    if (k.layar === 'tab') { tampil('pilih'); if (!pintaBuka) buka(k.jalur); }
    sorot(kotakDi(e.position));
  } else if (e.type === 'leave') {
    if (k.layar !== 'pilih' || !k.menyeret || k.dilepas) return;
    sorot(null); clearTimeout(tunda);
    tunda = setTimeout(() => { if (k.menyeret && !k.dilepas) tampil('tab'); }, 180);
  } else if (e.type === 'drop' && k.jalur && !k.dilepas) {
    clearTimeout(tunda);
    const m = kotakDi(e.position);
    k.dilepas = true; k.menyeret = false; k.sorot = null;
    if (!pintaBuka) buka(k.jalur);
    if (k.galat) return tampil('galat');
    m ? pilihMode(m) : tampil('pilih');
  }
}

// ---------- Klik dan tombol ----------
badan.addEventListener('click', async e => {
  const b = e.target.closest('button');
  if (!b || b.id === 'keluar' || b.closest('form')) return;
  if (b.dataset.mode) return pilihMode(b.dataset.mode);
  if (b.dataset.buang) { k.daftar.splice(+b.dataset.buang, 1); k.info = ''; return tampil('gabung'); }
  if (b.dataset.kb) return mulai({ mode: 'batas', kb: +b.dataset.kb });
  switch (b.dataset.aksi) {
    case 'tutup': return sembunyi();
    case 'batal': giliran++; panggil('batal'); k.menunggu = null; if (k.daftar) return tampil('gabung'); return k.file.siap ? tampil('pilih') : sembunyi();
    case 'gabungkan': return gabungkan();
    case 'ulangi': k.hasil = null; return tampil(k.daftar ? 'gabung' : 'pilih');
    case 'folder': return panggil('folder').catch(galat);
    case 'pilihfile': return panggil('pilihfile');
    case 'otomatis': k.otomatis = await panggil('otomatis', { nyala: !k.otomatis }); return tampil('awal');
    case 'simpan': try { k.hasil = await panggil('simpan'); tampil('hasil'); } catch (x) { galat(x); }
  }
});
badan.addEventListener('submit', e => {
  e.preventDefault();
  const v = parseInt($('#lain').value.replace(/\D/g, ''), 10);
  if (v >= 10) mulai({ mode: 'batas', kb: v }); else $('#lain').select();
});
// Seret hasil keluar: mulai setelah mouse bergeser sedikit, supaya klik biasa tidak memicunya
badan.addEventListener('pointerdown', e => {
  if (!e.target.closest('#keluar') || e.button) return;
  const { screenX: x, screenY: y } = e;
  const g = m => { if (Math.hypot(m.screenX - x, m.screenY - y) > 5) { henti(); panggil('seret_keluar').catch(galat); } };
  const henti = () => { removeEventListener('pointermove', g); removeEventListener('pointerup', henti); };
  addEventListener('pointermove', g); addEventListener('pointerup', henti);
});
addEventListener('keydown', e => {
  if (e.key === 'Escape') sembunyi();
  if (e.key === 'F5' || (e.ctrlKey && 'rRpPfF'.includes(e.key))) e.preventDefault();
});
addEventListener('contextmenu', e => e.preventDefault());

T.event.listen('seret-mulai', e => mulaiSeret(e.payload));
T.event.listen('seret-selesai', selesaiSeret);
T.event.listen('seret-batal', () => { if (k.menyeret && !k.dilepas) sembunyi(); });
T.event.listen('taksir', ({ payload: p }) => {
  if (p.giliran !== pintaBuka) return;
  k.taksir[p.mode] = p.ukuran;
  const s = badan.querySelector(`[data-mode=${p.mode}] small`);
  if (s) s.textContent = perkiraan(p.ukuran);
});
T.event.listen('progres', ({ payload: p }) => {
  const c = badan.querySelector('.maju');
  if (!c) return;
  c.style.strokeDashoffset = 326.7 * (1 - p);
  badan.querySelector('.cincin span').textContent = `${Math.round(p * 100)}%`;
});
// Dari menu tray: panel sambutan, atau file yang dipilih lewat jendela Windows
T.event.listen('awal', ({ payload: p }) => { if (k.layar === 'proses') return; giliran++; k = kosong(); k.otomatis = p.otomatis; latar(p.gambar, p.polos); tampil('awal'); });
T.event.listen('dipilih', ({ payload: p }) => {
  giliran++; k = kosong();
  Object.assign(k, { dilepas: true, jalur: p.jalur, file: { n: p.jalur.length, nama: p.nama, total: p.total, jenis: p.jenis, siap: false } });
  latar(p.gambar, p.polos); tampil('pilih'); buka(p.jalur);
});
T.event.listen('seret-gerak', seret);
// Daftar gabungan sedang terbuka: file baru ditambahkan, daftarnya tidak hilang
T.event.listen('seret-tambah', ({ payload: p }) => {
  if (k.layar !== 'gabung') return;
  k.tambah = p.jalur.some(f => /\.pdf$/i.test(f)) ? p.jalur : null;
  if (k.tambah) { $('.taruh')?.classList.add('siap'); lapor(); }
});
T.event.listen('tambah', ({ payload: j }) => { if (k.layar === 'gabung') tambahkan(j); });
// File yang jatuh langsung ke halaman jangan sampai dibuka di sini
for (const n of ['dragover', 'drop']) addEventListener(n, e => { e.preventDefault(); if (e.dataTransfer) e.dataTransfer.dropEffect = 'none'; });
panggil('siap');
