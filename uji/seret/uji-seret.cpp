// Uji Seret: program percobaan untuk Windows.
// Menguji apakah kotak bisa muncul hanya saat FILE diseret, bukan saat memilih teks atau menggeser jendela.
// Tidak memasang hook, tidak memakai internet, tidak membuka isi file, tidak mencatat nama file.
#define _WIN32_WINNT 0x0A00
#include <windows.h>
#include <windowsx.h>
#include <ole2.h>
#include <shellapi.h>
#include <shellscalingapi.h>
#include <string>
#include <cstdio>
#include <cwchar>

using std::wstring;
static HWND gUtama, gDaftar, gKotak, gUmpan;
static wstring gLogPath, gKotakTeks = L"Lepas file di sini";
static HFONT gHuruf, gHurufBesar;
static double gSkala = 1;

static void catat(const wstring& s) {
    SYSTEMTIME t; GetLocalTime(&t);
    wchar_t b[32]; swprintf(b, 32, L"%02d:%02d:%02d  ", t.wHour, t.wMinute, t.wSecond);
    wstring baris = b + s;
    int i = (int)SendMessageW(gDaftar, LB_ADDSTRING, 0, (LPARAM)baris.c_str());
    SendMessageW(gDaftar, LB_SETTOPINDEX, i, 0);
    if (FILE* f = _wfopen(gLogPath.c_str(), L"ab")) {
        char u[2048]; int n = WideCharToMultiByte(CP_UTF8, 0, baris.c_str(), -1, u, sizeof u, 0, 0);
        if (n > 1) fwrite(u, 1, n - 1, f);
        fwrite("\r\n", 1, 2, f); fclose(f);
    }
}

static bool adaFile(IDataObject* d) {
    FORMATETC f = {CF_HDROP, 0, DVASPECT_CONTENT, -1, TYMED_HGLOBAL};
    return d && d->QueryGetData(&f) == S_OK;
}
// File "virtual": lampiran email atau isi ZIP, belum ada di disk
static bool adaFileVirtual(IDataObject* d) {
    FORMATETC f = {(CLIPFORMAT)RegisterClipboardFormatW(L"FileGroupDescriptorW"), 0, DVASPECT_CONTENT, -1, TYMED_HGLOBAL};
    return d && d->QueryGetData(&f) == S_OK;
}

// ---------- Keadaan satu kali seret ----------
enum Jenis { BELUM, FILE_BIASA, FILE_VIRTUAL, BUKAN_FILE };
static struct {
    bool tekan, tanda, selesaiCek, catatGeser;
    POINT awal; DWORD mulai, tandaPada, umpanPada; int coba; Jenis jenis; bool caraB;
    wchar_t app[64];
} S;
static bool gUmpanAda, gKotakAda, gLepas; static DWORD gTutupPada;

static void sembunyiUmpan() { if (gUmpanAda) { ShowWindow(gUmpan, SW_HIDE); gUmpanAda = false; } }

static void tampilKotak() {
    POINT p; GetCursorPos(&p);
    MONITORINFO m = {sizeof m}; GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &m);
    int w = int(260 * gSkala), h = int(320 * gSkala);
    gKotakTeks = L"Lepas file di sini"; gLepas = false; gTutupPada = 0;
    SetWindowPos(gKotak, HWND_TOPMOST, m.rcWork.right - w - 12, (m.rcWork.top + m.rcWork.bottom - h) / 2, w, h,
                 SWP_NOACTIVATE | SWP_SHOWWINDOW);
    InvalidateRect(gKotak, 0, TRUE); gKotakAda = true;
}

static void hasilUmpan(IDataObject* d) {
    if (S.selesaiCek) return;
    S.selesaiCek = true;
    S.jenis = adaFile(d) ? FILE_BIASA : adaFileVirtual(d) ? FILE_VIRTUAL : BUKAN_FILE;
    wstring cara = S.caraB ? L" (cara B)" : L" (cara A)";
    wstring lama = L", " + std::to_wstring(GetTickCount() - S.mulai) + L" ms sejak klik, dari " + S.app;
    if (S.jenis == BUKAN_FILE) catat(L"DIABAIKAN: yang diseret bukan file" + cara + lama);
    else {
        catat(wstring(S.jenis == FILE_BIASA ? L"KOTAK MUNCUL: file" : L"KOTAK MUNCUL: file virtual (email/ZIP)") + cara + lama);
        tampilKotak();
    }
}

