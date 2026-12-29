#ifndef BLURB_HOST_H
#define BLURB_HOST_H

#include <stdint.h>

// ---- Clock & sleep ----
uint64_t blurb_mac_now_ns(void);
uint64_t blurb_mac_epoch_ms(void);
void     blurb_mac_sleep_ms(uint64_t ms);

// ---- Clipboard, frontmost app, haptics, Dock, privacy, Finder ----
uint64_t blurb_mac_pb_write_png_file(const uint8_t *path, uint64_t path_len);
uint64_t blurb_mac_pb_write_text(const uint8_t *utf8, uint64_t len);
uint64_t blurb_mac_frontmost_app_name(uint8_t *out, uint64_t cap);
uint64_t blurb_mac_haptic(uint64_t kind);
uint64_t blurb_mac_set_dock_visible(uint64_t visible);
uint64_t blurb_mac_open_privacy_pane(uint64_t kind);
uint64_t blurb_mac_reveal_path(const uint8_t *path, uint64_t len, uint64_t select_file);
uint64_t blurb_mac_open_url(const uint8_t *url, uint64_t len);
uint64_t blurb_mac_screen_cap_trusted(void);
uint64_t blurb_mac_ax_trusted(void);
uint64_t blurb_mac_request_screen_cap(void);
uint64_t blurb_mac_request_ax(void);
uint64_t blurb_mac_activate_app(void);
uint64_t blurb_mac_attach_console(void);
uint64_t blurb_mac_is_windows(void);
uint64_t blurb_mac_exe_dir(uint8_t *out, uint64_t cap);

// ---- Multi-display cursor tracking ----
// Writes [frame_x, frame_y, frame_w, frame_h, safe_top, scale, has_notch] into out (cap >= 7).
uint64_t blurb_mac_cursor_display(double *out, uint64_t cap);

// ---- CoreAudio / AVAudioEngine procedural PCM output ----
uint64_t blurb_mac_play_pcm_f32(const float *pcm, uint64_t n_frames, uint64_t sample_rate);

// ---- Global Carbon / Win32 hotkeys ----
// slot: 1=Capture, 2=QuickNote, 3=ToggleInbox, 4=UiMode
// mod_bits: bit0=Shift, bit1=Ctrl, bit2=Alt/Opt, bit3=Cmd
uint64_t blurb_mac_hotkey_start(void);
uint64_t blurb_mac_hotkey_stop(uint64_t handle);
uint64_t blurb_mac_hotkey_set_slot(uint64_t handle, uint64_t slot, uint64_t keycode, uint64_t mod_bits);
uint64_t blurb_mac_hotkey_poll(uint64_t handle);

// ---- NSStatusBar menu bar item ----
// Commands: 1=Capture, 2=QuickNote, 3=OpenInbox, 4=OpenSettings, 5=ShowHud, 6=Quit
uint64_t blurb_mac_status_open(void);
uint64_t blurb_mac_status_set_badge(uint64_t handle, uint64_t open_count);
uint64_t blurb_mac_status_poll(uint64_t handle);
uint64_t blurb_mac_status_close(uint64_t handle);

// ---- Native interactive capture reticle + UI Mode AX Inspector + ScreenCaptureKit PNG ----
uint64_t blurb_mac_picker_open(void);
uint64_t blurb_mac_picker_poll(uint64_t *out_display_id, uint64_t did_cap, double *out_rect, uint64_t rect_cap);
uint64_t blurb_mac_ui_picker_open(void);
uint64_t blurb_mac_ui_picker_poll(
    uint64_t *out_display_id, uint64_t did_cap,
    double *out_rect, uint64_t rect_cap,
    uint8_t *out_meta, uint64_t meta_cap,
    uint64_t *out_meta_len, uint64_t len_cap
);
uint64_t blurb_mac_capture_rect_png(
    uint64_t display_id,
    double x, double y, double w, double h,
    const uint8_t *out_path, uint64_t out_len,
    uint64_t *out_wh, uint64_t wh_cap
);

// ---- Native macOS NSDraggingSession file drag-out ----
uint64_t blurb_mac_start_file_drag(const uint8_t *path, uint64_t path_len);

// ---- Unix-domain socket IPC ----
uint64_t blurb_mac_ipc_listen(const uint8_t *path, uint64_t len);
uint64_t blurb_mac_ipc_poll(uint64_t handle, uint8_t *out, uint64_t cap);
uint64_t blurb_mac_ipc_close(uint64_t handle);
uint64_t blurb_mac_ipc_send(const uint8_t *path, uint64_t path_len, const uint8_t *msg, uint64_t msg_len);

// ---- Quiet background GitHub Releases update check ----
uint64_t blurb_mac_update_check_start(const uint8_t *repo, uint64_t len);
uint64_t blurb_mac_update_check_poll(uint8_t *out, uint64_t cap);

// ---- Native Liquid Glass Floating Capture Bar & Square Floating Stack ----
// Actions: 1=NoteSubmit, 2=PromoteTodo, 3=Annotate, 4=Copy, 5=CycleStack, 6=TogglePin, 7=OpenInbox,
// 8=Dismissed, 9=SetDock, 10=PopItem, 11=SelectItem, 12=ClearUnpinned, 13=CyclePrev, 14=CopyAgent, 15=UiMode
uint64_t blurb_mac_bar_show(
    uint64_t item_id,
    const uint8_t *png_path, uint64_t png_len,
    const uint8_t *dims, uint64_t dims_len,
    const uint8_t *src_app, uint64_t src_len,
    uint64_t pos_mode, uint64_t auto_hide_secs,
    uint64_t stack_count, uint64_t stack_idx,
    uint64_t accent_hex, uint64_t light_glass
);
uint64_t blurb_mac_bar_show_toast(const uint8_t *msg, uint64_t msg_len, uint64_t is_agent, uint64_t pos_mode, uint64_t accent_hex, uint64_t light_glass);
uint64_t blurb_mac_bar_open_note(uint64_t item_id, uint64_t pos_mode, uint64_t accent_hex, uint64_t light_glass);
uint64_t blurb_mac_bar_hide(void);
uint64_t blurb_mac_bar_poll(
    uint64_t *out_item_id, uint64_t id_cap,
    uint8_t *out_text, uint64_t text_cap,
    uint64_t *out_text_len, uint64_t len_cap
);
uint64_t blurb_mac_bar_snapshot(const uint8_t *out_png, uint64_t out_len, uint64_t light_glass);

uint64_t blurb_mac_stack_show(
    uint64_t item_id,
    const uint8_t *png_path, uint64_t png_len,
    uint64_t dock_idx, uint64_t auto_hide_secs,
    uint64_t stack_count, uint64_t stack_idx,
    uint64_t accent_hex, uint64_t light_glass
);
uint64_t blurb_mac_stack_set_burst(
    const uint64_t *item_ids, uint64_t count,
    const uint64_t *pinned_flags, uint64_t pinned_cap,
    const uint8_t *paths_nl, uint64_t paths_len
);
uint64_t blurb_mac_stack_hide(void);
uint64_t blurb_mac_stack_snapshot(const uint8_t *out_png, uint64_t out_len, uint64_t light_glass);

#endif
