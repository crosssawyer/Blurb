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

static BOOL CALLBACK win_find_main_cb(HWND hwnd, LPARAM lp) {
    DWORD pid = 0;
    GetWindowThreadProcessId(hwnd, &pid);
    if (pid != GetCurrentProcessId()) return TRUE;
    if (GetWindow(hwnd, GW_OWNER) != NULL) return TRUE;
    wchar_t cls[64] = {0};
    GetClassNameW(hwnd, cls, 63);
    if (wcscmp(cls, L"BlurbTrayHiddenWin") == 0 ||
        wcscmp(cls, L"BlurbFloatingBar") == 0 ||
        wcscmp(cls, L"BlurbCaptureOverlay") == 0) {
        return TRUE;
    }
    *(HWND *)lp = hwnd;
    return FALSE;
}

uint64_t blurb_mac_activate_app(void) {
    HWND w = NULL;
    EnumWindows(win_find_main_cb, (LPARAM)&w);
    if (!w) w = GetActiveWindow();
    if (w) {
        ShowWindow(w, SW_SHOW);
        ShowWindow(w, SW_RESTORE);
        SetForegroundWindow(w);
    }
    return 1;
}

uint64_t blurb_mac_attach_console(void) {
    HANDLE hOut = GetStdHandle(STD_OUTPUT_HANDLE);
    DWORD ft = (hOut && hOut != INVALID_HANDLE_VALUE) ? GetFileType(hOut) : FILE_TYPE_UNKNOWN;
    if (ft == FILE_TYPE_UNKNOWN && AttachConsole(ATTACH_PARENT_PROCESS)) {
        (void)freopen("CONOUT$", "w", stdout);
        (void)freopen("CONOUT$", "w", stderr);
        (void)freopen("CONIN$", "r", stdin);
        return 1;
    }
    return 0;
}

uint64_t blurb_mac_is_windows(void) {
    return 1;
}

uint64_t blurb_mac_exe_dir(uint8_t *out, uint64_t cap) {
    if (!out || cap == 0) return 0;
    wchar_t wpath[MAX_PATH] = {0};
    DWORD n = GetModuleFileNameW(NULL, wpath, MAX_PATH);
    if (n == 0 || n >= MAX_PATH) return 0;
    wchar_t *slash = wcsrchr(wpath, L'\\');
    if (!slash) slash = wcsrchr(wpath, L'/');
    if (slash) *slash = L'\0';
    int u8 = WideCharToMultiByte(CP_UTF8, 0, wpath, -1, (char *)out, (int)cap, NULL, NULL);
    return (u8 > 1) ? (uint64_t)(u8 - 1) : 0;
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
    // Match pkg/ui/win/shell_win.c ui_win_resolve_panel_origin:
    // origin (left, top) is monitor work-area pixel origin, and width/height are logical points!
    out[0] = (double)mi.rcWork.left;
    out[1] = (double)mi.rcWork.top;
    out[2] = (double)(mi.rcWork.right - mi.rcWork.left) / scale;
    out[3] = (double)(mi.rcWork.bottom - mi.rcWork.top) / scale;
    out[4] = 0.0;
    out[5] = scale;
    out[6] = 0.0;
    return 7;
}

static SRWLOCK g_upd_lock = SRWLOCK_INIT;
static char g_upd_tag[64] = {0};
static int g_upd_state = 0; // 0=idle, 1=checking, 2=ready

static DWORD WINAPI win_update_thread(LPVOID param) {
    char *repo = (char *)param;
    wchar_t pathW[256] = {0};
    _snwprintf(pathW, 255, L"/repos/%hs/releases/latest", repo ? repo : "crosssawyer/Blurb");
    free(repo);

    char found[64] = {0};
    HINTERNET hSes = WinHttpOpen(L"Blurb-Blood", WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, NULL, NULL, 0);
    if (hSes) {
        HINTERNET hCon = WinHttpConnect(hSes, L"api.github.com", INTERNET_DEFAULT_HTTPS_PORT, 0);
        if (hCon) {
            HINTERNET hReq = WinHttpOpenRequest(hCon, L"GET", pathW, NULL, WINHTTP_NO_REFERER, WINHTTP_DEFAULT_ACCEPT_TYPES, WINHTTP_FLAG_SECURE);
            if (hReq) {
                DWORD timeout_ms = 8000;
                WinHttpSetTimeouts(hReq, (int)timeout_ms, (int)timeout_ms, (int)timeout_ms, (int)timeout_ms);
                if (WinHttpSendRequest(hReq, WINHTTP_NO_ADDITIONAL_HEADERS, 0, WINHTTP_NO_REQUEST_DATA, 0, 0, 0) &&
                    WinHttpReceiveResponse(hReq, NULL)) {
                    DWORD status = 0, ssz = sizeof(status);
                    WinHttpQueryHeaders(hReq, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_HEADER_NAME_BY_INDEX, &status, &ssz, WINHTTP_NO_HEADER_INDEX);
                    if (status == 200) {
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
                                if (n >= sizeof(found)) n = sizeof(found) - 1;
                                memcpy(found, q1 + 1, n);
                                found[n] = '\0';
                            }
                        }
                    }
                }
                WinHttpCloseHandle(hReq);
            }
            WinHttpCloseHandle(hCon);
        }
        WinHttpCloseHandle(hSes);
    }

    AcquireSRWLockExclusive(&g_upd_lock);
    if (found[0]) {
        strncpy(g_upd_tag, found, sizeof(g_upd_tag) - 1);
        g_upd_tag[sizeof(g_upd_tag) - 1] = '\0';
    } else {
        strcpy(g_upd_tag, "!err");
    }
    g_upd_state = 2;
    ReleaseSRWLockExclusive(&g_upd_lock);
    return 0;
}

uint64_t blurb_mac_update_check_start(const uint8_t *repo, uint64_t len) {
    AcquireSRWLockExclusive(&g_upd_lock);
    if (g_upd_state == 1) {
        ReleaseSRWLockExclusive(&g_upd_lock);
        return 0;
    }
    g_upd_state = 1;
    g_upd_tag[0] = '\0';
    ReleaseSRWLockExclusive(&g_upd_lock);

    char *copy = (char *)calloc((size_t)len + 1, 1);
    if (!copy) {
        AcquireSRWLockExclusive(&g_upd_lock);
        g_upd_state = 0;
        ReleaseSRWLockExclusive(&g_upd_lock);
        return 0;
    }
    if (repo && len > 0) memcpy(copy, repo, (size_t)len);
    HANDLE ht = CreateThread(NULL, 0, win_update_thread, copy, 0, NULL);
    if (!ht) {
        free(copy);
        AcquireSRWLockExclusive(&g_upd_lock);
        g_upd_state = 0;
        ReleaseSRWLockExclusive(&g_upd_lock);
        return 0;
    }
    CloseHandle(ht);
    return 1;
}

uint64_t blurb_mac_update_check_poll(uint8_t *out, uint64_t cap) {
    if (!out || cap == 0) return 0;
    uint64_t n = 0;
    AcquireSRWLockExclusive(&g_upd_lock);
    if (g_upd_state == 2) {
        g_upd_state = 0;
        n = strlen(g_upd_tag);
        if (n > cap) n = cap;
        if (n > 0) memcpy(out, g_upd_tag, (size_t)n);
        g_upd_tag[0] = '\0';
    }
    ReleaseSRWLockExclusive(&g_upd_lock);
    return n;
}
