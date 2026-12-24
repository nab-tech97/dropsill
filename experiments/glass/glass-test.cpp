// Glass Test: an experimental program for Windows.
// Tests a small tab that grows out of the screen edge: frosted glass, smooth notches, dark/light theme, and it accepts files.
// Usage: glass-test.exe <snapshot|native> <color|white> <scale>
//   snapshot = capture the screen behind the tab, blur it ourselves, then draw it with smooth edges
//   native   = the built-in Windows acrylic effect, clipped to the shape
// Does not use the internet. The screen capture exists only in memory and is not saved.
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

static HWND gBackdrop, gTab;
static bool gNative, gWhite, gHover; static double K = 1;
static const int TAB_W = 80, TAB_H = 212, PAD = 34;   // tab size and shadow room, in 100% units
static wchar_t gLog[MAX_PATH], gFile[MAX_PATH];

static void writeLog(const char* f, ...) {
    char b[400]; va_list a; va_start(a, f); vsnprintf(b, sizeof b, f, a); va_end(a);
    if (FILE* h = _wfopen(gLog, L"ab")) { fprintf(h, "%s\n", b); fclose(h); }
}
static bool readFlag(const wchar_t* n, DWORD fallback) {
    DWORD v = fallback, u = sizeof v;
    RegGetValueW(HKEY_CURRENT_USER, L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", n, RRF_RT_REG_DWORD, 0, &v, &u);
    return v != 0;
}
static bool isLight() { return readFlag(L"AppsUseLightTheme", 1); }
static bool isTransparent() { return readFlag(L"EnableTransparency", 1); }

// Shape: merges into the right edge through two inward notches
static void shape(GraphicsPath& p, double x, double y, bool closed) {
    auto R = [&](double a, double b, double r, double m, double s) { p.AddArc(REAL(x + a*K), REAL(y + b*K), REAL(2*r*K), REAL(2*r*K), REAL(m), REAL(s)); };
    R(28, -26, 26, 0, 90);        // top notch
    R(0, 26, 30, 270, -90);       // top left corner
    R(0, 126, 30, 180, -90);      // bottom left corner
    R(28, 186, 26, 270, 90);      // bottom notch
    if (closed) p.CloseFigure();
}
static void roundedRect(GraphicsPath& p, double x, double y, double w, double h, double r) {
    p.AddArc(REAL(x), REAL(y), REAL(2*r), REAL(2*r), 180, 90); p.AddArc(REAL(x+w-2*r), REAL(y), REAL(2*r), REAL(2*r), 270, 90);
    p.AddArc(REAL(x+w-2*r), REAL(y+h-2*r), REAL(2*r), REAL(2*r), 0, 90); p.AddArc(REAL(x), REAL(y+h-2*r), REAL(2*r), REAL(2*r), 90, 90); p.CloseFigure();
}
static void folder(Graphics& g, double x, double y, double s) {
    double u = s / 64; auto X = [&](double v) { return x + v*u; }; auto Y = [&](double v) { return y + v*u; };
    LinearGradientBrush blue(PointF(0, REAL(Y(8))), PointF(0, REAL(Y(56))), Color(255, 91, 150, 255), Color(255, 23, 70, 200));
    GraphicsPath a(FillModeWinding); roundedRect(a, X(6), Y(10), 25*u, 20*u, 6*u); roundedRect(a, X(6), Y(15), 52*u, 39*u, 6*u); g.FillPath(&blue, &a);
    GraphicsPath k; roundedRect(k, X(15), Y(13), 34*u, 32*u, 4*u); SolidBrush paper(Color(255, 255, 255, 255)); g.FillPath(&paper, &k);
    Pen ruled(Color(255, 180, 195, 228), REAL(2.4*u)); g.DrawLine(&ruled, REAL(X(21)), REAL(Y(20)), REAL(X(43)), REAL(Y(20))); g.DrawLine(&ruled, REAL(X(21)), REAL(Y(25)), REAL(X(36)), REAL(Y(25)));
    LinearGradientBrush front(PointF(0, REAL(Y(27))), PointF(0, REAL(Y(56))), Color(205, 160, 198, 255), Color(255, 63, 120, 245));
    GraphicsPath d; roundedRect(d, X(4.5), Y(27.5), 55*u, 28*u, 6*u); g.FillPath(&front, &d);
    LinearGradientBrush shine(PointF(0, REAL(Y(27))), PointF(0, REAL(Y(57))), Color(240, 255, 255, 255), Color(40, 255, 255, 255)); Pen shinePen(&shine, REAL(1.4*u)); g.DrawPath(&shinePen, &d);
}
struct Plane { vector<float> v; int w, h, n; Plane(int w, int h, int n) : v(w*h*n), w(w), h(h), n(n) {} float* at(int x, int y) { return &v[(y*w + x)*n]; } };
static void blur(Plane& a, int r) {
    if (r < 1) return;
    for (int pass = 0; pass < 3; pass++) for (int dir = 0; dir < 2; dir++) {
        int P = dir ? a.h : a.w, L = dir ? a.w : a.h, step = dir ? a.w*a.n : a.n; vector<float> t(P);
        for (int l = 0; l < L; l++) for (int c = 0; c < a.n; c++) {
            float* q = &a.v[(dir ? l*a.n : l*a.w*a.n) + c]; double j = 0;
            auto G = [&](int i) { return q[std::min(std::max(i, 0), P-1)*step]; };
            for (int i = -r; i <= r; i++) j += G(i);
            for (int i = 0; i < P; i++) { t[i] = float(j/(2*r+1)); j += G(i+r+1) - G(i-r); }
            for (int i = 0; i < P; i++) q[i*step] = t[i];
        }
    }
}
struct Stop { float p, r, g, b, a; };
static void grad(const Stop* s, int n, float t, float* o) {
    t = std::min(std::max(t, s[0].p), s[n-1].p); int i = 1; while (i < n-1 && t > s[i].p) i++;
    float f = (t - s[i-1].p)/(s[i].p - s[i-1].p); const float *A = &s[i-1].r, *B = &s[i].r; for (int k = 0; k < 4; k++) o[k] = A[k] + (B[k]-A[k])*f;
}
static vector<BYTE> layer(int w, int h, void (*f)(Graphics&, double, double), double ox, double oy) {   // GDI+ drawing to BGRA
    vector<BYTE> b(w*h*4); Bitmap m(w, h, w*4, PixelFormat32bppARGB, b.data()); Graphics g(&m); g.SetSmoothingMode(SmoothingModeAntiAlias); g.SetPixelOffsetMode(PixelOffsetModeHalf); f(g, ox, oy); g.Flush(FlushIntentionSync); return b;
}
static bool gLight;
static POINT gPos;
static Plane* gBehind;   // screen snapshot, taken once when the tab appears

static void grabScreen(int w, int h) {
    HDC s = GetDC(0), m = CreateCompatibleDC(s); BITMAPINFO i = {{sizeof(BITMAPINFOHEADER), w, -h, 1, 32}}; void* px; HBITMAP b = CreateDIBSection(m, &i, 0, &px, 0, 0);
    SelectObject(m, b); BitBlt(m, 0, 0, w, h, s, gPos.x, gPos.y, SRCCOPY); GdiFlush();
    delete gBehind; gBehind = new Plane(w, h, 3); BYTE* q = (BYTE*)px; for (int k = 0; k < w*h; k++) for (int c = 0; c < 3; c++) gBehind->v[k*3+c] = q[k*4+2-c];
    DeleteDC(m); DeleteObject(b); ReleaseDC(0, s); blur(*gBehind, int(16*K));
}
static void drawTab() {
    int w = int((TAB_W + PAD)*K), h = int((TAB_H + 2*PAD)*K); double ox = w - TAB_W*K, oy = PAD*K; gLight = isLight(); bool T = gLight, glass = isTransparent();
    auto mask = layer(w, h, [](Graphics& g, double x, double y) { GraphicsPath p; shape(p, x, y, true); SolidBrush b(Color(255, 255, 255, 255)); g.FillPath(&b, &p); }, ox, oy);
    auto rim = layer(w, h, [](Graphics& g, double x, double y) {
        LinearGradientBrush b(PointF(0, REAL(y-1)), PointF(0, REAL(y + TAB_H*K + 1)), Color(230, 255, 255, 255), Color(230, 255, 255, 255));
        Color c[3] = {Color(gLight ? 255 : 230, 255, 255, 255), Color(gLight ? 180 : 64, 255, 255, 255), gLight ? Color(255, 255, 255, 255) : Color(178, 255, 214, 170)}; REAL ps[3] = {0, .35f, 1}; b.SetInterpolationColors(c, ps, 3);
        GraphicsPath p; shape(p, x, y, false); Pen q(&b, REAL(1.3*K)); g.DrawPath(&q, &p); }, ox, oy);
    // thin line outside the shape, so the light tab stays visible over a white document
    auto outline = layer(w, h, [](Graphics& g, double x, double y) { GraphicsPath p; shape(p, x, y, false); Pen q(Color(255, 17, 22, 40), REAL(3*K)); g.DrawPath(&q, &p); }, ox, oy);
    auto icon = layer(w, h, [](Graphics& g, double x, double y) { double s = (gHover ? 58 : 50)*K; folder(g, x + (TAB_W*K - s)/2, y + (TAB_H*K - s)/2, s); }, ox, oy);
    Plane shadow(w, h, 1); for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) { int yy = y - int(8*K); shadow.v[y*w+x] = yy >= 0 ? mask[(yy*w+x)*4+3]/255.f : 0; } blur(shadow, int(7*K));
    const Stop g1[] = {{0, 38, 40, 48, .86f}, {.55f, 16, 17, 21, .89f}, {1, 8, 9, 12, .92f}}, g2[] = {{0, 255, 255, 255, .90f}, {.6f, 244, 247, 253, .82f}, {1, 228, 237, 252, .84f}};
    BITMAPINFO bi = {{sizeof(BITMAPINFOHEADER), w, -h, 1, 32}}; void* px; HDC s = GetDC(0), m = CreateCompatibleDC(s); HBITMAP hb = CreateDIBSection(m, &bi, 0, &px, 0, 0); HGDIOBJ old = SelectObject(m, hb); BYTE* o = (BYTE*)px;
    for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) {
        int i = y*w + x; float cv = mask[i*4+3]/255.f, c[3], t[4], ty = float((y - oy)/(TAB_H*K)), tx = float((x - ox)/(TAB_W*K)); float* z = &gBehind->v[i*3];
        float L = .2126f*z[0] + .7152f*z[1] + .0722f*z[2]; grad(T ? g2 : g1, 3, ty*.93f + tx*.07f, t); float a = glass ? t[3] : 1;
        for (int k = 0; k < 3; k++) { float v = std::min(255.f, std::max(0.f, L + (z[k]-L)*1.7f)); c[k] = v*(1-a) + t[k]*a; }
        float gloss = T ? std::max(0.f, .75f*(1 - ty/.26f)) : ((tx*80 + ty*212*.53f) < 75 ? .15f - .10f*(tx*80 + ty*212*.53f)/75 : 0); for (float& v : c) v += (255 - v)*gloss;
        auto over = [&](vector<BYTE>& q) { float al = q[i*4+3]/255.f; for (int k = 0; k < 3; k++) c[k] += (q[i*4+2-k] - c[k])*al; };
        over(icon); over(rim);
        float sa = shadow.v[i]*(T ? .26f : .5f); if (T) sa = std::max(sa, outline[i*4+3]/255.f*.30f); float al = cv + sa*(1 - cv);
        for (int k = 0; k < 3; k++) o[i*4+2-k] = BYTE(c[k]*cv + (k == 2 ? 23 : 6)*sa*(1-cv)); o[i*4+3] = BYTE(al*255 + .5f);
    }
    if (gNative) for (int i = 0; i < w*h; i++) if (mask[i*4+3] < 128) o[i*4+3] = 0;
    SIZE sz = {w, h}; POINT zero = {0, 0}; BLENDFUNCTION bf = {AC_SRC_OVER, 0, 255, AC_SRC_ALPHA};
    if (!UpdateLayeredWindow(gTab, s, &gPos, &sz, m, &zero, 0, &bf, ULW_ALPHA)) writeLog("FAIL UpdateLayeredWindow %lu", GetLastError());
    SelectObject(m, old); DeleteObject(hb); DeleteDC(m); ReleaseDC(0, s);
}
static double ms() { static LARGE_INTEGER f; if (!f.QuadPart) QueryPerformanceFrequency(&f); LARGE_INTEGER t; QueryPerformanceCounter(&t); return t.QuadPart*1000.0/f.QuadPart; }

