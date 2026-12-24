"""Membuat PDF contoh. Semua isi fiktif."""
import io, os, random
import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageFilter
from reportlab.pdfgen import canvas
from reportlab.lib.utils import ImageReader
from reportlab.lib.pagesizes import A4
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from skimage import data
O='contoh'; os.makedirs(O,exist_ok=True)
random.seed(1); rng=np.random.default_rng(1)
F='/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf'
pdfmetrics.registerFont(TTFont('L',F)); W,H=A4
KATA='perusahaan karyawan laporan keuangan tanggal alamat nomor surat pekerjaan pengalaman pendidikan sekolah universitas jakarta bandung surabaya kepada dengan hormat bersama ini kami sampaikan dokumen sebagai lampiran persyaratan pendaftaran untuk bulan januari sampai desember total pembayaran sebesar rupiah telah diterima oleh bagian administrasi dan akan diproses dalam waktu tujuh hari kerja'.split()
def baris(n=11): 
    s=' '.join(random.choice(KATA) for _ in range(n)); return s.capitalize()+f' {random.randint(1000,999999)}.'
def jpg(im,q=92,**k): b=io.BytesIO(); im.save(b,'JPEG',quality=q,**k); b.seek(0); return b
def scan(teks):
    im=Image.new('RGB',(2480,3508),(247,244,236)); d=ImageDraw.Draw(im)
    f=ImageFont.truetype(F,42); y=250          # 42px @300dpi = 10pt
    for t in teks: d.text((230,y),t,font=f,fill=(35,35,45)); y+=68
    d.ellipse((1700,2900,2150,3300),outline=(60,60,170),width=9)
    im=im.rotate(rng.uniform(-.6,.6),fillcolor=(247,244,236),resample=Image.BICUBIC).filter(ImageFilter.GaussianBlur(.9))
    a=np.asarray(im).astype(np.int16); a=a+rng.normal(0,5,a.shape)
    return Image.fromarray(a.clip(0,255).astype('uint8'))
FOTO=[data.astronaut(),data.coffee(),data.chelsea(),data.rocket()]
def foto(i,w=2600):
    im=Image.fromarray(FOTO[i%4]); im=im.resize((w,int(w*im.height/im.width)),Image.LANCZOS)
    a=np.asarray(im).astype(np.int16)+rng.normal(0,4,(im.height,im.width,3)); return Image.fromarray(a.clip(0,255).astype('uint8'))
kunci=[]
# A: scan 10 halaman
c=canvas.Canvas(f'{O}/A_scan_10hal.pdf',pagesize=A4)
for p in range(10):
    t=[baris(9) for _ in range(36)]; kunci.append('\n'.join(t))
    c.drawImage(ImageReader(jpg(scan(t))),0,0,W,H); c.showPage()
c.save(); open(f'{O}/A_teks.txt','w').write('\f'.join(kunci))
# B: campuran teks dan foto
c=canvas.Canvas(f'{O}/B_campuran_12hal.pdf',pagesize=A4)
for p in range(12):
    c.setFont('L',11); y=H-60
    for _ in range(18): c.drawString(50,y,baris(10)); y-=17
    im=foto(p); w=440; h=min(330,w*im.height/im.width); c.drawImage(ImageReader(jpg(im)),50,60,w,h); c.showPage()
c.save()
# C: teks saja
c=canvas.Canvas(f'{O}/C_teks_80hal.pdf',pagesize=A4)
for p in range(80):
    c.setFont('L',10); y=H-50
    for _ in range(48): c.drawString(45,y,baris(11)); y-=15
    c.showPage()
c.save()
# D: kasus sulit: PNG transparan, gambar dipakai berulang, CMYK, hitam-putih 1 bit
c=canvas.Canvas(f'{O}/D_sulit_5hal.pdf',pagesize=A4)
logo=Image.new('RGBA',(1600,1600),(0,0,0,0)); d=ImageDraw.Draw(logo)
for r in range(780,0,-4): d.ellipse((800-r,800-r,800+r,800+r),fill=(220,int(r/4),60,int(255*(1-r/800))))
logo.save('/tmp/logo.png'); 
ss=Image.new('RGB',(2400,1500),'white'); d=ImageDraw.Draw(ss)
for i in range(30): d.text((60,40+i*47),baris(10),font=ImageFont.truetype(F,32),fill=(20,20,20))
ss.save('/tmp/ss.png'); cm=foto(1).convert('CMYK'); bw=scan([baris(9) for _ in range(36)]).convert('L').point(lambda v:255*(v>150)).convert('1'); bw.save('/tmp/bw.png')
isi=['/tmp/ss.png',ImageReader(jpg(cm)),'/tmp/bw.png',ImageReader(jpg(foto(0))),ImageReader(jpg(foto(2)))]
for p,g in enumerate(isi):
    c.setFillColorRGB(.8,.9,1); c.rect(0,0,W,H,fill=1,stroke=0); c.setFillColorRGB(0,0,0)
    c.setFont('L',12); c.drawString(50,H-40,f'Halaman {p+1}: '+baris(6)); c.drawImage(g,50,250,490,330 if p!=2 else 540)
    c.drawImage('/tmp/logo.png',420,40,130,130,mask='auto'); c.showPage()
c.save()
# E: scan huruf kecil 7pt
kunci=[]; c=canvas.Canvas(f'{O}/E_scan_kecil_4hal.pdf',pagesize=A4)
def scan7(t):
    global F7
    im=Image.new('RGB',(2480,3508),(247,244,236)); d=ImageDraw.Draw(im); y=200
    for b in t: d.text((230,y),b,font=ImageFont.truetype(F,29),fill=(35,35,45)); y+=50
    im=im.filter(ImageFilter.GaussianBlur(.9)); a=np.asarray(im).astype(np.int16); a=a+rng.normal(0,5,a.shape)
    return Image.fromarray(a.clip(0,255).astype('uint8'))
for p in range(4):
    t=[baris(13) for _ in range(60)]; kunci.append('\n'.join(t)); c.drawImage(ImageReader(jpg(scan7(t))),0,0,W,H); c.showPage()
c.save(); open(f'{O}/E_teks.txt','w').write('\f'.join(kunci))
for f in sorted(os.listdir(O)): print(f, round(os.path.getsize(f'{O}/{f}')/1024),'KB')
