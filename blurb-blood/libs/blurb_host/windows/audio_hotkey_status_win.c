#include <windows.h>
#include <mmsystem.h>
#include <shellapi.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "blurb_host.h"

// ---- 48 kHz procedural audio via WinMM waveOut ----
typedef struct {
    int16_t *samples;
    uint64_t n_frames;
    uint64_t sample_rate;
} WinAudioJob;

static DWORD WINAPI win_audio_thread(LPVOID param) {
    WinAudioJob *job = (WinAudioJob *)param;
    if (!job || !job->samples || job->n_frames == 0) { free(job); return 0; }
    WAVEFORMATEX wf = {0};
    wf.wFormatTag = WAVE_FORMAT_PCM;
    wf.nChannels = 1;
    wf.nSamplesPerSec = (DWORD)(job->sample_rate ? job->sample_rate : 48000);
    wf.wBitsPerSample = 16;
    wf.nBlockAlign = 2;
    wf.nAvgBytesPerSec = wf.nSamplesPerSec * wf.nBlockAlign;
    HWAVEOUT hwo = NULL;
    if (waveOutOpen(&hwo, WAVE_MAPPER, &wf, 0, 0, CALLBACK_NULL) == MMSYSERR_NOERROR && hwo) {
        WAVEHDR hdr = {0};
        hdr.lpData = (LPSTR)job->samples;
        hdr.dwBufferLength = (DWORD)(job->n_frames * sizeof(int16_t));
        if (waveOutPrepareHeader(hwo, &hdr, sizeof(hdr)) == MMSYSERR_NOERROR) {
            waveOutWrite(hwo, &hdr, sizeof(hdr));
            while (!(hdr.dwFlags & WHDR_DONE)) Sleep(8);
            waveOutUnprepareHeader(hwo, &hdr, sizeof(hdr));
        }
        waveOutClose(hwo);
    }
    free(job->samples);
    free(job);
    return 0;
}

uint64_t blurb_mac_play_pcm_f32(const float *pcm, uint64_t n_frames, uint64_t sample_rate) {
    if (!pcm || n_frames == 0 || n_frames > 480000) return 0;
    WinAudioJob *job = (WinAudioJob *)calloc(1, sizeof(WinAudioJob));
    int16_t *s16 = (int16_t *)malloc((size_t)(n_frames * sizeof(int16_t)));
    if (!job || !s16) { free(job); free(s16); return 0; }
    for (uint64_t i = 0; i < n_frames; i++) {
        float v = pcm[i];
        if (v > 1.0f) v = 1.0f;
        if (v < -1.0f) v = -1.0f;
        s16[i] = (int16_t)(v * 32767.0f);
    }
    job->samples = s16;
    job->n_frames = n_frames;
    job->sample_rate = sample_rate;
    HANDLE ht = CreateThread(NULL, 0, win_audio_thread, job, 0, NULL);
    if (!ht) { free(s16); free(job); return 0; }
    CloseHandle(ht);
    return 1;
}

// ---- Global Win32 Hotkeys (RegisterHotKey on dedicated message thread) ----
#define WIN_HK_MAX  8
#define WIN_HK_RING 32
#define WM_BLURB_REBIND (WM_APP + 10)

typedef struct {
    HANDLE thread;
    DWORD tid;
    _Atomic int running;
    uint64_t ring[WIN_HK_RING];
    _Atomic uint32_t head;
    _Atomic uint32_t tail;
    UINT slot_vk[WIN_HK_MAX];
    UINT slot_mod[WIN_HK_MAX];
} WinHotkeyCtx;

static UINT mac_kc_to_vk(uint64_t kc) {
    switch (kc) {
        case 0: return 'A'; case 1: return 'S'; case 2: return 'D'; case 3: return 'F';
        case 4: return 'H'; case 5: return 'G'; case 6: return 'Z'; case 7: return 'X';
        case 8: return 'C'; case 9: return 'V'; case 11: return 'B'; case 12: return 'Q';
        case 13: return 'W'; case 14: return 'E'; case 15: return 'R'; case 16: return 'Y';
        case 17: return 'T'; case 18: return '1'; case 19: return '2'; case 20: return '3';
        case 21: return '4'; case 22: return '6'; case 23: return '5'; case 31: return 'O';
        case 32: return 'U'; case 34: return 'I'; case 35: return 'P'; case 37: return 'L';
        case 38: return 'J'; case 40: return 'K'; case 45: return 'N'; case 46: return 'M';
        case 49: return VK_SPACE;
        default: return 0;
    }
}

