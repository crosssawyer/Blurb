#include <windows.h>
#include <objbase.h>
#include <shellapi.h>
#include <shellscalingapi.h>
#include <shlobj.h>
#include <winhttp.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "blurb_host.h"

static wchar_t *win_utf8_to_wide(const uint8_t *utf8, uint64_t len) {
    if (!utf8 || len == 0) {
        wchar_t *e = (wchar_t *)calloc(1, sizeof(wchar_t));
        return e;
    }
    int n = MultiByteToWideChar(CP_UTF8, 0, (const char *)utf8, (int)len, NULL, 0);
    if (n <= 0) return NULL;
    wchar_t *w = (wchar_t *)calloc((size_t)n + 1, sizeof(wchar_t));
    if (!w) return NULL;
    MultiByteToWideChar(CP_UTF8, 0, (const char *)utf8, (int)len, w, n);
    w[n] = L'\0';
    return w;
}

uint64_t blurb_mac_now_ns(void) {
    static LARGE_INTEGER freq = {0};
    if (freq.QuadPart == 0) QueryPerformanceFrequency(&freq);
    LARGE_INTEGER cnt = {0};
    QueryPerformanceCounter(&cnt);
    if (freq.QuadPart == 0) return 0;
    return (uint64_t)(((double)cnt.QuadPart / (double)freq.QuadPart) * 1e9);
}

uint64_t blurb_mac_epoch_ms(void) {
    FILETIME ft = {0};
    GetSystemTimeAsFileTime(&ft);
    ULARGE_INTEGER u = {0};
    u.LowPart = ft.dwLowDateTime;
    u.HighPart = ft.dwHighDateTime;
    if (u.QuadPart < 116444736000000000ULL) return 0;
    return (u.QuadPart - 116444736000000000ULL) / 10000ULL;
}

void blurb_mac_sleep_ms(uint64_t ms) {
    Sleep((DWORD)(ms > 0xFFFFFFFFULL ? 0xFFFFFFFFULL : ms));
}

uint64_t blurb_mac_pb_write_text(const uint8_t *utf8, uint64_t len) {
    wchar_t *w = win_utf8_to_wide(utf8, len);
    if (!w) return 0;
    size_t bytes = (wcslen(w) + 1) * sizeof(wchar_t);
    if (!OpenClipboard(NULL)) { free(w); return 0; }
    EmptyClipboard();
    HGLOBAL hg = GlobalAlloc(GMEM_MOVEABLE, bytes);
    if (!hg) { CloseClipboard(); free(w); return 0; }
    void *dst = GlobalLock(hg);
    if (dst) { memcpy(dst, w, bytes); GlobalUnlock(hg); }
    SetClipboardData(CF_UNICODETEXT, hg);
    CloseClipboard();
    free(w);
    return 1;
}

uint64_t blurb_mac_pb_write_png_file(const uint8_t *path, uint64_t path_len) {
    wchar_t *wpath = win_utf8_to_wide(path, path_len);
    if (!wpath) return 0;
    HANDLE hf = CreateFileW(wpath, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
    if (hf == INVALID_HANDLE_VALUE) { free(wpath); return 0; }
    LARGE_INTEGER fsz = {0};
    if (!GetFileSizeEx(hf, &fsz) || fsz.QuadPart <= 0 || fsz.QuadPart > 64 * 1024 * 1024) {
        CloseHandle(hf); free(wpath); return 0;
    }
    DWORD sz = (DWORD)fsz.QuadPart;
    HGLOBAL hPng = GlobalAlloc(GMEM_MOVEABLE, sz);
    if (!hPng) { CloseHandle(hf); free(wpath); return 0; }
    void *buf = GlobalLock(hPng);
    DWORD rd = 0;
    BOOL ok = (buf && ReadFile(hf, buf, sz, &rd, NULL) && rd == sz);
    GlobalUnlock(hPng);
    CloseHandle(hf);
    if (!ok) { GlobalFree(hPng); free(wpath); return 0; }

    // Also attach CF_HDROP so Explorer, Slack, and Discord paste the PNG cleanly
    size_t wlen = wcslen(wpath);
    size_t dropSz = sizeof(DROPFILES) + (wlen + 2) * sizeof(wchar_t);
    HGLOBAL hDrop = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, dropSz);
    if (hDrop) {
        DROPFILES *df = (DROPFILES *)GlobalLock(hDrop);
        if (df) {
            df->pFiles = sizeof(DROPFILES);
            df->fWide = TRUE;
            memcpy((uint8_t *)df + sizeof(DROPFILES), wpath, (wlen + 1) * sizeof(wchar_t));
            GlobalUnlock(hDrop);
        }
    }
    free(wpath);

    if (!OpenClipboard(NULL)) {
        GlobalFree(hPng);
        if (hDrop) GlobalFree(hDrop);
        return 0;
    }
    EmptyClipboard();
    UINT fmtPng = RegisterClipboardFormatW(L"PNG");
    if (fmtPng) SetClipboardData(fmtPng, hPng);
    else GlobalFree(hPng);
    if (hDrop) SetClipboardData(CF_HDROP, hDrop);
    CloseClipboard();
    return 1;
}

