"""Uji kompres.py pada PDF publik: python uji_asli.py DAFTAR.txt  (satu jalur per baris)"""
import collections, os, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
SINI = os.path.dirname(os.path.abspath(__file__))
ANAK = '''
import sys, time; sys.path.insert(0, %r)
import numpy as np, pypdfium2 as p
from skimage.metrics import structural_similarity as S
from kompres import kompres
f, r = sys.argv[1], float(sys.argv[2])
a = open(f, 'rb').read(); t = time.time(); b, i = kompres(f, int(len(a)*r)); t = time.time()-t
A, B = p.PdfDocument(a), p.PdfDocument(b); n = len(A)
hal = sorted({0, n//2, n-1})
def g(d, k):
    q = d[k]; s = min(1.2, 1000/max(q.get_size())); return np.asarray(q.render(scale=s).to_pil().convert('L'))
s = [S(g(A, k), g(B, k)) if min(g(A, k).shape) > 7 else 1 for k in hal]
x = all(A[k].get_textpage().get_text_range() == B[k].get_textpage().get_text_range() for k in hal)
print(i['status'], len(a)//1000, len(b)//1000, i['tingkat'], n == len(B), x, round(min(s), 3), round(t, 1), sep='|')
''' % SINI
def satu(j):
    f, r = j
    try:
        q = subprocess.run([sys.executable, '-I', '-c', ANAK, f, str(r)], capture_output=True, text=True, timeout=45)
        o = q.stdout.strip().splitlines()[-1] if q.returncode == 0 else 'ERROR|' + (q.stderr.strip().splitlines() or ['mati'])[-1][:110]
    except subprocess.TimeoutExpired:
        o = 'WAKTU HABIS'
    return f, r, o
daftar = [l.strip() for l in open(sys.argv[1]) if l.strip()]
c = collections.Counter()
with ThreadPoolExecutor(4) as p:
    for f, r, o in p.map(satu, [(f, r) for f in daftar for r in (.5, .25)]):
        c[(r, o.split('|')[0])] += 1; print(os.path.basename(f), r, o, sep='|', flush=True)
print(sorted(c.items()))
