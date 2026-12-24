// Uji Kaca: program percobaan untuk Windows.
// Menguji tab kecil yang tumbuh dari tepi layar: kaca buram, lekukan halus, tema gelap/terang, dan bisa menerima file.
// Pakai: uji-kaca.exe <potret|asli> <warna|putih> <skala>
//   potret = ambil gambar layar di belakang tab, buramkan sendiri, lalu gambar dengan tepi halus
//   asli   = efek acrylic bawaan Windows yang dipotong mengikuti bentuk
// Tidak memakai internet. Gambar layar hanya ada di memori dan tidak disimpan.
#define _WIN32_WINNT 0x0A00
#include <windows.h>
#include <windowsx.h>
#include <ole2.h>
#include <shlobj.h>
#include <gdiplus.h>
#include <algorithm>
#include <cmath>
#include <cstdio>
#include <string>
#include <vector>
using namespace Gdiplus;
using std::vector;

static HWND gLatar, gTab;
static bool gAsli, gPutih, gMasuk; static double K = 1;
static const int LB = 80, TG = 212, TEPI = 34;   // ukuran tab dan ruang bayangan, dalam satuan 100%
static wchar_t gLog[MAX_PATH], gFile[MAX_PATH];

static void catat(const char* f, ...) {
    char b[400]; va_list a; va_start(a, f); vsnprintf(b, sizeof b, f, a); va_end(a);
    if (FILE* h = _wfopen(gLog, L"ab")) { fprintf(h, "%s\n", b); fclose(h); }
}
static bool reg(const wchar_t* n, DWORD bawaan) {
    DWORD v = bawaan, u = sizeof v;
    RegGetValueW(HKEY_CURRENT_USER, L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", n, RRF_RT_REG_DWORD, 0, &v, &u);
    return v != 0;
}
static bool terang() { return reg(L"AppsUseLightTheme", 1); }
static bool tembus() { return reg(L"EnableTransparency", 1); }

// Bentuk: menyatu dengan tepi kanan lewat dua lekukan ke dalam
static void bentuk(GraphicsPath& p, double x, double y, bool tutup) {
    auto R = [&](double a, double b, double r, double m, double s) { p.AddArc(REAL(x + a*K), REAL(y + b*K), REAL(2*r*K), REAL(2*r*K), REAL(m), REAL(s)); };
    R(28, -26, 26, 0, 90);        // lekuk atas
    R(0, 26, 30, 270, -90);       // sudut kiri atas
    R(0, 126, 30, 180, -90);      // sudut kiri bawah
    R(28, 186, 26, 270, 90);      // lekuk bawah
    if (tutup) p.CloseFigure();
}
static void bulat(GraphicsPath& p, double x, double y, double w, double h, double r) {
    p.AddArc(REAL(x), REAL(y), REAL(2*r), REAL(2*r), 180, 90); p.AddArc(REAL(x+w-2*r), REAL(y), REAL(2*r), REAL(2*r), 270, 90);
    p.AddArc(REAL(x+w-2*r), REAL(y+h-2*r), REAL(2*r), REAL(2*r), 0, 90); p.AddArc(REAL(x), REAL(y+h-2*r), REAL(2*r), REAL(2*r), 90, 90); p.CloseFigure();
}
static void folder(Graphics& g, double x, double y, double s) {
    double u = s / 64; auto X = [&](double v) { return x + v*u; }; auto Y = [&](double v) { return y + v*u; };
    LinearGradientBrush bl(PointF(0, REAL(Y(8))), PointF(0, REAL(Y(56))), Color(255, 91, 150, 255), Color(255, 23, 70, 200));
    GraphicsPath a(FillModeWinding); bulat(a, X(6), Y(10), 25*u, 20*u, 6*u); bulat(a, X(6), Y(15), 52*u, 39*u, 6*u); g.FillPath(&bl, &a);
    GraphicsPath k; bulat(k, X(15), Y(13), 34*u, 32*u, 4*u); SolidBrush pt(Color(255, 255, 255, 255)); g.FillPath(&pt, &k);
    Pen gr(Color(255, 180, 195, 228), REAL(2.4*u)); g.DrawLine(&gr, REAL(X(21)), REAL(Y(20)), REAL(X(43)), REAL(Y(20))); g.DrawLine(&gr, REAL(X(21)), REAL(Y(25)), REAL(X(36)), REAL(Y(25)));
    LinearGradientBrush dp(PointF(0, REAL(Y(27))), PointF(0, REAL(Y(56))), Color(205, 160, 198, 255), Color(255, 63, 120, 245));
    GraphicsPath d; bulat(d, X(4.5), Y(27.5), 55*u, 28*u, 6*u); g.FillPath(&dp, &d);
    LinearGradientBrush kl(PointF(0, REAL(Y(27))), PointF(0, REAL(Y(57))), Color(240, 255, 255, 255), Color(40, 255, 255, 255)); Pen kp(&kl, REAL(1.4*u)); g.DrawPath(&kp, &d);
}
struct Kv { vector<float> v; int w, h, n; Kv(int w, int h, int n) : v(w*h*n), w(w), h(h), n(n) {} float* at(int x, int y) { return &v[(y*w + x)*n]; } };
static void buram(Kv& a, int r) {
    if (r < 1) return;
    for (int kali = 0; kali < 3; kali++) for (int arah = 0; arah < 2; arah++) {
        int P = arah ? a.h : a.w, L = arah ? a.w : a.h, lk = arah ? a.w*a.n : a.n; vector<float> t(P);
        for (int l = 0; l < L; l++) for (int c = 0; c < a.n; c++) {
            float* q = &a.v[(arah ? l*a.n : l*a.w*a.n) + c]; double j = 0;
            auto G = [&](int i) { return q[std::min(std::max(i, 0), P-1)*lk]; };
            for (int i = -r; i <= r; i++) j += G(i);
            for (int i = 0; i < P; i++) { t[i] = float(j/(2*r+1)); j += G(i+r+1) - G(i-r); }
            for (int i = 0; i < P; i++) q[i*lk] = t[i];
        }
    }
}
struct St { float p, r, g, b, a; };
static void grad(const St* s, int n, float t, float* o) {
    t = std::min(std::max(t, s[0].p), s[n-1].p); int i = 1; while (i < n-1 && t > s[i].p) i++;
    float f = (t - s[i-1].p)/(s[i].p - s[i-1].p); const float *A = &s[i-1].r, *B = &s[i].r; for (int k = 0; k < 4; k++) o[k] = A[k] + (B[k]-A[k])*f;
}
static vector<BYTE> lapis(int w, int h, void (*f)(Graphics&, double, double), double ox, double oy) {   // gambar GDI+ ke BGRA
    vector<BYTE> b(w*h*4); Bitmap m(w, h, w*4, PixelFormat32bppARGB, b.data()); Graphics g(&m); g.SetSmoothingMode(SmoothingModeAntiAlias); g.SetPixelOffsetMode(PixelOffsetModeHalf); f(g, ox, oy); g.Flush(FlushIntentionSync); return b;
}
static bool gTerang;
static POINT gPos;
static Kv* gBelakang;   // potret layar, diambil sekali saat tab muncul

static void ambilLayar(int w, int h) {
    HDC s = GetDC(0), m = CreateCompatibleDC(s); BITMAPINFO i = {{sizeof(BITMAPINFOHEADER), w, -h, 1, 32}}; void* px; HBITMAP b = CreateDIBSection(m, &i, 0, &px, 0, 0);
    SelectObject(m, b); BitBlt(m, 0, 0, w, h, s, gPos.x, gPos.y, SRCCOPY); GdiFlush();
    delete gBelakang; gBelakang = new Kv(w, h, 3); BYTE* q = (BYTE*)px; for (int k = 0; k < w*h; k++) for (int c = 0; c < 3; c++) gBelakang->v[k*3+c] = q[k*4+2-c];
    DeleteDC(m); DeleteObject(b); ReleaseDC(0, s); buram(*gBelakang, int(16*K));
}
static void gambarTab() {
    int w = int((LB + TEPI)*K), h = int((TG + 2*TEPI)*K); double ox = w - LB*K, oy = TEPI*K; gTerang = terang(); bool T = gTerang, kaca = tembus();
    auto bt = lapis(w, h, [](Graphics& g, double x, double y) { GraphicsPath p; bentuk(p, x, y, true); SolidBrush b(Color(255, 255, 255, 255)); g.FillPath(&b, &p); }, ox, oy);
    auto tp = lapis(w, h, [](Graphics& g, double x, double y) {
        LinearGradientBrush b(PointF(0, REAL(y-1)), PointF(0, REAL(y + TG*K + 1)), Color(230, 255, 255, 255), Color(230, 255, 255, 255));
        Color c[3] = {Color(gTerang ? 255 : 230, 255, 255, 255), Color(gTerang ? 180 : 64, 255, 255, 255), gTerang ? Color(255, 255, 255, 255) : Color(178, 255, 214, 170)}; REAL ps[3] = {0, .35f, 1}; b.SetInterpolationColors(c, ps, 3);
        GraphicsPath p; bentuk(p, x, y, false); Pen q(&b, REAL(1.3*K)); g.DrawPath(&q, &p); }, ox, oy);
    // garis tipis di luar bentuk, supaya tab terang tetap terlihat di atas dokumen putih
    auto gt = lapis(w, h, [](Graphics& g, double x, double y) { GraphicsPath p; bentuk(p, x, y, false); Pen q(Color(255, 17, 22, 40), REAL(3*K)); g.DrawPath(&q, &p); }, ox, oy);
    auto ik = lapis(w, h, [](Graphics& g, double x, double y) { double s = (gMasuk ? 58 : 50)*K; folder(g, x + (LB*K - s)/2, y + (TG*K - s)/2, s); }, ox, oy);
    Kv by(w, h, 1); for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) { int yy = y - int(8*K); by.v[y*w+x] = yy >= 0 ? bt[(yy*w+x)*4+3]/255.f : 0; } buram(by, int(7*K));
    const St g1[] = {{0, 38, 40, 48, .86f}, {.55f, 16, 17, 21, .89f}, {1, 8, 9, 12, .92f}}, g2[] = {{0, 255, 255, 255, .90f}, {.6f, 244, 247, 253, .82f}, {1, 228, 237, 252, .84f}};
    BITMAPINFO bi = {{sizeof(BITMAPINFOHEADER), w, -h, 1, 32}}; void* px; HDC s = GetDC(0), m = CreateCompatibleDC(s); HBITMAP hb = CreateDIBSection(m, &bi, 0, &px, 0, 0); HGDIOBJ lama = SelectObject(m, hb); BYTE* o = (BYTE*)px;
    for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
        int i = y*w + x; float cv = bt[i*4+3]/255.f, c[3], t[4], ty = float((y - oy)/(TG*K)), tx = float((x - ox)/(LB*K)); float* z = &gBelakang->v[i*3];
        float L = .2126f*z[0] + .7152f*z[1] + .0722f*z[2]; grad(T ? g2 : g1, 3, ty*.93f + tx*.07f, t); float a = kaca ? t[3] : 1;
        for (int k = 0; k < 3; k++) { float v = std::min(255.f, std::max(0.f, L + (z[k]-L)*1.7f)); c[k] = v*(1-a) + t[k]*a; }
        float kl = T ? std::max(0.f, .75f*(1 - ty/.26f)) : ((tx*80 + ty*212*.53f) < 75 ? .15f - .10f*(tx*80 + ty*212*.53f)/75 : 0); for (float& v : c) v += (255 - v)*kl;
        auto tumpuk = [&](vector<BYTE>& q) { float al = q[i*4+3]/255.f; for (int k = 0; k < 3; k++) c[k] += (q[i*4+2-k] - c[k])*al; };
        tumpuk(ik); tumpuk(tp);
        float bd = by.v[i]*(T ? .26f : .5f); if (T) bd = std::max(bd, gt[i*4+3]/255.f*.30f); float al = cv + bd*(1 - cv);
        for (int k = 0; k < 3; k++) o[i*4+2-k] = BYTE(c[k]*cv + (k == 2 ? 23 : 6)*bd*(1-cv)); o[i*4+3] = BYTE(al*255 + .5f);
    }
    if (gAsli) for (int i = 0; i < w*h; i++) if (bt[i*4+3] < 128) o[i*4+3] = 0;
    SIZE sz = {w, h}; POINT nol = {0, 0}; BLENDFUNCTION bf = {AC_SRC_OVER, 0, 255, AC_SRC_ALPHA};
    if (!UpdateLayeredWindow(gTab, s, &gPos, &sz, m, &nol, 0, &bf, ULW_ALPHA)) catat("GAGAL UpdateLayeredWindow %lu", GetLastError());
    SelectObject(m, lama); DeleteObject(hb); DeleteDC(m); ReleaseDC(0, s);
}
static double ms() { static LARGE_INTEGER f; if (!f.QuadPart) QueryPerformanceFrequency(&f); LARGE_INTEGER t; QueryPerformanceCounter(&t); return t.QuadPart*1000.0/f.QuadPart; }