uint64_t blurb_mac_frontmost_app_name(uint8_t *out, uint64_t cap) {
    if (!out || cap == 0) return 0;
    HWND fg = GetForegroundWindow();
    if (!fg) return 0;
    DWORD pid = 0;
    GetWindowThreadProcessId(fg, &pid);
    if (!pid) return 0;
    HANDLE hp = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
    if (!hp) return 0;
    wchar_t path[MAX_PATH] = {0};
    DWORD n = MAX_PATH;
    BOOL ok = QueryFullProcessImageNameW(hp, 0, path, &n);
    CloseHandle(hp);
    if (!ok || n == 0) return 0;
    const wchar_t *base = wcsrchr(path, L'\\');
    base = base ? (base + 1) : path;
    wchar_t clean[MAX_PATH] = {0};
    wcsncpy(clean, base, MAX_PATH - 1);
    wchar_t *dot = wcsrchr(clean, L'.');
    if (dot && _wcsicmp(dot, L".exe") == 0) *dot = L'\0';
    int u8 = WideCharToMultiByte(CP_UTF8, 0, clean, -1, (char *)out, (int)cap, NULL, NULL);
    return (u8 > 1) ? (uint64_t)(u8 - 1) : 0;
}

uint64_t blurb_mac_haptic(uint64_t kind) { (void)kind; return 1; }
uint64_t blurb_mac_set_dock_visible(uint64_t visible) { (void)visible; return 1; }
uint64_t blurb_mac_open_privacy_pane(uint64_t kind) { (void)kind; return 1; }
uint64_t blurb_mac_screen_cap_trusted(void) { return 1; }
uint64_t blurb_mac_ax_trusted(void) { return 1; }
uint64_t blurb_mac_request_screen_cap(void) { return 1; }
uint64_t blurb_mac_request_ax(void) { return 1; }

uint64_t blurb_mac_activate_app(void) {
    HWND w = GetActiveWindow();
    if (w) { ShowWindow(w, SW_RESTORE); SetForegroundWindow(w); }
    return 1;
}

uint64_t blurb_mac_reveal_path(const uint8_t *path, uint64_t path_len, uint64_t select_file) {
    wchar_t *w = win_utf8_to_wide(path, path_len);
    if (!w) return 0;
    if (select_file) {
        size_t n = wcslen(w) + 16;
        wchar_t *arg = (wchar_t *)calloc(n, sizeof(wchar_t));
        if (arg) {
            _snwprintf(arg, n - 1, L"/select,\"%ls\"", w);
            ShellExecuteW(NULL, L"open", L"explorer.exe", arg, NULL, SW_SHOWNORMAL);
            free(arg);
        }
    } else {
        ShellExecuteW(NULL, L"open", w, NULL, NULL, SW_SHOWNORMAL);
    }
    free(w);
    return 1;
}

uint64_t blurb_mac_open_url(const uint8_t *url, uint64_t len) {
    wchar_t *w = win_utf8_to_wide(url, len);
    if (!w) return 0;
    ShellExecuteW(NULL, L"open", w, NULL, NULL, SW_SHOWNORMAL);
    free(w);
    return 1;
}

uint64_t blurb_mac_start_file_drag(const uint8_t *path, uint64_t path_len) {
    return blurb_mac_pb_write_png_file(path, path_len);
}

