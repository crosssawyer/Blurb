#import <AppKit/AppKit.h>
#import <Foundation/Foundation.h>
#include <math.h>
#include <stdatomic.h>
#include <stdlib.h>
#include "blurb_host.h"

#define BLURB_STATUS_RING 16

static float blurb_sdf_rounded_box(float px, float py, float cx, float cy, float hx, float hy, float r) {
    float qx = fabsf(px - cx) - hx + r;
    float qy = fabsf(py - cy) - hy + r;
    float ox = qx > 0.0f ? qx : 0.0f;
    float oy = qy > 0.0f ? qy : 0.0f;
    float m = qx > qy ? qx : qy;
    return hypotf(ox, oy) + (m < 0.0f ? m : 0.0f) - r;
}

static float blurb_sdf_triangle(float px, float py, float ax, float ay, float bx, float by, float cx, float cy) {
    float e0x = bx - ax, e0y = by - ay;
    float e1x = cx - bx, e1y = cy - by;
    float e2x = ax - cx, e2y = ay - cy;
    float v0x = px - ax, v0y = py - ay;
    float v1x = px - bx, v1y = py - by;
    float v2x = px - cx, v2y = py - cy;

    float t0 = (v0x * e0x + v0y * e0y) / (e0x * e0x + e0y * e0y);
    t0 = t0 < 0.0f ? 0.0f : (t0 > 1.0f ? 1.0f : t0);
    float pq0x = v0x - e0x * t0, pq0y = v0y - e0y * t0;

    float t1 = (v1x * e1x + v1y * e1y) / (e1x * e1x + e1y * e1y);
    t1 = t1 < 0.0f ? 0.0f : (t1 > 1.0f ? 1.0f : t1);
    float pq1x = v1x - e1x * t1, pq1y = v1y - e1y * t1;

    float t2 = (v2x * e2x + v2y * e2y) / (e2x * e2x + e2y * e2y);
    t2 = t2 < 0.0f ? 0.0f : (t2 > 1.0f ? 1.0f : t2);
    float pq2x = v2x - e2x * t2, pq2y = v2y - e2y * t2;

    float s = (e0x * e2y - e0y * e2x) >= 0.0f ? 1.0f : -1.0f;
    float d0a = pq0x * pq0x + pq0y * pq0y;
    float d0b = s * (v0x * e0y - v0y * e0x);
    float d1a = pq1x * pq1x + pq1y * pq1y;
    float d1b = s * (v1x * e1y - v1y * e1x);
    float d2a = pq2x * pq2x + pq2y * pq2y;
    float d2b = s * (v2x * e2y - v2y * e2x);

    float min_d2 = d0a < d1a ? (d0a < d2a ? d0a : d2a) : (d1a < d2a ? d1a : d2a);
    float min_side = d0b < d1b ? (d0b < d2b ? d0b : d2b) : (d1b < d2b ? d1b : d2b);
    return -sqrtf(min_d2) * (min_side >= 0.0f ? 1.0f : -1.0f);
}

// Pixel-for-pixel port of Rune Blurb's crisp 44x44 @2x SDF "Drop Blurb" template icon.
static NSImage *blurb_make_tray_icon(void) {
    const int SIZE = 44;
    NSBitmapImageRep *rep = [[NSBitmapImageRep alloc]
        initWithBitmapDataPlanes:NULL
                      pixelsWide:SIZE
                      pixelsHigh:SIZE
                   bitsPerSample:8
                 samplesPerPixel:4
                        hasAlpha:YES
                        isPlanar:NO
                  colorSpaceName:NSCalibratedRGBColorSpace
                     bytesPerRow:SIZE * 4
                    bitsPerPixel:32];
    if (!rep) return nil;
    unsigned char *px = rep.bitmapData;
    const float scale = 28.0f / (float)SIZE;
    const float aa = scale;

    for (int y = 0; y < SIZE; y++) {
        float v = 28.0f - ((float)y + 0.5f) * scale;
        for (int x = 0; x < SIZE; x++) {
            float u = ((float)x + 0.5f) * scale;
            float d_notch = blurb_sdf_rounded_box(u, v, 14.0f, 24.8f, 8.0f, 1.3f, 1.3f);
            float d_body = blurb_sdf_rounded_box(u, v, 14.0f, 13.0f, 11.0f, 7.0f, 4.0f);
            float d_tail = blurb_sdf_triangle(u, v, 8.9f, 6.8f, 8.4f, 2.2f, 13.6f, 6.8f);
            float d_union = d_body < d_tail ? d_body : d_tail;
            float d_blurb_stroke = fabsf(d_union) - 1.2f;
            float d_dot = hypotf(u - 10.2f, v - 13.1f) - 1.7f;
            float d_dash = blurb_sdf_rounded_box(u, v, 17.1f, 13.05f, 3.1f, 1.25f, 1.25f);

            float d = d_notch;
            if (d_blurb_stroke < d) d = d_blurb_stroke;
            if (d_dot < d) d = d_dot;
            if (d_dash < d) d = d_dash;

            float cov = (0.5f * aa - d) / aa;
            if (cov < 0.0f) cov = 0.0f;
            if (cov > 1.0f) cov = 1.0f;
            unsigned char a = (unsigned char)lroundf(cov * 250.0f);
            int idx = (y * SIZE + x) * 4;
            px[idx + 0] = 0;
            px[idx + 1] = 0;
            px[idx + 2] = 0;
            px[idx + 3] = a;
        }
    }

    NSImage *img = [[NSImage alloc] initWithSize:NSMakeSize(18.0, 18.0)];
    [img addRepresentation:rep];
    [img setTemplate:YES];
    return img;
}

