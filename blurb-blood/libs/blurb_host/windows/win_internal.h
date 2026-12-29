#ifndef BLURB_WIN_INTERNAL_H
#define BLURB_WIN_INTERNAL_H

#include <windows.h>
#include <stdint.h>

#ifndef DWMWA_USE_IMMERSIVE_DARK_MODE
#define DWMWA_USE_IMMERSIVE_DARK_MODE 20
#endif
#ifndef DWMWA_WINDOW_CORNER_PREFERENCE
#define DWMWA_WINDOW_CORNER_PREFERENCE 33
#endif
#ifndef DWMWA_BORDER_COLOR
#define DWMWA_BORDER_COLOR 34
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
#define DWMSBT_TRANSIENTWINDOW 3
#endif

// Decode a UTF-8 PNG file into a 32-bit PBGRA DIB HBITMAP via WIC.
HBITMAP blurb_win_load_png(const char *utf8_path, int *out_w, int *out_h);
void    blurb_win_blend_rect(HDC hdc, RECT r, COLORREF col, BYTE alpha);
void    blurb_win_draw_bmp_fit(HDC hdc, HBITMAP bmp, int bw, int bh, RECT dst);

#endif
