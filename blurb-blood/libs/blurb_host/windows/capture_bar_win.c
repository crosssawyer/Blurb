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
#include "win_internal.h"

// ---- Native Win32 High-DPI Region Capture & UI Mode Overlay + WIC PNG Encode/Decode ----
static _Atomic int g_pick_state = 0; // 0=idle, 1=open, 2=done, 3=cancelled
static _Atomic int g_pick_ui_mode = 0;
static double g_pick_rect[4] = {0, 0, 0, 0};
static int g_pick_dragging = 0;
static POINT g_pick_p0 = {0, 0}, g_pick_p1 = {0, 0};
static char g_pick_fg_app[128] = {0};

static float pick_dpi_scale(HWND hwnd) {
    UINT dpi = hwnd ? GetDpiForWindow(hwnd) : 96u;
    float s = dpi >= 48u ? (float)dpi / 96.0f : 1.0f;
    return s < 1.0f ? 1.0f : (s > 3.0f ? 3.0f : s);
}

static void pick_record_fg_app(void) {
    g_pick_fg_app[0] = '\0';
    uint8_t buf[128] = {0};
    uint64_t n = blurb_mac_frontmost_app_name(buf, sizeof(buf) - 1);
    if (n > 0) {
        memcpy(g_pick_fg_app, buf, (size_t)n);
        g_pick_fg_app[n] = '\0';
        if (_stricmp(g_pick_fg_app, "Blurb") == 0) g_pick_fg_app[0] = '\0';
    }
}

