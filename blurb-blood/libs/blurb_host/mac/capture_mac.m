#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>
#import <ImageIO/ImageIO.h>
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#include <math.h>
#include <stdatomic.h>
#include <unistd.h>
#include "blurb_host.h"

// Native macOS full-screen capture reticle + reliable PNG export.
// State: 0=Idle, 1=Selecting, 2=Captured, 3=Cancelled.

@interface BlurbReticleView : NSView {
@public
    BOOL dragging;
    NSPoint startPt;
    NSPoint curPt;
    NSPoint hoverPt;
    void (^onDone)(BOOL ok, NSRect rect);
}
@end

@implementation BlurbReticleView

- (BOOL)acceptsFirstMouse:(NSEvent *)event { (void)event; return YES; }
- (BOOL)acceptsFirstResponder { return YES; }

- (void)resetCursorRects {
    [self addCursorRect:self.bounds cursor:[NSCursor crosshairCursor]];
}

- (void)updateTrackingAreas {
    [super updateTrackingAreas];
    for (NSTrackingArea *ta in self.trackingAreas) {
        [self removeTrackingArea:ta];
    }
    NSTrackingArea *area = [[NSTrackingArea alloc]
        initWithRect:self.bounds
             options:NSTrackingMouseMoved | NSTrackingActiveAlways | NSTrackingInVisibleRect
               owner:self
            userInfo:nil];
    [self addTrackingArea:area];
}

- (void)mouseMoved:(NSEvent *)event {
    hoverPt = [self convertPoint:event.locationInWindow fromView:nil];
    if (!dragging) [self setNeedsDisplay:YES];
}

- (void)drawRect:(NSRect)dirtyRect {
    (void)dirtyRect;
    NSRect b = self.bounds;
    [[NSColor colorWithWhite:0.0 alpha:0.28] setFill];
    NSRectFill(b);

    if (!dragging) {
        // Subtle crosshair guide lines before drag starts
        [[NSColor colorWithWhite:1.0 alpha:0.20] setFill];
        NSRectFillUsingOperation(NSMakeRect(round(hoverPt.x), 0, 1.0, b.size.height), NSCompositingOperationSourceOver);
        NSRectFillUsingOperation(NSMakeRect(0, round(hoverPt.y), b.size.width, 1.0), NSCompositingOperationSourceOver);
        return;
    }

    CGFloat x0 = floor(fmin(startPt.x, curPt.x));
    CGFloat y0 = floor(fmin(startPt.y, curPt.y));
    CGFloat w = ceil(fabs(curPt.x - startPt.x));
    CGFloat h = ceil(fabs(curPt.y - startPt.y));
    if (w < 2.0 || h < 2.0) return;

    NSRect sel = NSMakeRect(x0, y0, w, h);
    [[NSColor clearColor] setFill];
    NSRectFillUsingOperation(sel, NSCompositingOperationCopy);

    // Crisp 1pt reticle border + machined L-bracket corners
    [[NSColor colorWithWhite:1.0 alpha:0.88] setStroke];
    NSBezierPath *bp = [NSBezierPath bezierPathWithRect:NSInsetRect(sel, 0.5, 0.5)];
    bp.lineWidth = 1.0;
    [bp stroke];

    if (w >= 24.0 && h >= 24.0) {
        CGFloat tick = 8.0;
        CGFloat t = 2.0;
        [[NSColor colorWithSRGBRed:0.85 green:0.44 blue:0.25 alpha:0.95] setFill];
        NSRectFill(NSMakeRect(x0, y0, tick, t));
        NSRectFill(NSMakeRect(x0, y0, t, tick));
        NSRectFill(NSMakeRect(x0 + w - tick, y0, tick, t));
        NSRectFill(NSMakeRect(x0 + w - t, y0, t, tick));
        NSRectFill(NSMakeRect(x0, y0 + h - t, tick, t));
        NSRectFill(NSMakeRect(x0, y0 + h - tick, t, tick));
        NSRectFill(NSMakeRect(x0 + w - tick, y0 + h - t, tick, t));
        NSRectFill(NSMakeRect(x0 + w - t, y0 + h - tick, t, tick));
    }

    // Live frosted pill dimension badge
    NSString *lbl = [NSString stringWithFormat:@"%.0f × %.0f", w, h];
    NSDictionary *attrs = @{
        NSFontAttributeName: [NSFont monospacedDigitSystemFontOfSize:11.0 weight:NSFontWeightMedium],
        NSForegroundColorAttributeName: [NSColor colorWithWhite:0.96 alpha:1.0],
    };
    NSSize tsz = [lbl sizeWithAttributes:attrs];
    CGFloat bw = tsz.width + 14.0;
    CGFloat bh = tsz.height + 6.0;
    CGFloat bx = x0 + w - bw;
    if (bx < 8.0) bx = x0;
    CGFloat by = y0 - bh - 6.0;
    if (by < 8.0) by = y0 + h + 6.0;
    NSRect pill = NSMakeRect(bx, by, bw, bh);
    [[NSColor colorWithWhite:0.06 alpha:0.88] setFill];
    NSBezierPath *pp = [NSBezierPath bezierPathWithRoundedRect:pill xRadius:6.0 yRadius:6.0];
    [pp fill];
    [[NSColor colorWithWhite:1.0 alpha:0.18] setStroke];
    pp.lineWidth = 1.0;
    [pp stroke];
    [lbl drawAtPoint:NSMakePoint(bx + 7.0, by + 3.0) withAttributes:attrs];
}