static UINT bits_to_win_mods(uint64_t mb) {
    UINT m = MOD_NOREPEAT;
    if (mb & 1ULL) m |= MOD_SHIFT;
    if (mb & 2ULL) m |= MOD_CONTROL;
    if (mb & 4ULL) m |= MOD_ALT;
    if (mb & 8ULL) m |= MOD_WIN;
    return m;
}

static DWORD WINAPI win_hotkey_thread(LPVOID param) {
    WinHotkeyCtx *ctx = (WinHotkeyCtx *)param;
    MSG msg = {0};
    PeekMessageW(&msg, NULL, 0, 0, PM_NOREMOVE);
    for (int s = 1; s < WIN_HK_MAX; s++) {
        if (ctx->slot_vk[s]) RegisterHotKey(NULL, s, ctx->slot_mod[s], ctx->slot_vk[s]);
    }
    while (atomic_load(&ctx->running) && GetMessageW(&msg, NULL, 0, 0) > 0) {
        if (msg.message == WM_HOTKEY) {
            uint64_t slot = (uint64_t)msg.wParam;
            if (slot > 0 && slot < WIN_HK_MAX) {
                uint32_t h = atomic_load(&ctx->head);
                uint32_t nxt = (h + 1u) % WIN_HK_RING;
                if (nxt != atomic_load(&ctx->tail)) {
                    ctx->ring[h] = slot;
                    atomic_store(&ctx->head, nxt);
                }
            }
        } else if (msg.message == WM_BLURB_REBIND) {
            int s = (int)msg.wParam;
            if (s > 0 && s < WIN_HK_MAX) {
                UnregisterHotKey(NULL, s);
                if (ctx->slot_vk[s]) RegisterHotKey(NULL, s, ctx->slot_mod[s], ctx->slot_vk[s]);
            }
        }
    }
    for (int s = 1; s < WIN_HK_MAX; s++) UnregisterHotKey(NULL, s);
    return 0;
}

uint64_t blurb_mac_hotkey_start(void) {
    WinHotkeyCtx *ctx = (WinHotkeyCtx *)calloc(1, sizeof(WinHotkeyCtx));
    if (!ctx) return 0;
    atomic_store(&ctx->running, 1);
    ctx->slot_vk[1] = 'S'; ctx->slot_mod[1] = MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
    ctx->slot_vk[2] = 'N'; ctx->slot_mod[2] = MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
    ctx->slot_vk[3] = 'T'; ctx->slot_mod[3] = MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
    ctx->slot_vk[4] = 'U'; ctx->slot_mod[4] = MOD_ALT | MOD_SHIFT | MOD_NOREPEAT;
    ctx->thread = CreateThread(NULL, 0, win_hotkey_thread, ctx, 0, &ctx->tid);
    if (!ctx->thread) { free(ctx); return 0; }
    return (uint64_t)(uintptr_t)ctx;
}

uint64_t blurb_mac_hotkey_stop(uint64_t handle) {
    if (!handle) return 0;
    WinHotkeyCtx *ctx = (WinHotkeyCtx *)(uintptr_t)handle;
    atomic_store(&ctx->running, 0);
    PostThreadMessageW(ctx->tid, WM_QUIT, 0, 0);
    WaitForSingleObject(ctx->thread, 1000);
    CloseHandle(ctx->thread);
    free(ctx);
    return 1;
}

uint64_t blurb_mac_hotkey_set_slot(uint64_t handle, uint64_t slot, uint64_t keycode, uint64_t mod_bits) {
    if (!handle || slot == 0 || slot >= WIN_HK_MAX) return 0;
    WinHotkeyCtx *ctx = (WinHotkeyCtx *)(uintptr_t)handle;
    ctx->slot_vk[slot] = (keycode == 0xFFFF || mod_bits == 0) ? 0 : mac_kc_to_vk(keycode);
    ctx->slot_mod[slot] = bits_to_win_mods(mod_bits);
    PostThreadMessageW(ctx->tid, WM_BLURB_REBIND, (WPARAM)slot, 0);
    return 1;
}

uint64_t blurb_mac_hotkey_poll(uint64_t handle) {
    if (!handle) return 0;
    WinHotkeyCtx *ctx = (WinHotkeyCtx *)(uintptr_t)handle;
    uint32_t t = atomic_load(&ctx->tail);
    uint32_t h = atomic_load(&ctx->head);
    if (t == h) return 0;
    uint64_t slot = ctx->ring[t];
    atomic_store(&ctx->tail, (t + 1u) % WIN_HK_RING);
    return slot;
}

