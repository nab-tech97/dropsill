"""Compare with Ghostscript /screen: python compare_gs.py LIST.txt OUR_RESULTS.txt OUTPUT_FOLDER"""
import os, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
files = [l.strip() for l in open(sys.argv[1]) if l.strip()]; out = sys.argv[3]; os.makedirs(out, exist_ok=True)
o = {p[0]: int(p[4]) for p in (l.split('|') for l in open(sys.argv[2])) if len(p) > 8 and p[1] == '0.5'}
def run_one(f):
    q = os.path.join(out, os.path.basename(f))
    try: r = subprocess.run(['gs', '-q', '-dSAFER', '-dBATCH', '-dNOPAUSE', '-sDEVICE=pdfwrite', '-dPDFSETTINGS=/screen', '-o', q, f], capture_output=True, timeout=20)
    except subprocess.TimeoutExpired: return None
    return os.path.getsize(q) if r.returncode == 0 and os.path.exists(q) else None
with ThreadPoolExecutor(4) as p: h = list(p.map(run_one, files))
fitting = 0; g = []
for f, b in zip(files, h):
    n, a = os.path.basename(f), os.path.getsize(f)
    if b and b <= a/2:
        fitting += 1
        if o.get(n, 10**9)*1000 > a/2: g.append((n, a//1000, b//1000, o.get(n)))
print('Ghostscript failed/timeout:', h.count(None), '| fits 50%:', fitting, 'of', len(files), '| only Ghostscript fits:', len(g))
for x in g: print('  file, original, gs, ours:', *x)
