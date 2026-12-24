"""Experiment: compress a PDF to below a target size, without Ghostscript.
Only the images inside the PDF are shrunk; text and lines are not touched.
Usage: python compress.py input.pdf output.pdf 1000   (target in KB, 1 KB = 1000 bytes)
"""
import base64, io, sys, time, zlib
from concurrent.futures import ThreadPoolExecutor
import numpy as np
import pikepdf
from pikepdf import Name, PdfImage
from PIL import Image

# Quality ladder from best to worst: (dpi, JPEG quality), 64 levels from (300, 85) to (50, 20)
LADDER = [(round(300*(50/300)**(i/63)), round(85-65*(i/63))) for i in range(64)]


def multiply(a, b):
    return (a[0]*b[0]+a[1]*b[2], a[0]*b[1]+a[1]*b[3], a[2]*b[0]+a[3]*b[2], a[2]*b[1]+a[3]*b[3])


def find_images(pdf):
    """Return {objgen: (stream, width_inches, height_inches)} using the largest displayed size."""
    result = {}

    def walk(container, res, ctm, depth):
        if depth > 8 or res is None or Name.XObject not in res:
            return
        stack = []
        for ins in pikepdf.parse_content_stream(container, 'q Q cm Do'):
            op = str(ins.operator)
            if op == 'q':
                stack.append(ctm)
            elif op == 'Q' and stack:
                ctm = stack.pop()
            elif op == 'cm':
                ctm = multiply([float(v) for v in ins.operands[:4]], ctm)
            elif op == 'Do':
                x = res.XObject.get(ins.operands[0])
                if x is None:
                    continue
                if x.get(Name.Subtype) == Name.Image:
                    w = (ctm[0]**2+ctm[1]**2)**.5/72
                    h = (ctm[2]**2+ctm[3]**2)**.5/72
                    old = result.get(x.objgen, (x, 0, 0))
                    result[x.objgen] = (x, max(w, old[1]), max(h, old[2]))
                elif x.get(Name.Subtype) == Name.Form:
                    m = [float(v) for v in x.get(Name.Matrix, [1, 0, 0, 1, 0, 0])][:4]
                    walk(x, x.get(Name.Resources, res), multiply(m, ctm), depth+1)

    for page in pdf.pages:
        walk(page, page.get(Name.Resources), (1, 0, 0, 1), 0)
    return result


def is_safe(x):
    """Images that are safe to change. The rest are left as they are."""
    if x.get(Name.ImageMask):
        return False
    if x.get(Name.Decode) is not None and x.get(Name.ColorSpace) != Name.DeviceCMYK:
        return False
    if isinstance(x.get(Name.Mask), pikepdf.Array):
        return False
    return int(x.get(Name.BitsPerComponent, 8)) in (1, 8)


def raw_jpeg(x):
    """The JPEG bytes inside the stream, after the outer ASCII85/Flate layers are removed."""
    f = x.get(Name.Filter)
    f = list(f) if isinstance(f, pikepdf.Array) else [f]
    b = x.read_raw_bytes()
    for layer in f[:-1]:
        if layer == Name.ASCII85Decode:
            b = base64.a85decode(b.strip().removeprefix(b'<~').removesuffix(b'~>'))
        elif layer == Name.FlateDecode:
            b = zlib.decompress(b)
        else:
            return None
    return b if f[-1] == Name.DCTDecode else None


def cmyk_to_rgb(im, decode):
    """CMYK to RGB with the print color approximation formula from pdf.js (Apache-2.0)."""
    if im.mode != 'CMYK':
        return im.convert('RGB')
    a = np.asarray(im).astype(np.float32)/255
    # Pillow inverts Adobe-marked JPEGs, while PDF only inverts when Decode asks for it
    if ('adobe' in im.info) != (decode is not None and float(decode[0]) == 1):
        a = 1-a
    c, m, y, k = (a[..., i] for i in range(4))
    R = 255+c*(-4.387332384609988*c+54.48615194189176*m+18.82290502165302*y+212.25662451639585*k-285.2331026137004) \
        + m*(1.7149763477362134*m-5.6096736904047315*y-17.873870861415444*k-5.497006427196366) \
        + y*(-2.5217340131683033*y-21.248923337353073*k+17.5119270841813) + k*(-21.86122147463605*k-189.48180835922747)
    G = 255+c*(8.841041422036149*c+60.118027045597366*m+6.871425592049007*y+31.159100130055922*k-79.2970844816548) \
        + m*(-15.310361306967817*m+17.575251261109482*y+131.35250912493976*k-190.9453302588951) \
        + y*(4.444339102852739*y+9.8632861493405*k-24.86741582555878) + k*(-20.737325471181034*k-187.80453709719578)
    B = 255+c*(0.8842522430003296*c+8.078677503112928*m+30.89978309703729*y-0.23883238689178934*k-14.183576799673286) \
        + m*(10.49593273432072*m+63.02378494754052*y+50.606957656360734*k-112.23884253719248) \
        + y*(0.03296041114873217*y+115.60384449646641*k-193.58209356861505) + k*(-22.33816807309886*k-180.12613974708367)
    return Image.fromarray(np.stack([R, G, B], -1).clip(0, 255).astype('uint8'))


