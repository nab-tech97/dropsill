"""Robot uji tab kaca di Windows sungguhan. Mencetak tabel dan gambar layar (hanya berisi latar buatan)."""
import base64, ctypes, io, pathlib, subprocess, time, winreg
from ctypes import wintypes
from PIL import ImageGrab
U = ctypes.windll.user32
U.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
D = pathlib.Path(__file__).parent; EXE = D/'uji-kaca.exe'; LOG = D/'uji-kaca.log'; HASIL = D/'hasil'; HASIL.mkdir(exist_ok=True)
U.WindowFromPoint.argtypes = [wintypes.POINT]; U.WindowFromPoint.restype = wintypes.HWND
KUNCI = r'Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
gagal = 0
def atur(**k):
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, KUNCI) as h:
        for n, v in k.items(): winreg.SetValueEx(h, n, 0, winreg.REG_DWORD, v)
    r = wintypes.DWORD()
    U.SendMessageTimeoutW(0xFFFF, 0x1A, 0, ctypes.c_wchar_p('ImmersiveColorSet'), 2, 2000, ctypes.byref(r)); time.sleep(.8)
def isi(): return LOG.read_text('utf-8', 'replace') if LOG.exists() else ''
def cetak(n, ok, ket=''):
    global gagal; gagal += not ok; print(f"| {'LULUS' if ok else 'GAGAL'} | {n} | {ket} |", flush=True)
def buka(*a):
    p = subprocess.Popen([str(EXE), *map(str, a)])
    for _ in range(80):
        if 'SIAP' in isi() and p.poll() is None: break
        time.sleep(.1)
    time.sleep(.6); s = [b for b in isi().splitlines() if b.startswith('SIAP')]
    return p, tuple(map(int, s[0].split()[1:])) if s else None
def tutup(p): p.kill(); p.wait(); LOG.unlink(missing_ok=True); time.sleep(.4)
def foto(n, r):
    g = ImageGrab.grab().convert('RGB'); x, y, w, h = r; k = g.crop((max(0, x-130), y-20, x+w, y+h+20)); k.save(HASIL/f'{n}.png'); return g
def kelas(x, y):
    b = ctypes.create_unicode_buffer(64); U.GetClassNameW(U.WindowFromPoint(wintypes.POINT(x, y)), b, 64); return b.value
def terang(c): return .2126*c[0] + .7152*c[1] + .0722*c[2]
def geser(x, y, n=25):
    p = wintypes.POINT(); U.GetCursorPos(ctypes.byref(p))
    for i in range(1, n+1): U.SetCursorPos(int(p.x+(x-p.x)*i/n), int(p.y+(y-p.y)*i/n)); U.mouse_event(1, 0, 0, 0, 0); time.sleep(.02)

atur(AppsUseLightTheme=0, SystemUsesLightTheme=0, EnableTransparency=1)
for latar in ('warna', 'putih'):
    p, r = buka('potret', latar, 1); cetak(f'Tab muncul, latar {latar}', bool(r), ' '.join(isi().splitlines()[:1]))
    if not r: tutup(p); continue
    x, y, w, h = r; tx, ty = x+w-40, y+h//2 + 60
    g = foto(f'potret_{latar}_gelap', r); a = g.getpixel((tx, ty)); cetak('Tema gelap tergambar gelap', terang(a) < 90, str(a))
    # keburaman: garis tajam di belakang tidak boleh terlihat pada kolom di dalam tab
    kol = [terang(g.getpixel((x+w-12, y+70+i))) for i in range(100)]; beda = max(abs(kol[i+1]-kol[i]) for i in range(99)); cetak('Garis di belakang jadi buram', beda < 8, f'lompatan terbesar {beda:.1f}')
    # tepi halus: di sepanjang tepi kiri lengkung harus ada nilai antara
    if latar == 'putih':
        n = set(); 
        for i in range(30): n |= {round(terang(g.getpixel((x+w-80+j, y+34+26+i)))/12) for j in range(30)}
        cetak('Tepi lekukan halus, tidak bergerigi', len(n) >= 6, f'{len(n)} tingkat warna')
    cetak('Sudut di luar lekukan tembus klik', kelas(x+w-60, y+34+6) == 'UjiKacaLatar', kelas(x+w-60, y+34+6))
    cetak('Bagian tengah menerima klik', kelas(x+w-40, y+h//2) == 'UjiKacaTab', kelas(x+w-40, y+h//2))
    atur(AppsUseLightTheme=1); g = foto(f'potret_{latar}_terang', r); a = g.getpixel((tx, ty)); t = [b for b in isi().splitlines() if b.startswith('TEMA')]; cetak('Ganti ke terang saat program jalan', terang(a) > 190, f'{a} {t[-1:]}')
    if latar == 'putih':   # tab terang di atas putih harus tetap punya batas yang terlihat, atas dan kiri
        atas = min(terang(g.getpixel((x+w-45, y+60+d))) for d in range(-4, 5)); bawah = min(terang(g.getpixel((x+w-45, y+34+186+d))) for d in range(-4, 5))
        cetak('Tab terang tetap terlihat di atas putih', atas < 225 and bawah < 225, f'garis atas {atas:.0f}, bawah {bawah:.0f} (putih = 255)')
    if latar == 'warna':
        atur(EnableTransparency=0); g = foto('tanpa_transparansi', r); cetak('Efek transparansi mati: warna polos', 'kaca=0' in isi(), str(g.getpixel((tx, ty)))); atur(EnableTransparency=1)
        U.SetCursorPos(230, 340); time.sleep(.3); U.mouse_event(2, 0, 0, 0, 0); time.sleep(.2); geser(260, 340, 6); geser(x+w-40, y+h//2); time.sleep(.5); foto('seret_masuk', r)
        U.mouse_event(4, 0, 0, 0, 0); time.sleep(.8); cetak('File sungguhan bisa dilepas di tab', 'LEPAS 1' in isi(), ' / '.join(isi().splitlines()[-4:]))
        depan = ctypes.create_unicode_buffer(64); U.GetClassNameW(U.GetForegroundWindow(), depan, 64); cetak('Tab tidak merebut fokus', depan.value != 'UjiKacaTab', depan.value)
    tutup(p); atur(AppsUseLightTheme=0)
for s in (1.5, 2):
    p, r = buka('potret', 'warna', s); cetak(f'Skala {int(s*100)}%', bool(r), ' '.join(isi().splitlines()[:1])); r and foto(f'skala_{int(s*100)}', r); tutup(p)
p, r = buka('asli', 'warna', 1); cetak('Acrylic bawaan (pembanding)', bool(r), ' '.join(isi().splitlines()[:1])); r and foto('asli_warna', r); tutup(p)
for f in sorted(HASIL.glob('*.png')):
    from PIL import Image
    b = io.BytesIO(); Image.open(f).save(b, 'JPEG', quality=92); print(f'GAMBAR {f.stem} {base64.b64encode(b.getvalue()).decode()}', flush=True)
raise SystemExit(1 if gagal else 0)
