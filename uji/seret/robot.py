"""Robot: menjalankan uji-seret.exe di Windows sungguhan dan menggerakkan mouse seperti orang.
Menulis laporan.md dan tangkapan layar ke folder hasil/."""
import ctypes, os, subprocess, sys, time, traceback
from ctypes import wintypes as W
from pathlib import Path
from PIL import ImageGrab
from pywinauto import Desktop, keyboard

SINI = Path(__file__).parent.resolve(); HASIL = SINI/'hasil'; HASIL.mkdir(exist_ok=True)
LOG = SINI/'uji-seret-log.txt'; LOG.unlink(missing_ok=True)
U = ctypes.windll.user32
U.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
KERJA = Path(os.environ['USERPROFILE'])/'uji-file'; TUJUAN = KERJA/'tujuan'; TUJUAN.mkdir(parents=True, exist_ok=True)
for n in 'satu dua tiga p1 p2 p3 p4 p5 p6'.split(): (KERJA/f'{n}.pdf').write_bytes(b'%PDF-1.4 uji')
MEJA = Path(os.environ['USERPROFILE'])/'Desktop'; MEJA.mkdir(exist_ok=True); (MEJA/'dimeja.pdf').write_bytes(b'%PDF-1.4 uji')
laporan = []

def geser(x, y, langkah=25, jeda=.02):
    p = W.POINT(); U.GetCursorPos(ctypes.byref(p))
    for i in range(1, langkah+1):
        U.SetCursorPos(int(p.x+(x-p.x)*i/langkah), int(p.y+(y-p.y)*i/langkah))
        U.mouse_event(1, 0, 0, 0, 0); time.sleep(jeda)

def tekan(): U.mouse_event(2, 0, 0, 0, 0); time.sleep(.12)
def lepas(): U.mouse_event(4, 0, 0, 0, 0); time.sleep(.3)
def foto(n): ImageGrab.grab().save(HASIL/f'{n}.png')
def isi(): return LOG.read_text('utf-8') if LOG.exists() else ''

def kotak():
    h = U.FindWindowW(None, 'Kotak Uji Seret')
    if not h or not U.IsWindowVisible(h): return None
    r = W.RECT(); U.GetWindowRect(h, ctypes.byref(r)); return (r.left+r.right)//2, (r.top+r.bottom)//2

def tengah(el): r = el.rectangle(); return (r.left+r.right)//2, (r.top+r.bottom)//2

def seret(asal, nama, ke_kotak=True, ke=None, esc=False):
    """Kembalikan True kalau kotak muncul selama menyeret."""
    geser(*asal, 8); tekan(); geser(asal[0]+70, asal[1]+45); time.sleep(.6)
    k = kotak(); foto(nama)
    if esc:
        U.keybd_event(27, 1, 0, 0); time.sleep(.07); U.keybd_event(27, 1, 2, 0); time.sleep(1.5); foto(nama+'_setelah_esc'); sisa = kotak(); lepas(); return bool(k), not sisa
    if ke: geser(*ke, 40); time.sleep(.5)
    elif ke_kotak and k: geser(*k, 40); time.sleep(.5); foto(nama+'_di_kotak')
    else: geser(asal[0]+260, asal[1]+60)
    lepas(); time.sleep(3.6); return bool(k)

def langkah(no, judul, fungsi):
    awal = len(isi())
    try: ok, ket = fungsi()
    except Exception as e: traceback.print_exc(); ok, ket = None, f'robot gagal: {type(e).__name__}: {e}'; U.mouse_event(4, 0, 0, 0, 0)
    log = ' / '.join(l[10:] for l in isi()[awal:].splitlines())
    st = 'TIDAK TERUJI' if ok is None else 'LULUS' if ok else 'GAGAL'
    laporan.append(f'| {no} | {judul} | {st} | {ket} | {log} |'.replace('\n', ' ')); print(laporan[-1], flush=True)

def ke_depan(h):
    U.ShowWindow(h, 9)
    for z in (-1, -2): U.SetWindowPos(W.HWND(h), W.HWND(z), 0, 0, 0, 0, 0x13)   # naik ke atas tanpa menetap di atas
    time.sleep(.6)

