#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>
#import <QuartzCore/QuartzCore.h>
#include <math.h>
#include <os/lock.h>
#include <string.h>
#include "blurb_host.h"
#include "floating_bar_views.h"

#define BAR_RING_CAP 16
#define BAR_TEXT_CAP 1024

typedef struct {
    uint64_t action;
    uint64_t item_id;
    uint32_t text_len;
    char text[BAR_TEXT_CAP];
} BarEvent;

static BarEvent g_bar_ring[BAR_RING_CAP];
static uint32_t g_bar_head = 0, g_bar_tail = 0, g_bar_count = 0;
static os_unfair_lock g_bar_lock = OS_UNFAIR_LOCK_INIT;

void blurb_bar_wake_app(void) {
    if (!NSApp) return;
    NSEvent *wake = [NSEvent otherEventWithType:NSEventTypeApplicationDefined
                                       location:NSZeroPoint modifierFlags:0 timestamp:0
                                   windowNumber:0 context:nil subtype:0 data1:0 data2:0];
    if (wake) [NSApp postEvent:wake atStart:NO];
}

void blurb_bar_enqueue_event(uint64_t action, uint64_t item_id, NSString * _Nullable text) {
    os_unfair_lock_lock(&g_bar_lock);
    if (g_bar_count >= BAR_RING_CAP) {
        g_bar_head = (g_bar_head + 1u) % BAR_RING_CAP;
        g_bar_count--;
    }
    BarEvent *ev = &g_bar_ring[g_bar_tail];
    ev->action = action;
    ev->item_id = item_id;
    ev->text_len = 0;
    if (text.length > 0) {
        const char *u = text.UTF8String;
        if (u) {
            size_t n = strlen(u);
            if (n >= BAR_TEXT_CAP) n = BAR_TEXT_CAP - 1;
            memcpy(ev->text, u, n);
            ev->text[n] = '\0';
            ev->text_len = (uint32_t)n;
        }
    }
    g_bar_tail = (g_bar_tail + 1u) % BAR_RING_CAP;
    g_bar_count++;
    os_unfair_lock_unlock(&g_bar_lock);
    blurb_bar_wake_app();
}

uint64_t blurb_mac_bar_poll(
    uint64_t *out_item_id, uint64_t id_cap,
    uint8_t *out_text, uint64_t text_cap,
    uint64_t *out_text_len, uint64_t len_cap
) {
    os_unfair_lock_lock(&g_bar_lock);
    if (g_bar_count == 0) { os_unfair_lock_unlock(&g_bar_lock); return 0; }
    BarEvent ev = g_bar_ring[g_bar_head];
    g_bar_head = (g_bar_head + 1u) % BAR_RING_CAP;
    g_bar_count--;
    os_unfair_lock_unlock(&g_bar_lock);

    if (out_item_id && id_cap >= 1) out_item_id[0] = ev.item_id;
    uint64_t n = ev.text_len;
    if (out_text && text_cap > 0 && n > 0) {
        if (n > text_cap) n = text_cap;
        memcpy(out_text, ev.text, (size_t)n);
    } else { n = 0; }
    if (out_text_len && len_cap >= 1) out_text_len[0] = n;
    return ev.action;
}

NSString *blurb_bar_str(const uint8_t * _Nullable p, uint64_t n) {
    if (!p || n == 0) return @"";
    return [[NSString alloc] initWithBytes:p length:(NSUInteger)n encoding:NSUTF8StringEncoding] ?: @"";
}

NSScreen * _Nullable blurb_bar_cursor_screen(void) {
    NSPoint loc = [NSEvent mouseLocation];
    for (NSScreen *s in [NSScreen screens]) {
        if (NSPointInRect(loc, s.frame)) return s;
    }
    return [NSScreen mainScreen] ?: [[NSScreen screens] firstObject];
}

