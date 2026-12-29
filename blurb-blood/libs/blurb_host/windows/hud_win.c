#include <windows.h>
#include <dwmapi.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "blurb_host.h"
#include "win_internal.h"

// ---- Native Windows 11 Obsidian Acrylic Floating Stack, Sculpted Island HUD, Inline Note & Toast ----
#define WIN_BAR_CAP 16
#define WIN_BURST_MAX 6
#define WIN_MAX_BTNS 24
#define NOTE_EDIT_ID 4001

typedef enum {
    HUD_MODE_STACK = 0,
    HUD_MODE_ISLAND = 1,
    HUD_MODE_NOTE = 2,
    HUD_MODE_TOAST = 3
} WinHudMode;

typedef struct { uint64_t act, iid; uint32_t len; char txt[1024]; } WinBarEv;
typedef struct {
    RECT rc;
    int kind; // 1=Copy, 2=Note, 3=Todo, 4=Blur, 5=Agent, 6=Pin, 7=Close, 8=Prev, 9=Next, 10=Tray, 11=Pick, 12=Clear, 13=Dock0..4, 14=Burst0..5, 15=SaveNote
    uint64_t arg;
    int primary;
    int active;
    wchar_t label[32];
} HudBtn;

static WinBarEv g_wbar_ring[WIN_BAR_CAP];
static uint32_t g_wbar_h = 0, g_wbar_t = 0, g_wbar_n = 0;
static SRWLOCK g_wbar_lock = SRWLOCK_INIT;

static HWND g_hud_hwnd = NULL;
static HWND g_note_edit = NULL;
static WNDPROC g_orig_edit_proc = NULL;
static HBRUSH g_edit_bg_brush = NULL;
static HFONT g_fnt_reg = NULL, g_fnt_semi = NULL, g_fnt_small = NULL;
static float g_fnt_scale = 0.0f;

static WinHudMode g_mode = HUD_MODE_STACK;
static uint64_t g_hud_iid = 0, g_hud_sc = 1, g_hud_si = 0, g_hud_dock = 4;
static uint64_t g_auto_hide_secs = 5;
static uint32_t g_hud_accent = 0xCE4559u;
static int g_hud_pinned = 0, g_hud_light = 0, g_hud_compact = 0, g_hud_tray_open = 0;
static int g_hud_hovered = 0, g_hover_btn = -1, g_toast_agent = 0;

static char g_cur_png_path[512] = {0};
static HBITMAP g_preview_bmp = NULL;
static int g_preview_w = 0, g_preview_h = 0;
static wchar_t g_dims_w[64] = {0};
static wchar_t g_src_w[96] = {0};
static wchar_t g_toast_w[256] = {0};

static uint64_t g_burst_ids[WIN_BURST_MAX] = {0};
static uint64_t g_burst_pins[WIN_BURST_MAX] = {0};
static char g_burst_paths[WIN_BURST_MAX][512] = {{0}};
static HBITMAP g_burst_bmps[WIN_BURST_MAX] = {0};
static int g_burst_w[WIN_BURST_MAX] = {0}, g_burst_h[WIN_BURST_MAX] = {0};
static uint64_t g_burst_count = 0;

static HudBtn g_btns[WIN_MAX_BTNS];
static int g_btn_count = 0;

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

static float hud_scale(HWND hw) {
    UINT dpi = hw ? GetDpiForWindow(hw) : 96u;
    float s = dpi >= 48u ? (float)dpi / 96.0f : 1.0f;
    return s < 1.0f ? 1.0f : (s > 3.0f ? 3.0f : s);
}

static int S(float sc, float px) { return (int)(px * sc + 0.5f); }

static void hud_ensure_fonts(float sc) {
    if (g_fnt_reg && g_fnt_scale == sc) return;
    if (g_fnt_reg) DeleteObject(g_fnt_reg);
    if (g_fnt_semi) DeleteObject(g_fnt_semi);
    if (g_fnt_small) DeleteObject(g_fnt_small);
    g_fnt_reg = CreateFontW(-S(sc, 13.0f), 0, 0, 0, FW_NORMAL, FALSE, FALSE, FALSE,
        DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH | FF_SWISS, L"Segoe UI");
    g_fnt_semi = CreateFontW(-S(sc, 13.0f), 0, 0, 0, FW_SEMIBOLD, FALSE, FALSE, FALSE,
        DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH | FF_SWISS, L"Segoe UI");
    g_fnt_small = CreateFontW(-S(sc, 11.5f), 0, 0, 0, FW_SEMIBOLD, FALSE, FALSE, FALSE,
        DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH | FF_SWISS, L"Segoe UI");
    g_fnt_scale = sc;
}

static COLORREF acc_color(void) {
    return RGB((g_hud_accent >> 16) & 0xFF, (g_hud_accent >> 8) & 0xFF, g_hud_accent & 0xFF);
}

static void win_apply_backdrop(HWND hw, int acrylic, int light) {
    BOOL dark = light ? FALSE : TRUE;
    DWORD corner = DWMWCP_ROUND;
    DWORD backdrop = acrylic ? DWMSBT_TRANSIENTWINDOW : DWMSBT_NONE;
    COLORREF border = light ? RGB(204, 208, 218) : RGB(52, 56, 68);
    DwmSetWindowAttribute(hw, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark, sizeof(dark));
    DwmSetWindowAttribute(hw, DWMWA_WINDOW_CORNER_PREFERENCE, &corner, sizeof(corner));
    DwmSetWindowAttribute(hw, DWMWA_SYSTEMBACKDROP_TYPE, &backdrop, sizeof(backdrop));
    DwmSetWindowAttribute(hw, DWMWA_BORDER_COLOR, &border, sizeof(border));
}

