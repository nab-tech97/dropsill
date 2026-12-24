"""Percobaan: kompres PDF sampai di bawah target ukuran, tanpa Ghostscript.
Hanya gambar di dalam PDF yang dikecilkan; teks dan garis tidak disentuh.
Pemakaian: python kompres.py masuk.pdf keluar.pdf 1000   (target dalam KB, 1 KB = 1000 byte)
"""
import base64, io, sys, time, zlib
from concurrent.futures import ThreadPoolExecutor
import numpy as np
import pikepdf
from pikepdf import Name, PdfImage
from PIL import Image

# Tangga kualitas dari terbaik ke terburuk: (dpi, mutu JPEG), 64 tingkat dari (300, 85) ke (50, 20)
TANGGA = [(round(300*(50/300)**(i/63)), round(85-65*(i/63))) for i in range(64)]


def kali(a, b):
    return (a[0]*b[0]+a[1]*b[2], a[0]*b[1]+a[1]*b[3], a[2]*b[0]+a[3]*b[2], a[2]*b[1]+a[3]*b[3])


def cari_gambar(pdf):
    """Kembalikan {objgen: (stream, lebar_inci, tinggi_inci)} memakai ukuran tampil terbesar."""
    hasil = {}

    def telusur(wadah, res, ctm, dalam):
        if dalam > 8 or res is None or Name.XObject not in res:
            return
        tumpuk = []
        for ins in pikepdf.parse_content_stream(wadah, 'q Q cm Do'):
            op = str(ins.operator)
            if op == 'q':
                tumpuk.append(ctm)
            elif op == 'Q' and tumpuk:
                ctm = tumpuk.pop()
            elif op == 'cm':
                ctm = kali([float(v) for v in ins.operands[:4]], ctm)
            elif op == 'Do':
                x = res.XObject.get(ins.operands[0])
                if x is None:
                    continue
                if x.get(Name.Subtype) == Name.Image:
                    w = (ctm[0]**2+ctm[1]**2)**.5/72
                    h = (ctm[2]**2+ctm[3]**2)**.5/72
                    lama = hasil.get(x.objgen, (x, 0, 0))
                    hasil[x.objgen] = (x, max(w, lama[1]), max(h, lama[2]))
                elif x.get(Name.Subtype) == Name.Form:
                    m = [float(v) for v in x.get(Name.Matrix, [1, 0, 0, 1, 0, 0])][:4]
                    telusur(x, x.get(Name.Resources, res), kali(m, ctm), dalam+1)

    for hal in pdf.pages:
        telusur(hal, hal.get(Name.Resources), (1, 0, 0, 1), 0)
    return hasil


def boleh(x):
    """Gambar yang aman diubah. Sisanya dibiarkan apa adanya."""
    if x.get(Name.ImageMask):
        return False
    if x.get(Name.Decode) is not None and x.get(Name.ColorSpace) != Name.DeviceCMYK:
        return False
    if isinstance(x.get(Name.Mask), pikepdf.Array):
        return False
    return int(x.get(Name.BitsPerComponent, 8)) in (1, 8)


def jpeg_mentah(x):
    """Byte JPEG di dalam stream, setelah lapisan ASCII85/Flate di luarnya dibuka."""
    f = x.get(Name.Filter)
    f = list(f) if isinstance(f, pikepdf.Array) else [f]
    b = x.read_raw_bytes()
    for lapis in f[:-1]:
        if lapis == Name.ASCII85Decode:
            b = base64.a85decode(b.strip().removeprefix(b'<~').removesuffix(b'~>'))
        elif lapis == Name.FlateDecode:
            b = zlib.decompress(b)
        else:
            return None
    return b if f[-1] == Name.DCTDecode else None


def cmyk_ke_rgb(im, decode):
    """CMYK ke RGB dengan rumus pendekatan warna cetak dari pdf.js (Apache-2.0)."""
    if im.mode != 'CMYK':
        return im.convert('RGB')
    a = np.asarray(im).astype(np.float32)/255
    # Pillow membalik JPEG bertanda Adobe, sedangkan PDF hanya membalik kalau Decode memintanya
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