struct Sasaran : IDropTarget {
    HRESULT WINAPI QueryInterface(REFIID r, void** p) override { if (r == IID_IUnknown || r == IID_IDropTarget) { *p = this; return S_OK; } *p = 0; return E_NOINTERFACE; }
    ULONG WINAPI AddRef() override { return 1; } ULONG WINAPI Release() override { return 1; }
    void ubah(bool m) { gMasuk = m; if (!gAsli) gambarTab(); }
    HRESULT WINAPI DragEnter(IDataObject*, DWORD, POINTL, DWORD* e) override { *e = DROPEFFECT_COPY; catat("MASUK"); ubah(true); return S_OK; }
    HRESULT WINAPI DragOver(DWORD, POINTL, DWORD* e) override { *e = DROPEFFECT_COPY; return S_OK; }
    HRESULT WINAPI DragLeave() override { catat("KELUAR"); ubah(false); return S_OK; }
    HRESULT WINAPI Drop(IDataObject* d, DWORD, POINTL, DWORD* e) override {
        FORMATETC f = {CF_HDROP, 0, DVASPECT_CONTENT, -1, TYMED_HGLOBAL}; STGMEDIUM m; UINT n = 0; if (d->GetData(&f, &m) == S_OK) { n = DragQueryFileW((HDROP)m.hGlobal, ~0u, 0, 0); ReleaseStgMedium(&m); }
        *e = DROPEFFECT_COPY; catat("LEPAS %u", n); ubah(false); return S_OK; }
} gSasaran;

