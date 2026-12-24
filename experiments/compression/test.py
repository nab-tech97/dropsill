"""Runs compress.py on all samples and measures the results."""
import difflib, glob, os, sys, subprocess, time
from concurrent.futures import ProcessPoolExecutor
os.environ['OMP_THREAD_LIMIT'] = '1'
import numpy as np, pypdfium2 as pdfium
from skimage.metrics import structural_similarity as ssim
from compress import compress

os.makedirs('results', exist_ok=True)
TRUTH = {h: open(f'samples/{h}_text.txt').read().split('\f') for h in 'AE'}


def render(b, i, dpi):
    return pdfium.PdfDocument(b)[i].render(scale=dpi/72).to_pil().convert('RGB')


def ocr(b, i, truth):
    """Percentage of words Tesseract reads correctly from a scanned page."""
    png = f'/tmp/o{os.getpid()}.png'
    render(b, i, 300).save(png)
    t = subprocess.run(['tesseract', png, '-', '-l', 'eng', '--psm', '6'], capture_output=True, text=True).stdout
    a, c = truth[i].split(), t.split()
    return 100*sum(m.size for m in difflib.SequenceMatcher(None, a, c, autojunk=False).get_matching_blocks())/len(a)


def extract_text(b):
    d = pdfium.PdfDocument(b)
    return [d[i].get_textpage().get_text_range() for i in range(len(d))]


def run_one(task):
    f, kb = task
    original = open(f, 'rb').read()
    n = len(pdfium.PdfDocument(original))
    h = os.path.basename(f)[0]
    t0 = time.time()
    b, info = compress(f, kb*1000)
    dt = time.time()-t0
    open(f'results/{os.path.basename(f)[:-4]}_{kb}KB.pdf', 'wb').write(b)
    s = min(ssim(np.asarray(render(original, i, 100)), np.asarray(render(b, i, 100)), channel_axis=2) for i in range(min(n, 5)))
    o = '-'
    if h in TRUTH:
        pages = (0, n-1)
        o = f'{np.mean([ocr(b, i, TRUTH[h]) for i in pages]):.0f} (original {np.mean([ocr(original, i, TRUTH[h]) for i in pages]):.0f})'
    return f"| {os.path.basename(f)} | {len(original)//1000} | {kb} | {len(b)/1000:.0f} | {info['status']} | {info['level']} | {dt:.1f} | {s:.3f} | {extract_text(original) == extract_text(b)} | {o} |"


if __name__ == '__main__':
    print('| file | original KB | target KB | result KB | status | dpi,quality | seconds | min SSIM | same text | OCR % |')
    tasks = [(f, kb) for f in sorted(glob.glob('samples/*.pdf')) for kb in (5000, 2000, 1000, 500, 200)]
    with ProcessPoolExecutor(4) as p:
        for r in p.map(run_one, [t for t in tasks if len(sys.argv) < 2 or os.path.basename(t[0])[0] in sys.argv[1]]):
            print(r, flush=True)