// ---- Windows System Tray Icon (Shell_NotifyIconW) ----
#define WM_BLURB_TRAY (WM_APP + 20)
typedef struct {
    HWND hwnd;
    HANDLE thread;
    DWORD tid;
    _Atomic uint64_t pending_cmd;
    _Atomic uint64_t open_count;
} WinStatusCtx;

static LRESULT CALLBACK win_tray_proc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    WinStatusCtx *ctx = (WinStatusCtx *)GetWindowLongPtrW(hwnd, GWLP_USERDATA);
    if (msg == WM_BLURB_TRAY && ctx) {
        if (lp == WM_LBUTTONUP) {
            atomic_store(&ctx->pending_cmd, 3ULL);
        } else if (lp == WM_RBUTTONUP || lp == WM_CONTEXTMENU) {
            HMENU hm = CreatePopupMenu();
            if (hm) {
                AppendMenuW(hm, MF_STRING, 1, L"Capture Screen Region (Alt+Shift+S)");
                AppendMenuW(hm, MF_STRING, 2, L"Quick Note (Alt+Shift+N)");
                AppendMenuW(hm, MF_SEPARATOR, 0, NULL);
                AppendMenuW(hm, MF_STRING, 3, L"Open Inbox (Alt+Shift+T)");
                AppendMenuW(hm, MF_STRING, 4, L"Settings...");
                AppendMenuW(hm, MF_STRING, 5, L"Preview HUD");
                AppendMenuW(hm, MF_SEPARATOR, 0, NULL);
                AppendMenuW(hm, MF_STRING, 6, L"Quit Blurb");
                POINT pt = {0, 0};
                GetCursorPos(&pt);
                SetForegroundWindow(hwnd);
                UINT cmd = (UINT)TrackPopupMenu(hm, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, NULL);
                DestroyMenu(hm);
                if (cmd >= 1 && cmd <= 6) atomic_store(&ctx->pending_cmd, (uint64_t)cmd);
            }
        }
        return 0;
    }
    return DefWindowProcW(hwnd, msg, wp, lp);
}