static void hud_draw_dot(HDC hdc, int x, int y, int d, COLORREF col) {
    HBRUSH br = CreateSolidBrush(col);
    HPEN np = CreatePen(PS_NULL, 0, 0);
    HGDIOBJ ob = SelectObject(hdc, br), op = SelectObject(hdc, np);
    Ellipse(hdc, x, y, x + d, y + d);
    SelectObject(hdc, ob); SelectObject(hdc, op);
    DeleteObject(br); DeleteObject(np);
}

static void hud_add_btn(RECT rc, int kind, uint64_t arg, int primary, int active, const wchar_t *lbl) {
    if (g_btn_count >= WIN_MAX_BTNS) return;
    HudBtn *b = &g_btns[g_btn_count++];
    b->rc = rc; b->kind = kind; b->arg = arg; b->primary = primary; b->active = active;
    wcsncpy(b->label, lbl ? lbl : L"", 31); b->label[31] = L'\0';
}

static void hud_draw_pill_btn(HDC hdc, const HudBtn *b, int hovered, float sc) {
    COLORREF fill = g_hud_light ? RGB(236, 238, 244) : RGB(28, 31, 40);
    COLORREF rim = g_hud_light ? RGB(196, 200, 212) : RGB(62, 66, 80);
    COLORREF fg = g_hud_light ? RGB(24, 26, 32) : RGB(238, 240, 246);
    if (b->primary || b->active) {
        fill = acc_color();
        rim = acc_color();
        fg = RGB(255, 255, 255);
    } else if (hovered) {
        fill = g_hud_light ? RGB(222, 226, 236) : RGB(46, 50, 64);
        rim = g_hud_light ? RGB(166, 172, 188) : RGB(94, 100, 120);
    }
    HBRUSH br = CreateSolidBrush(fill);
    HPEN pn = CreatePen(PS_SOLID, 1, rim);
    HGDIOBJ ob = SelectObject(hdc, br), op = SelectObject(hdc, pn);
    int rad = S(sc, 8.0f);
    RoundRect(hdc, b->rc.left, b->rc.top, b->rc.right, b->rc.bottom, rad, rad);
    SelectObject(hdc, ob); SelectObject(hdc, op);
    DeleteObject(br); DeleteObject(pn);
    SetTextColor(hdc, fg);
    HGDIOBJ of = SelectObject(hdc, g_fnt_small);
    RECT tr = b->rc;
    DrawTextW(hdc, b->label, -1, &tr, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    SelectObject(hdc, of);
}

static void hud_reset_timer(HWND hw) {
    KillTimer(hw, 1);
    if (g_mode == HUD_MODE_NOTE) return;
    if (g_auto_hide_secs > 0 && !g_hud_pinned && !g_hud_tray_open && !g_hud_hovered) {
        SetTimer(hw, 1, (UINT)(g_auto_hide_secs * 1000ULL), NULL);
    }
}

static void hud_layout_window(HWND hw, int activate) {
    float sc = hud_scale(hw);
    int w_pt = 264, h_pt = 190;
    if (g_mode == HUD_MODE_STACK) {
        w_pt = 276;
        h_pt = g_hud_tray_open ? 286 : 196;
    } else if (g_mode == HUD_MODE_ISLAND) {
        w_pt = g_hud_compact ? 364 : 512;
        h_pt = g_hud_compact ? 50 : 68;
    } else if (g_mode == HUD_MODE_NOTE) {
        w_pt = 468; h_pt = 56;
    } else {
        w_pt = 360; h_pt = 46;
    }
    int w = S(sc, (float)w_pt), h = S(sc, (float)h_pt);
    RECT wa = {0};
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &wa, 0);
    int m = S(sc, 16.0f);
    int x = wa.left + (wa.right - wa.left - w) / 2;
    int y = wa.bottom - h - m;
    if (g_mode == HUD_MODE_STACK) {
        if (g_hud_dock == 0 || g_hud_dock == 3) x = wa.left + m;
        else if (g_hud_dock == 2 || g_hud_dock == 4) x = wa.right - w - m;
        y = (g_hud_dock < 3) ? (wa.top + m) : (wa.bottom - h - m);
    } else if (g_hud_dock == 1 || g_hud_dock == 2) {
        y = wa.top + m;
    }

    if (g_note_edit) {
        if (g_mode == HUD_MODE_NOTE) {
            int pad = S(sc, 12.0f), saveW = S(sc, 66.0f), xW = S(sc, 28.0f), eh = S(sc, 28.0f);
            MoveWindow(g_note_edit, pad, (h - eh) / 2, w - pad * 2 - saveW - xW - S(sc, 16.0f), eh, TRUE);
            SendMessageW(g_note_edit, WM_SETFONT, (WPARAM)g_fnt_reg, TRUE);
            ShowWindow(g_note_edit, SW_SHOW);
        } else {
            ShowWindow(g_note_edit, SW_HIDE);
        }
    }
    UINT fl = SWP_SHOWWINDOW | (activate ? 0 : SWP_NOACTIVATE);
    SetWindowPos(hw, HWND_TOPMOST, x, y, w, h, fl);
    if (activate && g_note_edit && g_mode == HUD_MODE_NOTE) {
        SetForegroundWindow(hw);
        SetFocus(g_note_edit);
    }
    InvalidateRect(hw, NULL, FALSE);
}

