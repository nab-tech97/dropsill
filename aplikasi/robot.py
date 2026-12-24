"""Robot: memakai Widget File di Windows sungguhan seperti orang, lalu memeriksa hasil di disk.
python robot.py widget-file.exe"""
import base64, ctypes, hashlib, io, os, re, subprocess, sys, time, traceback, winreg
from ctypes import wintypes as W
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, ImageGrab
import psutil
from pypdf import PdfReader, PdfWriter
from pywinauto import Desktop

EXE = str(Path(sys.argv[1]).resolve()); SINI = Path(__file__).parent.resolve(); HASIL = SINI/'hasil'; HASIL.mkdir(exist_ok=True)
LOG = SINI/'widget.log'; LOG.unlink(missing_ok=True); os.environ['WIDGET_LOG'] = str(LOG)
U = ctypes.windll.user32; U.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4)); U.WindowFromPoint.argtypes = [W.POINT]; U.WindowFromPoint.restype = W.HWND; U.GetForegroundWindow.restype = W.HWND; U.FindWindowExW.argtypes = [W.HWND, W.HWND, W.LPCWSTR, W.LPCWSTR]; U.FindWindowExW.restype = W.HWND
KERJA = Path(os.environ['USERPROFILE'])/'uji-widget'; TUJUAN = KERJA/'tujuan'; TUJUAN.mkdir(parents=True, exist_ok=True)
gagal = 0

def buat_contoh():
    f = ImageFont.truetype('arial.ttf', 44); hal = []
    for n in range(4):
        im = Image.effect_noise((1654, 2339), 14).convert('RGB').point(lambda v: min(255, v+105)); d = ImageDraw.Draw(im)
        for y in range(30): d.text((140, 160+y*68), f'Baris {y+1} halaman {n+1}: dengan hormat, bersama ini kami sampaikan', font=f, fill=(25, 25, 40))
        hal.append(im)
    hal[0].save(KERJA/'lamaran.pdf', save_all=True, append_images=hal[1:], resolution=200, quality=95)
    w = PdfWriter(clone_from=KERJA/'lamaran.pdf'); w.encrypt('rahasia'); w.write(KERJA/'terkunci.pdf')
    (KERJA/'catatan.txt').write_text('bukan pdf'); (KERJA/'rusak.pdf').write_bytes(b'%PDF-1.4 bukan pdf'); (KERJA/'pindah.pdf').write_bytes((KERJA/'lamaran.pdf').read_bytes())
def tema(gelap):
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, r'Software\Microsoft\Windows\CurrentVersion\Themes\Personalize') as h:
        for n, v in (('AppsUseLightTheme', not gelap), ('SystemUsesLightTheme', not gelap), ('EnableTransparency', 1)): winreg.SetValueEx(h, n, 0, winreg.REG_DWORD, int(v))
    r = W.DWORD(); U.SendMessageTimeoutW(0xFFFF, 0x1A, 0, ctypes.c_wchar_p('ImmersiveColorSet'), 2, 2000, ctypes.byref(r)); time.sleep(1)
def isi(): return LOG.read_text('utf-8', 'replace') if LOG.exists() else ''
def tunggu(pola, dari=0, lama=12):
    t = time.time()
    while time.time()-t < lama:
        m = re.findall(pola, isi()[dari:])
        if m: return m[-1]
        time.sleep(.05)
def geser(x, y, n=20, jeda=.012):
    p = W.POINT(); U.GetCursorPos(ctypes.byref(p))
    for i in range(1, n+1): U.SetCursorPos(int(p.x+(x-p.x)*i/n), int(p.y+(y-p.y)*i/n)); U.mouse_event(1, 0, 0, 0, 0); time.sleep(jeda)