static DWORD WINAPI win_tray_thread(LPVOID param) {
    WinStatusCtx *ctx = (WinStatusCtx *)param;
    WNDCLASSW wc = {0};
    wc.lpfnWndProc = win_tray_proc;
    wc.hInstance = GetModuleHandleW(NULL);
    wc.lpszClassName = L"BlurbTrayHiddenWin";
    RegisterClassW(&wc);
    ctx->hwnd = CreateWindowExW(0, wc.lpszClassName, L"Blurb", 0, 0, 0, 0, 0, HWND_MESSAGE, NULL, wc.hInstance, NULL);
    SetWindowLongPtrW(ctx->hwnd, GWLP_USERDATA, (LONG_PTR)ctx);

    NOTIFYICONDATAW nid = {0};
    nid.cbSize = sizeof(nid);
    nid.hWnd = ctx->hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_BLURB_TRAY;
    nid.hIcon = LoadIconW(NULL, IDI_APPLICATION);
    wcsncpy(nid.szTip, L"Blurb", 127);
    Shell_NotifyIconW(NIM_ADD, &nid);

    MSG msg = {0};
    while (GetMessageW(&msg, NULL, 0, 0) > 0) {
        if (msg.message == WM_APP + 21) {
            uint64_t cnt = atomic_load(&ctx->open_count);
            if (cnt > 0) _snwprintf(nid.szTip, 127, L"Blurb (%llu open)", (unsigned long long)cnt);
            else wcsncpy(nid.szTip, L"Blurb", 127);
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    Shell_NotifyIconW(NIM_DELETE, &nid);
    if (ctx->hwnd) DestroyWindow(ctx->hwnd);
    return 0;
}

uint64_t blurb_mac_status_open(void) {
    // Safety net for dev console builds: detach Explorer-spawned console so GUI runs cleanly
    DWORD pids[2] = {0, 0};
    if (GetConsoleWindow() != NULL && GetConsoleProcessList(pids, 2) <= 1) {
        FreeConsole();
    }
    WinStatusCtx *ctx = (WinStatusCtx *)calloc(1, sizeof(WinStatusCtx));
    if (!ctx) return 0;
    ctx->thread = CreateThread(NULL, 0, win_tray_thread, ctx, 0, &ctx->tid);
    if (!ctx->thread) { free(ctx); return 0; }
    return (uint64_t)(uintptr_t)ctx;
}

uint64_t blurb_mac_status_set_badge(uint64_t handle, uint64_t open_count) {
    if (!handle) return 0;
    WinStatusCtx *ctx = (WinStatusCtx *)(uintptr_t)handle;
    atomic_store(&ctx->open_count, open_count);
    PostThreadMessageW(ctx->tid, WM_APP + 21, 0, 0);
    return 1;
}

uint64_t blurb_mac_status_poll(uint64_t handle) {
    if (!handle) return 0;
    WinStatusCtx *ctx = (WinStatusCtx *)(uintptr_t)handle;
    return atomic_exchange(&ctx->pending_cmd, 0ULL);
}

uint64_t blurb_mac_status_close(uint64_t handle) {
    if (!handle) return 0;
    WinStatusCtx *ctx = (WinStatusCtx *)(uintptr_t)handle;
    PostThreadMessageW(ctx->tid, WM_QUIT, 0, 0);
    WaitForSingleObject(ctx->thread, 1000);
    CloseHandle(ctx->thread);
    free(ctx);
    return 1;
}

// ---- Named Pipe IPC (\\.\pipe\blurb-ipc) ----
typedef struct {
    HANDLE thread;
    _Atomic int running;
    SRWLOCK lock;
    char msg[512];
    uint32_t msg_len;
} WinIpcCtx;

static DWORD WINAPI win_ipc_thread(LPVOID param) {
    WinIpcCtx *ctx = (WinIpcCtx *)param;
    while (atomic_load(&ctx->running)) {
        HANDLE hp = CreateNamedPipeW(L"\\\\.\\pipe\\blurb-ipc", PIPE_ACCESS_INBOUND,
            PIPE_TYPE_BYTE | PIPE_WAIT, 4, 0, 1024, 250, NULL);
        if (hp == INVALID_HANDLE_VALUE) { Sleep(250); continue; }
        if (ConnectNamedPipe(hp, NULL) || GetLastError() == ERROR_PIPE_CONNECTED) {
            char buf[512] = {0};
            DWORD rd = 0;
            if (ReadFile(hp, buf, sizeof(buf) - 1, &rd, NULL) && rd > 0) {
                AcquireSRWLockExclusive(&ctx->lock);
                memcpy(ctx->msg, buf, rd);
                ctx->msg[rd] = '\0';
                ctx->msg_len = (uint32_t)rd;
                ReleaseSRWLockExclusive(&ctx->lock);
            }
        }
        DisconnectNamedPipe(hp);
        CloseHandle(hp);
    }
    return 0;
}

uint64_t blurb_mac_ipc_listen(const uint8_t *path, uint64_t len) {
    (void)path; (void)len;
    WinIpcCtx *ctx = (WinIpcCtx *)calloc(1, sizeof(WinIpcCtx));
    if (!ctx) return 0;
    InitializeSRWLock(&ctx->lock);
    atomic_store(&ctx->running, 1);
    ctx->thread = CreateThread(NULL, 0, win_ipc_thread, ctx, 0, NULL);
    if (!ctx->thread) { free(ctx); return 0; }
    return (uint64_t)(uintptr_t)ctx;
}

uint64_t blurb_mac_ipc_poll(uint64_t handle, uint8_t *out, uint64_t cap) {
    if (!handle || !out || cap == 0) return 0;
    WinIpcCtx *ctx = (WinIpcCtx *)(uintptr_t)handle;
    uint64_t n = 0;
    AcquireSRWLockExclusive(&ctx->lock);
    if (ctx->msg_len > 0) {
        n = ctx->msg_len;
        if (n > cap) n = cap;
        memcpy(out, ctx->msg, (size_t)n);
        ctx->msg_len = 0;
    }
    ReleaseSRWLockExclusive(&ctx->lock);
    return n;
}

uint64_t blurb_mac_ipc_close(uint64_t handle) {
    if (!handle) return 0;
    WinIpcCtx *ctx = (WinIpcCtx *)(uintptr_t)handle;
    atomic_store(&ctx->running, 0);
    CloseHandle(ctx->thread);
    free(ctx);
    return 1;
}

uint64_t blurb_mac_ipc_send(const uint8_t *path, uint64_t path_len, const uint8_t *msg, uint64_t msg_len) {
    (void)path; (void)path_len;
    if (!msg || msg_len == 0) return 0;
    HANDLE hp = CreateFileW(L"\\\\.\\pipe\\blurb-ipc", GENERIC_WRITE, 0, NULL, OPEN_EXISTING, 0, NULL);
    if (hp == INVALID_HANDLE_VALUE) return 0;
    DWORD wr = 0;
    BOOL ok = WriteFile(hp, msg, (DWORD)msg_len, &wr, NULL);
    CloseHandle(hp);
    return ok ? 1 : 0;
}