static void hud_submit_note(HWND hw) {
    if (!g_note_edit) return;
    wchar_t wbuf[512] = {0};
    GetWindowTextW(g_note_edit, wbuf, 511);
    char u8[1024] = {0};
    WideCharToMultiByte(CP_UTF8, 0, wbuf, -1, u8, sizeof(u8) - 1, NULL, NULL);
    SetWindowTextW(g_note_edit, L"");
    ShowWindow(g_note_edit, SW_HIDE);
    ShowWindow(hw, SW_HIDE);
    g_mode = HUD_MODE_STACK;
    win_bar_push(1, g_hud_iid, u8);
}

static LRESULT CALLBACK note_edit_subproc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    if (msg == WM_KEYDOWN) {
        if (wp == VK_RETURN) { hud_submit_note(GetParent(hwnd)); return 0; }
        if (wp == VK_ESCAPE) {
            ShowWindow(hwnd, SW_HIDE);
            ShowWindow(GetParent(hwnd), SW_HIDE);
            win_bar_push(8, g_hud_iid, NULL);
            return 0;
        }
    }
    return CallWindowProcW(g_orig_edit_proc, hwnd, msg, wp, lp);
}

static void hud_open_inline_note(HWND hw) {
    g_mode = HUD_MODE_NOTE;
    g_hud_tray_open = 0;
    KillTimer(hw, 1);
    float sc = hud_scale(hw);
    hud_ensure_fonts(sc);
    if (!g_note_edit) {
        g_note_edit = CreateWindowExW(0, L"EDIT", L"", WS_CHILD | ES_AUTOHSCROLL,
            12, 12, 300, 28, hw, (HMENU)(INT_PTR)NOTE_EDIT_ID, GetModuleHandleW(NULL), NULL);
        if (g_note_edit) {
            g_orig_edit_proc = (WNDPROC)SetWindowLongPtrW(g_note_edit, GWLP_WNDPROC, (LONG_PTR)note_edit_subproc);
        }
    }
    if (g_note_edit) SetWindowTextW(g_note_edit, L"");
    win_apply_backdrop(hw, 0, g_hud_light);
    hud_layout_window(hw, 1);
}

