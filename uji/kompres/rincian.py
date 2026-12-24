"""Isi apa yang memakan ukuran PDF? python rincian.py DAFTAR.txt"""
import collections, os, sys, pikepdf
from pikepdf import Name
tot = collections.Counter(); dom = collections.Counter()
for f in [l.strip() for l in open(sys.argv[1]) if l.strip()]:
    try: p = pikepdf.open(f)
    except Exception: continue
    font, icc, semua = set(), set(), {}
    for o in p.objects:
        try:
            if isinstance(o, pikepdf.Dictionary):
                for k in ('/FontFile', '/FontFile2', '/FontFile3'):
                    if k in o: font.add(o[k].objgen)
            if isinstance(o, pikepdf.Array) and len(o) == 2 and o[0] == Name.ICCBased: icc.add(o[1].objgen)
            if isinstance(o, (pikepdf.Dictionary, pikepdf.Stream)):
                for k in ('/ColorSpace', '/DestOutputProfile'):
                    v = o.get(k)
                    if isinstance(v, pikepdf.Array) and len(v) == 2 and v[0] == Name.ICCBased: icc.add(v[1].objgen)
                    if isinstance(v, pikepdf.Stream): icc.add(v.objgen)
        except Exception: pass
    c = collections.Counter()
    try: dipakai = {o.objgen for o in (lambda q: q.objects)(p)}
    except Exception: dipakai = set()
    for o in p.objects:
        if not isinstance(o, pikepdf.Stream): continue
        try: n = len(o.read_raw_bytes())
        except Exception: continue
        s = o.get(Name.Subtype)
        if o.objgen in font: j = 'font'
        elif o.objgen in icc or '/N' in o and o.get(Name.Type) is None and s is None: j = 'profil warna'
        elif s == Name.Image:
            fl = o.get(Name.Filter); fl = str(fl[-1] if isinstance(fl, pikepdf.Array) and len(fl) else fl)
            cs = o.get(Name.ColorSpace); cs = str(cs[0] if isinstance(cs, pikepdf.Array) else cs)
            j = f"gambar {fl[1:]} {'masker' if o.get(Name.ImageMask) else cs[1:]} {o.get(Name.BitsPerComponent, 1)}bit"
        elif s == Name.Form or s is None and o.get(Name.Type) is None: j = 'isi halaman/vektor'
        else: j = f'lain {s or o.get(Name.Type)}'
        c[j] += n
    tot.update(c)
    if c: k, n = c.most_common(1)[0]; dom[k] += 1; print(os.path.basename(f), os.path.getsize(f)//1000, [(a, b//1000) for a, b in c.most_common(3)])
print('TERBESAR DI TIAP FILE:', dom.most_common())