- (void)mouseDown:(NSEvent *)event {
    dragging = YES;
    startPt = [self convertPoint:event.locationInWindow fromView:nil];
    curPt = startPt;
    [self setNeedsDisplay:YES];
}

- (void)mouseDragged:(NSEvent *)event {
    curPt = [self convertPoint:event.locationInWindow fromView:nil];
    [self setNeedsDisplay:YES];
}

- (void)mouseUp:(NSEvent *)event {
    curPt = [self convertPoint:event.locationInWindow fromView:nil];
    dragging = NO;
    CGFloat x0 = floor(fmin(startPt.x, curPt.x));
    CGFloat y0 = floor(fmin(startPt.y, curPt.y));
    CGFloat w = ceil(fabs(curPt.x - startPt.x));
    CGFloat h = ceil(fabs(curPt.y - startPt.y));
    if (w >= 6.0 && h >= 6.0) {
        if (onDone) onDone(YES, NSMakeRect(x0, y0, w, h));
    } else {
        if (onDone) onDone(NO, NSZeroRect);
    }
}

- (void)keyDown:(NSEvent *)event {
    if (event.keyCode == 53) { // Escape
        dragging = NO;
        if (onDone) onDone(NO, NSZeroRect);
    }
}

@end

@interface BlurbReticlePanel : NSPanel
@end
@implementation BlurbReticlePanel
- (BOOL)canBecomeKeyWindow { return YES; }
@end

static BlurbReticlePanel *g_reticle_panel = nil;
static _Atomic uint64_t g_picker_state = 0; // 0=idle, 1=open, 2=captured, 3=cancelled
static uint64_t g_picker_display_id = 0;
static double g_picker_rect[4] = {0, 0, 0, 0};        // display-local top-left (for SCK)
static double g_picker_global_rect[4] = {0, 0, 0, 0}; // global top-left (for screencapture -R)

static BOOL g_reticle_cursor_pushed = NO;

static void blurb_reticle_close_main(void) {
    if (g_reticle_cursor_pushed) {
        [NSCursor pop];
        g_reticle_cursor_pushed = NO;
    }
    if (g_reticle_panel) {
        [g_reticle_panel orderOut:nil];
        g_reticle_panel = nil;
    }
}

