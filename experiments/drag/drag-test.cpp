// Drag Test: an experimental program for Windows.
// Tests whether a box can appear only while a FILE is being dragged, not while selecting text or moving a window.
// Installs no hooks, does not use the internet, does not open file contents, does not record file names.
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
static HWND gMain, gList, gBox, gDecoy;
static wstring gLogPath, gBoxText = L"Drop files here";
static HFONT gFont, gBigFont;
static double gScale = 1;

static void writeLog(const wstring& s) {
    SYSTEMTIME t; GetLocalTime(&t);
    wchar_t b[32]; swprintf(b, 32, L"%02d:%02d:%02d  ", t.wHour, t.wMinute, t.wSecond);
    wstring line = b + s;
    int i = (int)SendMessageW(gList, LB_ADDSTRING, 0, (LPARAM)line.c_str());
    SendMessageW(gList, LB_SETTOPINDEX, i, 0);
    if (FILE* f = _wfopen(gLogPath.c_str(), L"ab")) {
        char u[2048]; int n = WideCharToMultiByte(CP_UTF8, 0, line.c_str(), -1, u, sizeof u, 0, 0);
        if (n > 1) fwrite(u, 1, n - 1, f);
        fwrite("\r\n", 1, 2, f); fclose(f);
    }
}

static bool hasFiles(IDataObject* d) {
    FORMATETC f = {CF_HDROP, 0, DVASPECT_CONTENT, -1, TYMED_HGLOBAL};
    return d && d->QueryGetData(&f) == S_OK;
}
// "Virtual" files: email attachments or ZIP contents, not on disk yet
static bool hasVirtualFiles(IDataObject* d) {
    FORMATETC f = {(CLIPFORMAT)RegisterClipboardFormatW(L"FileGroupDescriptorW"), 0, DVASPECT_CONTENT, -1, TYMED_HGLOBAL};
    return d && d->QueryGetData(&f) == S_OK;
}

// ---------- State of a single drag ----------
enum Kind { KIND_UNKNOWN, KIND_REGULAR, KIND_VIRTUAL, KIND_NOT_FILE };
static struct {
    bool pressed, marker, checked, logMove;
    POINT start; DWORD startedAt, markerAt, decoyAt; int tries; Kind kind; bool methodB;
    wchar_t app[64];
} S;
static bool gDecoyShown, gBoxShown, gDropped; static DWORD gCloseAt;

static void hideDecoy() { if (gDecoyShown) { ShowWindow(gDecoy, SW_HIDE); gDecoyShown = false; } }

static void showBox() {
    POINT p; GetCursorPos(&p);
    MONITORINFO m = {sizeof m}; GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &m);
    int w = int(260 * gScale), h = int(320 * gScale);
    gBoxText = L"Drop files here"; gDropped = false; gCloseAt = 0;
    SetWindowPos(gBox, HWND_TOPMOST, m.rcWork.right - w - 12, (m.rcWork.top + m.rcWork.bottom - h) / 2, w, h,
                 SWP_NOACTIVATE | SWP_SHOWWINDOW);
    InvalidateRect(gBox, 0, TRUE); gBoxShown = true;
}

static void decoyResult(IDataObject* d) {
    if (S.checked) return;
    S.checked = true;
    S.kind = hasFiles(d) ? KIND_REGULAR : hasVirtualFiles(d) ? KIND_VIRTUAL : KIND_NOT_FILE;
    wstring method = S.methodB ? L" (method B)" : L" (method A)";
    wstring elapsed = L", " + std::to_wstring(GetTickCount() - S.startedAt) + L" ms since click, from " + S.app;
    if (S.kind == KIND_NOT_FILE) writeLog(L"IGNORED: what is dragged is not a file" + method + elapsed);
    else {
        writeLog(wstring(S.kind == KIND_REGULAR ? L"BOX SHOWN: file" : L"BOX SHOWN: virtual file (email/ZIP)") + method + elapsed);
        showBox();
    }
}