def to_bytes(pdf):
    b = io.BytesIO()
    pdf.save(b, compress_streams=True, object_stream_mode=pikepdf.ObjectStreamMode.generate,
             recompress_flate=True)
    return b.getvalue()


def compress(path, target):
    """Return (result bytes, info)."""
    original = open(path, 'rb').read()
    if len(original) <= target:
        return original, dict(status='already small', level=None)
    pdf = pikepdf.open(io.BytesIO(original))
    pdf.remove_unreferenced_resources()
    lossless = to_bytes(pdf)
    if len(lossless) <= target:
        return lossless, dict(status='lossless', level=None)

    items = []
    for x, w, h in find_images(pdf).values():
        if not is_safe(x) or not w or not h:
            continue
        try:
            if x.get(Name.ColorSpace) == Name.DeviceCMYK:
                b = raw_jpeg(x)
                if b is None:
                    continue
                im = cmyk_to_rgb(Image.open(io.BytesIO(b)), x.get(Name.Decode))
            else:
                im = PdfImage(x).as_pil_image()
            im.load()
        except Exception:
            continue
        if im.mode == 'P':
            im = im.convert('RGB')
        if im.mode == '1':
            im = im.convert('L')
        if im.mode not in ('RGB', 'L'):
            continue
        items.append((x, im, w, h, len(x.read_raw_bytes())))

    cache = {}

    def encode(i, t):
        x, im, w, h, old = items[i]
        dpi, q = LADDER[t]
        s = min(1, max(w*dpi/im.width, h*dpi/im.height))
        k = im if s >= 1 else im.resize((max(1, round(im.width*s)), max(1, round(im.height*s))), Image.LANCZOS)
        b = io.BytesIO()
        k.save(b, 'JPEG', quality=q, optimize=True, progressive=True)
        b = b.getvalue()
        return (b, k.width, k.height) if len(b) < old else None

    def prepare(t):
        if t not in cache:
            with ThreadPoolExecutor() as p:
                cache[t] = list(p.map(lambda i: encode(i, t), range(len(items))))
        return cache[t]

    def estimate(t):
        return len(lossless) - sum(d[4]-len(k[0]) for d, k in zip(items, prepare(t)) if k)

    def build(t):
        # always from the original file so the object numbers stay the same
        p2 = pikepdf.open(io.BytesIO(original))
        for (x, im, *_), k in zip(items, prepare(t)):
            if not k:
                continue
            y = p2.get_object(x.objgen)
            y.write(k[0], filter=Name.DCTDecode)
            y.Width, y.Height, y.BitsPerComponent = k[1], k[2], 8
            if Name.Decode in y:
                del y.Decode
            y.ColorSpace = Name.DeviceGray if im.mode == 'L' else Name.DeviceRGB
        return to_bytes(p2)

    lo, hi = 0, len(LADDER)-1
    while lo < hi:                          # best level estimated to fit
        mid = (lo+hi)//2
        if estimate(mid) <= target:
            hi = mid
        else:
            lo = mid+1
    result = build(lo)
    while len(result) > target and lo < len(LADDER)-1:   # estimate missed: go down one level
        lo += 1
        result = build(lo)
    while lo > 0:                           # or there is still room: go up
        attempt = build(lo-1)
        if len(attempt) > target:
            break
        lo, result = lo-1, attempt
    ok = len(result) <= target
    if len(result) >= len(original):             # never return a larger file
        result = original
    return result, dict(status='fits' if ok else 'DOES NOT FIT', level=LADDER[lo], images=len(items))


if __name__ == '__main__':
    t0 = time.time()
    b, info = compress(sys.argv[1], int(float(sys.argv[3])*1000))
    open(sys.argv[2], 'wb').write(b)
    print(len(b), info, round(time.time()-t0, 1), 'seconds')