def jendela_file():
    for _ in range(50):
        h = U.FindWindowW('CabinetWClass', None)
        if h: break
        time.sleep(.5)
    ke_depan(h); U.MoveWindow(W.HWND(h), 120, 60, 620, 480, True); time.sleep(1)
    return Desktop(backend='uia').window(handle=h)

def jendela_edge():
    w = Desktop(backend='uia').window(title_re='.*halaman.*Edge.*'); ke_depan(w.handle); return w

def item(w, n):
    return next(i for i in w.descendants(control_type='ListItem') if i.window_text().lower() in (n, n+'.pdf'))

def l1():
    w = jendela_file(); m = seret(tengah(item(w, 'satu')), '1'); return m and 'DITERIMA: 1 ' in isi(), f'kotak muncul: {m}'
def l2():
    w = jendela_file(); a = [item(w, n) for n in ('dua', 'satu', 'tiga')]
    a[0].select(); a[1].iface_selection_item.AddToSelection(); a[2].iface_selection_item.AddToSelection(); time.sleep(.5)
    m = seret(tengah(a[0]), '2'); return m and 'DITERIMA: 3 ' in isi(), f'kotak muncul: {m}'
def l3():
    keyboard.send_keys('{VK_LWIN down}d{VK_LWIN up}'); time.sleep(1.5); foto('3_desktop')
    from pywinauto.controls.common_controls import ListViewWrapper
    induk = [U.FindWindowW('Progman', None)]; h = 0
    while h := U.FindWindowExW(0, h, 'WorkerW', None): induk.append(h)
    lv = next(l for x in induk if (v := U.FindWindowExW(x, 0, 'SHELLDLL_DefView', None)) and (l := U.FindWindowExW(v, 0, 'SysListView32', None)))
    L = ListViewWrapper(lv); n = next(k for k in range(L.item_count()) if 'dimeja' in L.get_item(k).text())
    q = L.get_item(n).rectangle(area='icon'); o = L.rectangle(); i = (o.left+(q.left+q.right)//2, o.top+(q.top+q.bottom)//2)
    awal = isi().count('DITERIMA'); m = seret(i, '3'); return m and isi().count('DITERIMA') > awal, f'kotak muncul: {m}'
def l4():
    w = jendela_file()
    m, hilang = seret(tengah(item(w, 'satu')), '4', esc=True); return m and hilang, f'kotak muncul: {m}, hilang setelah Esc: {hilang}'
def edge():
    h = SINI/'halaman.html'
    h.write_text('<body style="margin:40px;font:22px sans-serif"><p id=t>' + 'Teks panjang untuk dipilih dengan mouse. '*13 +
                 '</p><img alt="gambaruji" width=220 height=110 src="gambar.png"></body>', 'utf-8')
    from PIL import Image; Image.new('RGB', (440, 320), (220, 80, 60)).save(SINI/'gambar.png')
    exe = next(p for p in (r'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe', r'C:\Program Files\Microsoft\Edge\Application\msedge.exe') if os.path.exists(p))
    subprocess.Popen([exe, '--no-first-run', '--force-renderer-accessibility', f'--user-data-dir={SINI/"profil"}', '--window-size=700,620', '--window-position=100,40', '--new-window', h.as_uri()])
    w = Desktop(backend='uia').window(title_re='.*halaman.*Edge.*'); w.wait('visible', 40); time.sleep(4); w.set_focus(); foto('5_edge'); return w
def l5():
    w = edge(); r = w.rectangle(); awal = isi().count('KOTAK MUNCUL'); x, y = r.left+90, r.top+190
    geser(x, y, 8); tekan(); geser(x+420, y+110, 50); time.sleep(.6); m = kotak(); foto('5'); lepas(); time.sleep(1)
    return not m and isi().count('KOTAK MUNCUL') == awal, f'kotak muncul: {bool(m)}'
def l5b():   # menyeret teks yang sudah dipilih
    w = jendela_edge(); r = w.rectangle(); m = seret((r.left+230, r.top+220), '5b', ke_kotak=False)
    return not m, f'kotak muncul: {m}'
def l6():
    w = jendela_file(); r = w.rectangle(); awal = isi().count('KOTAK MUNCUL'); p = r.left+330, r.top+14
    geser(*p, 8); tekan(); geser(p[0]+200, p[1]+120, 50); time.sleep(.5); m = kotak(); foto('6'); lepas(); time.sleep(1)
    r2 = w.rectangle(); pindah = r2.left != r.left
    return (None if not pindah else not m and isi().count('KOTAK MUNCUL') == awal), f'jendela pindah: {pindah}, kotak muncul: {bool(m)}'
def l7():
    w = jendela_edge()
    g = next(i for i in w.descendants(control_type='Image') if 'gambaruji' in i.window_text()); m = seret(tengah(g), '7')
    return True, f'hanya dicatat, kotak muncul: {m}'
def pindah(n, foto_):
    w = jendela_file(); item(w, n).select(); time.sleep(.4); m = seret(tengah(item(w, n)), foto_, ke=tengah(item(w, 'tujuan'))); time.sleep(1)
    ok = (TUJUAN/f'{n}.pdf').exists() and not (KERJA/f'{n}.pdf').exists(); return ok, f'file pindah: {ok}, kotak muncul: {m}'
def gambar_lalu_pindah(n, hidup):
    """Urutan yang pernah gagal: seret gambar di Edge, lalu langsung pindahkan file di Explorer."""
    def f():
        app.terminate(); time.sleep(.7)
        if hidup: nyalakan()
        l7(); return pindah(n, f'8_{n}')
    return f
def tanpa_edge(): os.system('taskkill /im msedge.exe /f >nul 2>&1'); time.sleep(2); return pindah('p6', '8_p6')

def nyalakan():
    global app
    app = subprocess.Popen([str(SINI/'uji-seret.exe')]); time.sleep(2); U.ShowWindow(U.FindWindowW(None, 'Uji Seret'), 6)

nyalakan()
if not U.FindWindowW('Progman', None): subprocess.Popen('explorer.exe'); time.sleep(6)
subprocess.Popen(['explorer.exe', str(KERJA)]); time.sleep(5); foto('0_awal')
for a in [(1, 'Seret 1 file', l1), (2, 'Seret 3 file', l2), (3, 'Seret dari Desktop', l3), (4, 'Batal dengan Esc', l4), (5, 'Pilih teks di Edge', l5),
          ('5b', 'Seret teks terpilih di Edge', l5b), (6, 'Geser jendela', l6), (7, 'Seret gambar web', l7), *[(f'8-{n}', f'Pindah file setelah seret gambar, program {"HIDUP" if h else "MATI"}', gambar_lalu_pindah(n, h))
             for n, h in (('p1', 1), ('p2', 0), ('p3', 1), ('p4', 0), ('p5', 1))], ('8-p6', 'Pindah file tanpa Edge, program HIDUP', tanpa_edge)]: langkah(*a)
app.terminate()
teks = f'# Uji seret di {sys.getwindowsversion()}\n\n| No | Uji | Hasil | Keterangan | Catatan program |\n|---|---|---|---|---|\n' + '\n'.join(laporan) + '\n'
(HASIL/'laporan.md').write_text(teks, 'utf-8'); (HASIL/'log.txt').write_text(isi(), 'utf-8')
if s := os.environ.get('GITHUB_STEP_SUMMARY'): open(s, 'a', encoding='utf-8').write(teks)

# Tangkapan layar kecil ke log, supaya bisa dilihat tanpa mengunduh artefak
import base64, io
from PIL import Image
for f in sorted(HASIL.glob('*.png')):
    im = Image.open(f).convert('RGB'); im.thumbnail((900, 700)); b = io.BytesIO(); im.save(b, 'JPEG', quality=45)
    print(f'GAMBAR {f.stem} {base64.b64encode(b.getvalue()).decode()}', flush=True)