struct Target : IDropTarget {
    bool umpan; Target(bool u) : umpan(u) {}
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID r, void** o) override {
        if (r == IID_IUnknown || r == IID_IDropTarget) { *o = this; return S_OK; }
        *o = 0; return E_NOINTERFACE;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return 1; }
    ULONG STDMETHODCALLTYPE Release() override { return 1; }
    static DWORD efek(DWORD boleh) { return boleh & DROPEFFECT_COPY ? DROPEFFECT_COPY : boleh & DROPEFFECT_LINK; }
    HRESULT STDMETHODCALLTYPE DragEnter(IDataObject* d, DWORD, POINTL, DWORD* e) override {
        if (umpan) { *e = DROPEFFECT_NONE; hasilUmpan(d); PostMessageW(gUtama, WM_APP, 0, 0); return S_OK; }
        *e = efek(*e); gKotakTeks = L"Lepaskan sekarang"; InvalidateRect(gKotak, 0, TRUE); return S_OK;
    }
    HRESULT STDMETHODCALLTYPE DragOver(DWORD, POINTL, DWORD* e) override { *e = umpan ? DROPEFFECT_NONE : efek(*e); return S_OK; }
    HRESULT STDMETHODCALLTYPE DragLeave() override {
        if (!umpan) { gKotakTeks = L"Lepas file di sini"; InvalidateRect(gKotak, 0, TRUE); } return S_OK;
    }
    HRESULT STDMETHODCALLTYPE Drop(IDataObject* d, DWORD, POINTL, DWORD* e) override {
        if (umpan) { *e = DROPEFFECT_NONE; return S_OK; }
        *e = efek(*e);
        FORMATETC f = {CF_HDROP, 0, DVASPECT_CONTENT, -1, TYMED_HGLOBAL}; STGMEDIUM m;
        if (d->GetData(&f, &m) == S_OK) {
            HDROP h = (HDROP)GlobalLock(m.hGlobal); UINT n = DragQueryFileW(h, ~0u, 0, 0);
            wchar_t p[1024] = L""; DragQueryFileW(h, 0, p, 1024);
            wchar_t* nama = wcsrchr(p, L'\\'); wchar_t* t = nama ? wcsrchr(nama, L'.') : 0;
            DWORD at = GetFileAttributesW(p);
            wstring jenis = at != INVALID_FILE_ATTRIBUTES && (at & FILE_ATTRIBUTE_DIRECTORY) ? L"folder" : t ? t : L"tanpa ekstensi";
            GlobalUnlock(m.hGlobal); ReleaseStgMedium(&m);
            gKotakTeks = std::to_wstring(n) + L" file diterima"; catat(L"DITERIMA: " + std::to_wstring(n) + L" item, jenis pertama " + jenis);
        } else { gKotakTeks = L"File virtual diterima"; catat(L"DITERIMA: file virtual"); }
        gLepas = true; gTutupPada = GetTickCount() + 2500; InvalidateRect(gKotak, 0, TRUE); return S_OK;
    }
};
static Target gTargetKotak(false), gTargetUmpan(true);

// Cara A: Windows membuat jendela "SysDragImage" (gambar bayangan) ketika seret OLE dimulai
static bool adaTandaSeret() {
    HWND h = 0;
    while ((h = FindWindowExW(0, h, L"SysDragImage", 0))) if (IsWindowVisible(h)) return true;
    return false;
}

static void pasangUmpan() {
    POINT p; GetCursorPos(&p); int r = 12;
    SetWindowPos(gUmpan, HWND_TOPMOST, p.x - r, p.y - r, 2 * r, 2 * r, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    gUmpanAda = true; S.umpanPada = GetTickCount(); S.coba++;
}

static void namaApp(POINT p) {
    wcscpy(S.app, L"?"); DWORD id = 0; HWND w = WindowFromPoint(p); if (w) GetWindowThreadProcessId(w, &id);
    if (HANDLE h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id)) {
        wchar_t b[MAX_PATH]; DWORD n = MAX_PATH;
        if (QueryFullProcessImageNameW(h, 0, b, &n)) { wchar_t* s = wcsrchr(b, L'\\'); wcsncpy(S.app, s ? s + 1 : b, 63); }
        CloseHandle(h);
    }
}