uint64_t blurb_mac_cursor_display(double *out, uint64_t cap) {
    if (!out || cap < 7) return 0;
    POINT pt = {0, 0};
    GetCursorPos(&pt);
    HMONITOR hm = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    MONITORINFO mi = {0};
    mi.cbSize = sizeof(mi);
    if (!GetMonitorInfoW(hm, &mi)) {
        out[0] = 0.0; out[1] = 0.0; out[2] = 1920.0; out[3] = 1080.0;
        out[4] = 0.0; out[5] = 1.0; out[6] = 0.0;
        return 7;
    }
    UINT dx = 96, dy = 96;
    if (GetDpiForMonitor(hm, MDT_EFFECTIVE_DPI, &dx, &dy) != S_OK || dx == 0) dx = 96;
    double scale = (double)dx / 96.0;
    out[0] = (double)mi.rcMonitor.left / scale;
    out[1] = (double)mi.rcMonitor.top / scale;
    out[2] = (double)(mi.rcMonitor.right - mi.rcMonitor.left) / scale;
    out[3] = (double)(mi.rcMonitor.bottom - mi.rcMonitor.top) / scale;
    out[4] = 0.0;
    out[5] = scale;
    out[6] = 0.0;
    return 7;
}

static SRWLOCK g_upd_lock = SRWLOCK_INIT;
static char g_upd_tag[64] = {0};
static int g_upd_done = 0;

static DWORD WINAPI win_update_thread(LPVOID param) {
    char *repo = (char *)param;
    wchar_t pathW[256] = {0};
    _snwprintf(pathW, 255, L"/repos/%hs/releases/latest", repo ? repo : "crosssawyer/Blurb");
    free(repo);

    HINTERNET hSes = WinHttpOpen(L"Blurb-Blood/1.0.0", WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, NULL, NULL, 0);
    if (!hSes) return 0;
    HINTERNET hCon = WinHttpConnect(hSes, L"api.github.com", INTERNET_DEFAULT_HTTPS_PORT, 0);
    if (hCon) {
        HINTERNET hReq = WinHttpOpenRequest(hCon, L"GET", pathW, NULL, WINHTTP_NO_REFERER, WINHTTP_DEFAULT_ACCEPT_TYPES, WINHTTP_FLAG_SECURE);
        if (hReq) {
            if (WinHttpSendRequest(hReq, WINHTTP_NO_ADDITIONAL_HEADERS, 0, WINHTTP_NO_REQUEST_DATA, 0, 0, 0) &&
                WinHttpReceiveResponse(hReq, NULL)) {
                char buf[8192] = {0};
                DWORD total = 0, avail = 0;
                while (WinHttpQueryDataAvailable(hReq, &avail) && avail > 0 && total + 1 < sizeof(buf)) {
                    DWORD want = avail;
                    if (want > (DWORD)(sizeof(buf) - 1 - total)) want = (DWORD)(sizeof(buf) - 1 - total);
                    DWORD rd = 0;
                    if (!WinHttpReadData(hReq, buf + total, want, &rd) || rd == 0) break;
                    total += rd;
                }
                buf[total] = '\0';
                const char *k = strstr(buf, "\"tag_name\"");
                if (k) {
                    const char *q1 = strchr(k + 10, '"');
                    const char *q2 = q1 ? strchr(q1 + 1, '"') : NULL;
                    if (q1 && q2 && q2 > q1 + 1) {
                        size_t n = (size_t)(q2 - (q1 + 1));
                        if (n >= sizeof(g_upd_tag)) n = sizeof(g_upd_tag) - 1;
                        AcquireSRWLockExclusive(&g_upd_lock);
                        memcpy(g_upd_tag, q1 + 1, n);
                        g_upd_tag[n] = '\0';
                        g_upd_done = 1;
                        ReleaseSRWLockExclusive(&g_upd_lock);
                    }
                }
            }
            WinHttpCloseHandle(hReq);
        }
        WinHttpCloseHandle(hCon);
    }
    WinHttpCloseHandle(hSes);
    return 0;
}

uint64_t blurb_mac_update_check_start(const uint8_t *repo, uint64_t len) {
    char *copy = (char *)calloc((size_t)len + 1, 1);
    if (!copy) return 0;
    if (repo && len > 0) memcpy(copy, repo, (size_t)len);
    HANDLE ht = CreateThread(NULL, 0, win_update_thread, copy, 0, NULL);
    if (!ht) { free(copy); return 0; }
    CloseHandle(ht);
    return 1;
}

uint64_t blurb_mac_update_check_poll(uint8_t *out, uint64_t cap) {
    if (!out || cap == 0) return 0;
    uint64_t n = 0;
    AcquireSRWLockExclusive(&g_upd_lock);
    if (g_upd_done && g_upd_tag[0]) {
        n = strlen(g_upd_tag);
        if (n > cap) n = cap;
        memcpy(out, g_upd_tag, (size_t)n);
        g_upd_tag[0] = '\0';
    }
    ReleaseSRWLockExclusive(&g_upd_lock);
    return n;
}
