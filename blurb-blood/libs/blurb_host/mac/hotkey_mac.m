#import <AppKit/AppKit.h>
#import <Carbon/Carbon.h>
#import <Foundation/Foundation.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <string.h>
#include "blurb_host.h"

// Zero-permission global macOS hotkeys via Carbon RegisterEventHotKey
// (same official API used by Rune, Raycast, Alfred, and CleanShot X —
// works immediately on first launch with NO Accessibility or Input Monitoring prompts!).

#define BLURB_MAX_SLOTS 8
#define BLURB_HK_RING   32
#define BLURB_HK_SIG    0x424C5242u // 'BLRB'

typedef struct {
    EventHandlerRef handler;
    EventHotKeyRef refs[BLURB_MAX_SLOTS];
    uint64_t ring[BLURB_HK_RING];
    _Atomic uint32_t head;
    _Atomic uint32_t tail;
} BlurbHotkeyCtx;

static UInt32 blurb_bits_to_carbon_mods(uint64_t mod_bits) {
    UInt32 m = 0;
    if (mod_bits & 1ULL) m |= shiftKey;
    if (mod_bits & 2ULL) m |= controlKey;
    if (mod_bits & 4ULL) m |= optionKey;
    if (mod_bits & 8ULL) m |= cmdKey;
    return m;
}

static OSStatus blurb_carbon_hotkey_handler(EventHandlerCallRef next, EventRef event, void *userData) {
    (void)next;
    BlurbHotkeyCtx *ctx = (BlurbHotkeyCtx *)userData;
    if (!ctx) return noErr;

    EventHotKeyID hkID;
    OSStatus err = GetEventParameter(
        event,
        kEventParamDirectObject,
        typeEventHotKeyID,
        NULL,
        sizeof(hkID),
        NULL,
        &hkID
    );
    if (err != noErr || hkID.signature != BLURB_HK_SIG) return eventNotHandledErr;

    uint64_t slot = (uint64_t)hkID.id;
    if (slot > 0 && slot < BLURB_MAX_SLOTS) {
        uint32_t h = atomic_load_explicit(&ctx->head, memory_order_relaxed);
        uint32_t nxt = (h + 1) % BLURB_HK_RING;
        if (nxt != atomic_load_explicit(&ctx->tail, memory_order_acquire)) {
            ctx->ring[h] = slot;
            atomic_store_explicit(&ctx->head, nxt, memory_order_release);
        }
        // Wake AppKit event loop immediately so Blood drains the hotkey with <1ms latency
        if (NSApp) {
            NSEvent *wake = [NSEvent otherEventWithType:NSEventTypeApplicationDefined
                                               location:NSZeroPoint
                                          modifierFlags:0
                                              timestamp:0
                                           windowNumber:0
                                                context:nil
                                                subtype:0
                                                  data1:0
                                                  data2:0];
            if (wake) [NSApp postEvent:wake atStart:NO];
        }
    }
    return noErr;
}

static void blurb_register_slot_main(BlurbHotkeyCtx *ctx, uint64_t slot, uint64_t keycode, uint64_t mod_bits) {
    if (!ctx || slot == 0 || slot >= BLURB_MAX_SLOTS) return;
    if (ctx->refs[slot]) {
        UnregisterEventHotKey(ctx->refs[slot]);
        ctx->refs[slot] = NULL;
    }
    if (keycode == 0xFFFF || mod_bits == 0) return;

    EventHotKeyID hkID;
    hkID.signature = BLURB_HK_SIG;
    hkID.id = (UInt32)slot;
    EventHotKeyRef ref = NULL;
    OSStatus st = RegisterEventHotKey(
        (UInt32)keycode,
        blurb_bits_to_carbon_mods(mod_bits),
        hkID,
        GetApplicationEventTarget(),
        0,
        &ref
    );
    if (st == noErr && ref) {
        ctx->refs[slot] = ref;
    }
}

uint64_t blurb_mac_hotkey_start(void) {
    BlurbHotkeyCtx *ctx = (BlurbHotkeyCtx *)calloc(1, sizeof(BlurbHotkeyCtx));
    if (!ctx) return 0;

    dispatch_block_t install = ^{
        EventTypeSpec spec;
        spec.eventClass = kEventClassKeyboard;
        spec.eventKind = kEventHotKeyPressed;
        InstallApplicationEventHandler(
            NewEventHandlerUPP(blurb_carbon_hotkey_handler),
            1,
            &spec,
            ctx,
            &ctx->handler
        );
        // Defaults: Opt+Shift+S (kc=1), Opt+Shift+N (kc=45), Opt+Shift+T (kc=17), Opt+Shift+U (kc=32, UI Mode!)
        blurb_register_slot_main(ctx, 1, 1ULL, 5ULL);
        blurb_register_slot_main(ctx, 2, 45ULL, 5ULL);
        blurb_register_slot_main(ctx, 3, 17ULL, 5ULL);
        blurb_register_slot_main(ctx, 4, 32ULL, 5ULL);
    };
    if ([NSThread isMainThread]) install();
    else dispatch_sync(dispatch_get_main_queue(), install);

    return (uint64_t)(uintptr_t)ctx;
}

uint64_t blurb_mac_hotkey_stop(uint64_t handle) {
    if (!handle) return 0;
    BlurbHotkeyCtx *ctx = (BlurbHotkeyCtx *)(uintptr_t)handle;
    dispatch_block_t teardown = ^{
        for (int s = 1; s < BLURB_MAX_SLOTS; s++) {
            if (ctx->refs[s]) {
                UnregisterEventHotKey(ctx->refs[s]);
                ctx->refs[s] = NULL;
            }
        }
        if (ctx->handler) {
            RemoveEventHandler(ctx->handler);
            ctx->handler = NULL;
        }
    };
    if ([NSThread isMainThread]) teardown();
    else dispatch_sync(dispatch_get_main_queue(), teardown);
    free(ctx);
    return 1;
}

uint64_t blurb_mac_hotkey_set_slot(uint64_t handle, uint64_t slot, uint64_t keycode, uint64_t mod_bits) {
    if (!handle || slot == 0 || slot >= BLURB_MAX_SLOTS) return 0;
    BlurbHotkeyCtx *ctx = (BlurbHotkeyCtx *)(uintptr_t)handle;
    dispatch_block_t upd = ^{
        blurb_register_slot_main(ctx, slot, keycode, mod_bits);
    };
    if ([NSThread isMainThread]) upd();
    else dispatch_async(dispatch_get_main_queue(), upd);
    return 1;
}

uint64_t blurb_mac_hotkey_poll(uint64_t handle) {
    if (!handle) return 0;
    BlurbHotkeyCtx *ctx = (BlurbHotkeyCtx *)(uintptr_t)handle;
    uint32_t t = atomic_load_explicit(&ctx->tail, memory_order_relaxed);
    uint32_t h = atomic_load_explicit(&ctx->head, memory_order_acquire);
    if (t == h) return 0;
    uint64_t slot = ctx->ring[t];
    atomic_store_explicit(&ctx->tail, (t + 1) % BLURB_HK_RING, memory_order_release);
    return slot;
}
