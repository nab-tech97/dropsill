"""Robot: uses Dropsill on real Windows like a person would, then checks the results on disk.
python robot.py dropsill.exe          every feature once
python robot.py dropsill.exe heavy    starting several times, other screen sizes, 60 big photos"""
import base64, ctypes, hashlib, io, os, re, shutil, subprocess, sys, threading, time, traceback, winreg
from ctypes import wintypes as W
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, ImageGrab
import psutil
from pypdf import PdfReader, PdfWriter
from pywinauto import Desktop

EXE = str(Path(sys.argv[1]).resolve()); HERE = Path(__file__).parent.resolve(); RESULTS = HERE/'results'; RESULTS.mkdir(exist_ok=True)
LOG = HERE/'widget.log'; LOG.unlink(missing_ok=True); os.environ['WIDGET_LOG'] = str(LOG)
U = ctypes.windll.user32; U.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4)); U.WindowFromPoint.argtypes = [W.POINT]; U.WindowFromPoint.restype = W.HWND; U.GetForegroundWindow.restype = W.HWND; U.FindWindowExW.argtypes = [W.HWND, W.HWND, W.LPCWSTR, W.LPCWSTR]; U.FindWindowExW.restype = W.HWND
WORK = Path(os.environ['USERPROFILE'])/'widget-test'; TARGET = WORK/'target'; TARGET.mkdir(parents=True, exist_ok=True)
failed = 0

def make_samples():
    f = ImageFont.truetype('arial.ttf', 44); pages = []
    for n in range(4):
        im = Image.effect_noise((1654, 2339), 14).convert('RGB').point(lambda v: min(255, v+105)); d = ImageDraw.Draw(im)
        for y in range(30): d.text((140, 160+y*68), f'Line {y+1} page {n+1}: dear sir or madam, please find enclosed', font=f, fill=(25, 25, 40))
        pages.append(im)
    pages[0].save(WORK/'letter.pdf', save_all=True, append_images=pages[1:], resolution=200, quality=95)
    w = PdfWriter(clone_from=WORK/'letter.pdf'); w.encrypt('secret'); w.write(WORK/'locked.pdf')
    (WORK/'notes.txt').write_text('not a pdf'); (WORK/'damaged.pdf').write_bytes(b'%PDF-1.4 not a pdf'); (WORK/'moving.pdf').write_bytes((WORK/'letter.pdf').read_bytes())
def theme(dark):
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, r'Software\Microsoft\Windows\CurrentVersion\Themes\Personalize') as h:
        for n, v in (('AppsUseLightTheme', not dark), ('SystemUsesLightTheme', not dark), ('EnableTransparency', 1)): winreg.SetValueEx(h, n, 0, winreg.REG_DWORD, int(v))
    r = W.DWORD(); U.SendMessageTimeoutW(0xFFFF, 0x1A, 0, ctypes.c_wchar_p('ImmersiveColorSet'), 2, 2000, ctypes.byref(r)); time.sleep(1)
def log_text(): return LOG.read_text('utf-8', 'replace') if LOG.exists() else ''
def wait_for(pattern, start=0, timeout=12):
    t = time.time()
    while time.time()-t < timeout:
        m = re.findall(pattern, log_text()[start:])
        if m: return m[-1]
        time.sleep(.05)
def move(x, y, n=20, delay=.012):
    p = W.POINT(); U.GetCursorPos(ctypes.byref(p))
    for i in range(1, n+1): U.SetCursorPos(int(p.x+(x-p.x)*i/n), int(p.y+(y-p.y)*i/n)); U.mouse_event(1, 0, 0, 0, 0); time.sleep(delay)
