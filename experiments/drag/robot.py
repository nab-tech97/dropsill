"""Robot: runs drag-test.exe on real Windows and moves the mouse like a person.
Writes report.md and screenshots to the results/ folder."""
import ctypes, os, subprocess, sys, time, traceback
from ctypes import wintypes as W
from pathlib import Path
from PIL import ImageGrab
from pywinauto import Desktop, keyboard

HERE = Path(__file__).parent.resolve(); RESULTS = HERE/'results'; RESULTS.mkdir(exist_ok=True)
LOG = HERE/'drag-test-log.txt'; LOG.unlink(missing_ok=True)
U = ctypes.windll.user32
U.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
WORK = Path(os.environ['USERPROFILE'])/'test-files'; DEST = WORK/'destination'; DEST.mkdir(parents=True, exist_ok=True)
for n in 'one two three p1 p2 p3 p4 p5 p6'.split(): (WORK/f'{n}.pdf').write_bytes(b'%PDF-1.4 test')
DESK = Path(os.environ['USERPROFILE'])/'Desktop'; DESK.mkdir(exist_ok=True); (DESK/'ondesktop.pdf').write_bytes(b'%PDF-1.4 test')
report = []

def move_mouse(x, y, steps=25, delay=.02):
    p = W.POINT(); U.GetCursorPos(ctypes.byref(p))
    for i in range(1, steps+1):
        U.SetCursorPos(int(p.x+(x-p.x)*i/steps), int(p.y+(y-p.y)*i/steps))
        U.mouse_event(1, 0, 0, 0, 0); time.sleep(delay)

def press(): U.mouse_event(2, 0, 0, 0, 0); time.sleep(.12)
def release(): U.mouse_event(4, 0, 0, 0, 0); time.sleep(.3)
def screenshot(n): ImageGrab.grab().save(RESULTS/f'{n}.png')
def read_log(): return LOG.read_text('utf-8') if LOG.exists() else ''

def box_center():
    h = U.FindWindowW(None, 'Drag Test Box')
    if not h or not U.IsWindowVisible(h): return None
    r = W.RECT(); U.GetWindowRect(h, ctypes.byref(r)); return (r.left+r.right)//2, (r.top+r.bottom)//2

def center(el): r = el.rectangle(); return (r.left+r.right)//2, (r.top+r.bottom)//2

def drag(start, name, to_box=True, dest=None, esc=False):
    """Return True if the box appeared during the drag."""
    move_mouse(*start, 8); press(); move_mouse(start[0]+70, start[1]+45); time.sleep(.6)
    k = box_center(); screenshot(name)
    if esc:
        U.keybd_event(27, 1, 0, 0); time.sleep(.07); U.keybd_event(27, 1, 2, 0); time.sleep(1.5); screenshot(name+'_after_esc'); remaining = box_center(); release(); return bool(k), not remaining
    if dest: move_mouse(*dest, 40); time.sleep(.5)
    elif to_box and k: move_mouse(*k, 40); time.sleep(.5); screenshot(name+'_on_box')
    else: move_mouse(start[0]+260, start[1]+60)
    release(); time.sleep(3.6); return bool(k)

def step(no, title, func):
    start = len(read_log())
    try: ok, note = func()
    except Exception as e: traceback.print_exc(); ok, note = None, f'robot failed: {type(e).__name__}: {e}'; U.mouse_event(4, 0, 0, 0, 0)
    log = ' / '.join(l[10:] for l in read_log()[start:].splitlines())
    st = 'NOT TESTED' if ok is None else 'PASS' if ok else 'FAIL'
    report.append(f'| {no} | {title} | {st} | {note} | {log} |'.replace('\n', ' ')); print(report[-1], flush=True)

def bring_to_front(h):
    U.ShowWindow(h, 9)
    for z in (-1, -2): U.SetWindowPos(W.HWND(h), W.HWND(z), 0, 0, 0, 0, 0x13)   # raise to the top without staying on top
    time.sleep(.6)

def explorer_window():
    for _ in range(50):
        h = U.FindWindowW('CabinetWClass', None)
        if h: break
        time.sleep(.5)
    bring_to_front(h); U.MoveWindow(W.HWND(h), 120, 60, 620, 480, True); time.sleep(1)
    return Desktop(backend='uia').window(handle=h)

def edge_window():
    w = Desktop(backend='uia').window(title_re='.*test-page.*Edge.*'); bring_to_front(w.handle); return w

def item(w, n):
    return next(i for i in w.descendants(control_type='ListItem') if i.window_text().lower() in (n, n+'.pdf'))

def l1():
    w = explorer_window(); m = drag(center(item(w, 'one')), '1'); return m and 'RECEIVED: 1 ' in read_log(), f'box appeared: {m}'
def l2():
    w = explorer_window(); a = [item(w, n) for n in ('two', 'one', 'three')]
    a[0].select(); a[1].iface_selection_item.AddToSelection(); a[2].iface_selection_item.AddToSelection(); time.sleep(.5)
    m = drag(center(a[0]), '2'); return m and 'RECEIVED: 3 ' in read_log(), f'box appeared: {m}'