static LRESULT CALLBACK win_picker_proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    switch (msg) {
        case WM_ERASEBKGND:
            return 1;
        case WM_KEYDOWN:
            if (wp == VK_ESCAPE) {
                atomic_store(&g_pick_state, 3);
                DestroyWindow(hwnd);
                return 0;
            }
            break;
        case WM_RBUTTONUP:
            atomic_store(&g_pick_state, 3);
            DestroyWindow(hwnd);
            return 0;
        case WM_LBUTTONDOWN:
            g_pick_dragging = 1;
            GetCursorPos(&g_pick_p0);
            g_pick_p1 = g_pick_p0;
            SetCapture(hwnd);
            InvalidateRect(hwnd, NULL, FALSE);
            return 0;
        case WM_MOUSEMOVE:
            if (g_pick_dragging) {
                GetCursorPos(&g_pick_p1);
                InvalidateRect(hwnd, NULL, FALSE);
            }
            return 0;
        case WM_LBUTTONUP:
            if (g_pick_dragging) {
                g_pick_dragging = 0;
                ReleaseCapture();
                GetCursorPos(&g_pick_p1);
                int x0 = g_pick_p0.x < g_pick_p1.x ? g_pick_p0.x : g_pick_p1.x;
                int y0 = g_pick_p0.y < g_pick_p1.y ? g_pick_p0.y : g_pick_p1.y;
                int w = abs(g_pick_p1.x - g_pick_p0.x);
                int h = abs(g_pick_p1.y - g_pick_p0.y);
                if (w >= 8 && h >= 8) {
                    g_pick_rect[0] = (double)x0;
                    g_pick_rect[1] = (double)y0;
                    g_pick_rect[2] = (double)w;
                    g_pick_rect[3] = (double)h;
                    atomic_store(&g_pick_state, 2);
                } else {
                    atomic_store(&g_pick_state, 3);
                }
                DestroyWindow(hwnd);
            }
            return 0;
        case WM_PAINT: {
            PAINTSTRUCT ps = {0};
            HDC hdc = BeginPaint(hwnd, &ps);
            RECT rc = {0};
            GetClientRect(hwnd, &rc);
            int rw = rc.right - rc.left;
            int rh = rc.bottom - rc.top;
            HDC mem = CreateCompatibleDC(hdc);
            HBITMAP bmp = CreateCompatibleBitmap(hdc, rw > 0 ? rw : 1, rh > 0 ? rh : 1);
            HGDIOBJ oldB = SelectObject(mem, bmp);

            HBRUSH bg = CreateSolidBrush(RGB(10, 11, 16));
            FillRect(mem, &rc, bg);
            DeleteObject(bg);

            float sc = pick_dpi_scale(hwnd);
            int isUi = atomic_load(&g_pick_ui_mode);
            HFONT fnt = CreateFontW(-(int)(13.0f * sc), 0, 0, 0, FW_SEMIBOLD, FALSE, FALSE, FALSE,
                DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY,
                DEFAULT_PITCH | FF_SWISS, L"Segoe UI");
            HGDIOBJ oldF = SelectObject(mem, fnt);
            SetBkMode(mem, TRANSPARENT);

            // Top-center floating status pill
            int pw = (int)((isUi ? 370.0f : 290.0f) * sc);
            int ph = (int)(36.0f * sc);
            int px = (rw - pw) / 2;
            int py = (int)(22.0f * sc);
            HBRUSH pillB = CreateSolidBrush(RGB(18, 20, 28));
            HPEN pillP = CreatePen(PS_SOLID, 1, isUi ? RGB(206, 69, 89) : RGB(84, 88, 104));
            HGDIOBJ op = SelectObject(mem, pillP), ob = SelectObject(mem, pillB);
            RoundRect(mem, px, py, px + pw, py + ph, (int)(18.0f * sc), (int)(18.0f * sc));
            SelectObject(mem, ob); SelectObject(mem, op);
            DeleteObject(pillB); DeleteObject(pillP);

            HBRUSH dotB = CreateSolidBrush(isUi ? RGB(206, 69, 89) : RGB(52, 211, 153));
            HPEN nullP = CreatePen(PS_NULL, 0, 0);
            op = SelectObject(mem, nullP); ob = SelectObject(mem, dotB);
            int ds = (int)(8.0f * sc);
            int dx = px + (int)(14.0f * sc);
            int dy = py + (ph - ds) / 2;
            Ellipse(mem, dx, dy, dx + ds, dy + ds);
            SelectObject(mem, ob); SelectObject(mem, op);
            DeleteObject(dotB); DeleteObject(nullP);

            SetTextColor(mem, RGB(246, 247, 250));
            RECT pt = { dx + ds + (int)(10.0f * sc), py, px + pw - (int)(12.0f * sc), py + ph };
            const wchar_t *hint = isUi
                ? L"UI Mode  \x00B7  Drag element or region  \x00B7  Esc when done"
                : L"Drag to capture region  \x00B7  Esc to cancel";
            DrawTextW(mem, hint, -1, &pt, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

            if (g_pick_dragging) {
                POINT a = g_pick_p0, b = g_pick_p1;
                ScreenToClient(hwnd, &a);
                ScreenToClient(hwnd, &b);
                RECT sr = {
                    a.x < b.x ? a.x : b.x, a.y < b.y ? a.y : b.y,
                    a.x > b.x ? a.x : b.x, a.y > b.y ? a.y : b.y
                };
                HBRUSH selFill = CreateSolidBrush(RGB(44, 48, 64));
                FillRect(mem, &sr, selFill);
                DeleteObject(selFill);

                HPEN pen = CreatePen(PS_SOLID, (int)(2.0f * sc), RGB(206, 69, 89));
                op = SelectObject(mem, pen);
                ob = SelectObject(mem, GetStockObject(NULL_BRUSH));
                Rectangle(mem, sr.left, sr.top, sr.right, sr.bottom);
                SelectObject(mem, ob); SelectObject(mem, op);
                DeleteObject(pen);

                int sw = sr.right - sr.left, sh = sr.bottom - sr.top;
                if (sw >= 12 && sh >= 12) {
                    wchar_t dimTxt[48] = {0};
                    _snwprintf(dimTxt, 47, L"%d \x00D7 %d", sw, sh);
                    int bw = (int)(86.0f * sc), bh = (int)(24.0f * sc);
                    int bx = sr.left;
                    int by = sr.top - bh - (int)(6.0f * sc);
                    if (by < 4) by = sr.bottom + (int)(6.0f * sc);
                    HBRUSH db = CreateSolidBrush(RGB(14, 16, 22));
                    HPEN dp = CreatePen(PS_SOLID, 1, RGB(206, 69, 89));
                    op = SelectObject(mem, dp); ob = SelectObject(mem, db);
                    RoundRect(mem, bx, by, bx + bw, by + bh, (int)(8.0f * sc), (int)(8.0f * sc));
                    SelectObject(mem, ob); SelectObject(mem, op);
                    DeleteObject(db); DeleteObject(dp);
                    RECT dr = { bx, by, bx + bw, by + bh };
                    DrawTextW(mem, dimTxt, -1, &dr, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                }
            }

            SelectObject(mem, oldF);
            DeleteObject(fnt);
            BitBlt(hdc, 0, 0, rw, rh, mem, 0, 0, SRCCOPY);
            SelectObject(mem, oldB);
            DeleteObject(bmp);
            DeleteDC(mem);
            EndPaint(hwnd, &ps);
            return 0;
        }
        case WM_DESTROY:
            PostQuitMessage(0);
            return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

static DWORD WINAPI win_picker_thread(LPVOID param) {
    (void)param;
    WNDCLASSW wc = {0};
    wc.lpfnWndProc = win_picker_proc;
    wc.hInstance = GetModuleHandleW(NULL);
    wc.hCursor = LoadCursorW(NULL, IDC_CROSS);
    wc.lpszClassName = L"BlurbCaptureOverlay";
    RegisterClassW(&wc);
    int vx = GetSystemMetrics(SM_XVIRTUALSCREEN), vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
    int vw = GetSystemMetrics(SM_CXVIRTUALSCREEN), vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
    HWND hw = CreateWindowExW(WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TOOLWINDOW,
        wc.lpszClassName, L"", WS_POPUP, vx, vy, vw, vh, NULL, NULL, wc.hInstance, NULL);
    if (!hw) { atomic_store(&g_pick_state, 3); return 0; }
    SetLayeredWindowAttributes(hw, 0, 118, LWA_ALPHA);
    ShowWindow(hw, SW_SHOW);
    SetForegroundWindow(hw);
    MSG msg = {0};
    while (GetMessageW(&msg, NULL, 0, 0) > 0) {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    return 0;
}

static uint64_t win_open_picker_impl(int is_ui_mode) {
    if (atomic_load(&g_pick_state) == 1) return 1;
    pick_record_fg_app();
    atomic_store(&g_pick_ui_mode, is_ui_mode);
    atomic_store(&g_pick_state, 1);
    g_pick_dragging = 0;
    HANDLE ht = CreateThread(NULL, 0, win_picker_thread, NULL, 0, NULL);
    if (!ht) { atomic_store(&g_pick_state, 0); return 0; }
    CloseHandle(ht);
    return 1;
}

uint64_t blurb_mac_picker_open(void) { return win_open_picker_impl(0); }

uint64_t blurb_mac_picker_poll(uint64_t *out_display_id, uint64_t did_cap, double *out_rect, uint64_t rect_cap) {
    int st = atomic_load(&g_pick_state);
    if (st == 2) {
        if (out_display_id && did_cap >= 1) out_display_id[0] = 1;
        if (out_rect && rect_cap >= 4) {
            for (int i = 0; i < 4; i++) out_rect[i] = g_pick_rect[i];
        }
        atomic_store(&g_pick_state, 0);
        return 2;
    }
    if (st == 3) {
        atomic_store(&g_pick_state, 0);
        return 3;
    }
    return (uint64_t)st;
}

uint64_t blurb_mac_ui_picker_open(void) { return win_open_picker_impl(1); }

uint64_t blurb_mac_ui_picker_poll(
    uint64_t *out_display_id, uint64_t did_cap,
    double *out_rect, uint64_t rect_cap,
    uint8_t *out_meta, uint64_t meta_cap,
    uint64_t *out_meta_len, uint64_t len_cap
) {
    uint64_t st = blurb_mac_picker_poll(out_display_id, did_cap, out_rect, rect_cap);
    if (st == 2) {
        char m[200] = {0};
        int rw = (int)g_pick_rect[2], rh = (int)g_pick_rect[3];
        if (g_pick_fg_app[0]) _snprintf(m, sizeof(m) - 1, "%s · Region %dx%d", g_pick_fg_app, rw, rh);
        else _snprintf(m, sizeof(m) - 1, "Desktop · Region %dx%d", rw, rh);
        uint64_t n = (uint64_t)strlen(m);
        if (out_meta && meta_cap > 0) {
            if (n > meta_cap) n = meta_cap;
            memcpy(out_meta, m, (size_t)n);
        } else {
            n = 0;
        }
        if (out_meta_len && len_cap >= 1) out_meta_len[0] = n;
    }
    return st;
}

static int win_save_bgra_png(const uint8_t *bgra, UINT w, UINT h, const wchar_t *dstPath) {
    HRESULT hr = CoInitializeEx(NULL, COINIT_APARTMENTTHREADED);
    BOOL didInit = SUCCEEDED(hr);
    IWICImagingFactory *fac = NULL;
    IWICStream *stream = NULL;
    IWICBitmapEncoder *enc = NULL;
    IWICBitmapFrameEncode *frame = NULL;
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
                SUCCEEDED(IWICBitmapEncoder_Commit(enc))) {
                ok = 1;
            }
        }
    }
    if (frame) IWICBitmapFrameEncode_Release(frame);
    if (enc) IWICBitmapEncoder_Release(enc);
    if (stream) IWICStream_Release(stream);
    if (fac) IWICImagingFactory_Release(fac);
    if (didInit) CoUninitialize();
    return ok;
}

HBITMAP blurb_win_load_png(const char *utf8_path, int *out_w, int *out_h) {
    if (out_w) *out_w = 0;
    if (out_h) *out_h = 0;
    if (!utf8_path || !utf8_path[0]) return NULL;
    int wn = MultiByteToWideChar(CP_UTF8, 0, utf8_path, -1, NULL, 0);
    if (wn <= 1) return NULL;
    wchar_t *wpath = (wchar_t *)calloc((size_t)wn, sizeof(wchar_t));
    if (!wpath) return NULL;
    MultiByteToWideChar(CP_UTF8, 0, utf8_path, -1, wpath, wn);

    HRESULT hr = CoInitializeEx(NULL, COINIT_APARTMENTTHREADED);
    BOOL didInit = SUCCEEDED(hr);
    IWICImagingFactory *fac = NULL;
    IWICBitmapDecoder *dec = NULL;
    IWICBitmapFrameDecode *frame = NULL;
    IWICFormatConverter *conv = NULL;
    HBITMAP hbmp = NULL;

    if (SUCCEEDED(CoCreateInstance(&CLSID_WICImagingFactory, NULL, CLSCTX_INPROC_SERVER,
            &IID_IWICImagingFactory, (void **)&fac)) && fac) {
        if (SUCCEEDED(IWICImagingFactory_CreateDecoderFromFilename(fac, wpath, NULL, GENERIC_READ,
                WICDecodeMetadataCacheOnLoad, &dec)) &&
            SUCCEEDED(IWICBitmapDecoder_GetFrame(dec, 0, &frame)) &&
            SUCCEEDED(IWICImagingFactory_CreateFormatConverter(fac, &conv)) &&
            SUCCEEDED(IWICFormatConverter_Initialize(conv, (IWICBitmapSource *)frame,
                &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, NULL, 0.0, WICBitmapPaletteTypeCustom))) {
            UINT w = 0, h = 0;
            if (SUCCEEDED(IWICFormatConverter_GetSize(conv, &w, &h)) && w > 0 && h > 0 && w <= 8192 && h <= 8192) {
                BITMAPINFO bi = {0};
                bi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
                bi.bmiHeader.biWidth = (LONG)w;
                bi.bmiHeader.biHeight = -(LONG)h;
                bi.bmiHeader.biPlanes = 1;
                bi.bmiHeader.biBitCount = 32;
                bi.bmiHeader.biCompression = BI_RGB;
                void *bits = NULL;
                HDC sdc = GetDC(NULL);
                hbmp = CreateDIBSection(sdc, &bi, DIB_RGB_COLORS, &bits, NULL, 0);
                ReleaseDC(NULL, sdc);
                if (hbmp && bits) {
                    if (SUCCEEDED(IWICFormatConverter_CopyPixels(conv, NULL, w * 4u, w * h * 4u, (BYTE *)bits))) {
                        if (out_w) *out_w = (int)w;
                        if (out_h) *out_h = (int)h;
                    } else {
                        DeleteObject(hbmp);
                        hbmp = NULL;
                    }
                }
            }
        }
    }
    if (conv) IWICFormatConverter_Release(conv);
    if (frame) IWICBitmapFrameDecode_Release(frame);
    if (dec) IWICBitmapDecoder_Release(dec);
    if (fac) IWICImagingFactory_Release(fac);
    if (didInit) CoUninitialize();
    free(wpath);
    return hbmp;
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
    bi.bmiHeader.biWidth = iw;
    bi.bmiHeader.biHeight = -ih;
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi.bmiHeader.biCompression = BI_RGB;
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
    DeleteDC(memDC);
    ReleaseDC(NULL, scrDC);
    free(wpath);
    if (saved && out_wh && wh_cap >= 2) {
        out_wh[0] = (uint64_t)iw;
        out_wh[1] = (uint64_t)ih;
    }
    return saved ? 1 : 0;
}

void blurb_win_blend_rect(HDC hdc, RECT r, COLORREF col, BYTE alpha) {
    int w = r.right - r.left, h = r.bottom - r.top;
    if (w <= 0 || h <= 0) return;
    HDC tmp = CreateCompatibleDC(hdc);
    BITMAPINFO bi = {0};
    bi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    bi.bmiHeader.biWidth = 1; bi.bmiHeader.biHeight = -1;
    bi.bmiHeader.biPlanes = 1; bi.bmiHeader.biBitCount = 32; bi.bmiHeader.biCompression = BI_RGB;
    void *bits = NULL;
    HBITMAP px = CreateDIBSection(hdc, &bi, DIB_RGB_COLORS, &bits, NULL, 0);
    if (px && bits) {
        uint8_t *p = (uint8_t *)bits;
        p[0] = (uint8_t)((GetBValue(col) * alpha) / 255);
        p[1] = (uint8_t)((GetGValue(col) * alpha) / 255);
        p[2] = (uint8_t)((GetRValue(col) * alpha) / 255);
        p[3] = alpha;
        HGDIOBJ ob = SelectObject(tmp, px);
        BLENDFUNCTION bf = { AC_SRC_OVER, 0, 255, AC_SRC_ALPHA };
        AlphaBlend(hdc, r.left, r.top, w, h, tmp, 0, 0, 1, 1, bf);
        SelectObject(tmp, ob);
        DeleteObject(px);
    }
    DeleteDC(tmp);
}

void blurb_win_draw_bmp_fit(HDC hdc, HBITMAP bmp, int bw, int bh, RECT dst) {
    if (!bmp || bw <= 0 || bh <= 0) return;
    int dw = dst.right - dst.left, dh = dst.bottom - dst.top;
    if (dw <= 0 || dh <= 0) return;
    float s = (float)dw / (float)bw;
    float sy = (float)dh / (float)bh;
    if (sy < s) s = sy;
    int tw = (int)((float)bw * s + 0.5f);
    int th = (int)((float)bh * s + 0.5f);
    if (tw < 1) tw = 1;
    if (th < 1) th = 1;
    int tx = dst.left + (dw - tw) / 2;
    int ty = dst.top + (dh - th) / 2;
    HDC src = CreateCompatibleDC(hdc);
    HGDIOBJ ob = SelectObject(src, bmp);
    SetStretchBltMode(hdc, HALFTONE);
    SetBrushOrgEx(hdc, 0, 0, NULL);
    StretchBlt(hdc, tx, ty, tw, th, src, 0, 0, bw, bh, SRCCOPY);
    SelectObject(src, ob);
    DeleteDC(src);
}