struct DropSink : IDropTarget {
    HRESULT WINAPI QueryInterface(REFIID r, void** p) override { if (r == IID_IUnknown || r == IID_IDropTarget) { *p = this; return S_OK; } *p = 0; return E_NOINTERFACE; }
    ULONG WINAPI AddRef() override { return 1; } ULONG WINAPI Release() override { return 1; }
    void setHover(bool m) { gHover = m; if (!gNative) drawTab(); }
    HRESULT WINAPI DragEnter(IDataObject*, DWORD, POINTL, DWORD* e) override { *e = DROPEFFECT_COPY; writeLog("ENTER"); setHover(true); return S_OK; }
    HRESULT WINAPI DragOver(DWORD, POINTL, DWORD* e) override { *e = DROPEFFECT_COPY; return S_OK; }
    HRESULT WINAPI DragLeave() override { writeLog("LEAVE"); setHover(false); return S_OK; }
    HRESULT WINAPI Drop(IDataObject* d, DWORD, POINTL, DWORD* e) override {
        FORMATETC f = {CF_HDROP, 0, DVASPECT_CONTENT, -1, TYMED_HGLOBAL}; STGMEDIUM m; UINT n = 0; if (d->GetData(&f, &m) == S_OK) { n = DragQueryFileW((HDROP)m.hGlobal, ~0u, 0, 0); ReleaseStgMedium(&m); }
        *e = DROPEFFECT_COPY; writeLog("DROP %u", n); setHover(false); return S_OK; }
} gSink;