uint64_t blurb_mac_picker_open(void) {
    @autoreleasepool {
        atomic_store(&g_picker_state, 1);
        dispatch_block_t open_blk = ^{
            blurb_reticle_close_main();
            NSPoint loc = [NSEvent mouseLocation];
            NSScreen *scr = [NSScreen mainScreen];
            for (NSScreen *s in [NSScreen screens]) {
                if (NSPointInRect(loc, s.frame)) { scr = s; break; }
            }
            if (!scr) scr = [[NSScreen screens] firstObject];
            if (!scr) {
                atomic_store(&g_picker_state, 3);
                return;
            }
            NSScreen *primary = [[NSScreen screens] firstObject];
            CGFloat primaryTop = primary ? (primary.frame.origin.y + primary.frame.size.height) : (scr.frame.origin.y + scr.frame.size.height);

            NSDictionary *desc = scr.deviceDescription;
            NSNumber *num = desc[@"NSScreenNumber"];
            g_picker_display_id = num ? num.unsignedLongLongValue : (uint64_t)CGMainDisplayID();

            NSRect f = scr.frame;
            BlurbReticlePanel *p = [[BlurbReticlePanel alloc]
                initWithContentRect:f
                          styleMask:NSWindowStyleMaskBorderless | NSWindowStyleMaskNonactivatingPanel
                            backing:NSBackingStoreBuffered
                              defer:NO];
            p.opaque = NO;
            p.backgroundColor = [NSColor clearColor];
            p.hasShadow = NO;
            p.level = NSScreenSaverWindowLevel;
            p.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces | NSWindowCollectionBehaviorFullScreenAuxiliary;

            BlurbReticleView *rv = [[BlurbReticleView alloc] initWithFrame:NSMakeRect(0, 0, f.size.width, f.size.height)];
            rv->hoverPt = NSMakePoint(loc.x - f.origin.x, loc.y - f.origin.y);
            rv->onDone = ^(BOOL ok, NSRect localRect) {
                if (ok) {
                    // Display-local top-left (for SCScreenshotManager)
                    double local_tl_y = (double)(f.size.height - (localRect.origin.y + localRect.size.height));
                    g_picker_rect[0] = (double)localRect.origin.x;
                    g_picker_rect[1] = local_tl_y;
                    g_picker_rect[2] = (double)localRect.size.width;
                    g_picker_rect[3] = (double)localRect.size.height;
                    // Global top-left (for Apple screencapture -R)
                    double gx = (double)(f.origin.x + localRect.origin.x);
                    double gy = (double)(primaryTop - (f.origin.y + localRect.origin.y + localRect.size.height));
                    g_picker_global_rect[0] = gx;
                    g_picker_global_rect[1] = gy;
                    g_picker_global_rect[2] = (double)localRect.size.width;
                    g_picker_global_rect[3] = (double)localRect.size.height;
                    blurb_reticle_close_main();
                    atomic_store(&g_picker_state, 2);
                    if (NSApp) {
                        NSEvent *wake = [NSEvent otherEventWithType:NSEventTypeApplicationDefined
                                                           location:NSZeroPoint modifierFlags:0 timestamp:0
                                                       windowNumber:0 context:nil subtype:0 data1:0 data2:0];
                        if (wake) [NSApp postEvent:wake atStart:NO];
                    }
                } else {
                    blurb_reticle_close_main();
                    atomic_store(&g_picker_state, 3);
                    if (NSApp) {
                        NSEvent *wake = [NSEvent otherEventWithType:NSEventTypeApplicationDefined
                                                           location:NSZeroPoint modifierFlags:0 timestamp:0
                                                       windowNumber:0 context:nil subtype:0 data1:0 data2:0];
                        if (wake) [NSApp postEvent:wake atStart:NO];
                    }
                }
            };
            p.contentView = rv;
            [p orderFrontRegardless];
            [p makeKeyAndOrderFront:nil];
            [p makeFirstResponder:rv];
            [[NSCursor crosshairCursor] push];
            g_reticle_cursor_pushed = YES;
            g_reticle_panel = p;
        };
        if ([NSThread isMainThread]) open_blk();
        else dispatch_async(dispatch_get_main_queue(), open_blk);
        return 1;
    }
}

uint64_t blurb_mac_picker_poll(uint64_t *out_display_id, uint64_t did_cap, double *out_rect, uint64_t rect_cap) {
    uint64_t st = atomic_load(&g_picker_state);
    if (st == 2) {
        if (out_display_id && did_cap >= 1) out_display_id[0] = g_picker_display_id;
        if (out_rect && rect_cap >= 4) {
            out_rect[0] = g_picker_rect[0];
            out_rect[1] = g_picker_rect[1];
            out_rect[2] = g_picker_rect[2];
            out_rect[3] = g_picker_rect[3];
        }
        atomic_store(&g_picker_state, 0);
        return 2;
    }
    if (st == 3) {
        atomic_store(&g_picker_state, 0);
        return 3;
    }
    return st;
}

static BOOL blurb_write_cgimage_png(CGImageRef cg, NSString *dstPath) {
    if (!cg || !dstPath) return NO;
    NSURL *url = [NSURL fileURLWithPath:dstPath];
    CGImageDestinationRef dest = CGImageDestinationCreateWithURL((__bridge CFURLRef)url, (__bridge CFStringRef)UTTypePNG.identifier, 1, NULL);
    if (!dest) return NO;
    CGImageDestinationAddImage(dest, cg, NULL);
    BOOL ok = CGImageDestinationFinalize(dest);
    CFRelease(dest);
    return ok;
}