void blurb_bar_notch_geometry(NSScreen * _Nullable scr, CGFloat *outW, CGFloat *outH) {
    CGFloat nh = 34.0, nw = 192.0;
    if (scr) {
        if (@available(macOS 12.0, *)) {
            if (scr.safeAreaInsets.top > 18.0) {
                nh = round(scr.safeAreaInsets.top);
                CGFloat lw = scr.auxiliaryTopLeftArea.size.width;
                CGFloat rw = scr.auxiliaryTopRightArea.size.width;
                if (lw > 10.0 && rw > 10.0) {
                    CGFloat gap = scr.frame.size.width - lw - rw;
                    if (gap >= 140.0 && gap <= 260.0) nw = round(gap);
                }
            }
        }
    }
    if (outW) *outW = nw;
    if (outH) *outH = nh;
}

NSColor *blurb_bar_finish_rim_color(uint64_t finishMode, uint32_t accentHex, BOOL lightMode) {
    if (finishMode == 1) return [NSColor colorWithSRGBRed:0.56 green:0.78 blue:1.0 alpha:0.46];
    if (finishMode == 2) return blurb_rgb_color(accentHex ? accentHex : 0xCE4559u, 0.56);
    if (finishMode == 3) return [NSColor colorWithSRGBRed:0.84 green:0.90 blue:0.98 alpha:0.42];
    return lightMode ? [NSColor colorWithWhite:1.0 alpha:0.42] : [NSColor colorWithWhite:1.0 alpha:0.20];
}

void blurb_bar_haptic(NSHapticFeedbackPattern pat) {
    [[NSHapticFeedbackManager defaultPerformer] performFeedbackPattern:pat
                                                       performanceTime:NSHapticFeedbackPerformanceTimeNow];
}

void blurb_bar_main_async(dispatch_block_t blk) {
    if ([NSThread isMainThread]) blk();
    else dispatch_async(dispatch_get_main_queue(), blk);
}

BlurbFloatingPanel *blurb_bar_make_panel(NSRect frame, BOOL hasShadow, NSInteger level) {
    BlurbFloatingPanel *p = [[BlurbFloatingPanel alloc]
        initWithContentRect:frame
                  styleMask:NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel
                    backing:NSBackingStoreBuffered
                      defer:NO];
    p.allowsKey = YES;
    p.floatingPanel = YES;
    p.hidesOnDeactivate = NO;
    p.opaque = NO;
    p.backgroundColor = [NSColor clearColor];
    p.hasShadow = hasShadow;
    p.level = level;
    p.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces |
                           NSWindowCollectionBehaviorFullScreenAuxiliary |
                           NSWindowCollectionBehaviorStationary;
    p.acceptsMouseMovedEvents = YES;
    return p;
}

BlurbBarButton *blurb_bar_add_btn(NSView *parent, NSRect frame, NSString * _Nullable label, NSString * _Nullable sym, BOOL primary, BOOL subtle, BOOL puck, NSString * _Nullable tip, void (^onPress)(void)) {
    BlurbBarButton *b = [[BlurbBarButton alloc] initWithFrame:frame];
    b.label = label;
    b.symbolName = sym;
    b.primary = primary;
    b.subtle = subtle;
    b.puck = puck;
    b.toolTip = tip;
    b.onPress = onPress;
    [parent addSubview:b];
    return b;
}