def l3():
    keyboard.send_keys('{VK_LWIN down}d{VK_LWIN up}'); time.sleep(1.5); screenshot('3_desktop')
    from pywinauto.controls.common_controls import ListViewWrapper
    parents = [U.FindWindowW('Progman', None)]; h = 0
    while h := U.FindWindowExW(0, h, 'WorkerW', None): parents.append(h)
    lv = next(l for x in parents if (v := U.FindWindowExW(x, 0, 'SHELLDLL_DefView', None)) and (l := U.FindWindowExW(v, 0, 'SysListView32', None)))
    L = ListViewWrapper(lv); n = next(k for k in range(L.item_count()) if 'ondesktop' in L.get_item(k).text())
    q = L.get_item(n).rectangle(area='icon'); o = L.rectangle(); i = (o.left+(q.left+q.right)//2, o.top+(q.top+q.bottom)//2)
    before = read_log().count('RECEIVED'); m = drag(i, '3'); return m and read_log().count('RECEIVED') > before, f'box appeared: {m}'
def l4():
    w = explorer_window()
    m, gone = drag(center(item(w, 'one')), '4', esc=True); return m and gone, f'box appeared: {m}, gone after Esc: {gone}'
def open_edge():
    h = HERE/'test-page.html'
    h.write_text('<body style="margin:40px;font:22px sans-serif"><p id=t>' + 'Long text to be selected with the mouse. '*13 +
                 '</p><img alt="testimage" width=220 height=110 src="image.png"></body>', 'utf-8')
    from PIL import Image; Image.new('RGB', (440, 320), (220, 80, 60)).save(HERE/'image.png')
    exe = next(p for p in (r'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe', r'C:\Program Files\Microsoft\Edge\Application\msedge.exe') if os.path.exists(p))
    subprocess.Popen([exe, '--no-first-run', '--force-renderer-accessibility', f'--user-data-dir={HERE/"profile"}', '--window-size=700,620', '--window-position=100,40', '--new-window', h.as_uri()])
    w = Desktop(backend='uia').window(title_re='.*test-page.*Edge.*'); w.wait('visible', 40); time.sleep(4); w.set_focus(); screenshot('5_edge'); return w
def l5():
    w = open_edge(); r = w.rectangle(); before = read_log().count('BOX SHOWN'); x, y = r.left+90, r.top+190
    move_mouse(x, y, 8); press(); move_mouse(x+420, y+110, 50); time.sleep(.6); m = box_center(); screenshot('5'); release(); time.sleep(1)
    return not m and read_log().count('BOX SHOWN') == before, f'box appeared: {bool(m)}'
def l5b():   # dragging text that is already selected
    w = edge_window(); r = w.rectangle(); m = drag((r.left+230, r.top+220), '5b', to_box=False)
    return not m, f'box appeared: {m}'
def l6():
    w = explorer_window(); r = w.rectangle(); before = read_log().count('BOX SHOWN'); p = r.left+330, r.top+14
    move_mouse(*p, 8); press(); move_mouse(p[0]+200, p[1]+120, 50); time.sleep(.5); m = box_center(); screenshot('6'); release(); time.sleep(1)
    r2 = w.rectangle(); moved = r2.left != r.left
    return (None if not moved else not m and read_log().count('BOX SHOWN') == before), f'window moved: {moved}, box appeared: {bool(m)}'
def l7():
    w = edge_window()
    g = next(i for i in w.descendants(control_type='Image') if 'testimage' in i.window_text()); m = drag(center(g), '7')
    return True, f'recorded only, box appeared: {m}'
def move_file(n, shot):
    w = explorer_window(); item(w, n).select(); time.sleep(.4); m = drag(center(item(w, n)), shot, dest=center(item(w, 'destination'))); time.sleep(1)
    ok = (DEST/f'{n}.pdf').exists() and not (WORK/f'{n}.pdf').exists(); return ok, f'file moved: {ok}, box appeared: {m}'
def image_then_move(n, running):
    """A sequence that once failed: drag an image in Edge, then immediately move a file in Explorer."""
    def f():
        app.terminate(); time.sleep(.7)
        if running: start_app()
        l7(); return move_file(n, f'8_{n}')
    return f
def without_edge(): os.system('taskkill /im msedge.exe /f >nul 2>&1'); time.sleep(2); return move_file('p6', '8_p6')

def start_app():
    global app
    app = subprocess.Popen([str(HERE/'drag-test.exe')]); time.sleep(2); U.ShowWindow(U.FindWindowW(None, 'Drag Test'), 6)

start_app()
if not U.FindWindowW('Progman', None): subprocess.Popen('explorer.exe'); time.sleep(6)
subprocess.Popen(['explorer.exe', str(WORK)]); time.sleep(5); screenshot('0_start')
for a in [(1, 'Drag 1 file', l1), (2, 'Drag 3 files', l2), (3, 'Drag from the Desktop', l3), (4, 'Cancel with Esc', l4), (5, 'Select text in Edge', l5),
          ('5b', 'Drag selected text in Edge', l5b), (6, 'Move a window', l6), (7, 'Drag a web image', l7), *[(f'8-{n}', f'Move a file after dragging an image, program {"RUNNING" if h else "CLOSED"}', image_then_move(n, h))
             for n, h in (('p1', 1), ('p2', 0), ('p3', 1), ('p4', 0), ('p5', 1))], ('8-p6', 'Move a file without Edge, program RUNNING', without_edge)]: step(*a)
app.terminate()
text = f'# Drag test on {sys.getwindowsversion()}\n\n| No | Test | Result | Notes | Program log |\n|---|---|---|---|---|\n' + '\n'.join(report) + '\n'
(RESULTS/'report.md').write_text(text, 'utf-8'); (RESULTS/'log.txt').write_text(read_log(), 'utf-8')
if s := os.environ.get('GITHUB_STEP_SUMMARY'): open(s, 'a', encoding='utf-8').write(text)

# Small screenshots in the log, so they can be viewed without downloading the artifact
import base64, io
from PIL import Image
for f in sorted(RESULTS.glob('*.png')):
    im = Image.open(f).convert('RGB'); im.thumbnail((900, 700)); b = io.BytesIO(); im.save(b, 'JPEG', quality=45)
    print(f'IMAGE {f.stem} {base64.b64encode(b.getvalue()).decode()}', flush=True)
