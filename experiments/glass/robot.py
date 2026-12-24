"""Test robot for the glass tab on real Windows. Prints a table and screenshots (which only show an artificial backdrop)."""
import base64, ctypes, io, pathlib, subprocess, time, winreg
from ctypes import wintypes
from PIL import ImageGrab
U = ctypes.windll.user32
U.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
D = pathlib.Path(__file__).parent; EXE = D/'glass-test.exe'; LOG = D/'glass-test.log'; RESULTS = D/'results'; RESULTS.mkdir(exist_ok=True)
U.WindowFromPoint.argtypes = [wintypes.POINT]; U.WindowFromPoint.restype = wintypes.HWND
KEY = r'Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
failures = 0
def set_theme(**k):
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, KEY) as h:
        for n, v in k.items(): winreg.SetValueEx(h, n, 0, winreg.REG_DWORD, v)
    r = wintypes.DWORD()
    U.SendMessageTimeoutW(0xFFFF, 0x1A, 0, ctypes.c_wchar_p('ImmersiveColorSet'), 2, 2000, ctypes.byref(r)); time.sleep(.8)
def read_log(): return LOG.read_text('utf-8', 'replace') if LOG.exists() else ''
def check(n, ok, note=''):
    global failures; failures += not ok; print(f"| {'PASS' if ok else 'FAIL'} | {n} | {note} |", flush=True)
def launch(*a):
    p = subprocess.Popen([str(EXE), *map(str, a)])
    for _ in range(80):
        if 'READY' in read_log() and p.poll() is None: break
        time.sleep(.1)
    time.sleep(.6); s = [b for b in read_log().splitlines() if b.startswith('READY')]
    return p, tuple(map(int, s[0].split()[1:])) if s else None
def close_app(p): p.kill(); p.wait(); LOG.unlink(missing_ok=True); time.sleep(.4)
def screenshot(n, r):
    g = ImageGrab.grab().convert('RGB'); x, y, w, h = r; k = g.crop((max(0, x-130), y-20, x+w, y+h+20)); k.save(RESULTS/f'{n}.png'); return g
def window_class(x, y):
    b = ctypes.create_unicode_buffer(64); U.GetClassNameW(U.WindowFromPoint(wintypes.POINT(x, y)), b, 64); return b.value
def brightness(c): return .2126*c[0] + .7152*c[1] + .0722*c[2]
def move_mouse(x, y, n=25):
    p = wintypes.POINT(); U.GetCursorPos(ctypes.byref(p))
    for i in range(1, n+1): U.SetCursorPos(int(p.x+(x-p.x)*i/n), int(p.y+(y-p.y)*i/n)); U.mouse_event(1, 0, 0, 0, 0); time.sleep(.02)

set_theme(AppsUseLightTheme=0, SystemUsesLightTheme=0, EnableTransparency=1)
for backdrop in ('color', 'white'):
    p, r = launch('snapshot', backdrop, 1); check(f'Tab appears, {backdrop} backdrop', bool(r), ' '.join(read_log().splitlines()[:1]))
    if not r: close_app(p); continue
    x, y, w, h = r; tx, ty = x+w-40, y+h//2 + 60
    g = screenshot(f'snapshot_{backdrop}_dark', r); a = g.getpixel((tx, ty)); check('Dark theme is drawn dark', brightness(a) < 90, str(a))
    # blur: the sharp lines behind must not be visible in a column inside the tab
    col = [brightness(g.getpixel((x+w-12, y+70+i))) for i in range(100)]; diff = max(abs(col[i+1]-col[i]) for i in range(99)); check('Lines behind are blurred', diff < 8, f'largest jump {diff:.1f}')
    # smooth edges: there must be in-between values along the curved left edge
    if backdrop == 'white':
        n = set(); 
        for i in range(30): n |= {round(brightness(g.getpixel((x+w-80+j, y+34+26+i)))/12) for j in range(30)}
        check('Notch edge is smooth, not jagged', len(n) >= 6, f'{len(n)} color levels')
    check('Corner outside the notch lets clicks through', window_class(x+w-60, y+34+6) == 'GlassTestBackdrop', window_class(x+w-60, y+34+6))
    check('Middle part receives clicks', window_class(x+w-40, y+h//2) == 'GlassTestTab', window_class(x+w-40, y+h//2))
    set_theme(AppsUseLightTheme=1); g = screenshot(f'snapshot_{backdrop}_light', r); a = g.getpixel((tx, ty)); t = [b for b in read_log().splitlines() if b.startswith('THEME')]; check('Switch to light while the program runs', brightness(a) > 190, f'{a} {t[-1:]}')
    if backdrop == 'white':   # a light tab over white must still have a visible border, top and left
        top = min(brightness(g.getpixel((x+w-45, y+60+d))) for d in range(-4, 5)); bottom = min(brightness(g.getpixel((x+w-45, y+34+186+d))) for d in range(-4, 5))
        check('Light tab stays visible over white', top < 225 and bottom < 225, f'top line {top:.0f}, bottom {bottom:.0f} (white = 255)')
    if backdrop == 'color':
        set_theme(EnableTransparency=0); g = screenshot('no_transparency', r); check('Transparency effects off: solid color', 'glass=0' in read_log(), str(g.getpixel((tx, ty)))); set_theme(EnableTransparency=1)
        U.SetCursorPos(230, 340); time.sleep(.3); U.mouse_event(2, 0, 0, 0, 0); time.sleep(.2); move_mouse(260, 340, 6); move_mouse(x+w-40, y+h//2); time.sleep(.5); screenshot('drag_enter', r)
        U.mouse_event(4, 0, 0, 0, 0); time.sleep(.8); check('A real file can be dropped on the tab', 'DROP 1' in read_log(), ' / '.join(read_log().splitlines()[-4:]))
        front = ctypes.create_unicode_buffer(64); U.GetClassNameW(U.GetForegroundWindow(), front, 64); check('Tab does not steal focus', front.value != 'GlassTestTab', front.value)
    close_app(p); set_theme(AppsUseLightTheme=0)
for s in (1.5, 2):
    p, r = launch('snapshot', 'color', s); check(f'Scale {int(s*100)}%', bool(r), ' '.join(read_log().splitlines()[:1])); r and screenshot(f'scale_{int(s*100)}', r); close_app(p)
p, r = launch('native', 'color', 1); check('Built-in acrylic (for comparison)', bool(r), ' '.join(read_log().splitlines()[:1])); r and screenshot('native_color', r); close_app(p)
for f in sorted(RESULTS.glob('*.png')):
    from PIL import Image
    b = io.BytesIO(); Image.open(f).save(b, 'JPEG', quality=92); print(f'IMAGE {f.stem} {base64.b64encode(b.getvalue()).decode()}', flush=True)
raise SystemExit(1 if failures else 0)