@interface BlurbStatusTarget : NSObject {
@public
    NSStatusItem *item;
    uint64_t ring[BLURB_STATUS_RING];
    _Atomic uint32_t head;
    _Atomic uint32_t tail;
}
- (void)pushCmd:(uint64_t)cmd;
- (void)onCapture:(id)sender;
- (void)onQuickNote:(id)sender;
- (void)onOpenInbox:(id)sender;
- (void)onOpenSettings:(id)sender;
- (void)onShowHud:(id)sender;
- (void)onQuit:(id)sender;
@end

@implementation BlurbStatusTarget

- (void)pushCmd:(uint64_t)cmd {
    uint32_t h = atomic_load_explicit(&head, memory_order_relaxed);
    uint32_t next = (h + 1) % BLURB_STATUS_RING;
    if (next != atomic_load_explicit(&tail, memory_order_acquire)) {
        ring[h] = cmd;
        atomic_store_explicit(&head, next, memory_order_release);
    }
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

- (void)onCapture:(id)sender      { (void)sender; [self pushCmd:1]; }
- (void)onQuickNote:(id)sender    { (void)sender; [self pushCmd:2]; }
- (void)onOpenInbox:(id)sender    { (void)sender; [self pushCmd:3]; }
- (void)onOpenSettings:(id)sender { (void)sender; [self pushCmd:4]; }
- (void)onShowHud:(id)sender      { (void)sender; [self pushCmd:5]; }
- (void)onQuit:(id)sender         { (void)sender; [self pushCmd:6]; }

@end

static NSMenuItem *blurb_make_item(NSString *title, SEL action, id target, NSString *keyEq) {
    NSMenuItem *mi = [[NSMenuItem alloc] initWithTitle:title action:action keyEquivalent:keyEq];
    mi.target = target;
    return mi;
}

uint64_t blurb_mac_status_open(void) {
    @autoreleasepool {
        __block BlurbStatusTarget *tgt = [[BlurbStatusTarget alloc] init];
        dispatch_block_t setup = ^{
            NSStatusItem *si = [[NSStatusBar systemStatusBar] statusItemWithLength:NSVariableStatusItemLength];
            if (si.button) {
                NSImage *icon = blurb_make_tray_icon();
                if (icon) {
                    si.button.image = icon;
                } else {
                    si.button.title = @"Blurb";
                }
            }
            NSMenu *menu = [[NSMenu alloc] initWithTitle:@"Blurb"];
            [menu addItem:blurb_make_item(@"Capture Screen (⌥⇧S)", @selector(onCapture:), tgt, @"")];
            [menu addItem:blurb_make_item(@"Quick Note (⌥⇧N)", @selector(onQuickNote:), tgt, @"")];
            [menu addItem:[NSMenuItem separatorItem]];
            [menu addItem:blurb_make_item(@"Open Blurb (⌥⇧T)", @selector(onOpenInbox:), tgt, @"")];
            [menu addItem:blurb_make_item(@"Show Capture HUD", @selector(onShowHud:), tgt, @"")];
            [menu addItem:blurb_make_item(@"Settings (⌘,)", @selector(onOpenSettings:), tgt, @",")];
            [menu addItem:[NSMenuItem separatorItem]];
            [menu addItem:blurb_make_item(@"Quit Blurb", @selector(onQuit:), tgt, @"q")];
            si.menu = menu;
            tgt->item = si;
        };
        if ([NSThread isMainThread]) setup();
        else dispatch_sync(dispatch_get_main_queue(), setup);
        return (uint64_t)(uintptr_t)(__bridge_retained void *)tgt;
    }
}

uint64_t blurb_mac_status_set_badge(uint64_t handle, uint64_t open_count) {
    if (!handle) return 0;
    @autoreleasepool {
        BlurbStatusTarget *tgt = (__bridge BlurbStatusTarget *)(void *)(uintptr_t)handle;
        dispatch_block_t blk = ^{
            if (tgt->item && tgt->item.button) {
                tgt->item.button.title = open_count > 0
                    ? [NSString stringWithFormat:@" %llu", (unsigned long long)open_count]
                    : @"";
            }
        };
        if ([NSThread isMainThread]) blk();
        else dispatch_async(dispatch_get_main_queue(), blk);
        return 1;
    }
}

uint64_t blurb_mac_status_poll(uint64_t handle) {
    if (!handle) return 0;
    BlurbStatusTarget *tgt = (__bridge BlurbStatusTarget *)(void *)(uintptr_t)handle;
    uint32_t t = atomic_load_explicit(&tgt->tail, memory_order_relaxed);
    uint32_t h = atomic_load_explicit(&tgt->head, memory_order_acquire);
    if (t == h) return 0;
    uint64_t cmd = tgt->ring[t];
    atomic_store_explicit(&tgt->tail, (t + 1) % BLURB_STATUS_RING, memory_order_release);
    return cmd;
}

uint64_t blurb_mac_status_close(uint64_t handle) {
    if (!handle) return 0;
    @autoreleasepool {
        BlurbStatusTarget *tgt = (__bridge_transfer BlurbStatusTarget *)(void *)(uintptr_t)handle;
        dispatch_block_t blk = ^{
            if (tgt->item) {
                [[NSStatusBar systemStatusBar] removeStatusItem:tgt->item];
                tgt->item = nil;
            }
        };
        if ([NSThread isMainThread]) blk();
        else dispatch_sync(dispatch_get_main_queue(), blk);
        return 1;
    }
}