struct Target : IDropTarget {
    bool decoy; Target(bool u) : decoy(u) {}
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID r, void** o) override {
        if (r == IID_IUnknown || r == IID_IDropTarget) { *o = this; return S_OK; }
        *o = 0; return E_NOINTERFACE;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return 1; }
    ULONG STDMETHODCALLTYPE Release() override { return 1; }
    static DWORD effect(DWORD allowed) { return allowed & DROPEFFECT_COPY ? DROPEFFECT_COPY : allowed & DROPEFFECT_LINK; }
    HRESULT STDMETHODCALLTYPE DragEnter(IDataObject* d, DWORD, POINTL, DWORD* e) override {
        if (decoy) { *e = DROPEFFECT_NONE; decoyResult(d); PostMessageW(gMain, WM_APP, 0, 0); return S_OK; }
        *e = effect(*e); gBoxText = L"Release now"; InvalidateRect(gBox, 0, TRUE); return S_OK;
    }
    HRESULT STDMETHODCALLTYPE DragOver(DWORD, POINTL, DWORD* e) override { *e = decoy ? DROPEFFECT_NONE : effect(*e); return S_OK; }
    HRESULT STDMETHODCALLTYPE DragLeave() override {
        if (!decoy) { gBoxText = L"Drop files here"; InvalidateRect(gBox, 0, TRUE); } return S_OK;
    }
    HRESULT STDMETHODCALLTYPE Drop(IDataObject* d, DWORD, POINTL, DWORD* e) override {
        if (decoy) { *e = DROPEFFECT_NONE; return S_OK; }
        *e = effect(*e);
        FORMATETC f = {CF_HDROP, 0, DVASPECT_CONTENT, -1, TYMED_HGLOBAL}; STGMEDIUM m;
        if (d->GetData(&f, &m) == S_OK) {
            HDROP h = (HDROP)GlobalLock(m.hGlobal); UINT n = DragQueryFileW(h, ~0u, 0, 0);
            wchar_t p[1024] = L""; DragQueryFileW(h, 0, p, 1024);
            wchar_t* name = wcsrchr(p, L'\\'); wchar_t* t = name ? wcsrchr(name, L'.') : 0;
            DWORD at = GetFileAttributesW(p);
            wstring type = at != INVALID_FILE_ATTRIBUTES && (at & FILE_ATTRIBUTE_DIRECTORY) ? L"folder" : t ? t : L"no extension";
            GlobalUnlock(m.hGlobal); ReleaseStgMedium(&m);
            gBoxText = std::to_wstring(n) + L" files received"; writeLog(L"RECEIVED: " + std::to_wstring(n) + L" items, first type " + type);
        } else { gBoxText = L"Virtual file received"; writeLog(L"RECEIVED: virtual file"); }
        gDropped = true; gCloseAt = GetTickCount() + 2500; InvalidateRect(gBox, 0, TRUE); return S_OK;
    }
};
static Target gBoxTarget(false), gDecoyTarget(true);

// Method A: Windows creates a "SysDragImage" window (the ghost image) when an OLE drag starts
static bool dragMarkerVisible() {
    HWND h = 0;
    while ((h = FindWindowExW(0, h, L"SysDragImage", 0))) if (IsWindowVisible(h)) return true;
    return false;
}

static void placeDecoy() {
    POINT p; GetCursorPos(&p); int r = 12;
    SetWindowPos(gDecoy, HWND_TOPMOST, p.x - r, p.y - r, 2 * r, 2 * r, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    gDecoyShown = true; S.decoyAt = GetTickCount(); S.tries++;
}

static void appName(POINT p) {
    wcscpy(S.app, L"?"); DWORD id = 0; HWND w = WindowFromPoint(p); if (w) GetWindowThreadProcessId(w, &id);
    if (HANDLE h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id)) {
        wchar_t b[MAX_PATH]; DWORD n = MAX_PATH;
        if (QueryFullProcessImageNameW(h, 0, b, &n)) { wchar_t* s = wcsrchr(b, L'\\'); wcsncpy(S.app, s ? s + 1 : b, 63); }
        CloseHandle(h);
    }
}