def press(): U.mouse_event(2, 0, 0, 0, 0); time.sleep(.12)
def release(): U.mouse_event(4, 0, 0, 0, 0); time.sleep(.15)
def click(x, y): move(x, y, 8); time.sleep(.1); press(); release()
def snap(n, full=False):
    g = ImageGrab.grab().convert('RGB')
    if not full: g = g.crop((g.width-440, max(0, g.height//2-330), g.width, g.height//2+300))
    g.save(RESULTS/f'{n}.png')
def area(kind, start=0, timeout=12):
    m = wait_for(rf'AREA {kind} (-?\d+) (-?\d+) (\d+) (\d+)', start, timeout); return tuple(map(int, m)) if m else None
def check(n, ok, detail=''):
    global failed; failed += not ok; print(f"| {'PASS' if ok else 'FAIL'} | {n} | {detail} |", flush=True); return ok
def window():
    for _ in range(50):
        h = U.FindWindowW('CabinetWClass', None)
        if h: break
        time.sleep(.3)
    U.ShowWindow(h, 9); [U.SetWindowPos(W.HWND(h), W.HWND(z), 40, 40, 560, 560, 0x10) for z in (-1, -2)]; time.sleep(.5); return Desktop(backend='uia').window(handle=h)
def item(n):
    w = window(); i = next(i for i in w.descendants(control_type='ListItem') if i.window_text().lower() in (n.lower(), n.lower().rsplit('.', 1)[0])); r = i.rectangle(); return (r.left+r.right)//2, (r.top+r.bottom)//2
def dragging():
    """Is Windows itself showing a drag image? Does not depend on the widget."""
    h = None
    while h := U.FindWindowExW(None, h, 'SysDragImage', None):
        if U.IsWindowVisible(W.HWND(h)): return True
    return False
def pick_up(n):
    for attempt in range(3):
        a = item(n); d = len(log_text()); move(*a, 6); press(); move(a[0]+60, a[1]+40, 12); t = time.time()
        while time.time()-t < 1.5:
            if dragging() or 'DRAGGED' in log_text()[d:]: return d
            time.sleep(.02)
        print(f'| REDO | Explorer did not start dragging {n} | attempt {attempt+1} |', flush=True); snap(f'98_redo_{attempt}', True); release(); time.sleep(1.5)
    return d
def widget_pids(): return {p.pid for p in psutil.process_iter(['name']) if p.info['name'] == Path(EXE).name}
def owned_by_widget(x, y):
    d = W.DWORD(); U.GetWindowThreadProcessId(U.WindowFromPoint(W.POINT(x, y)), ctypes.byref(d)); p = d.value
    try: return p in widget_pids() or any(q.pid in widget_pids() for q in psutil.Process(p).parents())
    except psutil.Error: return False
def to_panel(d):
    """Drag to the tab, wait for the panel, return its position."""
    t = area('tab', d); assert t, 'the tab did not appear'; time.sleep(.35); d = len(log_text()); move(t[0]+30, t[1]+t[3]//2, 25); p = area('panel', d); assert p, 'the panel did not open'; time.sleep(.35); return p
BOXES = {'small': (75, 128), 'balanced': (228, 128), 'sharp': (75, 244), 'limit': (228, 244)}
def to_box(p, k): move(p[0]+BOXES[k][0], p[1]+BOXES[k][1], 12); time.sleep(.25)
def close_panel():
    p = area('panel'); time.sleep(.3); click(p[0]+p[2]-27, p[1]+27); time.sleep(.5)
def checksum(n): return hashlib.md5((WORK/n).read_bytes()).hexdigest()
def new_panel(d): p = area('panel', d); time.sleep(.45); return p

def test_welcome():
    p = area('panel', timeout=90); print('| INFO | Starting |', start_times(BEGAN), '|', flush=True); time.sleep(1); snap('01_welcome', True); ok = check('Welcome panel appears on first start', bool(p) and owned_by_widget(p[0]+150, p[1]+60), str(p))
    check('Left of the panel passes through to other windows', not owned_by_widget(p[0]-40, p[1]+60)); close_panel(); check('Close button', not owned_by_widget(p[0]+150, p[1]+60))
def test_main(dark):
    n = 'dark' if dark else 'light'; before = checksum('letter.pdf'); d = pick_up('letter.pdf'); t = area('tab', d, 5); time.sleep(.4); snap(f'10_tab_{n}', dark)
    if not check(f'Tab appears while dragging a PDF ({n})', bool(t)): release(); return
    check('Does not take focus', U.GetForegroundWindow() not in (U.FindWindowW(None, 'Dropsill'),))
    p = to_panel(d); time.sleep(1.2); snap(f'11_panel_{n}'); to_box(p, 'small'); snap(f'12_highlight_{n}'); d = len(log_text()); release()
    f = wait_for(r'SAVED (.+)', d); time.sleep(.6); snap(f'13_result_{n}'); b = Path(f.strip()) if f else None
    ok = b and b.exists() and b.stat().st_size < (WORK/'letter.pdf').stat().st_size/3 and len(PdfReader(b).pages) == 4
    check(f'Dropping on "Smallest" makes a small PDF ({n})', bool(ok), f"{(WORK/'letter.pdf').stat().st_size//1000} KB to {b.stat().st_size//1000 if ok else '-'} KB, {b.name if b else ''}")
    check('Original file is unchanged', checksum('letter.pdf') == before); return b
def test_drag_out(b):
    p = area('panel'); w = item('target'); d = len(log_text()); time.sleep(.3); move(p[0]+150, p[1]+130, 10); time.sleep(.2); press(); move(p[0]+60, p[1]+140, 10); time.sleep(.3); snap('20_drag_out', True); move(*w, 30); time.sleep(.6); release()
    k = wait_for(r'OUT (\w+)', d, 6); time.sleep(1); found = list(TARGET.glob('*.pdf')); check('Result can be dragged out to a folder', k == 'true' and len(found) == 1, f'{k} {[a.name for a in found]}')
    check('Dragging our own result does not show the tab', 'AREA tab' not in log_text()[d:]); [a.replace(WORK/a.name) for a in found]; close_panel()
def test_not_a_pdf():
    d = pick_up('notes.txt'); time.sleep(1); ok = 'AREA tab' not in log_text()[d:] and 'DRAGGED 0' in log_text()[d:]; release(); time.sleep(.6); check('Other file types are ignored', ok)
def test_esc():
    d = pick_up('letter.pdf'); t = area('tab', d, 5); time.sleep(.3); U.keybd_event(27, 1, 0, 0); time.sleep(.07); U.keybd_event(27, 1, 2, 0); ok = wait_for('HIDDEN', d, 3); release(); time.sleep(.4); check('Esc cancels', bool(t and ok))
def test_move():
    w = item('target'); d = pick_up('moving.pdf'); t = area('tab', d, 5); move(*w, 30); time.sleep(.5); release(); ok = wait_for('HIDDEN', d, 4); time.sleep(.8); check('Moving a file normally still works, the tab goes away', bool(t and ok) and (TARGET/'moving.pdf').exists() and not (WORK/'moving.pdf').exists())
def test_limit():
    p = to_panel(pick_up('letter.pdf')); front = U.GetForegroundWindow(); to_box(p, 'limit'); d = len(log_text()); release(); p = new_panel(d); time.sleep(.8); snap('30_limit')
    for c in '200': U.keybd_event(ord(c), 0, 0, 0); U.keybd_event(ord(c), 0, 2, 0); time.sleep(.06)
    time.sleep(.2); snap('31_typing'); d = len(log_text()); U.keybd_event(13, 0, 0, 0); U.keybd_event(13, 0, 2, 0)
    j = wait_for(r'MADE (\w+) \d+ (\d+)', d); time.sleep(.8); snap('32_blurry'); check('Typing a 200 KB limit', bool(j) and j[0] == 'Done' and int(j[1]) <= 200000, str(j))
    check('Asks before saving something hard to read', 'SAVED' not in log_text()[d:]); p = area('panel', d); click(p[0]+150, p[1]+p[3]-42); f = wait_for(r'SAVED (.+)', d, 5); time.sleep(.5); snap('33_kept'); check('Keep 200 KB is saved', bool(f) and Path(f.strip()).stat().st_size <= 200000, f or ''); close_panel(); check('Focus returns to the previous window after typing', U.GetForegroundWindow() == front)
def test_error(n, what):
    p = to_panel(pick_up(n)); to_box(p, 'small'); d = len(log_text()); release(); q = new_panel(d); time.sleep(.6); snap(f'40_{what}'); check(f'PDF {what} is explained, nothing hangs', bool(q) and 'MADE' not in log_text()[d:] and q[3] < 220, str(q)); close_panel()
def test_many():
    a, b = item('letter.pdf'), item('locked.pdf'); (WORK/'locked.pdf').write_bytes((WORK/'letter.pdf').read_bytes()); time.sleep(1)
    click(*a); U.keybd_event(17, 0, 0, 0); click(*b); time.sleep(.9); d = len(log_text()); move(b[0]+2, b[1], 3); press(); U.keybd_event(17, 0, 2, 0); move(b[0]+80, b[1]+30, 14)
    p = to_panel(d); time.sleep(1); snap('50_many'); to_box(p, 'balanced'); d = len(log_text()); release(); wait_for(r'SAVED (.+)', d); time.sleep(2.5); snap('51_many_result'); check('Two PDFs at once', log_text()[d:].count('SAVED') == 2)
    p = area('panel', d); click(p[0]+80, p[1]+p[3]-42); time.sleep(4); snap('52_folder', True); w = [x.window_text() for x in Desktop(backend='uia').windows(class_name='CabinetWClass')]; check('Folder button opens the folder', len(w) >= 1, str(w)); close_panel()
def test_images():
    F = WORK.parent/'image-test'; F.mkdir(exist_ok=True); im = Image.effect_mandelbrot((3000, 2000), (-2.2, -1.2, 0.8, 1.2), 90).convert('L'); im = Image.merge('RGB', (im, im.rotate(180), im.transpose(0))); d = Image.effect_noise(im.size, 30).convert('RGB'); im = Image.blend(im, d, .3)
    im.paste((255, 0, 0), (0, 0, 700, 500)); e = Image.Exif(); e[0x0112] = 6; e.get_ifd(0x8825).update({1: 'S', 2: (6.0, 12.0, 0.0), 3: 'E', 4: (106.0, 49.0, 0.0)}); im.save(F/'phonephoto.jpg', quality=96, exif=e); im.resize((1500, 1000)).save(F/'pngphoto.png'); (F/'document.pdf').write_bytes((WORK/'letter.pdf').read_bytes()); (F/'fake.png').write_bytes(b'not an image')
    for x in Desktop(backend='uia').windows(class_name='CabinetWClass'): U.PostMessageW(W.HWND(x.handle), 0x10, 0, 0)
    time.sleep(2); subprocess.Popen(['explorer.exe', str(F)]); time.sleep(4); found = lambda d: [Path(x.strip()) for x in re.findall(r'SAVED (.+)', log_text()[d:])]
    d = pick_up('phonephoto.jpg'); p = to_panel(d); time.sleep(1); snap('60_photo'); to_box(p, 'small'); d = len(log_text()); release(); wait_for(r'SAVED (.+)', d); time.sleep(.6); snap('61_photo_result'); h = found(d); g = Image.open(h[0]); r, gr, b = g.convert('RGB').getpixel((g.width-40, 40))
    check('Phone photo is smaller, upright, location removed', g.size == (853, 1280) and r > 200 and gr < 80 and len(g.getexif()) == 0 and h[0].suffix == '.jpg', f"{(F/'phonephoto.jpg').stat().st_size//1000} KB to {h[0].stat().st_size//1000} KB {g.size} corner={(r, gr, b)} {h[0].name}"); close_panel()
    p = to_panel(pick_up('pngphoto.png')); to_box(p, 'limit'); d = len(log_text()); release(); p = new_panel(d); snap('62_limit_photo'); d = len(log_text()); click(p[0]+228, p[1]+145); wait_for(r'SAVED (.+)', d); time.sleep(.6); snap('63_png'); h = found(d); check('PNG photo becomes JPG under 200 KB', bool(h) and h[0].suffix == '.jpg' and h[0].stat().st_size <= 200000 and Image.open(h[0]).format == 'JPEG', str(h))
    p = area('panel', d); d = len(log_text()); w = item('document.pdf'); w = (w[0], w[1]+230); move(p[0]+150, p[1]+130, 10); time.sleep(.2); press(); move(p[0]+60, p[1]+140, 10); time.sleep(.3); snap('64_drag_image', True); U.keybd_event(27, 1, 0, 0); time.sleep(.07); U.keybd_event(27, 1, 2, 0); time.sleep(.3); release(); time.sleep(.5); check('Esc while dragging the result does not close the panel', 'HIDDEN' not in log_text()[d:]); close_panel()
    x = [item(n) for n in ('document.pdf', 'phonephoto.jpg', 'fake.png')]; click(*x[0]); U.keybd_event(17, 0, 0, 0); click(*x[1]); click(*x[2]); time.sleep(.9); d = len(log_text()); move(x[2][0]+2, x[2][1], 3); press(); U.keybd_event(17, 0, 2, 0); move(x[2][0]+80, x[2][1]+30, 14)
    p = to_panel(d); time.sleep(1.2); snap('65_mixed'); to_box(p, 'balanced'); d = len(log_text()); release(); wait_for(r'SAVED .+\n(?:.*\n)*?SAVED (.+)', d); time.sleep(.8); snap('66_mixed_result'); h = found(d); check('PDF and image at once, the damaged one is skipped', sorted(a.suffix for a in h) == ['.jpg', '.pdf'], str([a.name for a in h])); close_panel()
def test_merge():
    F = WORK.parent/'merge-test'; F.mkdir(exist_ok=True); [x.unlink() for x in F.iterdir()]
    for n, l in (('1 letter', [300]), ('2 diploma', [310, 311]), ('10 certificate', [320, 321, 322]), ('idcard', [330])):
        w = PdfWriter(); [w.add_blank_page(a, 400) for a in l]; w.write(F/f'{n}.pdf')
    for x in Desktop(backend='uia').windows(class_name='CabinetWClass'): U.PostMessageW(W.HWND(x.handle), 0x10, 0, 0)
    time.sleep(2); subprocess.Popen(['explorer.exe', str(F)]); time.sleep(4); widths = lambda f: [int(h.mediabox.width) for h in PdfReader(f).pages]
    x = [item(f'{n}.pdf') for n in ('1 letter', '2 diploma', '10 certificate')]; click(*x[0]); U.keybd_event(17, 0, 0, 0); click(*x[1]); click(*x[2]); time.sleep(.9); d = len(log_text()); move(x[2][0]+2, x[2][1], 3); press(); U.keybd_event(17, 0, 2, 0); move(x[2][0]+80, x[2][1]+30, 14)
    p = to_panel(d); time.sleep(.6); move(p[0]+150, p[1]+p[3]-46, 12); time.sleep(.25); snap('70_merge_pick'); d = len(log_text()); release(); time.sleep(1); p = area('panel', d); snap('71_list')
    move(p[0]+40, p[1]+88+120, 10); press(); move(p[0]+42, p[1]+84, 20); time.sleep(.3); snap('72_moving'); release(); time.sleep(.4); snap('73_moved')
    d = pick_up('idcard.pdf'); time.sleep(.5); check('List panel stays in place while dragging another PDF', 'AREA tab' not in log_text()[d:] and owned_by_widget(p[0]+150, p[1]+30)); move(p[0]+150, p[1]+150, 25); time.sleep(.3); snap('74_adding', True); d = len(log_text()); release(); time.sleep(1); p = area('panel', d); snap('75_added')
    d = len(log_text()); click(p[0]+150, p[1]+p[3]-44); f = wait_for(r'SAVED (.+)', d); time.sleep(.7); snap('76_merge_result'); f = Path(f.strip()) if f else None; l = widths(f) if f else []
    check('Merging 4 PDFs, in the order of the dragged rows', l == [320, 321, 322, 300, 310, 311, 330], f'{f and f.name} {l}'); check('All four originals are still there', len(list(F.glob('*.pdf'))) == 5); close_panel()
    p = to_panel(pick_up('idcard.pdf')); move(p[0]+75, p[1]+p[3]-46, 12); d = len(log_text()); release(); time.sleep(1); p = area('panel', d); snap('77_one'); click(p[0]+p[2]-27, p[1]+27); time.sleep(.5); d = pick_up('idcard.pdf'); check('After closing the list the tab appears as usual', bool(area('tab', d, 5))); U.keybd_event(27, 1, 0, 0); time.sleep(.07); U.keybd_event(27, 1, 2, 0); time.sleep(.2); release()
def test_split():
    F = WORK.parent/'split-test'; F.mkdir(exist_ok=True); w = PdfWriter(clone_from=WORK/'letter.pdf')
    for i, h in enumerate(w.pages): h.mediabox.right = 590+i
    w.write(F/'report.pdf'); before = (F/'report.pdf').read_bytes(); widths = lambda f: [int(h.mediabox.width) for h in PdfReader(f).pages]
    for x in Desktop(backend='uia').windows(class_name='CabinetWClass'): U.PostMessageW(W.HWND(x.handle), 0x10, 0, 0)
    time.sleep(2); subprocess.Popen(['explorer.exe', str(F)]); time.sleep(4)
    def open_split(n): p = to_panel(pick_up('report.pdf')); move(p[0]+228, p[1]+p[3]-46, 12); time.sleep(.25); snap(n); d = len(log_text()); release(); time.sleep(2); return area('panel', d)
    p = open_split('78_split_pick'); snap('78b_pages')
    for c in (0x31, 0xBD, 0x33): U.keybd_event(c, 0, 0, 0); U.keybd_event(c, 0, 2, 0); time.sleep(.08)
    time.sleep(.3); click(p[0]+152, p[1]+130); time.sleep(.3); snap('78c_picked'); d = len(log_text()); click(p[0]+150, p[1]+p[3]-44); f = wait_for(r'SAVED (.+)', d); time.sleep(.7); snap('78d_split_result'); f = Path(f.strip()) if f else None
    check('Typing 1-3 and clicking page 2 away extracts pages 1 and 3', bool(f) and f.name == 'report pages 1, 3.pdf' and widths(f) == [590, 592], f and f.name)
    check('The extracted copy only carries its own pages', bool(f) and f.stat().st_size < len(before)*.6, f and f'{len(before)//1000} KB to {f.stat().st_size//1000} KB'); close_panel()
    p = open_split('79_again'); click(p[0]+p[2]-41, p[1]+p[3]-98); time.sleep(.4); snap('79b_each'); d = len(log_text()); click(p[0]+150, p[1]+p[3]-44); f = wait_for(r'SAVED (.+)', d); time.sleep(.7); snap('79c_each_result', True); v = sorted(Path(f.strip()).glob('*')) if f else []
    check('One file per page goes into a new folder', [a.name for a in v] == [f'report page {i}.pdf' for i in range(1, 5)] and [widths(a) for a in v] == [[590], [591], [592], [593]], str([a.name for a in v]))
    check('The split original is unchanged', (F/'report.pdf').read_bytes() == before); close_panel()
def test_album():
    F = WORK.parent/'album-test'; F.mkdir(exist_ok=True); [x.unlink() for x in F.iterdir()]; base = Image.effect_mandelbrot((1000, 800), (-2.2, -1.2, 0.8, 1.2), 90); base = Image.merge('RGB', (base, base.rotate(180), base.transpose(0)))
    e = Image.Exif(); e[0x0112] = 6; e.get_ifd(0x8825).update({1: 'S', 2: (6.0, 12.0, 0.0), 3: 'E', 4: (106.0, 49.0, 0.0)}); base.resize((800, 600)).save(F/'a photo.jpg', quality=92, exif=e); base.resize((1000, 500)).save(F/'b wide.png'); base.resize((400, 400)).save(F/'c square.webp')
    for x in Desktop(backend='uia').windows(class_name='CabinetWClass'): U.PostMessageW(W.HWND(x.handle), 0x10, 0, 0)
    time.sleep(2); subprocess.Popen(['explorer.exe', str(F)]); time.sleep(4)
    def about(f): r = PdfReader(f); return [(round(h.mediabox.width), round(h.mediabox.height), h['/Resources']['/XObject']['/I']['/Width']) for h in r.pages]
    x = [item(n) for n in ('a photo.jpg', 'b wide.png', 'c square.webp')]; click(*x[0]); U.keybd_event(17, 0, 0, 0); click(*x[1]); click(*x[2]); time.sleep(.9); d = len(log_text()); move(x[2][0]+2, x[2][1], 3); press(); U.keybd_event(17, 0, 2, 0); move(x[2][0]+80, x[2][1]+30, 14)
    p = to_panel(d); time.sleep(.6); move(p[0]+75, p[1]+p[3]-46, 12); time.sleep(.25); snap('90_album_pick'); d = len(log_text()); release(); time.sleep(1.5); p = area('panel', d); snap('91_images')
    move(p[0]+40, p[1]+88+120, 10); press(); move(p[0]+42, p[1]+84, 20); time.sleep(.3); release(); time.sleep(.4); snap('92_images_moved')
    d = len(log_text()); click(p[0]+150, p[1]+p[3]-44); f = wait_for(r'SAVED (.+)', d); time.sleep(.7); snap('93_album_result'); f = Path(f.strip()) if f else None; v = about(f) if f else []
    check('Three images become one A4 PDF in the dragged order', v == [(595, 842, 400), (595, 842, 800), (842, 595, 1000)] and f.name == 'c square images.pdf', f'{f and f.name} {v}')
    raw = f.read_bytes() if f else b'Exif'; check('Location data stays out of the PDF', b'Exif' not in raw and b'GPS' not in raw); close_panel()
    click(*item('a photo.jpg')); time.sleep(.9)  # the three files are still selected
    p = to_panel(pick_up('a photo.jpg')); move(p[0]+75, p[1]+p[3]-46, 12); d = len(log_text()); release(); time.sleep(1.5); p = area('panel', d); click(p[0]+p[2]-41, p[1]+p[3]-98); time.sleep(.4); snap('94_fit'); d = len(log_text()); click(p[0]+150, p[1]+p[3]-44); f = wait_for(r'SAVED (.+)', d); time.sleep(.5); snap('95_fit_result'); f = Path(f.strip()) if f else None; v = about(f) if f else []
    check('One image, page as large as the image', v == [(450, 600, 800)] and f.name == 'a photo.pdf', f'{f and f.name} {v}'); close_panel()
def test_convert():
    import pillow_heif; pillow_heif.register_heif_opener()
    F = WORK.parent/'convert-test'; F.mkdir(exist_ok=True); [x.unlink() for x in F.iterdir()]; base = Image.effect_mandelbrot((1600, 1200), (-2.2, -1.2, 0.8, 1.2), 90); base = Image.merge('RGB', (base, base.rotate(180), base.transpose(0))); base.paste((255, 0, 0), (0, 0, 400, 300))
    e = Image.Exif(); e[0x010F] = 'Robot'; e.get_ifd(0x8825).update({1: 'S', 2: (6.0, 12.0, 0.0), 3: 'E', 4: (106.0, 49.0, 0.0)}); base.save(F/'phone.heic', quality=85, exif=e); logo = Image.new('RGBA', (600, 400), (0, 0, 0, 0)); ImageDraw.Draw(logo).ellipse((100, 50, 500, 350), fill=(30, 90, 220, 255)); logo.save(F/'logo.png'); base.resize((800, 600)).save(F/'old.jpg', quality=92); before = {x.name: x.read_bytes() for x in F.iterdir()}
    for x in Desktop(backend='uia').windows(class_name='CabinetWClass'): U.PostMessageW(W.HWND(x.handle), 0x10, 0, 0)
    time.sleep(2); subprocess.Popen(['explorer.exe', str(F)]); time.sleep(4); found = lambda d: [Path(x.strip()) for x in re.findall(r'SAVED (.+)', log_text()[d:])]
    def to_formats(d, n): p = to_panel(d); time.sleep(.6); move(p[0]+228, p[1]+p[3]-46, 12); time.sleep(.25); snap(n); d = len(log_text()); release(); time.sleep(1); return area('panel', d)
    row = lambda p, i: (p[0]+150, p[1]+p[3]-52-68*(2-i))
    p = to_formats(pick_up('phone.heic'), '100_format_pick'); snap('101_formats'); d = len(log_text()); click(*row(p, 0)); wait_for(r'SAVED (.+)', d); time.sleep(.7); snap('102_jpg_result'); h = found(d); g = Image.open(h[0]) if h else None; c = g and g.convert('RGB').getpixel((60, 60))
    check('iPhone photo (HEIC) becomes JPG at full size, location removed', bool(h) and h[0].name == 'phone.jpg' and g.format == 'JPEG' and g.size == (1600, 1200) and len(g.getexif()) == 0 and c[0] > 230 and c[1] < 30, f'{h and h[0].name} {g and g.size} {c}'); close_panel()
    p = to_panel(pick_up('phone.heic')); time.sleep(.8); to_box(p, 'small'); d = len(log_text()); release(); wait_for(r'SAVED (.+)', d); time.sleep(.6); snap('103_heic_small'); h = found(d); check('HEIC can be compressed', bool(h) and h[0].name == 'phone small.jpg' and Image.open(h[0]).size == (1280, 960), str(h)); close_panel(); [x.unlink() for x in h]; (F/'phone.jpg').unlink(missing_ok=True); time.sleep(1)
    x = [item(n) for n in ('phone.heic', 'logo.png', 'old.jpg')]; click(*x[0]); U.keybd_event(17, 0, 0, 0); click(*x[1]); click(*x[2]); time.sleep(.9); d = len(log_text()); move(x[2][0]+2, x[2][1], 3); press(); U.keybd_event(17, 0, 2, 0); move(x[2][0]+80, x[2][1]+30, 14)
    p = to_formats(d, '104_three'); d = len(log_text()); click(*row(p, 0)); wait_for(r'SAVED .+\n(?:.*\n)*?SAVED (.+)', d); time.sleep(.8); snap('105_three_result'); h = found(d); check('Three images to JPG: two are made, the JPG is skipped', sorted(a.name for a in h) == ['logo.jpg', 'phone.jpg'], str([a.name for a in h]))
    check('Transparent parts become white', (F/'logo.jpg').exists() and min(Image.open(F/'logo.jpg').convert('RGB').getpixel((5, 5))) > 250); p = area('panel'); d = len(log_text()); click(p[0]+228, p[1]+p[3]-44); time.sleep(.8); p = area('panel', d); d = len(log_text()); click(*row(p, 2)); wait_for(r'(?:SAVED (?:.+)\n(?:.*\n)*?){2}SAVED (.+)', d); time.sleep(.8); snap('106_webp_result'); h = found(d); check('Redo, then all three to WebP', sorted(a.name for a in h) == ['logo.webp', 'old.webp', 'phone.webp'] and all(Image.open(a).format == 'WEBP' for a in h) and Image.open(F/'logo.webp').convert('RGBA').getpixel((5, 5))[3] == 0, str([a.name for a in h]))
    check('The converted originals are unchanged', all((F/n).read_bytes() == b for n, b in before.items())); close_panel()
def test_idle():
    ps = [q for p in widget_pids() for q in [psutil.Process(p), *psutil.Process(p).children(recursive=True)]]; [q.cpu_percent() for q in ps]; time.sleep(6)
    c = sum(q.cpu_percent() for q in ps); core = psutil.Process(min(widget_pids())); m = sum(q.memory_info().private for q in ps)/1e6
    check('Light when idle', c < 3, f'CPU {c:.1f}% of one core, memory {m:.0f} MB (the program itself {core.memory_info().private/1e6:.0f} MB)')

def test_language():
    """Switch to Indonesian through the real tray menu, use it once, and check that it survives a restart."""
    global app
    def icon():
        """Centre of our tray icon. Windows may have moved it behind the arrow with hidden icons."""
        def find(cls, text):
            for w in Desktop(backend='uia').windows(class_name=cls, visible_only=False):
                for i in w.descendants(control_type='Button'):
                    if text in i.window_text(): r = i.rectangle(); return (r.left+r.right)//2, (r.top+r.bottom)//2
        for _ in range(3):
            for cls in ('NotifyIconOverflowWindow', 'TopLevelWindowForOverflowXamlIsland', 'Shell_TrayWnd'):
                if (p := find(cls, 'Dropsill:')) and p[0] > 0: return p, cls
            if c := find('Shell_TrayWnd', 'idden') or find('Shell_TrayWnd', 'Chevron'): click(*c); time.sleep(1)
        raise RuntimeError('no tray icon')
    def tray(first, second, name):
        d = len(log_text()); p, where = icon(); click(*p); check('Tray icon opens the panel', bool(area('panel', d)), where); time.sleep(.5); close_panel()
        p, where = icon(); move(*p, 8); snap(name+'_icon', True); U.mouse_event(8, 0, 0, 0, 0); time.sleep(.1); U.mouse_event(16, 0, 0, 0, 0); time.sleep(1)
        for c in (first, second): U.keybd_event(ord(c), 0, 0, 0); U.keybd_event(ord(c), 0, 2, 0); time.sleep(.6); c == first and snap(name, True)
    d = len(log_text()); tray('L', 'B', '80_tray'); check('Tray menu switches to Indonesian', wait_for(r'LANGUAGE (\w+)', d, 5) == 'id')
    app.terminate(); time.sleep(2); d = len(log_text()); app = subprocess.Popen([EXE]); p = area('panel', d, 30); time.sleep(1); snap('81_welcome_id', True); close_panel()
    for x in Desktop(backend='uia').windows(class_name='CabinetWClass'): U.PostMessageW(W.HWND(x.handle), 0x10, 0, 0)
    time.sleep(2); subprocess.Popen(['explorer.exe', str(WORK)]); time.sleep(4); p = to_panel(pick_up('letter.pdf')); time.sleep(1); snap('82_panel_id'); to_box(p, 'small'); d = len(log_text()); release(); f = wait_for(r'SAVED (.+)', d); time.sleep(.6); snap('83_result_id')
    check('Indonesian is kept after a restart', bool(f) and Path(f.strip()).name.startswith('letter kecil'), f or ''); close_panel()
    d = len(log_text()); tray('B', 'E', '84_tray_id'); check('Tray menu switches back to English', wait_for(r'LANGUAGE (\w+)', d, 5) == 'en')

def start_times(began):
    """Seconds after launch at which each step was reached."""
    return ', '.join(f'{n} {int(t)/1000-began:.1f} s' for n, t in re.findall(r'TIME (\w+) (\d+)', log_text())) + f', panel {time.time()-began:.1f} s, CPU {psutil.cpu_percent(.3):.0f}%'
def stop():
    global app; ps = [psutil.Process(app.pid), *psutil.Process(app.pid).children(recursive=True)]
    for q in ps:
        try: q.kill()
        except psutil.Error: pass
    psutil.wait_procs(ps, 10); LOG.unlink(missing_ok=True)
def test_starts():
    """A first start (WebView2 has no data yet) three times, then two normal starts."""
    global app; data = Path(os.environ['LOCALAPPDATA'])/'io.github.nab-tech97.dropsill'; slow = []
    for n in range(5):
        stop(); fresh = n < 3
        if fresh: shutil.rmtree(data, ignore_errors=True)
        t = time.time(); app = subprocess.Popen([EXE]); p = area('panel', timeout=90); s = time.time()-t; slow.append(s if p else 999); print('| INFO |', 'First start' if fresh else 'Normal start', '|', start_times(t), '|', flush=True); time.sleep(2)
    check('Every start shows the panel within 15 s', max(slow) < 15, ' '.join(f'{s:.1f}' for s in slow)); close_panel()
class DEVMODE(ctypes.Structure): _fields_ = [('name', W.WCHAR*32), ('a', W.WORD*2), ('size', W.WORD), ('extra', W.WORD), ('fields', W.DWORD), ('b', ctypes.c_byte*16), ('c', W.WORD*5), ('form', W.WCHAR*32), ('log', W.WORD), ('bits', W.DWORD), ('w', W.DWORD), ('h', W.DWORD), ('rest', W.DWORD*10)]
def test_screens():
    """The screen changes while the app runs, as when a monitor is plugged in or out."""
    old = U.GetSystemMetrics(0), U.GetSystemMetrics(1); subprocess.Popen(['explorer.exe', str(WORK)]); time.sleep(4); done = 0
    for w, h in ((1920, 1080), (1280, 720), (2560, 1440), old):
        m = DEVMODE(); m.size = ctypes.sizeof(m); m.fields = 0x180000; m.w, m.h = w, h; r = U.ChangeDisplaySettingsW(ctypes.byref(m), 0); time.sleep(3)
        if r or (U.GetSystemMetrics(0), U.GetSystemMetrics(1)) != (w, h): print(f'| INFO | This machine has no {w} x {h} | {r} |', flush=True); continue
        k = W.RECT(); U.SystemParametersInfoW(0x30, 0, ctypes.byref(k), 0); t = area('tab', pick_up('letter.pdf'), 5); time.sleep(.4); snap(f'110_screen_{w}', True); U.keybd_event(27, 1, 0, 0); time.sleep(.07); U.keybd_event(27, 1, 2, 0); time.sleep(.3); release(); time.sleep(1); done += 1
        check(f'Tab sits at the right edge, screen {w} x {h}', bool(t) and abs(t[0]+t[2]-k.right) <= 2 and abs(t[1]+t[3]/2-(k.top+k.bottom)/2) <= 2, f'{t} work area {k.right} x {k.bottom}')
    check('At least one other screen size was tried', done > 1)
class Peak:
    """Highest memory of the app with its WebView2 processes, and the lowest free memory, while something runs."""
    def __enter__(self): self.app = self.core = 0; self.free = 1e12; self.on = True; self.t = time.time(); self.th = threading.Thread(target=self.watch); self.th.start(); return self
    def watch(self):
        while self.on:
            m = c = 0
            for p in widget_pids():
                try: c += psutil.Process(p).memory_info().private; m += sum(q.memory_info().private for q in psutil.Process(p).children(recursive=True))
                except psutil.Error: pass
            self.app, self.core, self.free = max(self.app, m+c), max(self.core, c), min(self.free, psutil.virtual_memory().available); time.sleep(.2)
    def __exit__(self, *_): self.on = False; self.th.join()
    def __str__(self): return f'{time.time()-self.t:.0f} s, most memory {self.app/1e6:.0f} MB (the program itself {self.core/1e6:.0f} MB), least free {self.free/1e9:.1f} GB'
def test_photos():
    """60 different 12 megapixel photos in one drag, through three features."""
    F = WORK.parent/'many-test'; F.mkdir(exist_ok=True); [x.unlink() for x in F.iterdir()]; N = 60
    base = Image.effect_mandelbrot((4000, 3000), (-2.2, -1.2, 0.8, 1.2), 90); base = Image.merge('RGB', (base, base.rotate(180), Image.effect_noise((4000, 3000), 40)))
    for n in range(N): im = base.copy(); im.paste((n*4, 90, 200-n*3), (n*50, 200, n*50+600, 900)); im.save(F/f'photo {n:02}.jpg', quality=88)
    names = {x.name for x in F.iterdir()}; print(f'| INFO | {N} photos | {sum(x.stat().st_size for x in F.iterdir())/1e6:.0f} MB on disk, machine has {psutil.virtual_memory().total/1e9:.0f} GB |', flush=True)
    for x in Desktop(backend='uia').windows(class_name='CabinetWClass'): U.PostMessageW(W.HWND(x.handle), 0x10, 0, 0)
    time.sleep(2); subprocess.Popen(['explorer.exe', str(F)]); time.sleep(6)
    def drag_all():
        a = item('photo 00.jpg'); click(*a); time.sleep(.5); U.keybd_event(17, 0, 0, 0); U.keybd_event(65, 0, 0, 0); U.keybd_event(65, 0, 2, 0); U.keybd_event(17, 0, 2, 0); time.sleep(1); d = len(log_text()); move(a[0]+2, a[1], 3); press(); move(a[0]+80, a[1]+30, 14); return to_panel(d)
    def finish(d, count, limit=240):
        t = time.time()
        while time.time()-t < limit and log_text()[d:].count('SAVED') < count: time.sleep(.3)
        time.sleep(1.5); return [Path(x.strip()) for x in re.findall(r'SAVED (.+)', log_text()[d:])]
    def clean(): close_panel(); [x.unlink() for x in F.iterdir() if x.name not in names]; time.sleep(2)
    with Peak() as k: p = drag_all(); time.sleep(1); snap('120_sixty'); to_box(p, 'balanced'); d = len(log_text()); release(); time.sleep(2); snap('121_sixty_busy'); h = finish(d, N)
    snap('122_sixty_result'); check(f'{N} big photos compressed at once', len(h) == N and k.core < 1.5e9, str(k)); clean()
    with Peak() as k: p = drag_all(); time.sleep(.6); move(p[0]+228, p[1]+p[3]-46, 12); d = len(log_text()); release(); time.sleep(1.5); p = area('panel', d); d = len(log_text()); click(p[0]+150, p[1]+p[3]-52); h = finish(d, N)
    snap('123_sixty_webp'); check(f'{N} big photos to WebP', len(h) == N and k.core < 1.5e9, str(k)); clean()
    with Peak() as k: p = drag_all(); time.sleep(.6); move(p[0]+75, p[1]+p[3]-46, 12); d = len(log_text()); release(); p = area('panel', d, 90); time.sleep(12); snap('124_sixty_list'); p = area('panel'); d = len(log_text()); click(p[0]+150, p[1]+p[3]-44); h = finish(d, 1)
    snap('125_sixty_pdf'); check(f'{N} big photos in one PDF', len(h) == 1 and len(PdfReader(h[0]).pages) == N and k.core < 1.5e9, str(k)); clean()
    time.sleep(8); m = sum(psutil.Process(p).memory_info().private for p in widget_pids())/1e6; check('The memory is given back afterwards', m < 150, f'the program itself {m:.0f} MB')
def run(f, *a):
    try: return f(*a)
    except Exception as e: traceback.print_exc(); check(f.__name__, False, f'{type(e).__name__}: {e}'); U.mouse_event(4, 0, 0, 0, 0); snap(f'99_{f.__name__}', True); time.sleep(1)

# ---------- Pictures for the README ----------
K = 1.5; HOME = Path(os.environ['USERPROFILE'])/'Exhibition'; PIC = HERE/'pictures'
class HEAD(ctypes.Structure): _fields_ = [('type', ctypes.c_int32), ('size', W.DWORD), ('low', W.DWORD), ('high', ctypes.c_int32), ('id', W.DWORD)]
class GETS(ctypes.Structure): _fields_ = [('h', HEAD), ('min', ctypes.c_int32), ('cur', ctypes.c_int32), ('max', ctypes.c_int32)]
class SETS(ctypes.Structure): _fields_ = [('h', HEAD), ('rel', ctypes.c_int32)]
def scale(percent):
    V = [100, 125, 150, 175, 200, 225, 250]; n, m = W.DWORD(), W.DWORD(); U.GetDisplayConfigBufferSizes(2, ctypes.byref(n), ctypes.byref(m)); a, b = (ctypes.c_byte*(72*n.value))(), (ctypes.c_byte*(64*m.value))()
    r = U.QueryDisplayConfig(2, ctypes.byref(n), a, ctypes.byref(m), b, None); low, high, sid = [int.from_bytes(bytes(a)[o:o+4], 'little', signed=o == 4) for o in (0, 4, 8)]
    g = GETS(HEAD(-3, 32, low, high, sid)); r2 = U.DisplayConfigGetDeviceInfo(ctypes.byref(g)); q = SETS(HEAD(-4, 24, low, high, sid), V.index(percent)+g.min); r3 = U.DisplayConfigSetDeviceInfo(ctypes.byref(q)); time.sleep(4)
    print('| INFO | scale |', r, r2, r3, g.min, g.cur, g.max, 'dpi now', U.GetDpiForSystem(), '|', flush=True)
def resolution(w, h): m = DEVMODE(); m.size = ctypes.sizeof(m); m.fields = 0x180000; m.w, m.h = w, h; print('| INFO | resolution |', U.ChangeDisplaySettingsW(ctypes.byref(m), 0), '|', flush=True); time.sleep(3)
def full(n): ImageGrab.grab().convert('RGB').save(RESULTS/f'{n}.png')
def window():
    for _ in range(50):
        h = U.FindWindowW('CabinetWClass', None)
        if h: break
        time.sleep(.3)
    U.ShowWindow(h, 9); [U.SetWindowPos(W.HWND(h), W.HWND(z), 90, 90, 1190, 860, 0x10) for z in (-1, -2)]; time.sleep(.4); return Desktop(backend='uia').window(handle=h)
def key(*v): [U.keybd_event(c, 0, 0, 0) for c in v]; time.sleep(.05); [U.keybd_event(c, 0, 2, 0) for c in v[::-1]]; time.sleep(.3)
def folder(name, *files):
    for x in Desktop(backend='uia').windows(class_name='CabinetWClass'): U.PostMessageW(W.HWND(x.handle), 0x10, 0, 0)
    time.sleep(1.5); F = HOME/name; shutil.rmtree(F, ignore_errors=True); F.mkdir(parents=True); [shutil.copy(PIC/'files'/f, F/f) for f in files]; subprocess.Popen(['explorer.exe', str(F)]); time.sleep(4); window(); U.SetForegroundWindow(U.FindWindowW('CabinetWClass', None)); key(0x11, 0x10, 0x32); time.sleep(2.5); return F
def box(p, k): move(p[0]+int(BOXES[k][0]*K), p[1]+int(BOXES[k][1]*K), 14); time.sleep(.35)
def low(p, right): move(p[0]+int((228 if right else 75)*K), p[1]+p[3]-int(46*K), 14); time.sleep(.35)
def shut(): p = area('panel'); time.sleep(.3); click(p[0]+p[2]-int(27*K), p[1]+int(27*K)); time.sleep(.7)
def select(names):
    x = [item(n) for n in names]; click(*x[0]); U.keybd_event(17, 0, 0, 0); [click(*a) for a in x[1:]]; time.sleep(.6); d = len(log_text()); a = x[-1]; move(a[0]+2, a[1], 3); press(); U.keybd_event(17, 0, 2, 0); move(a[0]+90, a[1]+50, 14); return d
def finish(d, t=40): f = wait_for(r'SAVED (.+)', d, t); time.sleep(1.2); return f
class Film:
    def __init__(self, n): self.n = n; self.v = []; self.on = True
    def __enter__(self): self.t = threading.Thread(target=self.go); self.t.start(); return self
    def go(self):
        t0 = time.time()
        while self.on:
            t = time.time()-t0; p = W.POINT(); U.GetCursorPos(ctypes.byref(p)); b = io.BytesIO(); ImageGrab.grab().convert('RGB').resize((1440, 810), Image.LANCZOS).save(b, 'JPEG', quality=90); self.v.append((t, p.x, p.y, b.getvalue())); time.sleep(max(0, .066-(time.time()-t0-t)))
    def __exit__(self, *_):
        self.on = False; self.t.join(); print('| INFO | film', self.n, len(self.v), 'frames', round(self.v[-1][0], 1), 's |', flush=True)
        for i, (t, x, y, b) in enumerate(self.v): print(f'FILM {self.n} {i} {t:.3f} {x} {y} {base64.b64encode(b).decode()}', flush=True)
DOCS = ['Exhibition guide.pdf', 'Floor plan.pdf', 'Press release.pdf', 'Ticket.pdf']; PHOTOS = ['Cat.jpg', 'Coffee.png', 'Great Wave.jpg', 'Raccoon.jpg', 'Rocket.jpg']
def look(dark):
    theme(dark); ctypes.windll.user32.SystemParametersInfoW(20, 0, str(PIC/('dark.jpg' if dark else 'light.jpg')), 3); time.sleep(2)
def pdfs(n):
    folder('Documents', *DOCS); d = pick_up('Exhibition guide.pdf'); t = area('tab', d); move(1330, 560, 20); time.sleep(.7); full(f'{n}_tab'); p = to_panel(d); time.sleep(5); box(p, 'balanced'); full(f'{n}_pick'); d = len(log_text()); release(); time.sleep(.25); full(f'{n}_working'); finish(d); move(1330, 700); full(f'{n}_result'); shut()
    p = to_panel(select(DOCS[1:])); time.sleep(.8); low(p, False); full(f'{n}_mergebox'); d = len(log_text()); release(); time.sleep(2); p = area('panel', d); move(1330, 800); full(f'{n}_merge'); shut()
    p = to_panel(select(['Exhibition guide.pdf'])); time.sleep(.8); low(p, True); d = len(log_text()); release(); time.sleep(4); [key(c) for c in (0x32, 0xBD, 0x34)]; time.sleep(1.5); full(f'{n}_split'); shut()
def photos(n):
    folder('Photos', *PHOTOS); p = to_panel(select(['Great Wave.jpg'])); time.sleep(3); box(p, 'small'); full(f'{n}_photo'); release(); time.sleep(3); shut()
    p = to_panel(select(PHOTOS)); time.sleep(3); low(p, False); d = len(log_text()); release(); time.sleep(3); move(1330, 860); full(f'{n}_album'); shut()
    p = to_panel(select(PHOTOS)); time.sleep(3); low(p, True); d = len(log_text()); release(); time.sleep(3); p = area('panel', d); move(p[0]+int(150*K), p[1]+p[3]-int(52*K)); time.sleep(.4); full(f'{n}_convert'); shut()
def films():
    folder('Documents', *DOCS); item('Exhibition guide.pdf'); move(700, 780)
    with Film('pdf'):
        time.sleep(.8); a = item('Exhibition guide.pdf'); d = len(log_text()); move(*a, 22); time.sleep(.3); press(); move(a[0]+90, a[1]+60, 14); area('tab', d); time.sleep(.7); t = area('tab', d); move(t[0]+30, t[1]+t[3]//2, 40); p = area('panel', d); time.sleep(1.6); box(p, 'small'); time.sleep(.3); box(p, 'balanced'); time.sleep(.6); d = len(log_text()); release(); finish(d); time.sleep(.3)
        out = p[0]+int(150*K), area('panel', d)[1]+int(150*K); move(*out, 14); time.sleep(.3); press(); move(out[0]-80, out[1]+10, 8); move(760, 700, 36); time.sleep(.5); release(); time.sleep(1.8)
    shut()
[U.ShowWindow(W.HWND(x.handle), 0) for c in ('ConsoleWindowClass', 'CASCADIA_HOSTING_WINDOW_CLASS') for x in Desktop(backend='win32').windows(class_name=c)]
with winreg.CreateKey(winreg.HKEY_CURRENT_USER, r'Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced') as h: [winreg.SetValueEx(h, n, 0, winreg.REG_DWORD, v) for n, v in (('HideIcons', 1), ('HideFileExt', 0), ('IconsOnly', 0), ('ShowTaskViewButton', 0))]
resolution(1920, 1080); scale(150); subprocess.run(['taskkill', '/f', '/im', 'explorer.exe']); time.sleep(3)
if not U.FindWindowW('Progman', None): subprocess.Popen('explorer.exe'); time.sleep(6)
[U.PostMessageW(W.HWND(x.handle), 0x10, 0, 0) for x in Desktop(backend='win32').windows(class_name='#32770')]
look(True); app = subprocess.Popen([EXE]); area('panel', timeout=90); time.sleep(1.5); full('dark_welcome'); shut()
def step(f, *a):
    try: f(*a)
    except Exception: traceback.print_exc(); U.mouse_event(4, 0, 0, 0, 0); full(f'zz_{f.__name__}_{"_".join(map(str, a))}'); time.sleep(.5); key(27)
step(films); step(pdfs, 'dark'); step(photos, 'dark'); look(False); step(pdfs, 'light'); step(photos, 'light')
app.terminate(); print('LOG', log_text()[-1500:])
for f in sorted(RESULTS.glob('*.png')): b = io.BytesIO(); Image.open(f).save(b, 'WEBP', quality=97, method=4); print(f'IMAGE {f.stem} {base64.b64encode(b.getvalue()).decode()}', flush=True)