def tekan(): U.mouse_event(2, 0, 0, 0, 0); time.sleep(.12)
def lepas(): U.mouse_event(4, 0, 0, 0, 0); time.sleep(.15)
def klik(x, y): geser(x, y, 8); time.sleep(.1); tekan(); lepas()
def foto(n, seluruh=False):
    g = ImageGrab.grab().convert('RGB')
    if not seluruh: g = g.crop((g.width-440, max(0, g.height//2-330), g.width, g.height//2+300))
    g.save(HASIL/f'{n}.png')
def area(jenis, dari=0, lama=12):
    m = tunggu(rf'AREA {jenis} (-?\d+) (-?\d+) (\d+) (\d+)', dari, lama); return tuple(map(int, m)) if m else None
def cek(n, ok, ket=''):
    global gagal; gagal += not ok; print(f"| {'LULUS' if ok else 'GAGAL'} | {n} | {ket} |", flush=True); return ok
def jendela():
    for _ in range(50):
        h = U.FindWindowW('CabinetWClass', None)
        if h: break
        time.sleep(.3)
    U.ShowWindow(h, 9); [U.SetWindowPos(W.HWND(h), W.HWND(z), 40, 40, 560, 560, 0x10) for z in (-1, -2)]; time.sleep(.5); return Desktop(backend='uia').window(handle=h)
def item(n):
    w = jendela(); i = next(i for i in w.descendants(control_type='ListItem') if i.window_text().lower() in (n, n.rsplit('.', 1)[0])); r = i.rectangle(); return (r.left+r.right)//2, (r.top+r.bottom)//2
def menyeret():
    """Apakah Windows sendiri sedang menampilkan gambar seretan? Tidak bergantung pada widget."""
    h = None
    while h := U.FindWindowExW(None, h, 'SysDragImage', None):
        if U.IsWindowVisible(W.HWND(h)): return True
    return False
def angkat(n):
    for ke in range(3):
        a = item(n); d = len(isi()); geser(*a, 6); tekan(); geser(a[0]+60, a[1]+40, 12); t = time.time()
        while time.time()-t < 1.5:
            if menyeret() or 'DISERET' in isi()[d:]: return d
            time.sleep(.02)
        print(f'| ULANG | Explorer belum memulai seretan {n} | percobaan {ke+1} |', flush=True); foto(f'98_ulang_{ke}', True); lepas(); time.sleep(1.5)
    return d
def pid_widget(): return {p.pid for p in psutil.process_iter(['name']) if p.info['name'] == Path(EXE).name}
def milik_widget(x, y):
    d = W.DWORD(); U.GetWindowThreadProcessId(U.WindowFromPoint(W.POINT(x, y)), ctypes.byref(d)); p = d.value
    try: return p in pid_widget() or any(q.pid in pid_widget() for q in psutil.Process(p).parents())
    except psutil.Error: return False
def ke_panel(d):
    """Seret ke tab, tunggu panel, kembalikan letaknya."""
    t = area('tab', d); assert t, 'tab tidak muncul'; time.sleep(.35); d = len(isi()); geser(t[0]+30, t[1]+t[3]//2, 25); p = area('panel', d); assert p, 'panel tidak terbuka'; time.sleep(.35); return p
KOTAK = {'kecil': (75, 128), 'seimbang': (228, 128), 'tajam': (75, 244), 'batas': (228, 244)}
def ke_kotak(p, k): geser(p[0]+KOTAK[k][0], p[1]+KOTAK[k][1], 12); time.sleep(.25)
def tutup():
    p = area('panel'); time.sleep(.3); klik(p[0]+p[2]-27, p[1]+27); time.sleep(.5)
def sidik(n): return hashlib.md5((KERJA/n).read_bytes()).hexdigest()
def panel_baru(d): p = area('panel', d); time.sleep(.45); return p

def uji_awal():
    p = area('panel', lama=30); time.sleep(1); foto('01_awal', True); ok = cek('Sambutan muncul saat pertama dibuka', bool(p) and milik_widget(p[0]+150, p[1]+60), str(p))
    cek('Kiri panel tembus ke jendela lain', not milik_widget(p[0]-40, p[1]+60)); tutup(); cek('Tombol tutup', not milik_widget(p[0]+150, p[1]+60))
def uji_utama(gelap):
    n = 'gelap' if gelap else 'terang'; asal = sidik('lamaran.pdf'); d = angkat('lamaran.pdf'); t = area('tab', d, 5); time.sleep(.4); foto(f'10_tab_{n}', gelap)
    if not cek(f'Tab muncul saat menyeret PDF ({n})', bool(t)): lepas(); return
    cek('Tidak merebut fokus', U.GetForegroundWindow() not in (U.FindWindowW(None, 'Widget File'),))
    p = ke_panel(d); time.sleep(1.2); foto(f'11_panel_{n}'); ke_kotak(p, 'kecil'); foto(f'12_sorot_{n}'); d = len(isi()); lepas()
    f = tunggu(r'TERSIMPAN (.+)', d); time.sleep(.6); foto(f'13_hasil_{n}'); b = Path(f.strip()) if f else None
    ok = b and b.exists() and b.stat().st_size < (KERJA/'lamaran.pdf').stat().st_size/3 and len(PdfReader(b).pages) == 4
    cek(f'Lepas di "Paling kecil" menghasilkan PDF kecil ({n})', bool(ok), f"{(KERJA/'lamaran.pdf').stat().st_size//1000} KB jadi {b.stat().st_size//1000 if ok else '-'} KB, {b.name if b else ''}")
    cek('File asli tidak berubah', sidik('lamaran.pdf') == asal); return b
def uji_keluar(b):
    p = area('panel'); w = item('tujuan'); d = len(isi()); time.sleep(.3); geser(p[0]+150, p[1]+130, 10); time.sleep(.2); tekan(); geser(p[0]+60, p[1]+140, 10); time.sleep(.3); foto('20_seret_keluar', True); geser(*w, 30); time.sleep(.6); lepas()
    k = tunggu(r'KELUAR (\w+)', d, 6); time.sleep(1); ada = list(TUJUAN.glob('*.pdf')); cek('Hasil bisa diseret keluar ke folder', k == 'true' and len(ada) == 1, f'{k} {[a.name for a in ada]}')
    cek('Menyeret hasil sendiri tidak memunculkan tab', 'AREA tab' not in isi()[d:]); [a.replace(KERJA/a.name) for a in ada]; tutup()
def uji_bukan_pdf():
    d = angkat('catatan.txt'); time.sleep(1); ok = 'AREA tab' not in isi()[d:] and 'DISERET 0' in isi()[d:]; lepas(); time.sleep(.6); cek('File selain PDF diabaikan', ok)
def uji_esc():
    d = angkat('lamaran.pdf'); t = area('tab', d, 5); time.sleep(.3); U.keybd_event(27, 1, 0, 0); time.sleep(.07); U.keybd_event(27, 1, 2, 0); ok = tunggu('SEMBUNYI', d, 3); lepas(); time.sleep(.4); cek('Esc membatalkan', bool(t and ok))
def uji_pindah():
    w = item('tujuan'); d = angkat('pindah.pdf'); t = area('tab', d, 5); geser(*w, 30); time.sleep(.5); lepas(); ok = tunggu('SEMBUNYI', d, 4); time.sleep(.8); cek('Memindah file biasa tetap normal, tab hilang sendiri', bool(t and ok) and (TUJUAN/'pindah.pdf').exists() and not (KERJA/'pindah.pdf').exists())
def uji_batas():
    p = ke_panel(angkat('lamaran.pdf')); depan = U.GetForegroundWindow(); ke_kotak(p, 'batas'); d = len(isi()); lepas(); p = panel_baru(d); time.sleep(.8); foto('30_batas')
    for c in '200': U.keybd_event(ord(c), 0, 0, 0); U.keybd_event(ord(c), 0, 2, 0); time.sleep(.06)
    time.sleep(.2); foto('31_ketik'); d = len(isi()); U.keybd_event(13, 0, 0, 0); U.keybd_event(13, 0, 2, 0)
    j = tunggu(r'JADI (\w+) \d+ (\d+)', d); time.sleep(.8); foto('32_sulit'); cek('Mengetik batas 200 KB', bool(j) and j[0] == 'Selesai' and int(j[1]) <= 200000, str(j))
    cek('Bertanya dulu sebelum menyimpan yang sulit dibaca', 'TERSIMPAN' not in isi()[d:]); p = area('panel', d); klik(p[0]+150, p[1]+p[3]-42); f = tunggu(r'TERSIMPAN (.+)', d, 5); time.sleep(.5); foto('33_tetap'); cek('Tetap 200 KB tersimpan', bool(f) and Path(f.strip()).stat().st_size <= 200000, f or ''); tutup(); cek('Fokus kembali ke jendela semula setelah mengetik', U.GetForegroundWindow() == depan)
def uji_galat(n, teks):
    p = ke_panel(angkat(n)); ke_kotak(p, 'kecil'); d = len(isi()); lepas(); q = panel_baru(d); time.sleep(.6); foto(f'40_{teks}'); cek(f'PDF {teks} dijelaskan, tidak macet', bool(q) and 'JADI' not in isi()[d:] and q[3] < 220, str(q)); tutup()
def uji_banyak():
    a, b = item('lamaran.pdf'), item('terkunci.pdf'); (KERJA/'terkunci.pdf').write_bytes((KERJA/'lamaran.pdf').read_bytes()); time.sleep(1)
    klik(*a); U.keybd_event(17, 0, 0, 0); klik(*b); time.sleep(.9); d = len(isi()); geser(b[0]+2, b[1], 3); tekan(); U.keybd_event(17, 0, 2, 0); geser(b[0]+80, b[1]+30, 14)
    p = ke_panel(d); time.sleep(1); foto('50_banyak'); ke_kotak(p, 'seimbang'); d = len(isi()); lepas(); tunggu(r'TERSIMPAN (.+)', d); time.sleep(2.5); foto('51_banyak_hasil'); cek('Dua PDF sekaligus', isi()[d:].count('TERSIMPAN') == 2)
    p = area('panel', d); klik(p[0]+80, p[1]+p[3]-42); time.sleep(4); foto('52_folder', True); w = [x.window_text() for x in Desktop(backend='uia').windows(class_name='CabinetWClass')]; cek('Tombol Folder membuka foldernya', len(w) >= 1, str(w)); tutup()
def uji_gambar():
    F = KERJA.parent/'uji-gambar'; F.mkdir(exist_ok=True); im = Image.effect_mandelbrot((3000, 2000), (-2.2, -1.2, 0.8, 1.2), 90).convert('L'); im = Image.merge('RGB', (im, im.rotate(180), im.transpose(0))); d = Image.effect_noise(im.size, 30).convert('RGB'); im = Image.blend(im, d, .3)
    im.paste((255, 0, 0), (0, 0, 700, 500)); e = Image.Exif(); e[0x0112] = 6; e.get_ifd(0x8825).update({1: 'S', 2: (6.0, 12.0, 0.0), 3: 'E', 4: (106.0, 49.0, 0.0)}); im.save(F/'fotohp.jpg', quality=96, exif=e); im.resize((1500, 1000)).save(F/'pngfoto.png'); (F/'berkas.pdf').write_bytes((KERJA/'lamaran.pdf').read_bytes()); (F/'palsu.png').write_bytes(b'bukan gambar')
    for x in Desktop(backend='uia').windows(class_name='CabinetWClass'): U.PostMessageW(W.HWND(x.handle), 0x10, 0, 0)
    time.sleep(2); subprocess.Popen(['explorer.exe', str(F)]); time.sleep(4); ada = lambda d: [Path(x.strip()) for x in re.findall(r'TERSIMPAN (.+)', isi()[d:])]
    d = angkat('fotohp.jpg'); p = ke_panel(d); time.sleep(1); foto('60_foto'); ke_kotak(p, 'kecil'); d = len(isi()); lepas(); tunggu(r'TERSIMPAN (.+)', d); time.sleep(.6); foto('61_foto_hasil'); h = ada(d); g = Image.open(h[0]); r, gr, b = g.convert('RGB').getpixel((g.width-40, 40))
    cek('Foto HP mengecil, arahnya benar, lokasinya terhapus', g.size == (853, 1280) and r > 200 and gr < 80 and len(g.getexif()) == 0 and h[0].suffix == '.jpg', f"{(F/'fotohp.jpg').stat().st_size//1000} KB jadi {h[0].stat().st_size//1000} KB {g.size} sudut={(r, gr, b)} {h[0].name}"); tutup()
    p = ke_panel(angkat('pngfoto.png')); ke_kotak(p, 'batas'); d = len(isi()); lepas(); p = panel_baru(d); foto('62_batas_foto'); d = len(isi()); klik(p[0]+228, p[1]+145); tunggu(r'TERSIMPAN (.+)', d); time.sleep(.6); foto('63_png'); h = ada(d); cek('Foto PNG jadi JPG di bawah 200 KB', bool(h) and h[0].suffix == '.jpg' and h[0].stat().st_size <= 200000 and Image.open(h[0]).format == 'JPEG', str(h))
    p = area('panel', d); d = len(isi()); w = item('berkas.pdf'); w = (w[0], w[1]+230); geser(p[0]+150, p[1]+130, 10); time.sleep(.2); tekan(); geser(p[0]+60, p[1]+140, 10); time.sleep(.3); foto('64_seret_gambar', True); U.keybd_event(27, 1, 0, 0); time.sleep(.07); U.keybd_event(27, 1, 2, 0); time.sleep(.3); lepas(); time.sleep(.5); cek('Esc saat menyeret hasil tidak menutup panel', 'SEMBUNYI' not in isi()[d:]); tutup()
    x = [item(n) for n in ('berkas.pdf', 'fotohp.jpg', 'palsu.png')]; klik(*x[0]); U.keybd_event(17, 0, 0, 0); klik(*x[1]); klik(*x[2]); time.sleep(.9); d = len(isi()); geser(x[2][0]+2, x[2][1], 3); tekan(); U.keybd_event(17, 0, 2, 0); geser(x[2][0]+80, x[2][1]+30, 14)
    p = ke_panel(d); time.sleep(1.2); foto('65_campur'); ke_kotak(p, 'seimbang'); d = len(isi()); lepas(); tunggu(r'TERSIMPAN .+\n(?:.*\n)*?TERSIMPAN (.+)', d); time.sleep(.8); foto('66_campur_hasil'); h = ada(d); cek('PDF dan gambar sekaligus, yang rusak dilewati', sorted(a.suffix for a in h) == ['.jpg', '.pdf'], str([a.name for a in h])); tutup()
def uji_gabung():
    F = KERJA.parent/'uji-gabung'; F.mkdir(exist_ok=True); [x.unlink() for x in F.iterdir()]
    for n, l in (('1 surat', [300]), ('2 ijazah', [310, 311]), ('10 sertifikat', [320, 321, 322]), ('ktp', [330])):
        w = PdfWriter(); [w.add_blank_page(a, 400) for a in l]; w.write(F/f'{n}.pdf')
    for x in Desktop(backend='uia').windows(class_name='CabinetWClass'): U.PostMessageW(W.HWND(x.handle), 0x10, 0, 0)
    time.sleep(2); subprocess.Popen(['explorer.exe', str(F)]); time.sleep(4); lebar = lambda f: [int(h.mediabox.width) for h in PdfReader(f).pages]
    x = [item(f'{n}.pdf') for n in ('1 surat', '2 ijazah', '10 sertifikat')]; klik(*x[0]); U.keybd_event(17, 0, 0, 0); klik(*x[1]); klik(*x[2]); time.sleep(.9); d = len(isi()); geser(x[2][0]+2, x[2][1], 3); tekan(); U.keybd_event(17, 0, 2, 0); geser(x[2][0]+80, x[2][1]+30, 14)
    p = ke_panel(d); time.sleep(.6); geser(p[0]+150, p[1]+p[3]-46, 12); time.sleep(.25); foto('70_gabung_pilih'); d = len(isi()); lepas(); time.sleep(1); p = area('panel', d); foto('71_daftar')
    geser(p[0]+40, p[1]+88+120, 10); tekan(); geser(p[0]+42, p[1]+84, 20); time.sleep(.3); foto('72_memindah'); lepas(); time.sleep(.4); foto('73_dipindah')
    d = angkat('ktp.pdf'); time.sleep(.5); cek('Panel daftar tetap di tempat saat menyeret PDF lain', 'AREA tab' not in isi()[d:] and milik_widget(p[0]+150, p[1]+30)); geser(p[0]+150, p[1]+150, 25); time.sleep(.3); foto('74_menambah', True); d = len(isi()); lepas(); time.sleep(1); p = area('panel', d); foto('75_ditambah')
    d = len(isi()); klik(p[0]+150, p[1]+p[3]-44); f = tunggu(r'TERSIMPAN (.+)', d); time.sleep(.7); foto('76_gabung_hasil'); f = Path(f.strip()) if f else None; l = lebar(f) if f else []
    cek('Gabung 4 PDF, urutannya sesuai geseran', l == [320, 321, 322, 300, 310, 311, 330], f'{f and f.name} {l}'); cek('Keempat file asli tetap ada', len(list(F.glob('*.pdf'))) == 5); tutup()
    p = ke_panel(angkat('ktp.pdf')); geser(p[0]+150, p[1]+p[3]-46, 12); d = len(isi()); lepas(); time.sleep(1); p = area('panel', d); foto('77_satu'); klik(p[0]+p[2]-27, p[1]+27); time.sleep(.5); d = angkat('ktp.pdf'); cek('Setelah daftar ditutup, tab muncul lagi seperti biasa', bool(area('tab', d, 5))); U.keybd_event(27, 1, 0, 0); time.sleep(.07); U.keybd_event(27, 1, 2, 0); time.sleep(.2); lepas()
def uji_diam():
    ps = [q for p in pid_widget() for q in [psutil.Process(p), *psutil.Process(p).children(recursive=True)]]; [q.cpu_percent() for q in ps]; time.sleep(6)
    c = sum(q.cpu_percent() for q in ps); inti = psutil.Process(min(pid_widget())); m = sum(q.memory_info().private for q in ps)/1e6
    cek('Ringan saat diam', c < 3, f'CPU {c:.1f}% dari satu inti, memori {m:.0f} MB (program sendiri {inti.memory_info().private/1e6:.0f} MB)')

def jalan(f, *a):
    try: return f(*a)
    except Exception as e: traceback.print_exc(); cek(f.__name__, False, f'{type(e).__name__}: {e}'); U.mouse_event(4, 0, 0, 0, 0); foto(f'99_{f.__name__}', True); time.sleep(1)
buat_contoh(); tema(True); app = subprocess.Popen([EXE]); 
if not U.FindWindowW('Progman', None): subprocess.Popen('explorer.exe'); time.sleep(5)
jalan(uji_awal); subprocess.Popen(['explorer.exe', str(KERJA)]); time.sleep(4)
b = jalan(uji_utama, True)
if b: jalan(uji_keluar, b)
for f in (uji_bukan_pdf, uji_esc, uji_pindah, uji_batas): jalan(f)
jalan(uji_galat, 'terkunci.pdf', 'terkunci'); jalan(uji_galat, 'rusak.pdf', 'rusak')
tema(False); jalan(uji_utama, False); jalan(tutup); jalan(uji_banyak); jalan(uji_gambar); jalan(uji_gabung); jalan(uji_diam)
cek('Program tidak pernah mati', app.poll() is None, str(app.poll())); app.terminate(); print('LOG', isi()[-3000:])
for f in sorted(HASIL.glob('*.png')):
    im = Image.open(f); q = 60 if im.width > 500 else 88; b = io.BytesIO(); im.save(b, 'JPEG', quality=q); print(f'GAMBAR {f.stem} {base64.b64encode(b.getvalue()).decode()}', flush=True)
raise SystemExit(1 if gagal else 0)