BOOL blurb_bar_write_view_png(NSView *v, NSString *dst, NSColor * _Nullable pillBg) {
    NSRect b = v.bounds;
    if (dst.length == 0 || b.size.width < 1.0 || b.size.height < 1.0) return NO;
    NSBitmapImageRep *rep = [[NSBitmapImageRep alloc]
        initWithBitmapDataPlanes:NULL
                      pixelsWide:(NSInteger)(b.size.width * 2.0)
                      pixelsHigh:(NSInteger)(b.size.height * 2.0)
                   bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO
                  colorSpaceName:NSCalibratedRGBColorSpace bytesPerRow:0 bitsPerPixel:0];
    rep.size = b.size;
    [NSGraphicsContext saveGraphicsState];
    NSGraphicsContext *gc = [NSGraphicsContext graphicsContextWithBitmapImageRep:rep];
    [NSGraphicsContext setCurrentContext:gc];
    if (pillBg) {
        [pillBg setFill];
        [[NSBezierPath bezierPathWithRoundedRect:b xRadius:b.size.height * 0.5 yRadius:b.size.height * 0.5] fill];
    }
    [v displayRectIgnoringOpacity:b inContext:gc];
    [NSGraphicsContext restoreGraphicsState];
    NSData *png = [rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
    return (png && [png writeToFile:dst atomically:YES]);
}

@implementation BlurbFloatingPanel
- (BOOL)canBecomeKeyWindow { return self.allowsKey; }
- (BOOL)canBecomeMainWindow { return NO; }
- (void)keyDown:(NSEvent *)event {
    if (self.onKey && self.onKey(event)) return;
    [super keyDown:event];
}
@end

@implementation BlurbStackStageView
- (BOOL)acceptsFirstMouse:(NSEvent *)e { (void)e; return YES; }
- (void)updateTrackingAreas {
    [super updateTrackingAreas];
    if (self.ta) [self removeTrackingArea:self.ta];
    NSRect tr = (self.trackingRect.size.width > 1.0 && self.trackingRect.size.height > 1.0) ? self.trackingRect : self.bounds;
    self.ta = [[NSTrackingArea alloc] initWithRect:tr
                                           options:NSTrackingMouseEnteredAndExited | NSTrackingActiveAlways | NSTrackingInVisibleRect
                                             owner:self
                                          userInfo:nil];
    [self addTrackingArea:self.ta];
}
- (void)mouseEntered:(NSEvent *)e { (void)e; self.hovered = YES; if (self.onHover) self.onHover(YES); }
- (void)mouseExited:(NSEvent *)e { (void)e; self.hovered = NO; if (self.onHover) self.onHover(NO); }
- (void)mouseDown:(NSEvent *)e {
    (void)e;
    self.draggingCard = YES;
    self.dragStartScreen = [NSEvent mouseLocation];
    self.lastScreen = self.dragStartScreen;
    self.winStartOrigin = self.window.frame.origin;
    self.lastDragTime = CACurrentMediaTime();
}
- (void)mouseDragged:(NSEvent *)e {
    (void)e;
    if (!self.draggingCard || !self.window) return;
    NSPoint cur = [NSEvent mouseLocation];
    double now = CACurrentMediaTime();
    double dt = fmax(0.008, now - self.lastDragTime);
    CGFloat vx = (cur.x - self.lastScreen.x) / (CGFloat)dt;
    self.lastScreen = cur;
    self.lastDragTime = now;
    NSPoint next = NSMakePoint(self.winStartOrigin.x + (cur.x - self.dragStartScreen.x),
                               self.winStartOrigin.y + (cur.y - self.dragStartScreen.y));
    if (self.onDragMove) self.onDragMove(next, vx);
}
- (void)mouseUp:(NSEvent *)e {
    (void)e;
    if (self.draggingCard && self.window && self.onDragEnd) self.onDragEnd(self.window.frame.origin);
    self.draggingCard = NO;
}
@end

@implementation BlurbNotchShellView
- (instancetype)initWithFrame:(NSRect)f {
    self = [super initWithFrame:f];
    if (self) {
        self.wantsLayer = YES;
        self.earRadius = 12.0;
        self.bottomRadius = 20.0;
        self.accentHex = 0xCE4559u;
    }
    return self;
}
- (void)drawRect:(NSRect)dirty {
    (void)dirty;
    NSRect b = self.bounds;
    CGFloat w = b.size.width, h = b.size.height;
    CGFloat e = fmin(self.earRadius, fmin(w * 0.15, h * 0.45));
    CGFloat r = fmin(self.bottomRadius, fmin((w - e * 2.0) * 0.45, h - e));
    NSBezierPath *shell = [NSBezierPath bezierPath];
    [shell moveToPoint:NSMakePoint(0.0, h)];
    [shell appendBezierPathWithArcWithCenter:NSMakePoint(0.0, h - e) radius:e startAngle:90.0 endAngle:0.0 clockwise:YES];
    [shell lineToPoint:NSMakePoint(e, r)];
    [shell appendBezierPathWithArcWithCenter:NSMakePoint(e + r, r) radius:r startAngle:180.0 endAngle:270.0 clockwise:NO];
    [shell lineToPoint:NSMakePoint(w - e - r, 0.0)];
    [shell appendBezierPathWithArcWithCenter:NSMakePoint(w - e - r, r) radius:r startAngle:270.0 endAngle:360.0 clockwise:NO];
    [shell lineToPoint:NSMakePoint(w - e, h - e)];
    [shell appendBezierPathWithArcWithCenter:NSMakePoint(w, h - e) radius:e startAngle:180.0 endAngle:90.0 clockwise:YES];
    [shell closePath];
    [[NSColor blackColor] setFill];
    [shell fill];

    NSBezierPath *rim = [NSBezierPath bezierPath];
    [rim moveToPoint:NSMakePoint(e + 0.5, h - e)];
    [rim lineToPoint:NSMakePoint(e + 0.5, r)];
    [rim appendBezierPathWithArcWithCenter:NSMakePoint(e + r, r) radius:fmax(1.0, r - 0.5) startAngle:180.0 endAngle:270.0 clockwise:NO];
    [rim lineToPoint:NSMakePoint(w - e - r, 0.5)];
    [rim appendBezierPathWithArcWithCenter:NSMakePoint(w - e - r, r) radius:fmax(1.0, r - 0.5) startAngle:270.0 endAngle:360.0 clockwise:NO];
    [rim lineToPoint:NSMakePoint(w - e - 0.5, h - e)];
    NSColor *rimCol = (self.finishMode == 0)
        ? [NSColor colorWithWhite:1.0 alpha:0.15]
        : blurb_bar_finish_rim_color(self.finishMode, self.accentHex, NO);
    [rimCol setStroke];
    rim.lineWidth = (self.finishMode == 0) ? 0.75 : 1.15;
    [rim stroke];
}
@end

@implementation BlurbIslandShellView
- (instancetype)initWithFrame:(NSRect)f {
    self = [super initWithFrame:f];
    if (self) {
        self.wantsLayer = YES;
        self.accentHex = 0xCE4559u;
    }
    return self;
}
- (void)drawRect:(NSRect)dirty {
    (void)dirty;
    NSRect b = self.bounds;
    CGFloat r = b.size.height * 0.5;
    NSBezierPath *pill = [NSBezierPath bezierPathWithRoundedRect:NSInsetRect(b, 0.5, 0.5) xRadius:r yRadius:r];

    // Deep pitch-obsidian machined body mirroring the MacBook Notch (or sculpted ceramic on Porcelain)
    NSColor *topC = self.lightMode
        ? [NSColor colorWithSRGBRed:0.99 green:0.99 blue:1.0 alpha:0.98]
        : [NSColor colorWithSRGBRed:0.06 green:0.06 blue:0.08 alpha:0.98];
    NSColor *botC = self.lightMode
        ? [NSColor colorWithSRGBRed:0.93 green:0.93 blue:0.96 alpha:0.98]
        : [NSColor colorWithSRGBRed:0.00 green:0.00 blue:0.01 alpha:0.99];
    NSGradient *grad = [[NSGradient alloc] initWithStartingColor:topC endingColor:botC];
    [grad drawInBezierPath:pill angle:-90.0];

    // Subtle upper optical catchlight rim
    NSBezierPath *topGlint = [NSBezierPath bezierPath];
    [topGlint moveToPoint:NSMakePoint(r, b.size.height - 1.25)];
    [topGlint lineToPoint:NSMakePoint(b.size.width - r, b.size.height - 1.25)];
    [[NSColor colorWithWhite:1.0 alpha:(self.lightMode ? 0.80 : 0.14)] setStroke];
    topGlint.lineWidth = 0.75;
    [topGlint stroke];

    // Specular hardware perimeter rim tinted by live HUD surface finish
    NSColor *rimCol = (self.finishMode == 0)
        ? (self.lightMode ? [NSColor colorWithWhite:0.0 alpha:0.12] : [NSColor colorWithWhite:1.0 alpha:0.17])
        : blurb_bar_finish_rim_color(self.finishMode, self.accentHex, self.lightMode);
    [rimCol setStroke];
    pill.lineWidth = (self.finishMode == 0) ? 0.85 : 1.20;
    [pill stroke];
}
@end