static void hud_paint_stack(HDC hdc, RECT rc, float sc) {
    int rw = rc.right - rc.left, rh = rc.bottom - rc.top;
    int trayH = g_hud_tray_open ? S(sc, 90.0f) : 0;
    int cardH = rh - trayH;
    int pad = S(sc, 8.0f);

    // Full-bleed preview area with dark well
    RECT prevR = { pad, pad, rw - pad, cardH - pad };
    HBRUSH well = CreateSolidBrush(g_hud_light ? RGB(230, 232, 238) : RGB(10, 11, 16));
    FillRect(hdc, &prevR, well);
    DeleteObject(well);
    if (g_preview_bmp) {
        blurb_win_draw_bmp_fit(hdc, g_preview_bmp, g_preview_w, g_preview_h, prevR);
    } else {
        SetTextColor(hdc, g_hud_light ? RGB(100, 104, 118) : RGB(150, 156, 174));
        HGDIOBJ of = SelectObject(hdc, g_fnt_reg);
        DrawTextW(hdc, L"Screenshot Ready", -1, &prevR, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SelectObject(hdc, of);
    }

    // Translucent top overlay strip
    RECT topStrip = { prevR.left, prevR.top, prevR.right, prevR.top + S(sc, 32.0f) };
    blurb_win_blend_rect(hdc, topStrip, g_hud_light ? RGB(248, 248, 252) : RGB(8, 9, 14), 208);

    int by = topStrip.top + S(sc, 4.0f), bh = S(sc, 24.0f);
    int lx = topStrip.left + S(sc, 6.0f);
    if (g_hud_sc > 1) {
        RECT rPrev = { lx, by, lx + S(sc, 22.0f), by + bh };
        hud_add_btn(rPrev, 8, 0, 0, 0, L"\x2039");
        lx = rPrev.right + S(sc, 3.0f);
        wchar_t cnt[24] = {0};
        _snwprintf(cnt, 23, L"%llu/%llu", (unsigned long long)(g_hud_si + 1), (unsigned long long)g_hud_sc);
        RECT rCnt = { lx, by, lx + S(sc, 44.0f), by + bh };
        hud_add_btn(rCnt, 10, 0, 0, g_hud_tray_open, cnt);
        lx = rCnt.right + S(sc, 3.0f);
        RECT rNext = { lx, by, lx + S(sc, 22.0f), by + bh };
        hud_add_btn(rNext, 9, 0, 0, 0, L"\x203A");
    } else {
        int ds = S(sc, 7.0f);
        hud_draw_dot(hdc, lx + 2, topStrip.top + (S(sc, 32.0f) - ds) / 2, ds, g_hud_pinned ? acc_color() : RGB(52, 211, 153));
        SetTextColor(hdc, g_hud_light ? RGB(20, 22, 28) : RGB(240, 242, 248));
        HGDIOBJ of = SelectObject(hdc, g_fnt_small);
        RECT tr = { lx + ds + S(sc, 8.0f), topStrip.top, topStrip.right - S(sc, 88.0f), topStrip.bottom };
        DrawTextW(hdc, g_hud_pinned ? L"Pinned" : L"Copied", -1, &tr, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        SelectObject(hdc, of);
    }
    int rx = topStrip.right - S(sc, 6.0f);
    RECT rClose = { rx - S(sc, 24.0f), by, rx, by + bh };
    hud_add_btn(rClose, 7, 0, 0, 0, L"\x00D7");
    rx = rClose.left - S(sc, 4.0f);
    RECT rPin = { rx - S(sc, 48.0f), by, rx, by + bh };
    hud_add_btn(rPin, 6, 0, 0, g_hud_pinned, g_hud_pinned ? L"Pinned" : L"Pin");

    // Hover 5-corner dock strip right above bottom action bar
    if (g_hud_hovered) {
        const wchar_t *dNames[5] = { L"TL", L"Mid", L"TR", L"BL", L"BR" };
        int dw = S(sc, 30.0f), dh = S(sc, 19.0f), gap = S(sc, 4.0f);
        int tot = dw * 5 + gap * 4;
        int dx = (rw - tot) / 2;
        int dy = prevR.bottom - S(sc, 36.0f) - dh - S(sc, 5.0f);
        RECT dBar = { dx - S(sc, 4.0f), dy - S(sc, 3.0f), dx + tot + S(sc, 4.0f), dy + dh + S(sc, 3.0f) };
        blurb_win_blend_rect(hdc, dBar, g_hud_light ? RGB(246, 247, 250) : RGB(8, 9, 14), 216);
        for (int i = 0; i < 5; i++) {
            RECT dr = { dx + i * (dw + gap), dy, dx + i * (dw + gap) + dw, dy + dh };
            hud_add_btn(dr, 13, (uint64_t)i, 0, (int)(g_hud_dock == (uint64_t)i), dNames[i]);
        }
    }

    // Bottom translucent glass action dock (Copy · Note · To-Do · Blur · Agent)
    RECT botStrip = { prevR.left, prevR.bottom - S(sc, 34.0f), prevR.right, prevR.bottom };
    blurb_win_blend_rect(hdc, botStrip, g_hud_light ? RGB(248, 248, 252) : RGB(8, 9, 14), 224);
    const wchar_t *aLbl[5] = { L"Copy", L"Note", L"To-Do", L"Blur", L"Agent" };
    int aKind[5] = { 1, 2, 3, 4, 5 };
    int gap = S(sc, 4.0f), innerW = (botStrip.right - botStrip.left) - S(sc, 12.0f);
    int bw = (innerW - gap * 4) / 5;
    int ax = botStrip.left + S(sc, 6.0f), ay = botStrip.top + S(sc, 5.0f), ah = S(sc, 24.0f);
    for (int i = 0; i < 5; i++) {
        RECT ar = { ax + i * (bw + gap), ay, ax + i * (bw + gap) + bw, ay + ah };
        hud_add_btn(ar, aKind[i], 0, i == 4 ? 1 : 0, 0, aLbl[i]);
    }

    // Expandable Burst Tray below card
    if (g_hud_tray_open) {
        HPEN sep = CreatePen(PS_SOLID, 1, g_hud_light ? RGB(210, 214, 224) : RGB(42, 46, 58));
        HGDIOBJ op = SelectObject(hdc, sep);
        MoveToEx(hdc, pad, cardH, NULL); LineTo(hdc, rw - pad, cardH);
        SelectObject(hdc, op); DeleteObject(sep);

        int thW = S(sc, 40.0f), thH = S(sc, 34.0f), tGap = S(sc, 5.0f);
        int tx = pad, ty = cardH + S(sc, 8.0f);
        for (uint64_t i = 0; i < g_burst_count && i < WIN_BURST_MAX; i++) {
            RECT tr = { tx, ty, tx + thW, ty + thH };
            HBRUSH tb = CreateSolidBrush(g_hud_light ? RGB(224, 228, 236) : RGB(22, 24, 32));
            FillRect(hdc, &tr, tb); DeleteObject(tb);
            if (g_burst_bmps[i]) blurb_win_draw_bmp_fit(hdc, g_burst_bmps[i], g_burst_w[i], g_burst_h[i], tr);
            int isCur = (g_burst_ids[i] == g_hud_iid);
            HPEN bp = CreatePen(PS_SOLID, isCur ? 2 : 1, isCur ? acc_color() : RGB(70, 74, 90));
            HGDIOBJ o1 = SelectObject(hdc, bp), o2 = SelectObject(hdc, GetStockObject(NULL_BRUSH));
            Rectangle(hdc, tr.left, tr.top, tr.right, tr.bottom);
            SelectObject(hdc, o2); SelectObject(hdc, o1); DeleteObject(bp);
            hud_add_btn(tr, 14, g_burst_ids[i], 0, 0, L"");
            tx += thW + tGap;
        }
        int fy = cardH + S(sc, 50.0f), fh = S(sc, 28.0f);
        RECT rPick = { pad, fy, pad + S(sc, 58.0f), fy + fh };
        RECT rClear = { rw - pad - S(sc, 52.0f), fy, rw - pad, fy + fh };
        RECT rAg = { rPick.right + S(sc, 6.0f), fy, rClear.left - S(sc, 6.0f), fy + fh };
        hud_add_btn(rPick, 11, 0, 0, 0, L"+ Pick");
        hud_add_btn(rAg, 5, 0, 1, 0, L"\x2726 Copy for Agent");
        hud_add_btn(rClear, 12, 0, 0, 0, L"Clear");
    }
}

static void hud_paint_island(HDC hdc, RECT rc, float sc) {
    int rw = rc.right - rc.left, rh = rc.bottom - rc.top;
    int pad = S(sc, 10.0f);
    int tx = pad;
    if (!g_hud_compact) {
        int tw = S(sc, 56.0f), th = S(sc, 44.0f);
        RECT tr = { tx, (rh - th) / 2, tx + tw, (rh + th) / 2 };
        HBRUSH tb = CreateSolidBrush(g_hud_light ? RGB(224, 228, 236) : RGB(22, 24, 32));
        FillRect(hdc, &tr, tb); DeleteObject(tb);
        if (g_preview_bmp) blurb_win_draw_bmp_fit(hdc, g_preview_bmp, g_preview_w, g_preview_h, tr);
        HPEN tp = CreatePen(PS_SOLID, 1, g_hud_light ? RGB(196, 200, 212) : RGB(62, 66, 80));
        HGDIOBJ op = SelectObject(hdc, tp), ob = SelectObject(hdc, GetStockObject(NULL_BRUSH));
        Rectangle(hdc, tr.left, tr.top, tr.right, tr.bottom);
        SelectObject(hdc, ob); SelectObject(hdc, op); DeleteObject(tp);
        tx = tr.right + S(sc, 10.0f);
    } else {
        int ds = S(sc, 8.0f);
        hud_draw_dot(hdc, tx, (rh - ds) / 2, ds, RGB(52, 211, 153));
        tx += ds + S(sc, 8.0f);
    }

    int rx = rw - pad;
    int bh = S(sc, 28.0f), by = (rh - bh) / 2, gap = S(sc, 5.0f);
    RECT rClose = { rx - S(sc, 26.0f), by, rx, by + bh };
    hud_add_btn(rClose, 7, 0, 0, 0, L"\x00D7");
    rx = rClose.left - gap;
    RECT rPin = { rx - S(sc, 48.0f), by, rx, by + bh };
    hud_add_btn(rPin, 6, 0, 0, g_hud_pinned, g_hud_pinned ? L"Pinned" : L"Pin");
    rx = rPin.left - gap;
    RECT rBlur = { rx - S(sc, 44.0f), by, rx, by + bh };
    hud_add_btn(rBlur, 4, 0, 0, 0, L"Blur");
    rx = rBlur.left - gap;
    RECT rTodo = { rx - S(sc, 50.0f), by, rx, by + bh };
    hud_add_btn(rTodo, 3, 0, 0, 0, L"To-Do");
    rx = rTodo.left - gap;
    RECT rNote = { rx - S(sc, 48.0f), by, rx, by + bh };
    hud_add_btn(rNote, 2, 0, 1, 0, L"Note");

    COLORREF fg = g_hud_light ? RGB(20, 22, 28) : RGB(246, 247, 250);
    COLORREF muted = g_hud_light ? RGB(104, 108, 122) : RGB(148, 154, 172);
    SetTextColor(hdc, fg);
    HGDIOBJ of = SelectObject(hdc, g_fnt_semi);
    if (g_hud_compact) {
        RECT mr = { tx, 0, rNote.left - S(sc, 8.0f), rh };
        DrawTextW(hdc, g_dims_w[0] ? g_dims_w : L"Copied", -1, &mr, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    } else {
        RECT t1 = { tx, S(sc, 14.0f), rNote.left - S(sc, 8.0f), S(sc, 34.0f) };
        wchar_t head[96] = {0};
        _snwprintf(head, 95, L"Copied%ls%ls", g_dims_w[0] ? L"  \x00B7  " : L"", g_dims_w);
        DrawTextW(hdc, head, -1, &t1, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        SelectObject(hdc, g_fnt_small);
        SetTextColor(hdc, muted);
        RECT t2 = { tx, S(sc, 35.0f), rNote.left - S(sc, 8.0f), S(sc, 54.0f) };
        DrawTextW(hdc, g_src_w[0] ? g_src_w : L"Ready to paste (Ctrl+V)", -1, &t2, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    }
    SelectObject(hdc, of);
}

static LRESULT CALLBACK win_hud_proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    switch (msg) {
        case WM_ERASEBKGND:
            return 1;
        case WM_CTLCOLOREDIT: {
            HDC edc = (HDC)wp;
            COLORREF bg = g_hud_light ? RGB(236, 238, 244) : RGB(22, 24, 32);
            COLORREF fg = g_hud_light ? RGB(20, 22, 28) : RGB(246, 247, 250);
            SetTextColor(edc, fg);
            SetBkColor(edc, bg);
            if (g_edit_bg_brush) DeleteObject(g_edit_bg_brush);
            g_edit_bg_brush = CreateSolidBrush(bg);
            return (LRESULT)g_edit_bg_brush;
        }
        case WM_TIMER:
            if (!g_hud_pinned && !g_hud_tray_open && !g_hud_hovered && g_mode != HUD_MODE_NOTE) {
                KillTimer(hwnd, 1);
                ShowWindow(hwnd, SW_HIDE);
                win_bar_push(8, g_hud_iid, NULL);
            }
            return 0;
        case WM_MOUSEMOVE: {
            int entered = 0;
            if (!g_hud_hovered) {
                g_hud_hovered = 1;
                entered = 1;
                KillTimer(hwnd, 1);
                TRACKMOUSEEVENT tme = { sizeof(tme), TME_LEAVE, hwnd, 0 };
                TrackMouseEvent(&tme);
            }
            POINT pt = { (int)(short)LOWORD(lp), (int)(short)HIWORD(lp) };
            int hit = -1;
            for (int i = 0; i < g_btn_count; i++) {
                if (PtInRect(&g_btns[i].rc, pt)) { hit = i; break; }
            }
            if (entered || hit != g_hover_btn) {
                g_hover_btn = hit;
                InvalidateRect(hwnd, NULL, FALSE);
            }
            return 0;
        }
        case WM_MOUSELEAVE:
            g_hud_hovered = 0;
            g_hover_btn = -1;
            InvalidateRect(hwnd, NULL, FALSE);
            hud_reset_timer(hwnd);
            return 0;
        case WM_MOUSEWHEEL:
            if (g_hud_sc > 1 && g_mode == HUD_MODE_STACK) {
                int delta = GET_WHEEL_DELTA_WPARAM(wp);
                win_bar_push(delta < 0 ? 5 : 13, g_hud_iid, NULL);
            }
            return 0;
        case WM_KEYDOWN:
            if (wp == VK_ESCAPE) {
                if (g_hud_tray_open) { g_hud_tray_open = 0; hud_layout_window(hwnd, 0); }
                else { ShowWindow(hwnd, SW_HIDE); win_bar_push(8, g_hud_iid, NULL); }
                return 0;
            }
            if (wp == 'N') { hud_open_inline_note(hwnd); return 0; }
            if (wp == VK_LEFT && g_hud_sc > 1) { win_bar_push(13, g_hud_iid, NULL); return 0; }
            if ((wp == VK_RIGHT || wp == VK_SPACE || wp == VK_TAB) && g_hud_sc > 1) { win_bar_push(5, g_hud_iid, NULL); return 0; }
            if (wp == 'E' && g_hud_sc > 1) { g_hud_tray_open = !g_hud_tray_open; hud_layout_window(hwnd, 0); return 0; }
            if (wp == VK_BACK) { win_bar_push(g_hud_sc > 1 ? 10 : 8, g_hud_iid, NULL); return 0; }
            if (wp == 'T') { win_bar_push(2, g_hud_iid, NULL); return 0; }
            if (wp == 'C') { win_bar_push(4, g_hud_iid, NULL); return 0; }
            if (wp == 'G') { win_bar_push(14, g_hud_iid, NULL); return 0; }
            if (wp == 'U') { ShowWindow(hwnd, SW_HIDE); win_bar_push(15, g_hud_iid, NULL); return 0; }
            if (wp == 'A') { win_bar_push(3, g_hud_iid, NULL); ShowWindow(hwnd, SW_HIDE); return 0; }
            if (wp == 'P') { g_hud_pinned = !g_hud_pinned; win_bar_push(6, g_hud_iid, NULL); hud_reset_timer(hwnd); InvalidateRect(hwnd, NULL, FALSE); return 0; }
            if (wp >= '1' && wp <= '5') { g_hud_dock = (uint64_t)(wp - '1'); win_bar_push(9, g_hud_dock, NULL); hud_layout_window(hwnd, 0); return 0; }
            break;
        case WM_LBUTTONUP: {
            POINT pt = { (int)(short)LOWORD(lp), (int)(short)HIWORD(lp) };
            for (int i = 0; i < g_btn_count; i++) {
                if (!PtInRect(&g_btns[i].rc, pt)) continue;
                HudBtn b = g_btns[i];
                switch (b.kind) {
                    case 1: win_bar_push(4, g_hud_iid, NULL); return 0;
                    case 2: hud_open_inline_note(hwnd); return 0;
                    case 3: win_bar_push(2, g_hud_iid, NULL); return 0;
                    case 4: win_bar_push(3, g_hud_iid, NULL); ShowWindow(hwnd, SW_HIDE); return 0;
                    case 5: win_bar_push(14, g_hud_iid, NULL); return 0;
                    case 6: g_hud_pinned = !g_hud_pinned; win_bar_push(6, g_hud_iid, NULL); hud_reset_timer(hwnd); InvalidateRect(hwnd, NULL, FALSE); return 0;
                    case 7:
                        if (g_mode == HUD_MODE_STACK && g_hud_sc > 1) win_bar_push(10, g_hud_iid, NULL);
                        else { ShowWindow(hwnd, SW_HIDE); win_bar_push(8, g_hud_iid, NULL); }
                        return 0;
                    case 8: win_bar_push(13, g_hud_iid, NULL); return 0;
                    case 9: win_bar_push(5, g_hud_iid, NULL); return 0;
                    case 10: g_hud_tray_open = !g_hud_tray_open; hud_layout_window(hwnd, 0); return 0;
                    case 11: ShowWindow(hwnd, SW_HIDE); win_bar_push(15, g_hud_iid, NULL); return 0;
                    case 12: win_bar_push(12, g_hud_iid, NULL); return 0;
                    case 13: g_hud_dock = b.arg; win_bar_push(9, g_hud_dock, NULL); hud_layout_window(hwnd, 0); return 0;
                    case 14: win_bar_push(11, b.arg, NULL); return 0;
                    case 15: hud_submit_note(hwnd); return 0;
                }
            }
            if (g_mode == HUD_MODE_TOAST) { ShowWindow(hwnd, SW_HIDE); return 0; }
            win_bar_push(4, g_hud_iid, NULL);
            return 0;
        }
        case WM_PAINT: {
            PAINTSTRUCT ps = {0};
            HDC hdc = BeginPaint(hwnd, &ps);
            RECT rc = {0}; GetClientRect(hwnd, &rc);
            int rw = rc.right - rc.left, rh = rc.bottom - rc.top;
            float sc = hud_scale(hwnd);
            hud_ensure_fonts(sc);

            HDC mem = CreateCompatibleDC(hdc);
            HBITMAP bmp = CreateCompatibleBitmap(hdc, rw > 0 ? rw : 1, rh > 0 ? rh : 1);
            HGDIOBJ oldB = SelectObject(mem, bmp);

            COLORREF bgCol = g_hud_light ? RGB(246, 247, 251) : (g_mode == HUD_MODE_STACK ? RGB(17, 19, 25) : RGB(9, 10, 15));
            HBRUSH bg = CreateSolidBrush(bgCol);
            FillRect(mem, &rc, bg); DeleteObject(bg);
            SetBkMode(mem, TRANSPARENT);
            g_btn_count = 0;

            if (g_mode == HUD_MODE_STACK) {
                hud_paint_stack(mem, rc, sc);
            } else if (g_mode == HUD_MODE_ISLAND) {
                hud_paint_island(mem, rc, sc);
            } else if (g_mode == HUD_MODE_NOTE) {
                int pad = S(sc, 10.0f), bh = S(sc, 30.0f), by = (rh - bh) / 2;
                RECT rX = { rw - pad - S(sc, 28.0f), by, rw - pad, by + bh };
                RECT rSv = { rX.left - S(sc, 6.0f) - S(sc, 64.0f), by, rX.left - S(sc, 6.0f), by + bh };
                hud_add_btn(rSv, 15, 0, 1, 0, L"Save");
                hud_add_btn(rX, 7, 0, 0, 0, L"\x00D7");
            } else {
                int ds = S(sc, 8.0f), dx = S(sc, 16.0f);
                hud_draw_dot(mem, dx, (rh - ds) / 2, ds, g_toast_agent ? acc_color() : RGB(52, 211, 153));
                SetTextColor(mem, g_hud_light ? RGB(20, 22, 28) : RGB(246, 247, 250));
                HGDIOBJ of = SelectObject(mem, g_fnt_semi);
                RECT tr = { dx + ds + S(sc, 10.0f), 0, rw - S(sc, 14.0f), rh };
                DrawTextW(mem, g_toast_w[0] ? g_toast_w : L"Blurb", -1, &tr, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
                SelectObject(mem, of);
            }

            // Draw all registered pill buttons (skip blank burst thumbnail hitboxes)
            for (int i = 0; i < g_btn_count; i++) {
                if (g_btns[i].label[0]) hud_draw_pill_btn(mem, &g_btns[i], i == g_hover_btn, sc);
            }

            // Subtle specular rim
            HPEN rim = CreatePen(PS_SOLID, 1, g_hud_light ? RGB(204, 208, 218) : RGB(52, 56, 70));
            HGDIOBJ op = SelectObject(mem, rim), ob = SelectObject(mem, GetStockObject(NULL_BRUSH));
            Rectangle(mem, rc.left, rc.top, rc.right, rc.bottom);
            SelectObject(mem, ob); SelectObject(mem, op); DeleteObject(rim);

            BitBlt(hdc, 0, 0, rw, rh, mem, 0, 0, SRCCOPY);
            SelectObject(mem, oldB); DeleteObject(bmp); DeleteDC(mem);
            EndPaint(hwnd, &ps);
            return 0;
        }
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

static HWND hud_ensure_window(void) {
    if (g_hud_hwnd) return g_hud_hwnd;
    WNDCLASSW wc = {0};
    wc.lpfnWndProc = win_hud_proc;
    wc.hInstance = GetModuleHandleW(NULL);
    wc.hCursor = LoadCursorW(NULL, IDC_ARROW);
    wc.lpszClassName = L"BlurbFloatingBar";
    RegisterClassW(&wc);
    g_hud_hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, wc.lpszClassName, L"Blurb",
        WS_POPUP, 0, 0, 276, 196, NULL, NULL, wc.hInstance, NULL);
    return g_hud_hwnd;
}

static void hud_set_preview_path(const uint8_t *png_path, uint64_t png_len) {
    char next[512] = {0};
    if (png_path && png_len > 0) {
        size_t n = png_len >= sizeof(next) ? sizeof(next) - 1 : (size_t)png_len;
        memcpy(next, png_path, n);
        next[n] = '\0';
    }
    if (strcmp(next, g_cur_png_path) == 0 && g_preview_bmp) return;
    strncpy(g_cur_png_path, next, sizeof(g_cur_png_path) - 1);
    if (g_preview_bmp) { DeleteObject(g_preview_bmp); g_preview_bmp = NULL; }
    g_preview_w = 0; g_preview_h = 0;
    if (next[0]) g_preview_bmp = blurb_win_load_png(next, &g_preview_w, &g_preview_h);
}

static void copy_u8_to_w(const uint8_t *src, uint64_t len, wchar_t *dst, int dst_cap) {
    if (!dst || dst_cap <= 0) return;
    dst[0] = L'\0';
    if (!src || len == 0) return;
    int n = MultiByteToWideChar(CP_UTF8, 0, (const char *)src, (int)len, dst, dst_cap - 1);
    dst[n > 0 ? n : 0] = L'\0';
}

uint64_t blurb_mac_stack_set_burst(
    const uint64_t *item_ids, uint64_t count,
    const uint64_t *pinned_flags, uint64_t pinned_cap,
    const uint8_t *paths_nl, uint64_t paths_len
) {
    uint64_t n = count > WIN_BURST_MAX ? WIN_BURST_MAX : count;
    g_burst_count = n;
    size_t pos = 0;
    for (uint64_t i = 0; i < n; i++) {
        g_burst_ids[i] = item_ids ? item_ids[i] : 0;
        g_burst_pins[i] = (pinned_flags && i < pinned_cap) ? pinned_flags[i] : 0;
        char p[512] = {0};
        size_t pi = 0;
        while (paths_nl && pos < (size_t)paths_len && paths_nl[pos] != '\n') {
            if (pi + 1 < sizeof(p)) p[pi++] = (char)paths_nl[pos];
            pos++;
        }
        if (paths_nl && pos < (size_t)paths_len && paths_nl[pos] == '\n') pos++;
        if (strcmp(p, g_burst_paths[i]) != 0 || !g_burst_bmps[i]) {
            strncpy(g_burst_paths[i], p, sizeof(g_burst_paths[i]) - 1);
            if (g_burst_bmps[i]) { DeleteObject(g_burst_bmps[i]); g_burst_bmps[i] = NULL; }
            g_burst_w[i] = 0; g_burst_h[i] = 0;
            if (p[0]) g_burst_bmps[i] = blurb_win_load_png(p, &g_burst_w[i], &g_burst_h[i]);
        }
    }
    if (g_hud_hwnd) InvalidateRect(g_hud_hwnd, NULL, FALSE);
    return 1;
}

uint64_t blurb_mac_bar_show(
    uint64_t item_id, const uint8_t *png_path, uint64_t png_len,
    const uint8_t *dims, uint64_t dims_len, const uint8_t *src_app, uint64_t src_len,
    uint64_t pos_mode, uint64_t auto_hide_secs, uint64_t stack_count, uint64_t stack_idx,
    uint64_t accent_hex, uint64_t style_flags
) {
    HWND hw = hud_ensure_window();
    if (!hw) return 0;
    g_mode = HUD_MODE_ISLAND;
    g_hud_iid = item_id; g_hud_dock = pos_mode; g_auto_hide_secs = auto_hide_secs;
    g_hud_sc = stack_count > 0 ? stack_count : 1; g_hud_si = stack_idx;
    g_hud_accent = accent_hex ? (uint32_t)accent_hex : 0xCE4559u;
    g_hud_light = (style_flags & 1ULL) != 0;
    g_hud_compact = (style_flags & 2ULL) != 0;
    g_hud_pinned = (style_flags & 16ULL) != 0;
    g_hud_tray_open = 0;
    hud_set_preview_path(png_path, png_len);
    copy_u8_to_w(dims, dims_len, g_dims_w, 64);
    copy_u8_to_w(src_app, src_len, g_src_w, 96);
    win_apply_backdrop(hw, 0, g_hud_light);
    hud_layout_window(hw, 0);
    hud_reset_timer(hw);
    return 1;
}

uint64_t blurb_mac_stack_show(
    uint64_t item_id, const uint8_t *png_path, uint64_t png_len,
    uint64_t dock_idx, uint64_t auto_hide_secs, uint64_t stack_count, uint64_t stack_idx,
    uint64_t accent_hex, uint64_t style_flags
) {
    HWND hw = hud_ensure_window();
    if (!hw) return 0;
    g_mode = HUD_MODE_STACK;
    g_hud_iid = item_id; g_hud_dock = dock_idx; g_auto_hide_secs = auto_hide_secs;
    g_hud_sc = stack_count > 0 ? stack_count : 1; g_hud_si = stack_idx;
    g_hud_accent = accent_hex ? (uint32_t)accent_hex : 0xCE4559u;
    g_hud_light = (style_flags & 1ULL) != 0;
    g_hud_pinned = (style_flags & 16ULL) != 0;
    if (style_flags & 32ULL) g_hud_tray_open = 1;
    hud_set_preview_path(png_path, png_len);
    win_apply_backdrop(hw, 1, g_hud_light);
    hud_layout_window(hw, 0);
    hud_reset_timer(hw);
    return 1;
}

uint64_t blurb_mac_bar_show_toast(const uint8_t *msg, uint64_t msg_len, uint64_t is_agent, uint64_t pos_mode, uint64_t accent_hex, uint64_t style_flags) {
    HWND hw = hud_ensure_window();
    if (!hw) return 0;
    g_mode = HUD_MODE_TOAST;
    g_toast_agent = is_agent != 0;
    g_hud_dock = pos_mode;
    g_auto_hide_secs = 3;
    g_hud_accent = accent_hex ? (uint32_t)accent_hex : 0xCE4559u;
    g_hud_light = (style_flags & 1ULL) != 0;
    g_hud_pinned = 0; g_hud_tray_open = 0;
    copy_u8_to_w(msg, msg_len, g_toast_w, 256);
    win_apply_backdrop(hw, 0, g_hud_light);
    hud_layout_window(hw, 0);
    hud_reset_timer(hw);
    return 1;
}

uint64_t blurb_mac_bar_open_note(uint64_t item_id, uint64_t pos_mode, uint64_t accent_hex, uint64_t style_flags) {
    HWND hw = hud_ensure_window();
    if (!hw) return 0;
    g_hud_iid = item_id; g_hud_dock = pos_mode;
    g_hud_accent = accent_hex ? (uint32_t)accent_hex : 0xCE4559u;
    g_hud_light = (style_flags & 1ULL) != 0;
    hud_open_inline_note(hw);
    return 1;
}

uint64_t blurb_mac_bar_hide(void) {
    if (g_hud_hwnd) {
        KillTimer(g_hud_hwnd, 1);
        if (g_note_edit) ShowWindow(g_note_edit, SW_HIDE);
        ShowWindow(g_hud_hwnd, SW_HIDE);
    }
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
    if (out_text && text_cap > 0 && n > 0) {
        if (n > text_cap) n = text_cap;
        memcpy(out_text, ev.txt, (size_t)n);
    } else n = 0;
    if (out_text_len && len_cap >= 1) out_text_len[0] = n;
    return ev.act;
}

uint64_t blurb_mac_bar_snapshot(const uint8_t *out_png, uint64_t out_len, uint64_t light_glass) {
    (void)out_png; (void)out_len; (void)light_glass; return 0;
}

uint64_t blurb_mac_stack_hide(void) { return blurb_mac_bar_hide(); }
uint64_t blurb_mac_stack_snapshot(const uint8_t *out_png, uint64_t out_len, uint64_t light_glass) {
    (void)out_png; (void)out_len; (void)light_glass; return 0;
}
