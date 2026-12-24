"""Test compress.py on public PDFs: python test_real_files.py LIST.txt  (one path per line)"""
import collections, os, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
HERE = os.path.dirname(os.path.abspath(__file__))
CHILD = '''
import sys, time; sys.path.insert(0, %r)
import numpy as np, pypdfium2 as p
from skimage.metrics import structural_similarity as S
from compress import compress
f, r = sys.argv[1], float(sys.argv[2])
a = open(f, 'rb').read(); t = time.time(); b, i = compress(f, int(len(a)*r)); t = time.time()-t
A, B = p.PdfDocument(a), p.PdfDocument(b); n = len(A)
pages = sorted({0, n//2, n-1})
def g(d, k):
    q = d[k]; s = min(1.2, 1000/max(q.get_size())); return np.asarray(q.render(scale=s).to_pil().convert('L'))
s = [S(g(A, k), g(B, k)) if min(g(A, k).shape) > 7 else 1 for k in pages]
x = all(A[k].get_textpage().get_text_range() == B[k].get_textpage().get_text_range() for k in pages)
print(i['status'], len(a)//1000, len(b)//1000, i['level'], n == len(B), x, round(min(s), 3), round(t, 1), sep='|')
''' % HERE
def run_one(job):
    f, r = job
    try:
        q = subprocess.run([sys.executable, '-I', '-c', CHILD, f, str(r)], capture_output=True, text=True, timeout=45)
        o = q.stdout.strip().splitlines()[-1] if q.returncode == 0 else 'ERROR|' + (q.stderr.strip().splitlines() or ['died'])[-1][:110]
    except subprocess.TimeoutExpired:
        o = 'TIMED OUT'
    return f, r, o
files = [l.strip() for l in open(sys.argv[1]) if l.strip()]
c = collections.Counter()
with ThreadPoolExecutor(4) as p:
    for f, r, o in p.map(run_one, [(f, r) for f in files for r in (.5, .25)]):
        c[(r, o.split('|')[0])] += 1; print(os.path.basename(f), r, o, sep='|', flush=True)
print(sorted(c.items()))