static void detak() {
    DWORD kini = GetTickCount();
    bool turun = GetAsyncKeyState(GetSystemMetrics(SM_SWAPBUTTON) ? VK_RBUTTON : VK_LBUTTON) & 0x8000;
    POINT p; GetCursorPos(&p);
    if (turun && !S.tekan) { S = {}; S.tekan = true; S.awal = p; S.mulai = kini; namaApp(p); GetAsyncKeyState(VK_ESCAPE); }
    if (gUmpanAda && (S.selesaiCek || !turun || kini - S.umpanPada > 200)) sembunyiUmpan();
    if (turun) {
        int dx = p.x - S.awal.x, dy = p.y - S.awal.y; double jauh = double(dx) * dx + double(dy) * dy;
        bool tanda = adaTandaSeret();
        if (tanda && !S.tanda) { S.tanda = true; S.tandaPada = kini; S.caraB = false; S.coba = 0; }
        if (!S.selesaiCek && !gUmpanAda) {
            if (S.tanda && S.coba < 6) pasangUmpan();
            // Cara B: tidak ada tanda, tetapi mouse ditahan dan bergeser jauh. Dicoba sekali saja.
            else if (!S.tanda && S.coba == 0 && jauh > 120.0 * 120 * gSkala * gSkala && kini - S.mulai > 250) { S.caraB = true; pasangUmpan(); }
        }
        if (jauh > 120.0 * 120 * gSkala * gSkala) S.catatGeser = true;
        // Dibatalkan dengan Esc. Hilangnya "SysDragImage" tidak bisa jadi patokan: Windows
        // menyembunyikannya setiap kali kursor berada di atas jendela yang tidak ikut menggambarnya.
        if (gKotakAda && !gLepas && !gTutupPada && GetAsyncKeyState(VK_ESCAPE)) gTutupPada = kini + 200;
    } else if (S.tekan) {
        S.tekan = false;
        if (!S.selesaiCek) {
            if (S.tanda) catat(wstring(L"GAGAL CEK: ada tanda seret, tetapi isinya tidak terbaca, dari ") + S.app);
            else if (S.catatGeser) catat(wstring(L"DIABAIKAN: hanya menggeser mouse, dari ") + S.app);
        }
        if (gKotakAda && !gLepas) gTutupPada = kini + 700;
    }
    if (gKotakAda && gTutupPada && (int)(kini - gTutupPada) >= 0) { ShowWindow(gKotak, SW_HIDE); gKotakAda = false; gTutupPada = 0; }
}

