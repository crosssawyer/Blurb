#include <windows.h>
#include <dwmapi.h>
#include <objbase.h>
#include <wincodec.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "blurb_host.h"

#ifndef DWMWA_USE_IMMERSIVE_DARK_MODE
#define DWMWA_USE_IMMERSIVE_DARK_MODE 20
#endif
#ifndef DWMWA_WINDOW_CORNER_PREFERENCE
#define DWMWA_WINDOW_CORNER_PREFERENCE 33
#endif
#ifndef DWMWA_SYSTEMBACKDROP_TYPE
#define DWMWA_SYSTEMBACKDROP_TYPE 38
#endif
#ifndef DWMWCP_ROUND
#define DWMWCP_ROUND 2
#endif
#ifndef DWMSBT_NONE
#define DWMSBT_NONE 1
#endif
#ifndef DWMSBT_TRANSIENTWINDOW
#define DWMSBT_TRANSIENTWINDOW 3 // Windows 11 Obsidian Acrylic!
#endif

// ---- Native Win32 Interactive Region Capture Overlay + WIC PNG Export ----
static _Atomic int g_pick_state = 0; // 0=idle, 1=open, 2=done, 3=cancelled
static double g_pick_rect[4] = {0, 0, 0, 0};
static int g_pick_dragging = 0;
static POINT g_pick_p0 = {0, 0}, g_pick_p1 = {0, 0};