static void lukisLatar(HDC dc, int w, int h) {   // latar dengan warna dan garis tajam supaya keburaman terlihat
    Bitmap b(w, h, PixelFormat32bppRGB); Graphics g(&b); g.SetSmoothingMode(SmoothingModeAntiAlias);
    if (gPutih) { g.Clear(Color(255, 255, 255, 255)); SolidBrush s(Color(255, 60, 66, 80)); for (int y = 20; y < h; y += 26) g.FillRectangle(&s, 30, y, w - 60, 9); }
    else { LinearGradientBrush q(Point(0, 0), Point(w, h), Color(255, 22, 32, 74), Color(255, 59, 42, 92)); g.FillRectangle(&q, 0, 0, w, h);
        Color c[] = {Color(255, 74, 107, 224), Color(255, 246, 201, 168), Color(255, 228, 119, 95), Color(255, 124, 155, 242)}; for (int i = 0; i < 9; i++) { Pen p(c[i%4], 34); g.DrawLine(&p, w/3 + i*90 - 200, h, w/3 + i*90 + 260, 0); } }
    SolidBrush s(Color(255, 229, 72, 77)); g.FillRectangle(&s, 200, 300, 70, 90); Graphics o(dc); o.DrawImage(&b, 0, 0);
}
static LRESULT CALLBACK pLatar(HWND h, UINT m, WPARAM w, LPARAM l) {
    if (m == WM_PAINT) { PAINTSTRUCT p; HDC d = BeginPaint(h, &p); RECT r; GetClientRect(h, &r); lukisLatar(d, r.right, r.bottom); EndPaint(h, &p); return 0; }
    if (m == WM_LBUTTONDOWN) {   // seret file sungguhan lewat OLE
        catat("KLIK LATAR"); LPITEMIDLIST id = 0; IShellFolder* f = 0; LPCITEMIDLIST anak; IDataObject* d = 0;
        if (SHParseDisplayName(gFile, 0, &id, 0, 0) == S_OK && SHBindToParent(id, IID_IShellFolder, (void**)&f, &anak) == S_OK && f->GetUIObjectOf(h, 1, &anak, IID_IDataObject, 0, (void**)&d) == S_OK) { DWORD e = 0; HRESULT r = SHDoDragDrop(h, d, 0, DROPEFFECT_COPY, &e); catat("SERET SELESAI %lx", r); d->Release(); }
        else catat("GAGAL membuat data seret"); if (f) f->Release(); CoTaskMemFree(id); return 0; }
    if (m == WM_CLOSE) { PostQuitMessage(0); return 0; }
    return DefWindowProcW(h, m, w, l);
}
static LRESULT CALLBACK pTab(HWND h, UINT m, WPARAM w, LPARAM l) {
    if (m == WM_SETTINGCHANGE && l && !wcscmp((wchar_t*)l, L"ImmersiveColorSet") && gBelakang && !gAsli) { double a = ms(); gambarTab(); catat("TEMA %s kaca=%d %.1f ms", gTerang ? "terang" : "gelap", tembus(), ms()-a); return 0; }
    if (m == WM_MOUSEACTIVATE) return MA_NOACTIVATE;
    if (m == WM_ERASEBKGND && gAsli) return 1;
    return DefWindowProcW(h, m, w, l);
}
int WINAPI wWinMain(HINSTANCE hi, HINSTANCE, PWSTR, int) {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); OleInitialize(0); GdiplusStartupInput gi; ULONG_PTR gt; GdiplusStartup(&gt, &gi, 0);
    int n; LPWSTR* a = CommandLineToArgvW(GetCommandLineW(), &n); gAsli = n > 1 && !wcscmp(a[1], L"asli"); gPutih = n > 2 && !wcscmp(a[2], L"putih"); if (n > 3) K = _wtof(a[3]);
    GetModuleFileNameW(0, gFile, MAX_PATH); wcscpy(gLog, gFile); wcscpy(wcsrchr(gLog, L'\\'), L"\\uji-kaca.log"); DeleteFileW(gLog);
    WNDCLASSW c = {}; c.hInstance = hi; c.hCursor = LoadCursor(0, IDC_ARROW); c.lpfnWndProc = pLatar; c.lpszClassName = L"UjiKacaLatar"; RegisterClassW(&c); c.lpfnWndProc = pTab; c.lpszClassName = L"UjiKacaTab"; RegisterClassW(&c);
    int sw = GetSystemMetrics(SM_CXSCREEN), sh = GetSystemMetrics(SM_CYSCREEN);
    gLatar = CreateWindowExW(0, L"UjiKacaLatar", L"Uji Kaca", WS_POPUP | WS_VISIBLE, 0, 0, sw, sh, 0, 0, hi, 0); SetWindowPos(gLatar, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE); SetForegroundWindow(gLatar); UpdateWindow(gLatar);
    MSG m; for (DWORD t = GetTickCount(); GetTickCount() - t < 1200;) { while (PeekMessageW(&m, 0, 0, 0, PM_REMOVE)) DispatchMessageW(&m); Sleep(10); }
    int w = int((LB + TEPI)*K), h = int((TG + 2*TEPI)*K); gPos = {sw - w, (sh - h)/2};
    DWORD ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | (gAsli ? 0 : WS_EX_LAYERED);
    gTab = CreateWindowExW(ex, L"UjiKacaTab", L"Tab", WS_POPUP, gPos.x, gPos.y, w, h, gLatar, 0, hi, 0);
    if (gAsli) {   // acrylic bawaan, dipotong dengan region
        struct { int s, f; DWORD c; int an; } ac = {4, 2, terang() ? 0xD8FDF7F4u : 0xDC151110u, 0}; struct { int at; void* d; ULONG u; } dt = {19, &ac, sizeof ac};
        auto f = (BOOL (WINAPI*)(HWND, void*))(void*)GetProcAddress(GetModuleHandleW(L"user32"), "SetWindowCompositionAttribute"); BOOL ok = f && f(gTab, &dt);
        GraphicsPath p; bentuk(p, w - LB*K, TEPI*K, true); Region r(&p); Graphics g(gTab); SetWindowRgn(gTab, r.GetHRGN(&g), TRUE); ShowWindow(gTab, SW_SHOWNOACTIVATE); catat("ASLI acrylic=%d tembus=%d", ok, tembus());
    } else { double t0 = ms(); ambilLayar(w, h); double t1 = ms(); gambarTab(); ShowWindow(gTab, SW_SHOWNOACTIVATE); catat("POTRET ambil+buram %.1f ms, gambar %.1f ms, tema %s", t1-t0, ms()-t1, gTerang ? "terang" : "gelap"); }
    catat("DAFTAR %lx", RegisterDragDrop(gTab, &gSasaran)); catat("SIAP %ld %ld %d %d", gPos.x, gPos.y, w, h);
    while (GetMessageW(&m, 0, 0, 0) > 0) { TranslateMessage(&m); DispatchMessageW(&m); }
    return 0;
}