static void paintBackdrop(HDC dc, int w, int h) {   // backdrop with colors and sharp lines so the blur is visible
    Bitmap b(w, h, PixelFormat32bppRGB); Graphics g(&b); g.SetSmoothingMode(SmoothingModeAntiAlias);
    if (gWhite) { g.Clear(Color(255, 255, 255, 255)); SolidBrush s(Color(255, 60, 66, 80)); for (int y = 20; y < h; y += 26) g.FillRectangle(&s, 30, y, w - 60, 9); }
    else { LinearGradientBrush q(Point(0, 0), Point(w, h), Color(255, 22, 32, 74), Color(255, 59, 42, 92)); g.FillRectangle(&q, 0, 0, w, h);
        Color c[] = {Color(255, 74, 107, 224), Color(255, 246, 201, 168), Color(255, 228, 119, 95), Color(255, 124, 155, 242)}; for (int i = 0; i < 9; i++) { Pen p(c[i%4], 34); g.DrawLine(&p, w/3 + i*90 - 200, h, w/3 + i*90 + 260, 0); } }
    SolidBrush s(Color(255, 229, 72, 77)); g.FillRectangle(&s, 200, 300, 70, 90); Graphics o(dc); o.DrawImage(&b, 0, 0);
}
static LRESULT CALLBACK backdropProc(HWND h, UINT m, WPARAM w, LPARAM l) {
    if (m == WM_PAINT) { PAINTSTRUCT p; HDC d = BeginPaint(h, &p); RECT r; GetClientRect(h, &r); paintBackdrop(d, r.right, r.bottom); EndPaint(h, &p); return 0; }
    if (m == WM_LBUTTONDOWN) {   // drag a real file through OLE
        writeLog("BACKDROP CLICK"); LPITEMIDLIST id = 0; IShellFolder* f = 0; LPCITEMIDLIST child; IDataObject* d = 0;
        if (SHParseDisplayName(gFile, 0, &id, 0, 0) == S_OK && SHBindToParent(id, IID_IShellFolder, (void**)&f, &child) == S_OK && f->GetUIObjectOf(h, 1, &child, IID_IDataObject, 0, (void**)&d) == S_OK) { DWORD e = 0; HRESULT r = SHDoDragDrop(h, d, 0, DROPEFFECT_COPY, &e); writeLog("DRAG DONE %lx", r); d->Release(); }
        else writeLog("FAIL to create drag data"); if (f) f->Release(); CoTaskMemFree(id); return 0; }
    if (m == WM_CLOSE) { PostQuitMessage(0); return 0; }
    return DefWindowProcW(h, m, w, l);
}
static LRESULT CALLBACK tabProc(HWND h, UINT m, WPARAM w, LPARAM l) {
    if (m == WM_SETTINGCHANGE && l && !wcscmp((wchar_t*)l, L"ImmersiveColorSet") && gBehind && !gNative) { double a = ms(); drawTab(); writeLog("THEME %s glass=%d %.1f ms", gLight ? "light" : "dark", isTransparent(), ms()-a); return 0; }
    if (m == WM_MOUSEACTIVATE) return MA_NOACTIVATE;
    if (m == WM_ERASEBKGND && gNative) return 1;
    return DefWindowProcW(h, m, w, l);
}
int WINAPI wWinMain(HINSTANCE hi, HINSTANCE, PWSTR, int) {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); OleInitialize(0); GdiplusStartupInput gi; ULONG_PTR gt; GdiplusStartup(&gt, &gi, 0);
    int n; LPWSTR* a = CommandLineToArgvW(GetCommandLineW(), &n); gNative = n > 1 && !wcscmp(a[1], L"native"); gWhite = n > 2 && !wcscmp(a[2], L"white"); if (n > 3) K = _wtof(a[3]);
    GetModuleFileNameW(0, gFile, MAX_PATH); wcscpy(gLog, gFile); wcscpy(wcsrchr(gLog, L'\\'), L"\\glass-test.log"); DeleteFileW(gLog);
    WNDCLASSW c = {}; c.hInstance = hi; c.hCursor = LoadCursor(0, IDC_ARROW); c.lpfnWndProc = backdropProc; c.lpszClassName = L"GlassTestBackdrop"; RegisterClassW(&c); c.lpfnWndProc = tabProc; c.lpszClassName = L"GlassTestTab"; RegisterClassW(&c);
    int sw = GetSystemMetrics(SM_CXSCREEN), sh = GetSystemMetrics(SM_CYSCREEN);
    gBackdrop = CreateWindowExW(0, L"GlassTestBackdrop", L"Glass Test", WS_POPUP | WS_VISIBLE, 0, 0, sw, sh, 0, 0, hi, 0); SetWindowPos(gBackdrop, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE); SetForegroundWindow(gBackdrop); UpdateWindow(gBackdrop);
    MSG m; for (DWORD t = GetTickCount(); GetTickCount() - t < 1200;) { while (PeekMessageW(&m, 0, 0, 0, PM_REMOVE)) DispatchMessageW(&m); Sleep(10); }
    int w = int((TAB_W + PAD)*K), h = int((TAB_H + 2*PAD)*K); gPos = {sw - w, (sh - h)/2};
    DWORD ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | (gNative ? 0 : WS_EX_LAYERED);
    gTab = CreateWindowExW(ex, L"GlassTestTab", L"Tab", WS_POPUP, gPos.x, gPos.y, w, h, gBackdrop, 0, hi, 0);
    if (gNative) {   // built-in acrylic, clipped with a region
        struct { int s, f; DWORD c; int an; } ac = {4, 2, isLight() ? 0xD8FDF7F4u : 0xDC151110u, 0}; struct { int at; void* d; ULONG u; } dt = {19, &ac, sizeof ac};
        auto f = (BOOL (WINAPI*)(HWND, void*))(void*)GetProcAddress(GetModuleHandleW(L"user32"), "SetWindowCompositionAttribute"); BOOL ok = f && f(gTab, &dt);
        GraphicsPath p; shape(p, w - TAB_W*K, PAD*K, true); Region r(&p); Graphics g(gTab); SetWindowRgn(gTab, r.GetHRGN(&g), TRUE); ShowWindow(gTab, SW_SHOWNOACTIVATE); writeLog("NATIVE acrylic=%d transparency=%d", ok, isTransparent());
    } else { double t0 = ms(); grabScreen(w, h); double t1 = ms(); drawTab(); ShowWindow(gTab, SW_SHOWNOACTIVATE); writeLog("SNAPSHOT capture+blur %.1f ms, draw %.1f ms, theme %s", t1-t0, ms()-t1, gLight ? "light" : "dark"); }
    writeLog("REGISTER %lx", RegisterDragDrop(gTab, &gSink)); writeLog("READY %ld %ld %d %d", gPos.x, gPos.y, w, h);
    while (GetMessageW(&m, 0, 0, 0) > 0) { TranslateMessage(&m); DispatchMessageW(&m); }
    return 0;
}