def simpan(pdf):
    b = io.BytesIO()
    pdf.save(b, compress_streams=True, object_stream_mode=pikepdf.ObjectStreamMode.generate,
             recompress_flate=True)
    return b.getvalue()


def kompres(jalur, target):
    """Kembalikan (byte hasil, info)."""
    asli = open(jalur, 'rb').read()
    if len(asli) <= target:
        return asli, dict(status='sudah kecil', tingkat=None)
    pdf = pikepdf.open(io.BytesIO(asli))
    pdf.remove_unreferenced_resources()
    tanpa_rugi = simpan(pdf)
    if len(tanpa_rugi) <= target:
        return tanpa_rugi, dict(status='tanpa rugi', tingkat=None)

    daftar = []
    for x, w, h in cari_gambar(pdf).values():
        if not boleh(x) or not w or not h:
            continue
        try:
            if x.get(Name.ColorSpace) == Name.DeviceCMYK:
                b = jpeg_mentah(x)
                if b is None:
                    continue
                im = cmyk_ke_rgb(Image.open(io.BytesIO(b)), x.get(Name.Decode))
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
        daftar.append((x, im, w, h, len(x.read_raw_bytes())))

    cache = {}

    def kode(i, t):
        x, im, w, h, lama = daftar[i]
        dpi, q = TANGGA[t]
        s = min(1, max(w*dpi/im.width, h*dpi/im.height))
        k = im if s >= 1 else im.resize((max(1, round(im.width*s)), max(1, round(im.height*s))), Image.LANCZOS)
        b = io.BytesIO()
        k.save(b, 'JPEG', quality=q, optimize=True, progressive=True)
        b = b.getvalue()
        return (b, k.width, k.height) if len(b) < lama else None

    def siapkan(t):
        if t not in cache:
            with ThreadPoolExecutor() as p:
                cache[t] = list(p.map(lambda i: kode(i, t), range(len(daftar))))
        return cache[t]

    def taksir(t):
        return len(tanpa_rugi) - sum(d[4]-len(k[0]) for d, k in zip(daftar, siapkan(t)) if k)

    def bangun(t):
        # selalu dari berkas asli supaya nomor objeknya tetap sama
        p2 = pikepdf.open(io.BytesIO(asli))
        for (x, im, *_), k in zip(daftar, siapkan(t)):
            if not k:
                continue
            y = p2.get_object(x.objgen)
            y.write(k[0], filter=Name.DCTDecode)
            y.Width, y.Height, y.BitsPerComponent = k[1], k[2], 8
            if Name.Decode in y:
                del y.Decode
            y.ColorSpace = Name.DeviceGray if im.mode == 'L' else Name.DeviceRGB
        return simpan(p2)

    lo, hi = 0, len(TANGGA)-1
    while lo < hi:                          # tingkat terbaik yang ditaksir muat
        mid = (lo+hi)//2
        if taksir(mid) <= target:
            hi = mid
        else:
            lo = mid+1
    hasil = bangun(lo)
    while len(hasil) > target and lo < len(TANGGA)-1:   # taksiran meleset: turun satu tingkat
        lo += 1
        hasil = bangun(lo)
    while lo > 0:                           # atau masih ada ruang: naik
        coba = bangun(lo-1)
        if len(coba) > target:
            break
        lo, hasil = lo-1, coba
    ok = len(hasil) <= target
    if len(hasil) >= len(asli):             # jangan pernah mengembalikan file yang lebih besar
        hasil = asli
    return hasil, dict(status='muat' if ok else 'TIDAK MUAT', tingkat=TANGGA[lo], gambar=len(daftar))


if __name__ == '__main__':
    t0 = time.time()
    b, info = kompres(sys.argv[1], int(float(sys.argv[3])*1000))
    open(sys.argv[2], 'wb').write(b)
    print(len(b), info, round(time.time()-t0, 1), 'detik')
