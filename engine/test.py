"""Tests the engine on many PDFs: python test.py BIN LIST.txt OUTDIR
Every PDF is tried at the smallest level and at a limit of 50% of its size, then compared with the original."""
import collections, os, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
BIN, LIST, OUT = sys.argv[1:4]; os.makedirs(OUT, exist_ok=True)
COMPARE = '''
import sys, numpy as np, pypdfium2 as p
from skimage.metrics import structural_similarity as S
A, B = p.PdfDocument(sys.argv[1]), p.PdfDocument(sys.argv[2]); n = len(A)
def g(d, k):
    q = d[k]; return np.asarray(q.render(scale=min(1.2, 900/max(q.get_size()))).to_pil().convert('RGB'))
pages = sorted({0, n//2, n-1}); s = []; w = []
for k in pages:
    a, b = g(A, k), g(B, k)
    if a.shape != b.shape: print('DIFFERENT SIZE'); sys.exit()
    s.append(S(a, b, channel_axis=2) if min(a.shape[:2]) > 7 else 1); w.append(abs(a.astype(int).mean((0, 1))-b.astype(int).mean((0, 1))).max())
t = all(A[k].get_textpage().get_text_range() == B[k].get_textpage().get_text_range() for k in pages)
print(n == len(B), t, round(min(s), 3), round(max(w), 1), sep='|')
'''
def one(j):
    f, m = j; o = f'{OUT}/{os.path.basename(f)[:-4]}_{m}.pdf'; n = os.path.getsize(f)
    try:
        r = subprocess.run([BIN, f, o, 'small' if m == 'small' else str(n/2000)], capture_output=True, text=True, timeout=60, env={**os.environ, 'RAYON_NUM_THREADS': '2'})
        h = r.stdout.strip() or 'CRASHED ' + r.stderr.strip()[-150:]
        if '|before' not in h: return f, m, h, ''
        try: subprocess.run(['qpdf', '--check', f], capture_output=True, timeout=30, check=True); before = 0
        except subprocess.CalledProcessError as e: before = e.returncode
        c = subprocess.run(['qpdf', '--check', o], capture_output=True, timeout=30).returncode
        b = subprocess.run([sys.executable, '-I', '-c', COMPARE, f, o], capture_output=True, text=True, timeout=60)
        return f, m, h, f'check {before}>{c}|' + (b.stdout.strip() or 'COMPARE FAILED ' + b.stderr.strip()[-80:])
    except subprocess.TimeoutExpired as e: return f, m, f'TIMEOUT {e.cmd[0][-10:]}', ''
if __name__ == '__main__':
    fs = [l.strip() for l in open(LIST) if l.strip()]; counts = collections.Counter()
    with ThreadPoolExecutor(3) as p:
        for f, m, h, b in p.map(one, [(f, m) for f in fs for m in ('small', 'half')]):
            counts[m, h.split('|')[0].split(' ')[0]] += 1; x = b.split('|')
            odd = len(x) != 5 or x[1] != 'True' or x[2] != 'True' or float(x[3]) < .8 or float(x[4]) > 4 or x[0][-1] > x[0][-3]
            if odd: print(os.path.basename(f), m, h, b, sep=' | ', flush=True)
    print(dict(counts))
