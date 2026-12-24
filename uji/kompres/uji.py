"""Menjalankan kompres.py pada semua contoh dan mengukur hasilnya."""
import difflib, glob, os, sys, subprocess, time
from concurrent.futures import ProcessPoolExecutor
os.environ['OMP_THREAD_LIMIT'] = '1'
import numpy as np, pypdfium2 as pdfium
from skimage.metrics import structural_similarity as ssim
from kompres import kompres

os.makedirs('hasil', exist_ok=True)
KUNCI = {h: open(f'contoh/{h}_teks.txt').read().split('\f') for h in 'AE'}


def render(b, i, dpi):
    return pdfium.PdfDocument(b)[i].render(scale=dpi/72).to_pil().convert('RGB')


def ocr(b, i, kunci):
    """Persen kata yang terbaca benar oleh Tesseract dari halaman scan."""
    png = f'/tmp/o{os.getpid()}.png'
    render(b, i, 300).save(png)
    t = subprocess.run(['tesseract', png, '-', '-l', 'ind', '--psm', '6'], capture_output=True, text=True).stdout
    a, c = kunci[i].split(), t.split()
    return 100*sum(m.size for m in difflib.SequenceMatcher(None, a, c, autojunk=False).get_matching_blocks())/len(a)


def teks(b):
    d = pdfium.PdfDocument(b)
    return [d[i].get_textpage().get_text_range() for i in range(len(d))]


def satu(tugas):
    f, kb = tugas
    asli = open(f, 'rb').read()
    n = len(pdfium.PdfDocument(asli))
    h = os.path.basename(f)[0]
    t0 = time.time()
    b, info = kompres(f, kb*1000)
    dt = time.time()-t0
    open(f'hasil/{os.path.basename(f)[:-4]}_{kb}KB.pdf', 'wb').write(b)
    s = min(ssim(np.asarray(render(asli, i, 100)), np.asarray(render(b, i, 100)), channel_axis=2) for i in range(min(n, 5)))
    o = '-'
    if h in KUNCI:
        hal = (0, n-1)
        o = f'{np.mean([ocr(b, i, KUNCI[h]) for i in hal]):.0f} (asal {np.mean([ocr(asli, i, KUNCI[h]) for i in hal]):.0f})'
    return f"| {os.path.basename(f)} | {len(asli)//1000} | {kb} | {len(b)/1000:.0f} | {info['status']} | {info['tingkat']} | {dt:.1f} | {s:.3f} | {teks(asli) == teks(b)} | {o} |"


if __name__ == '__main__':
    print('| berkas | asal KB | target KB | hasil KB | status | dpi,mutu | detik | SSIM min | teks sama | OCR % |')
    tugas = [(f, kb) for f in sorted(glob.glob('contoh/*.pdf')) for kb in (5000, 2000, 1000, 500, 200)]
    with ProcessPoolExecutor(4) as p:
        for r in p.map(satu, [t for t in tugas if len(sys.argv) < 2 or os.path.basename(t[0])[0] in sys.argv[1]]):
            print(r, flush=True)