static void tick() {
    DWORD now = GetTickCount();
    bool down = GetAsyncKeyState(GetSystemMetrics(SM_SWAPBUTTON) ? VK_RBUTTON : VK_LBUTTON) & 0x8000;
    POINT p; GetCursorPos(&p);
    if (down && !S.pressed) { S = {}; S.pressed = true; S.start = p; S.startedAt = now; appName(p); GetAsyncKeyState(VK_ESCAPE); }
    if (gDecoyShown && (S.checked || !down || now - S.decoyAt > 200)) hideDecoy();
    if (down) {
        int dx = p.x - S.start.x, dy = p.y - S.start.y; double dist = double(dx) * dx + double(dy) * dy;
        bool marker = dragMarkerVisible();
        if (marker && !S.marker) { S.marker = true; S.markerAt = now; S.methodB = false; S.tries = 0; }
        if (!S.checked && !gDecoyShown) {
            if (S.marker && S.tries < 6) placeDecoy();
            // Method B: no marker, but the mouse is held and has moved far. Tried only once.
            else if (!S.marker && S.tries == 0 && dist > 120.0 * 120 * gScale * gScale && now - S.startedAt > 250) { S.methodB = true; placeDecoy(); }
        }
        if (dist > 120.0 * 120 * gScale * gScale) S.logMove = true;
        // Cancelled with Esc. The disappearance of "SysDragImage" cannot be relied on: Windows
        // hides it every time the cursor is over a window that does not take part in drawing it.
        if (gBoxShown && !gDropped && !gCloseAt && GetAsyncKeyState(VK_ESCAPE)) gCloseAt = now + 200;
    } else if (S.pressed) {
        S.pressed = false;
        if (!S.checked) {
            if (S.marker) writeLog(wstring(L"CHECK FAILED: there is a drag marker, but the content could not be read, from ") + S.app);
            else if (S.logMove) writeLog(wstring(L"IGNORED: only a mouse move, from ") + S.app);
        }
        if (gBoxShown && !gDropped) gCloseAt = now + 700;
    }
    if (gBoxShown && gCloseAt && (int)(now - gCloseAt) >= 0) { ShowWindow(gBox, SW_HIDE); gBoxShown = false; gCloseAt = 0; }
}