static BOOL blurb_capture_via_screencapture_rect(NSString *dst, uint64_t *out_wh, uint64_t wh_cap) {
    NSString *rectArg = [NSString stringWithFormat:@"%.0f,%.0f,%.0f,%.0f",
        g_picker_global_rect[0], g_picker_global_rect[1],
        g_picker_global_rect[2], g_picker_global_rect[3]];
    NSTask *task = [[NSTask alloc] init];
    task.executableURL = [NSURL fileURLWithPath:@"/usr/sbin/screencapture"];
    task.arguments = @[@"-x", @"-R", rectArg, @"-t", @"png", dst];
    NSError *err = nil;
    if (![task launchAndReturnError:&err]) return NO;
    [task waitUntilExit];
    if (task.terminationStatus != 0) return NO;
    NSData *data = [NSData dataWithContentsOfFile:dst];
    if (!data || data.length < 24) return NO;
    const uint8_t *b = (const uint8_t *)data.bytes;
    if (b[0] != 0x89 || b[1] != 0x50 || b[2] != 0x4E || b[3] != 0x47) return NO;
    uint64_t pw = ((uint64_t)b[16] << 24) | ((uint64_t)b[17] << 16) | ((uint64_t)b[18] << 8) | (uint64_t)b[19];
    uint64_t ph = ((uint64_t)b[20] << 24) | ((uint64_t)b[21] << 16) | ((uint64_t)b[22] << 8) | (uint64_t)b[23];
    if (out_wh && wh_cap >= 2) {
        out_wh[0] = pw;
        out_wh[1] = ph;
    }
    return pw > 0 && ph > 0;
}

uint64_t blurb_mac_capture_rect_png(
    uint64_t display_id,
    double x, double y, double w, double h,
    const uint8_t *out_path, uint64_t out_len,
    uint64_t *out_wh, uint64_t wh_cap
) {
    if (!out_path || out_len == 0 || w < 2.0 || h < 2.0) return 0;
    @autoreleasepool {
        NSString *dst = [[NSString alloc] initWithBytes:out_path length:(NSUInteger)out_len encoding:NSUTF8StringEncoding];
        if (!dst || dst.length == 0) return 0;

        // Let WindowServer composite one frame after reticle hides so it never appears in the shot
        usleep(35000);

        // Fast path: ScreenCaptureKit when permission is already granted
        if (CGPreflightScreenCaptureAccess()) {
            if (@available(macOS 14.0, *)) {
                __block SCShareableContent *content = nil;
                dispatch_semaphore_t sem = dispatch_semaphore_create(0);
                [SCShareableContent getShareableContentExcludingDesktopWindows:NO onScreenWindowsOnly:YES
                    completionHandler:^(SCShareableContent *sc, NSError *err) {
                        (void)err;
                        content = sc;
                        dispatch_semaphore_signal(sem);
                    }];
                if (dispatch_semaphore_wait(sem, dispatch_time(DISPATCH_TIME_NOW, (int64_t)(2ull * NSEC_PER_SEC))) == 0 && content) {
                    SCDisplay *disp = nil;
                    for (SCDisplay *d in content.displays) {
                        if ((uint64_t)d.displayID == display_id) { disp = d; break; }
                    }
                    if (!disp) disp = content.displays.firstObject;
                    if (disp) {
                        CGDisplayModeRef mode = CGDisplayCopyDisplayMode(disp.displayID);
                        double scale = 2.0;
                        if (mode) {
                            size_t pw = CGDisplayModeGetPixelWidth(mode);
                            size_t lw = CGDisplayModeGetWidth(mode);
                            CGDisplayModeRelease(mode);
                            if (lw > 0 && pw > 0) scale = (double)pw / (double)lw;
                        }
                        SCContentFilter *filter = [[SCContentFilter alloc] initWithDisplay:disp excludingWindows:@[]];
                        SCStreamConfiguration *cfg = [[SCStreamConfiguration alloc] init];
                        cfg.sourceRect = CGRectMake(x, y, w, h);
                        cfg.width = (size_t)llround(w * scale);
                        cfg.height = (size_t)llround(h * scale);
                        cfg.showsCursor = NO;
                        cfg.scalesToFit = YES;

                        __block CGImageRef shot = NULL;
                        dispatch_semaphore_t s2 = dispatch_semaphore_create(0);
                        [SCScreenshotManager captureImageWithFilter:filter configuration:cfg
                            completionHandler:^(CGImageRef img, NSError *err) {
                                (void)err;
                                if (img) shot = CGImageRetain(img);
                                dispatch_semaphore_signal(s2);
                            }];
                        if (dispatch_semaphore_wait(s2, dispatch_time(DISPATCH_TIME_NOW, (int64_t)(3ull * NSEC_PER_SEC))) == 0 && shot) {
                            uint64_t pw = (uint64_t)CGImageGetWidth(shot);
                            uint64_t ph = (uint64_t)CGImageGetHeight(shot);
                            BOOL ok = blurb_write_cgimage_png(shot, dst);
                            CGImageRelease(shot);
                            if (ok) {
                                if (out_wh && wh_cap >= 2) {
                                    out_wh[0] = pw;
                                    out_wh[1] = ph;
                                }
                                return 1;
                            }
                        }
                    }
                }
            }
        }

        // Reliable exact-rect fallback via Apple's signed /usr/sbin/screencapture -R (zero double-drag!)
        return blurb_capture_via_screencapture_rect(dst, out_wh, wh_cap) ? 1 : 0;
    }
}