static LRESULT CALLBACK procKotak(HWND h, UINT m, WPARAM w, LPARAM l) {
    if (m == WM_PAINT && h == gKotak) {
        PAINTSTRUCT ps; HDC d = BeginPaint(h, &ps); RECT r; GetClientRect(h, &r);
        HBRUSH b = CreateSolidBrush(gLepas ? RGB(22, 120, 74) : RGB(32, 36, 48)); FillRect(d, &r, b); DeleteObject(b);
        InflateRect(&r, -14, -14); HPEN pen = CreatePen(PS_DASH, 1, RGB(170, 180, 200));
        SelectObject(d, pen); SelectObject(d, GetStockObject(NULL_BRUSH)); Rectangle(d, r.left, r.top, r.right, r.bottom);
        SetBkMode(d, TRANSPARENT); SetTextColor(d, RGB(255, 255, 255)); SelectObject(d, gHurufBesar);
        DrawTextW(d, gKotakTeks.c_str(), -1, &r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        EndPaint(h, &ps); DeleteObject(pen); return 0;
    }
    if (m == WM_MOUSEACTIVATE) return MA_NOACTIVATE;
    return DefWindowProcW(h, m, w, l);
}

static const wchar_t* PETUNJUK =
    L"Lakukan 8 langkah ini, tekan tombol nomor langkah sebelum memulainya:\r\n"
    L"1. Seret 1 file dari File Explorer, lepas di kotak yang muncul di kanan layar.\r\n"
    L"2. Seret 3 file sekaligus dari File Explorer ke kotak.\r\n"
    L"3. Seret 1 file dari Desktop ke kotak.\r\n"
    L"4. Mulai menyeret file, lalu tekan Esc. Kotak harus hilang.\r\n"
    L"5. Pilih teks panjang di browser dengan mouse. Kotak TIDAK boleh muncul.\r\n"
    L"6. Geser jendela lewat judulnya, dan tarik scrollbar. Kotak TIDAK boleh muncul.\r\n"
    L"7. Seret gambar dari halaman web di browser. Catat saja apa yang terjadi.\r\n"
    L"8. Seret file dari Explorer ke folder lain seperti biasa. File harus tetap pindah normal.";

static LRESULT CALLBACK procUtama(HWND h, UINT m, WPARAM w, LPARAM l) {
    switch (m) {
    case WM_TIMER: detak(); return 0;
    case WM_APP: sembunyiUmpan(); return 0;
    case WM_COMMAND:
        if (LOWORD(w) >= 1 && LOWORD(w) <= 8) catat(L"=== LANGKAH " + std::to_wstring(LOWORD(w)) + L" ===");
        if (LOWORD(w) == 20) {
            wstring s; int n = (int)SendMessageW(gDaftar, LB_GETCOUNT, 0, 0);
            for (int i = 0; i < n; i++) {
                wstring b(SendMessageW(gDaftar, LB_GETTEXTLEN, i, 0) + 1, 0);
                SendMessageW(gDaftar, LB_GETTEXT, i, (LPARAM)&b[0]); b.pop_back(); s += b + L"\r\n";
            }
            if (OpenClipboard(h)) {
                EmptyClipboard(); HGLOBAL g = GlobalAlloc(GMEM_MOVEABLE, (s.size() + 1) * 2);
                memcpy(GlobalLock(g), s.c_str(), (s.size() + 1) * 2); GlobalUnlock(g);
                SetClipboardData(CF_UNICODETEXT, g); CloseClipboard();
                SetWindowTextW((HWND)l, L"Tersalin. Tempel di chat Claude");
            }
        }
        return 0;
    case WM_CTLCOLORSTATIC: SetBkMode((HDC)w, TRANSPARENT); return (LRESULT)GetSysColorBrush(COLOR_WINDOW);
    case WM_DESTROY: PostQuitMessage(0); return 0;
    }
    return DefWindowProcW(h, m, w, l);
}

int WINAPI wWinMain(HINSTANCE I, HINSTANCE, PWSTR, int) {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    if (FAILED(OleInitialize(0))) return 1;
    gSkala = GetDpiForSystem() / 96.0; auto k = [](int v) { return int(v * gSkala); };
    wchar_t p[MAX_PATH]; GetModuleFileNameW(0, p, MAX_PATH); gLogPath = p;
    gLogPath = gLogPath.substr(0, gLogPath.rfind(L'\\') + 1) + L"uji-seret-log.txt";
    gHuruf = CreateFontW(-k(14), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, L"Segoe UI");
    gHurufBesar = CreateFontW(-k(19), 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, L"Segoe UI");
    WNDCLASSW c = {}; c.hInstance = I; c.hCursor = LoadCursor(0, IDC_ARROW);
    c.lpfnWndProc = procUtama; c.lpszClassName = L"UjiSeretUtama"; c.hbrBackground = GetSysColorBrush(COLOR_WINDOW); RegisterClassW(&c);
    c.lpfnWndProc = procKotak; c.lpszClassName = L"UjiSeretKotak"; RegisterClassW(&c);
    RECT r = {0, 0, k(700), k(600)}; AdjustWindowRect(&r, WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX, 0);
    gUtama = CreateWindowW(L"UjiSeretUtama", L"Uji Seret", WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                           k(40), k(40), r.right - r.left, r.bottom - r.top, 0, 0, I, 0);
    auto anak = [&](const wchar_t* kls, const wchar_t* t, DWORD g, int x, int y, int w, int h, int id) {
        HWND a = CreateWindowW(kls, t, WS_CHILD | WS_VISIBLE | g, k(x), k(y), k(w), k(h), gUtama, (HMENU)(INT_PTR)id, I, 0);
        SendMessageW(a, WM_SETFONT, (WPARAM)gHuruf, 1); return a;
    };
    anak(L"STATIC", PETUNJUK, 0, 16, 12, 670, 190, 0);
    for (int i = 1; i <= 8; i++) anak(L"BUTTON", (L"Langkah " + std::to_wstring(i)).c_str(), 0, 16 + (i - 1) * 84, 210, 80, 32, i);
    gDaftar = anak(L"LISTBOX", L"", WS_BORDER | WS_VSCROLL | LBS_NOINTEGRALHEIGHT, 16, 254, 668, 290, 0);
    anak(L"BUTTON", L"Salin catatan", 0, 16, 554, 300, 34, 20);
    DWORD ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    gKotak = CreateWindowExW(ex, L"UjiSeretKotak", L"Kotak Uji Seret", WS_POPUP, 0, 0, 10, 10, 0, 0, I, 0);
    gUmpan = CreateWindowExW(ex | WS_EX_LAYERED, L"UjiSeretKotak", L"Umpan Uji Seret", WS_POPUP, 0, 0, 10, 10, 0, 0, I, 0);
    SetLayeredWindowAttributes(gUmpan, 0, 1, LWA_ALPHA);     // nyaris tak terlihat
    RegisterDragDrop(gKotak, &gTargetKotak); RegisterDragDrop(gUmpan, &gTargetUmpan);
    catat(L"Program siap. Skala layar " + std::to_wstring(int(gSkala * 100)) + L"%, jumlah layar " + std::to_wstring(GetSystemMetrics(SM_CMONITORS)));
    ShowWindow(gUtama, SW_SHOWNORMAL); SetTimer(gUtama, 1, 15, 0);
    MSG m; while (GetMessageW(&m, 0, 0, 0)) { TranslateMessage(&m); DispatchMessageW(&m); }
    RevokeDragDrop(gKotak); RevokeDragDrop(gUmpan); OleUninitialize(); return 0;
}