static LRESULT CALLBACK boxProc(HWND h, UINT m, WPARAM w, LPARAM l) {
    if (m == WM_PAINT && h == gBox) {
        PAINTSTRUCT ps; HDC d = BeginPaint(h, &ps); RECT r; GetClientRect(h, &r);
        HBRUSH b = CreateSolidBrush(gDropped ? RGB(22, 120, 74) : RGB(32, 36, 48)); FillRect(d, &r, b); DeleteObject(b);
        InflateRect(&r, -14, -14); HPEN pen = CreatePen(PS_DASH, 1, RGB(170, 180, 200));
        SelectObject(d, pen); SelectObject(d, GetStockObject(NULL_BRUSH)); Rectangle(d, r.left, r.top, r.right, r.bottom);
        SetBkMode(d, TRANSPARENT); SetTextColor(d, RGB(255, 255, 255)); SelectObject(d, gBigFont);
        DrawTextW(d, gBoxText.c_str(), -1, &r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        EndPaint(h, &ps); DeleteObject(pen); return 0;
    }
    if (m == WM_MOUSEACTIVATE) return MA_NOACTIVATE;
    return DefWindowProcW(h, m, w, l);
}

static const wchar_t* INSTRUCTIONS =
    L"Do these 8 steps, press the step number button before you start each one:\r\n"
    L"1. Drag 1 file from File Explorer and drop it on the box that appears on the right of the screen.\r\n"
    L"2. Drag 3 files at once from File Explorer to the box.\r\n"
    L"3. Drag 1 file from the Desktop to the box.\r\n"
    L"4. Start dragging a file, then press Esc. The box must disappear.\r\n"
    L"5. Select a long text in a browser with the mouse. The box must NOT appear.\r\n"
    L"6. Move a window by its title bar, and pull a scrollbar. The box must NOT appear.\r\n"
    L"7. Drag an image from a web page in a browser. Just note what happens.\r\n"
    L"8. Drag a file from Explorer to another folder as usual. The file must still move normally.";

static LRESULT CALLBACK mainProc(HWND h, UINT m, WPARAM w, LPARAM l) {
    switch (m) {
    case WM_TIMER: tick(); return 0;
    case WM_APP: hideDecoy(); return 0;
    case WM_COMMAND:
        if (LOWORD(w) >= 1 && LOWORD(w) <= 8) writeLog(L"=== STEP " + std::to_wstring(LOWORD(w)) + L" ===");
        if (LOWORD(w) == 20) {
            wstring s; int n = (int)SendMessageW(gList, LB_GETCOUNT, 0, 0);
            for (int i = 0; i < n; i++) {
                wstring b(SendMessageW(gList, LB_GETTEXTLEN, i, 0) + 1, 0);
                SendMessageW(gList, LB_GETTEXT, i, (LPARAM)&b[0]); b.pop_back(); s += b + L"\r\n";
            }
            if (OpenClipboard(h)) {
                EmptyClipboard(); HGLOBAL g = GlobalAlloc(GMEM_MOVEABLE, (s.size() + 1) * 2);
                memcpy(GlobalLock(g), s.c_str(), (s.size() + 1) * 2); GlobalUnlock(g);
                SetClipboardData(CF_UNICODETEXT, g); CloseClipboard();
                SetWindowTextW((HWND)l, L"Copied. Paste into the Claude chat");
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
    gScale = GetDpiForSystem() / 96.0; auto k = [](int v) { return int(v * gScale); };
    wchar_t p[MAX_PATH]; GetModuleFileNameW(0, p, MAX_PATH); gLogPath = p;
    gLogPath = gLogPath.substr(0, gLogPath.rfind(L'\\') + 1) + L"drag-test-log.txt";
    gFont = CreateFontW(-k(14), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, L"Segoe UI");
    gBigFont = CreateFontW(-k(19), 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, L"Segoe UI");
    WNDCLASSW c = {}; c.hInstance = I; c.hCursor = LoadCursor(0, IDC_ARROW);
    c.lpfnWndProc = mainProc; c.lpszClassName = L"DragTestMain"; c.hbrBackground = GetSysColorBrush(COLOR_WINDOW); RegisterClassW(&c);
    c.lpfnWndProc = boxProc; c.lpszClassName = L"DragTestBox"; RegisterClassW(&c);
    RECT r = {0, 0, k(700), k(600)}; AdjustWindowRect(&r, WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX, 0);
    gMain = CreateWindowW(L"DragTestMain", L"Drag Test", WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                          k(40), k(40), r.right - r.left, r.bottom - r.top, 0, 0, I, 0);
    auto child = [&](const wchar_t* cls, const wchar_t* t, DWORD g, int x, int y, int w, int h, int id) {
        HWND a = CreateWindowW(cls, t, WS_CHILD | WS_VISIBLE | g, k(x), k(y), k(w), k(h), gMain, (HMENU)(INT_PTR)id, I, 0);
        SendMessageW(a, WM_SETFONT, (WPARAM)gFont, 1); return a;
    };
    child(L"STATIC", INSTRUCTIONS, 0, 16, 12, 670, 190, 0);
    for (int i = 1; i <= 8; i++) child(L"BUTTON", (L"Step " + std::to_wstring(i)).c_str(), 0, 16 + (i - 1) * 84, 210, 80, 32, i);
    gList = child(L"LISTBOX", L"", WS_BORDER | WS_VSCROLL | LBS_NOINTEGRALHEIGHT, 16, 254, 668, 290, 0);
    child(L"BUTTON", L"Copy log", 0, 16, 554, 300, 34, 20);
    DWORD ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    gBox = CreateWindowExW(ex, L"DragTestBox", L"Drag Test Box", WS_POPUP, 0, 0, 10, 10, 0, 0, I, 0);
    gDecoy = CreateWindowExW(ex | WS_EX_LAYERED, L"DragTestBox", L"Drag Test Decoy", WS_POPUP, 0, 0, 10, 10, 0, 0, I, 0);
    SetLayeredWindowAttributes(gDecoy, 0, 1, LWA_ALPHA);     // almost invisible
    RegisterDragDrop(gBox, &gBoxTarget); RegisterDragDrop(gDecoy, &gDecoyTarget);
    writeLog(L"Program ready. Screen scale " + std::to_wstring(int(gScale * 100)) + L"%, number of screens " + std::to_wstring(GetSystemMetrics(SM_CMONITORS)));
    ShowWindow(gMain, SW_SHOWNORMAL); SetTimer(gMain, 1, 15, 0);
    MSG m; while (GetMessageW(&m, 0, 0, 0)) { TranslateMessage(&m); DispatchMessageW(&m); }
    RevokeDragDrop(gBox); RevokeDragDrop(gDecoy); OleUninitialize(); return 0;
}