static LRESULT CALLBACK win_picker_proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    switch (msg) {
        case WM_KEYDOWN:
            if (wp == VK_ESCAPE) { atomic_store(&g_pick_state, 3); DestroyWindow(hwnd); return 0; }
            break;
        case WM_LBUTTONDOWN:
            g_pick_dragging = 1; GetCursorPos(&g_pick_p0); g_pick_p1 = g_pick_p0;
            SetCapture(hwnd); InvalidateRect(hwnd, NULL, TRUE); return 0;
        case WM_MOUSEMOVE:
            if (g_pick_dragging) { GetCursorPos(&g_pick_p1); InvalidateRect(hwnd, NULL, TRUE); }
            return 0;
        case WM_LBUTTONUP:
            if (g_pick_dragging) {
                g_pick_dragging = 0; ReleaseCapture(); GetCursorPos(&g_pick_p1);
                int x0 = g_pick_p0.x < g_pick_p1.x ? g_pick_p0.x : g_pick_p1.x;
                int y0 = g_pick_p0.y < g_pick_p1.y ? g_pick_p0.y : g_pick_p1.y;
                int w = abs(g_pick_p1.x - g_pick_p0.x), h = abs(g_pick_p1.y - g_pick_p0.y);
                if (w >= 8 && h >= 8) {
                    g_pick_rect[0] = (double)x0; g_pick_rect[1] = (double)y0;
                    g_pick_rect[2] = (double)w;  g_pick_rect[3] = (double)h;
                    atomic_store(&g_pick_state, 2);
                } else atomic_store(&g_pick_state, 3);
                DestroyWindow(hwnd);
            }
            return 0;
        case WM_PAINT: {
            PAINTSTRUCT ps = {0}; HDC hdc = BeginPaint(hwnd, &ps);
            RECT rc = {0}; GetClientRect(hwnd, &rc);
            HBRUSH bg = CreateSolidBrush(RGB(10, 11, 16));
            FillRect(hdc, &rc, bg); DeleteObject(bg);
            if (g_pick_dragging) {
                POINT a = g_pick_p0, b = g_pick_p1;
                ScreenToClient(hwnd, &a); ScreenToClient(hwnd, &b);
                RECT sr = { a.x < b.x ? a.x : b.x, a.y < b.y ? a.y : b.y,
                            a.x > b.x ? a.x : b.x, a.y > b.y ? a.y : b.y };
                HPEN pen = CreatePen(PS_SOLID, 2, RGB(206, 69, 89));
                HGDIOBJ oldP = SelectObject(hdc, pen), oldB = SelectObject(hdc, GetStockObject(NULL_BRUSH));
                Rectangle(hdc, sr.left, sr.top, sr.right, sr.bottom);
                SelectObject(hdc, oldB); SelectObject(hdc, oldP); DeleteObject(pen);
            }
            EndPaint(hwnd, &ps); return 0;
        }
        case WM_DESTROY: PostQuitMessage(0); return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

static DWORD WINAPI win_picker_thread(LPVOID param) {
    (void)param;
    WNDCLASSW wc = {0};
    wc.lpfnWndProc = win_picker_proc; wc.hInstance = GetModuleHandleW(NULL);
    wc.hCursor = LoadCursorW(NULL, IDC_CROSS); wc.lpszClassName = L"BlurbCaptureOverlay";
    RegisterClassW(&wc);
    int vx = GetSystemMetrics(SM_XVIRTUALSCREEN), vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
    int vw = GetSystemMetrics(SM_CXVIRTUALSCREEN), vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
    HWND hw = CreateWindowExW(WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TOOLWINDOW,
        wc.lpszClassName, L"", WS_POPUP, vx, vy, vw, vh, NULL, NULL, wc.hInstance, NULL);
    if (!hw) { atomic_store(&g_pick_state, 3); return 0; }
    SetLayeredWindowAttributes(hw, 0, 96, LWA_ALPHA);
    ShowWindow(hw, SW_SHOW); SetForegroundWindow(hw);
    MSG msg = {0};
    while (GetMessageW(&msg, NULL, 0, 0) > 0) { TranslateMessage(&msg); DispatchMessageW(&msg); }
    return 0;
}

uint64_t blurb_mac_picker_open(void) {
    if (atomic_load(&g_pick_state) == 1) return 1;
    atomic_store(&g_pick_state, 1); g_pick_dragging = 0;
    HANDLE ht = CreateThread(NULL, 0, win_picker_thread, NULL, 0, NULL);
    if (!ht) { atomic_store(&g_pick_state, 0); return 0; }
    CloseHandle(ht); return 1;
}

uint64_t blurb_mac_picker_poll(uint64_t *out_display_id, uint64_t did_cap, double *out_rect, uint64_t rect_cap) {
    int st = atomic_load(&g_pick_state);
    if (st == 2) {
        if (out_display_id && did_cap >= 1) out_display_id[0] = 1;
        if (out_rect && rect_cap >= 4) { for (int i = 0; i < 4; i++) out_rect[i] = g_pick_rect[i]; }
        atomic_store(&g_pick_state, 0); return 2;
    }
    if (st == 3) { atomic_store(&g_pick_state, 0); return 3; }
    return (uint64_t)st;
}

uint64_t blurb_mac_ui_picker_open(void) { return blurb_mac_picker_open(); }

uint64_t blurb_mac_ui_picker_poll(
    uint64_t *out_display_id, uint64_t did_cap,
    double *out_rect, uint64_t rect_cap,
    uint8_t *out_meta, uint64_t meta_cap,
    uint64_t *out_meta_len, uint64_t len_cap
) {
    uint64_t st = blurb_mac_picker_poll(out_display_id, did_cap, out_rect, rect_cap);
    if (st == 2) {
        const char *m = "UI Element";
        uint64_t n = strlen(m);
        if (out_meta && meta_cap > 0) { if (n > meta_cap) n = meta_cap; memcpy(out_meta, m, (size_t)n); }
        else n = 0;
        if (out_meta_len && len_cap >= 1) out_meta_len[0] = n;
    }
    return st;
}

static int win_save_bgra_png(const uint8_t *bgra, UINT w, UINT h, const wchar_t *dstPath) {
    HRESULT hr = CoInitializeEx(NULL, COINIT_APARTMENTTHREADED);
    BOOL didInit = SUCCEEDED(hr);
    IWICImagingFactory *fac = NULL; IWICStream *stream = NULL;
    IWICBitmapEncoder *enc = NULL; IWICBitmapFrameEncode *frame = NULL;
    int ok = 0;
    if (SUCCEEDED(CoCreateInstance(&CLSID_WICImagingFactory, NULL, CLSCTX_INPROC_SERVER,
            &IID_IWICImagingFactory, (void **)&fac)) && fac) {
        if (SUCCEEDED(IWICImagingFactory_CreateStream(fac, &stream)) &&
            SUCCEEDED(IWICStream_InitializeFromFilename(stream, dstPath, GENERIC_WRITE)) &&
            SUCCEEDED(IWICImagingFactory_CreateEncoder(fac, &GUID_ContainerFormatPng, NULL, &enc)) &&
            SUCCEEDED(IWICBitmapEncoder_Initialize(enc, (IStream *)stream, WICBitmapEncoderNoCache)) &&
            SUCCEEDED(IWICBitmapEncoder_CreateNewFrame(enc, &frame, NULL)) &&
            SUCCEEDED(IWICBitmapFrameEncode_Initialize(frame, NULL)) &&
            SUCCEEDED(IWICBitmapFrameEncode_SetSize(frame, w, h))) {
            WICPixelFormatGUID pf = GUID_WICPixelFormat32bppBGRA;
            if (SUCCEEDED(IWICBitmapFrameEncode_SetPixelFormat(frame, &pf)) &&
                SUCCEEDED(IWICBitmapFrameEncode_WritePixels(frame, h, w * 4u, w * h * 4u, (BYTE *)bgra)) &&
                SUCCEEDED(IWICBitmapFrameEncode_Commit(frame)) &&
                SUCCEEDED(IWICBitmapEncoder_Commit(enc))) ok = 1;
        }
    }
    if (frame) IWICBitmapFrameEncode_Release(frame);
    if (enc) IWICBitmapEncoder_Release(enc);
    if (stream) IWICStream_Release(stream);
    if (fac) IWICImagingFactory_Release(fac);
    if (didInit) CoUninitialize();
    return ok;
}

uint64_t blurb_mac_capture_rect_png(
    uint64_t display_id, double x, double y, double w, double h,
    const uint8_t *out_path, uint64_t out_len, uint64_t *out_wh, uint64_t wh_cap
) {
    (void)display_id;
    int ix = (int)x, iy = (int)y, iw = (int)w, ih = (int)h;
    if (iw <= 0 || ih <= 0 || !out_path || out_len == 0) return 0;
    int wn = MultiByteToWideChar(CP_UTF8, 0, (const char *)out_path, (int)out_len, NULL, 0);
    wchar_t *wpath = (wchar_t *)calloc((size_t)wn + 1, sizeof(wchar_t));
    if (!wpath) return 0;
    MultiByteToWideChar(CP_UTF8, 0, (const char *)out_path, (int)out_len, wpath, wn);

    HDC scrDC = GetDC(NULL), memDC = CreateCompatibleDC(scrDC);
    BITMAPINFO bi = {0};
    bi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    bi.bmiHeader.biWidth = iw; bi.bmiHeader.biHeight = -ih;
    bi.bmiHeader.biPlanes = 1; bi.bmiHeader.biBitCount = 32; bi.bmiHeader.biCompression = BI_RGB;
    void *bits = NULL;
    HBITMAP bmp = CreateDIBSection(scrDC, &bi, DIB_RGB_COLORS, &bits, NULL, 0);
    int saved = 0;
    if (bmp && bits) {
        HGDIOBJ old = SelectObject(memDC, bmp);
        BitBlt(memDC, 0, 0, iw, ih, scrDC, ix, iy, SRCCOPY | CAPTUREBLT);
        SelectObject(memDC, old);
        uint8_t *px = (uint8_t *)bits;
        size_t total = (size_t)iw * (size_t)ih;
        for (size_t i = 0; i < total; i++) px[i * 4 + 3] = 255;
        saved = win_save_bgra_png(px, (UINT)iw, (UINT)ih, wpath);
    }
    if (bmp) DeleteObject(bmp);
    DeleteDC(memDC); ReleaseDC(NULL, scrDC); free(wpath);
    if (saved && out_wh && wh_cap >= 2) { out_wh[0] = (uint64_t)iw; out_wh[1] = (uint64_t)ih; }
    return saved ? 1 : 0;
}

// ---- Windows 11 Obsidian Acrylic Floating Stack + Sculpted Obsidian Island HUD ----
#define WIN_BAR_CAP 16
#define WIN_BURST_MAX 6
typedef struct { uint64_t act, iid; uint32_t len; char txt[1024]; } WinBarEv;
static WinBarEv g_wbar_ring[WIN_BAR_CAP];
static uint32_t g_wbar_h = 0, g_wbar_t = 0, g_wbar_n = 0;
static SRWLOCK g_wbar_lock = SRWLOCK_INIT;
static HWND g_hud_hwnd = NULL;
static uint64_t g_hud_iid = 0, g_hud_sc = 1, g_hud_si = 0, g_hud_dock = 4;
static uint32_t g_hud_accent = 0xCE4559u;
static int g_hud_is_stack = 1, g_hud_pinned = 0, g_hud_light = 0, g_hud_tray_open = 0;
static uint64_t g_burst_ids[WIN_BURST_MAX] = {0};
static uint64_t g_burst_pins[WIN_BURST_MAX] = {0};
static uint64_t g_burst_count = 0;

static void win_bar_push(uint64_t act, uint64_t iid, const char *txt) {
    AcquireSRWLockExclusive(&g_wbar_lock);
    if (g_wbar_n >= WIN_BAR_CAP) { g_wbar_h = (g_wbar_h + 1u) % WIN_BAR_CAP; g_wbar_n--; }
    WinBarEv *e = &g_wbar_ring[g_wbar_t];
    e->act = act; e->iid = iid; e->len = 0;
    if (txt && txt[0]) {
        size_t n = strlen(txt);
        if (n >= sizeof(e->txt)) n = sizeof(e->txt) - 1;
        memcpy(e->txt, txt, n); e->txt[n] = '\0'; e->len = (uint32_t)n;
    }
    g_wbar_t = (g_wbar_t + 1u) % WIN_BAR_CAP; g_wbar_n++;
    ReleaseSRWLockExclusive(&g_wbar_lock);
}

static void win_apply_backdrop(HWND hw, int acrylic, int light) {
    BOOL dark = light ? FALSE : TRUE;
    DWORD corner = DWMWCP_ROUND;
    DWORD backdrop = acrylic ? DWMSBT_TRANSIENTWINDOW : DWMSBT_NONE;
    DwmSetWindowAttribute(hw, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark, sizeof(dark));
    DwmSetWindowAttribute(hw, DWMWA_WINDOW_CORNER_PREFERENCE, &corner, sizeof(corner));
    DwmSetWindowAttribute(hw, DWMWA_SYSTEMBACKDROP_TYPE, &backdrop, sizeof(backdrop));
}

static LRESULT CALLBACK win_hud_proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    switch (msg) {
        case WM_TIMER:
            if (!g_hud_pinned && !g_hud_tray_open) {
                KillTimer(hwnd, 1); ShowWindow(hwnd, SW_HIDE); win_bar_push(8, g_hud_iid, NULL);
            }
            return 0;
        case WM_MOUSEWHEEL: {
            if (g_hud_sc > 1) {
                int delta = GET_WHEEL_DELTA_WPARAM(wp);
                win_bar_push(delta < 0 ? 5 : 13, g_hud_iid, NULL);
            }
            return 0;
        }
        case WM_KEYDOWN:
            if (wp == VK_ESCAPE) {
                if (g_hud_tray_open) { g_hud_tray_open = 0; InvalidateRect(hwnd, NULL, TRUE); }
                else { ShowWindow(hwnd, SW_HIDE); win_bar_push(8, g_hud_iid, NULL); }
                return 0;
            }
            if (wp == VK_LEFT && g_hud_sc > 1) { win_bar_push(13, g_hud_iid, NULL); return 0; }
            if ((wp == VK_RIGHT || wp == VK_SPACE || wp == VK_TAB) && g_hud_sc > 1) { win_bar_push(5, g_hud_iid, NULL); return 0; }
            if (wp == 'E' && g_hud_sc > 1) { g_hud_tray_open = !g_hud_tray_open; InvalidateRect(hwnd, NULL, TRUE); return 0; }
            if (wp == VK_BACK) { win_bar_push(g_hud_sc > 1 ? 10 : 8, g_hud_iid, NULL); return 0; }
            if (wp == 'T') { win_bar_push(2, g_hud_iid, NULL); return 0; }
            if (wp == 'C') { win_bar_push(4, g_hud_iid, NULL); return 0; }
            if (wp == 'G') { win_bar_push(14, g_hud_iid, NULL); return 0; }
            if (wp == 'U') { ShowWindow(hwnd, SW_HIDE); win_bar_push(15, g_hud_iid, NULL); return 0; }
            if (wp == 'A') { win_bar_push(3, g_hud_iid, NULL); ShowWindow(hwnd, SW_HIDE); return 0; }
            if (wp == 'P') { g_hud_pinned = !g_hud_pinned; if (g_hud_pinned) KillTimer(hwnd, 1); win_bar_push(6, g_hud_iid, NULL); InvalidateRect(hwnd, NULL, TRUE); return 0; }
            break;
        case WM_LBUTTONUP: {
            RECT rc = {0}; GetClientRect(hwnd, &rc);
            int mx = (int)(short)LOWORD(lp);
            int w = rc.right - rc.left;
            if (mx >= w - 34) { // Smart Close (pop active card if burst > 1, else dismiss)
                if (g_hud_sc > 1) win_bar_push(10, g_hud_iid, NULL);
                else { ShowWindow(hwnd, SW_HIDE); win_bar_push(8, g_hud_iid, NULL); }
            } else if (mx >= w - 68) { // Pin toggle
                g_hud_pinned = !g_hud_pinned; if (g_hud_pinned) KillTimer(hwnd, 1);
                win_bar_push(6, g_hud_iid, NULL); InvalidateRect(hwnd, NULL, TRUE);
            } else if (g_hud_sc > 1 && mx >= w - 124) { // Burst cycle / tray
                win_bar_push(5, g_hud_iid, NULL);
            } else {
                win_bar_push(4, g_hud_iid, NULL);
            }
            return 0;
        }
        case WM_PAINT: {
            PAINTSTRUCT ps = {0}; HDC hdc = BeginPaint(hwnd, &ps);
            RECT rc = {0}; GetClientRect(hwnd, &rc);
            COLORREF bgCol = g_hud_light ? RGB(246, 246, 250) : (g_hud_is_stack ? RGB(18, 20, 26) : RGB(6, 6, 9));
            COLORREF fgCol = g_hud_light ? RGB(18, 20, 26) : RGB(246, 247, 250);
            COLORREF accCol = RGB((g_hud_accent >> 16) & 0xFF, (g_hud_accent >> 8) & 0xFF, g_hud_accent & 0xFF);
            HBRUSH bg = CreateSolidBrush(bgCol);
            FillRect(hdc, &rc, bg); DeleteObject(bg);
            // Crisp specular top catchlight + perimeter rim matching macOS Notch/Island aesthetic!
            HPEN rim = CreatePen(PS_SOLID, 1, g_hud_light ? RGB(205, 208, 218) : RGB(56, 58, 68));
            HGDIOBJ oldP = SelectObject(hdc, rim), oldB = SelectObject(hdc, GetStockObject(NULL_BRUSH));
            Rectangle(hdc, rc.left, rc.top, rc.right, rc.bottom);
            SelectObject(hdc, oldB); SelectObject(hdc, oldP); DeleteObject(rim);

            // Emerald live status beacon (or Garnet when pinned in stack)
            HBRUSH dotB = CreateSolidBrush(g_hud_pinned ? accCol : RGB(52, 211, 153));
            HGDIOBJ od = SelectObject(hdc, dotB);
            Ellipse(hdc, 14, (rc.bottom - 8) / 2, 22, (rc.bottom + 8) / 2);
            SelectObject(hdc, od); DeleteObject(dotB);

            SetBkMode(hdc, TRANSPARENT); SetTextColor(hdc, fgCol);
            wchar_t line[160] = {0};
            if (g_hud_sc > 1) {
                _snwprintf(line, 159, L"Copied  (%llu/%llu)  %ls   [T] To-Do   [A] Blur   [%ls]   [x]",
                    (unsigned long long)(g_hud_si + 1), (unsigned long long)g_hud_sc,
                    g_hud_pinned ? L"Pinned" : L"Burst", g_hud_pinned ? L"Unpin" : L"Pin");
            } else {
                _snwprintf(line, 159, L"Copied   [T] To-Do   [A] Blur   [%ls]   [x]",
                    g_hud_pinned ? L"Pinned" : L"Pin");
            }
            RECT tr = rc; tr.left += 30; tr.right -= 12;
            DrawTextW(hdc, line, -1, &tr, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            EndPaint(hwnd, &ps); return 0;
        }
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

static void win_show_hud_window(uint64_t iid, uint64_t auto_hide_secs, int is_stack, uint64_t dock, uint64_t sc, uint64_t si, uint32_t acc, uint64_t flags) {
    g_hud_iid = iid; g_hud_is_stack = is_stack; g_hud_dock = dock;
    g_hud_sc = sc > 0 ? sc : 1; g_hud_si = si;
    g_hud_accent = acc ? acc : 0xCE4559u;
    g_hud_light = (flags & 1ULL) != 0;
    g_hud_pinned = (flags & 16ULL) != 0;
    if (!g_hud_hwnd) {
        WNDCLASSW wc = {0};
        wc.lpfnWndProc = win_hud_proc; wc.hInstance = GetModuleHandleW(NULL);
        wc.lpszClassName = L"BlurbWinHud";
        RegisterClassW(&wc);
        g_hud_hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, wc.lpszClassName, L"Blurb",
            WS_POPUP, 0, 0, 420, 52, NULL, NULL, wc.hInstance, NULL);
    }
    if (!g_hud_hwnd) return;
    // Floating Stack -> Windows 11 Obsidian Acrylic; Floating HUD -> Sculpted Obsidian Island!
    win_apply_backdrop(g_hud_hwnd, is_stack ? 1 : 0, g_hud_light);
    RECT wa = {0}; SystemParametersInfoW(SPI_GETWORKAREA, 0, &wa, 0);
    int w = is_stack ? 336 : ((flags & 2ULL) ? 310 : 448);
    int h = is_stack ? 56 : ((flags & 2ULL) ? 40 : 54);
    int x = wa.left + (wa.right - wa.left - w) / 2;
    int y = wa.bottom - h - 18;
    if (is_stack) {
        if (dock == 0 || dock == 3) x = wa.left + 18;
        else if (dock == 2 || dock == 4) x = wa.right - w - 18;
        y = (dock < 3) ? (wa.top + 14) : (wa.bottom - h - 18);
    } else if (dock == 1 || dock == 2) {
        y = wa.top + 12;
    }
    SetWindowPos(g_hud_hwnd, HWND_TOPMOST, x, y, w, h, SWP_SHOWWINDOW | SWP_NOACTIVATE);
    InvalidateRect(g_hud_hwnd, NULL, TRUE);
    KillTimer(g_hud_hwnd, 1);
    if (auto_hide_secs > 0 && !g_hud_pinned) SetTimer(g_hud_hwnd, 1, (UINT)(auto_hide_secs * 1000ULL), NULL);
}

uint64_t blurb_mac_stack_set_burst(
    const uint64_t *item_ids, uint64_t count,
    const uint64_t *pinned_flags, uint64_t pinned_cap,
    const uint8_t *paths_nl, uint64_t paths_len
) {
    (void)paths_nl; (void)paths_len;
    uint64_t n = count > WIN_BURST_MAX ? WIN_BURST_MAX : count;
    g_burst_count = n;
    for (uint64_t i = 0; i < n; i++) {
        g_burst_ids[i] = item_ids ? item_ids[i] : 0;
        g_burst_pins[i] = (pinned_flags && i < pinned_cap) ? pinned_flags[i] : 0;
    }
    if (g_hud_hwnd) InvalidateRect(g_hud_hwnd, NULL, TRUE);
    return 1;
}

uint64_t blurb_mac_bar_show(
    uint64_t item_id, const uint8_t *png_path, uint64_t png_len,
    const uint8_t *dims, uint64_t dims_len, const uint8_t *src_app, uint64_t src_len,
    uint64_t pos_mode, uint64_t auto_hide_secs, uint64_t stack_count, uint64_t stack_idx,
    uint64_t accent_hex, uint64_t light_glass
) {
    (void)png_path; (void)png_len; (void)dims; (void)dims_len; (void)src_app; (void)src_len;
    win_show_hud_window(item_id, auto_hide_secs, 0, pos_mode, stack_count, stack_idx, (uint32_t)accent_hex, light_glass);
    return 1;
}

uint64_t blurb_mac_bar_show_toast(const uint8_t *msg, uint64_t msg_len, uint64_t is_agent, uint64_t pos_mode, uint64_t accent_hex, uint64_t light_glass) {
    (void)msg; (void)msg_len; (void)is_agent;
    win_show_hud_window(0, 3, 0, pos_mode, 1, 0, (uint32_t)accent_hex, light_glass);
    return 1;
}

uint64_t blurb_mac_bar_open_note(uint64_t item_id, uint64_t pos_mode, uint64_t accent_hex, uint64_t light_glass) {
    (void)pos_mode; (void)accent_hex; (void)light_glass;
    win_bar_push(7, item_id, NULL); return 1;
}

uint64_t blurb_mac_bar_hide(void) {
    if (g_hud_hwnd) { KillTimer(g_hud_hwnd, 1); ShowWindow(g_hud_hwnd, SW_HIDE); }
    return 1;
}

uint64_t blurb_mac_bar_poll(uint64_t *out_item_id, uint64_t id_cap, uint8_t *out_text, uint64_t text_cap, uint64_t *out_text_len, uint64_t len_cap) {
    AcquireSRWLockExclusive(&g_wbar_lock);
    if (g_wbar_n == 0) { ReleaseSRWLockExclusive(&g_wbar_lock); return 0; }
    WinBarEv ev = g_wbar_ring[g_wbar_h];
    g_wbar_h = (g_wbar_h + 1u) % WIN_BAR_CAP; g_wbar_n--;
    ReleaseSRWLockExclusive(&g_wbar_lock);
    if (out_item_id && id_cap >= 1) out_item_id[0] = ev.iid;
    uint64_t n = ev.len;
    if (out_text && text_cap > 0 && n > 0) { if (n > text_cap) n = text_cap; memcpy(out_text, ev.txt, (size_t)n); }
    else n = 0;
    if (out_text_len && len_cap >= 1) out_text_len[0] = n;
    return ev.act;
}

uint64_t blurb_mac_bar_snapshot(const uint8_t *out_png, uint64_t out_len, uint64_t light_glass) {
    (void)out_png; (void)out_len; (void)light_glass; return 0;
}

uint64_t blurb_mac_stack_show(
    uint64_t item_id, const uint8_t *png_path, uint64_t png_len,
    uint64_t dock_idx, uint64_t auto_hide_secs, uint64_t stack_count, uint64_t stack_idx,
    uint64_t accent_hex, uint64_t light_glass
) {
    (void)png_path; (void)png_len;
    win_show_hud_window(item_id, auto_hide_secs, 1, dock_idx, stack_count, stack_idx, (uint32_t)accent_hex, light_glass);
    return 1;
}

uint64_t blurb_mac_stack_hide(void) { return blurb_mac_bar_hide(); }
uint64_t blurb_mac_stack_snapshot(const uint8_t *out_png, uint64_t out_len, uint64_t light_glass) {
    (void)out_png; (void)out_len; (void)light_glass; return 0;
}
