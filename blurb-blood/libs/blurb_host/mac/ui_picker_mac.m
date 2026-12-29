#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>
#include <math.h>
#include <stdatomic.h>
#include <string.h>
#include "blurb_host.h"
#include "floating_bar_views.h"

// Native macOS "UI Mode" Visual Element Inspector for Blurb v1.0.
// - Hybrid AX + Freeform Drag: snaps magnetically to native & web UI elements across Chrome,
//   Safari, Arc, VS Code, Electron, and native macOS apps via AXUIElementCopyElementAtPosition.
// - Scroll wheel or Up/Down steps up/down the AX parent tree (Button -> Card -> Section).
// - Dragging (> 6pt) seamlessly switches to a precision freeform marquee for video frames,
//   canvases, or Metal GPU apps (including Blurb itself!).
// - Clicking without an AX lock captures a clean 320x200 focus crop around the click point.

static _Atomic uint32_t g_ui_state = 0; // 0=idle, 1=open, 2=captured, 3=cancelled
static uint64_t g_ui_did = 0;
static double g_ui_rect[4] = {0, 0, 0, 0};
static char g_ui_meta[256] = {0};
static uint32_t g_ui_meta_len = 0;

static NSString *ax_copy_str(AXUIElementRef el, CFStringRef attr) {
    CFTypeRef v = NULL;
    if (AXUIElementCopyAttributeValue(el, attr, &v) != kAXErrorSuccess || !v) return nil;
    NSString *out = nil;
    if (CFGetTypeID(v) == CFStringGetTypeID()) out = [(__bridge NSString *)v copy];
    CFRelease(v);
    return out;
}

static NSString *ax_copy_first_dom_class(AXUIElementRef el) {
    CFTypeRef v = NULL;
    if (AXUIElementCopyAttributeValue(el, CFSTR("AXDOMClassList"), &v) != kAXErrorSuccess || !v) return nil;
    NSString *out = nil;
    if (CFGetTypeID(v) == CFArrayGetTypeID()) {
        NSArray *arr = (__bridge NSArray *)v;
        for (id item in arr) {
            if ([item isKindOfClass:[NSString class]] && [(NSString *)item length] > 0) {
                out = [(NSString *)item copy];
                break;
            }
        }
    }
    CFRelease(v);
    return out;
}

// Wake Chromium (Chrome, Arc, Brave, Edge) & Electron (VS Code, Cursor, Slack, Discord)
// live web DOM accessibility trees on demand — zero browser extension required!
static NSMutableSet<NSNumber *> *g_ax_woken_pids = nil;
static void ax_wake_web_tree(AXUIElementRef appEl, pid_t pid) {
    if (!appEl || pid <= 0) return;
    if (!g_ax_woken_pids) g_ax_woken_pids = [NSMutableSet set];
    if (g_ax_woken_pids.count > 128) [g_ax_woken_pids removeAllObjects];
    NSNumber *key = @(pid);
    if ([g_ax_woken_pids containsObject:key]) return;
    [g_ax_woken_pids addObject:key];
    AXUIElementSetAttributeValue(appEl, CFSTR("AXEnhancedUserInterface"), kCFBooleanTrue);
    AXUIElementSetAttributeValue(appEl, CFSTR("AXManualAccessibility"), kCFBooleanTrue);
}

static BOOL ax_copy_rect(AXUIElementRef el, CGRect *outR) {
    CFTypeRef pv = NULL, sv = NULL;
    if (AXUIElementCopyAttributeValue(el, kAXPositionAttribute, &pv) != kAXErrorSuccess || !pv) return NO;
    if (AXUIElementCopyAttributeValue(el, kAXSizeAttribute, &sv) != kAXErrorSuccess || !sv) { CFRelease(pv); return NO; }
    CGPoint pt = CGPointZero; CGSize sz = CGSizeZero;
    BOOL ok = (CFGetTypeID(pv) == AXValueGetTypeID() && AXValueGetValue((AXValueRef)pv, kAXValueTypeCGPoint, &pt) &&
               CFGetTypeID(sv) == AXValueGetTypeID() && AXValueGetValue((AXValueRef)sv, kAXValueTypeCGSize, &sz));
    CFRelease(pv); CFRelease(sv);
    if (!ok || sz.width < 10.0 || sz.height < 10.0) return NO;
    *outR = CGRectMake(pt.x, pt.y, sz.width, sz.height);
    return YES;
}

static NSString *clean_ax_role(NSString *raw) {
    if (raw.length == 0) return @"Element";
    if ([raw hasPrefix:@"AX"] && raw.length > 2) return [raw substringFromIndex:2];
    return raw;
}

NS_ASSUME_NONNULL_BEGIN
@interface BlurbUiInspectorView : NSView
@property (nonatomic, assign) NSRect highlightLocal;
@property (nonatomic, assign) BOOL hasHighlight;
@property (nonatomic, assign) BOOL dragging;
@property (nonatomic, assign) NSPoint downLocal;
@property (nonatomic, assign) NSPoint curLocal;
@property (nonatomic, assign) int parentDepth;
@property (nonatomic, copy) NSString *metaLabel;
@property (nonatomic, copy) NSString *appLabel;
@property (nonatomic, assign) BOOL axTrusted;
@property (nonatomic, assign) NSRect doneBtnRect;
@property (nonatomic, assign) BOOL hoverDone;
@property (nonatomic, assign) NSRect axBtnRect;
@property (nonatomic, assign) BOOL hoverAxBtn;
@property (nonatomic, copy, nullable) void (^onCommit)(NSRect localRect, NSString *meta, BOOL isElement);
@property (nonatomic, copy, nullable) void (^onCancel)(void);
@property (nonatomic, strong, nullable) NSTrackingArea *ta;
@end
NS_ASSUME_NONNULL_END

@implementation BlurbUiInspectorView
- (BOOL)acceptsFirstResponder { return YES; }
- (BOOL)acceptsFirstMouse:(NSEvent *)e { (void)e; return YES; }
- (void)updateTrackingAreas {
    [super updateTrackingAreas];
    if (self.ta) [self removeTrackingArea:self.ta];
    self.ta = [[NSTrackingArea alloc] initWithRect:self.bounds
                                           options:NSTrackingMouseMoved | NSTrackingActiveAlways | NSTrackingInVisibleRect
                                             owner:self userInfo:nil];
    [self addTrackingArea:self.ta];
}

// Convert AppKit bottom-left screen point to CG top-left global coordinate for AX/CGWindowList
- (CGPoint)cgPointForScreenPt:(NSPoint)sp {
    CGFloat h0 = [NSScreen screens].firstObject ? [NSScreen screens].firstObject.frame.size.height : 982.0;
    return CGPointMake(sp.x, h0 - sp.y);
}

// Convert CG top-left global rect into this view's local AppKit bottom-left coordinates
- (NSRect)localRectForCGRect:(CGRect)gr {
    CGFloat h0 = [NSScreen screens].firstObject ? [NSScreen screens].firstObject.frame.size.height : 982.0;
    NSRect sr = NSMakeRect(gr.origin.x, h0 - gr.origin.y - gr.size.height, gr.size.width, gr.size.height);
    NSRect wr = [self.window convertRectFromScreen:sr];
    return [self convertRect:wr fromView:nil];
}

- (void)probeAtMouse {
    if (self.dragging || !self.window) return;
    NSPoint sp = [NSEvent mouseLocation];
    CGPoint gp = [self cgPointForScreenPt:sp];
    NSInteger myNum = self.window.windowNumber;

    pid_t targetPid = 0;
    NSString *ownerName = @"Desktop";
    CGRect winRect = CGRectZero;
    CFArrayRef list = CGWindowListCopyWindowInfo(kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements, kCGNullWindowID);
    if (list) {
        CFIndex cnt = CFArrayGetCount(list);
        for (CFIndex i = 0; i < cnt; i++) {
            NSDictionary *d = (__bridge NSDictionary *)CFArrayGetValueAtIndex(list, i);
            NSInteger wn = [d[(__bridge NSString *)kCGWindowNumber] integerValue];
            if (wn == myNum) continue;
            NSInteger layer = [d[(__bridge NSString *)kCGWindowLayer] integerValue];
            if (layer > 25 || layer < 0) continue;
            CGRect b = CGRectZero;
            if (!CGRectMakeWithDictionaryRepresentation((__bridge CFDictionaryRef)d[(__bridge NSString *)kCGWindowBounds], &b)) continue;
            if (b.size.width < 20 || b.size.height < 20 || !CGRectContainsPoint(b, gp)) continue;
            targetPid = (pid_t)[d[(__bridge NSString *)kCGWindowOwnerPID] intValue];
            ownerName = d[(__bridge NSString *)kCGWindowOwnerName] ?: @"App";
            winRect = b;
            break;
        }
        CFRelease(list);
    }

    self.appLabel = ownerName;
    self.axTrusted = AXIsProcessTrusted() ? YES : NO;
    CGRect bestCG = CGRectZero;
    NSString *bestLabel = nil;

    if (self.axTrusted && targetPid > 0) {
        AXUIElementRef appEl = AXUIElementCreateApplication(targetPid);
        AXUIElementRef hit = NULL;
        if (appEl) {
            ax_wake_web_tree(appEl, targetPid);
            if (AXUIElementCopyElementAtPosition(appEl, (float)gp.x, (float)gp.y, &hit) == kAXErrorSuccess && hit) {
                AXUIElementRef cur = hit;
                CFRetain(cur);
                for (int step = 0; step < self.parentDepth; step++) {
                    CFTypeRef par = NULL;
                    if (AXUIElementCopyAttributeValue(cur, kAXParentAttribute, &par) == kAXErrorSuccess && par) {
                        CGRect pr = CGRectZero;
                        if (ax_copy_rect((AXUIElementRef)par, &pr) && pr.size.width < self.bounds.size.width * 0.96) {
                            CFRelease(cur);
                            cur = (AXUIElementRef)par;
                        } else { CFRelease(par); break; }
                    } else break;
                }
                CGRect er = CGRectZero;
                if (ax_copy_rect(cur, &er)) {
                    // Reject giant whole-screen containers so video/canvas views gracefully show focus crop
                    if (er.size.width < self.bounds.size.width * 0.94 || er.size.height < self.bounds.size.height * 0.94) {
                        bestCG = er;
                        NSString *role = clean_ax_role(ax_copy_str(cur, kAXRoleAttribute));
                        NSString *title = ax_copy_str(cur, kAXTitleAttribute);
                        if (title.length == 0) title = ax_copy_str(cur, kAXDescriptionAttribute);
                        if (title.length == 0) {
                            NSString *val = ax_copy_str(cur, kAXValueAttribute);
                            if (val.length > 0 && val.length <= 44) title = val;
                        }
                        if (title.length == 0) title = ax_copy_str(cur, kAXIdentifierAttribute);
                        if (title.length > 34) title = [[title substringToIndex:34] stringByAppendingString:@"…"];
                        NSString *domCls = ax_copy_first_dom_class(cur);
                        if (title.length > 0 && domCls.length > 0 && domCls.length <= 24) {
                            bestLabel = [NSString stringWithFormat:@"%@ · \"%@\" (.%@)", role, title, domCls];
                        } else if (title.length > 0) {
                            bestLabel = [NSString stringWithFormat:@"%@ · \"%@\"", role, title];
                        } else if (domCls.length > 0 && domCls.length <= 28) {
                            bestLabel = [NSString stringWithFormat:@"%@ (.%@)", role, domCls];
                        } else {
                            bestLabel = role;
                        }
                    }
                }
                CFRelease(cur);
                CFRelease(hit);
            }
            CFRelease(appEl);
        }
    }

    if (bestCG.size.width >= 12.0 && bestCG.size.height >= 12.0) {
        self.highlightLocal = [self localRectForCGRect:bestCG];
        self.hasHighlight = YES;
        self.metaLabel = bestLabel ?: @"Element";
    } else if (winRect.size.width >= 40.0 && winRect.size.height >= 40.0) {
        // Hybrid Focus Crop around cursor for video frames, canvases, and Metal apps!
        NSPoint loc = [self convertPoint:[self.window convertPointFromScreen:sp] fromView:nil];
        self.highlightLocal = NSIntersectionRect(self.bounds, NSMakeRect(round(loc.x - 150.0), round(loc.y - 95.0), 300.0, 190.0));
        self.hasHighlight = YES;
        self.metaLabel = @"Focus Frame (or Drag to resize)";
    } else {
        self.hasHighlight = NO;
        self.metaLabel = @"Drag any region";
    }
    [self setNeedsDisplay:YES];
}

- (void)mouseMoved:(NSEvent *)e {
    NSPoint loc = [self convertPoint:e.locationInWindow fromView:nil];
    BOOL hd = NSPointInRect(loc, self.doneBtnRect);
    BOOL ha = (!self.axTrusted && NSPointInRect(loc, self.axBtnRect));
    if (hd != self.hoverDone || ha != self.hoverAxBtn) {
        self.hoverDone = hd; self.hoverAxBtn = ha;
        [self setNeedsDisplay:YES];
    }
    if (!hd && !ha) [self probeAtMouse];
}

- (void)rightMouseDown:(NSEvent *)e {
    (void)e;
    if (self.onCancel) self.onCancel();
}

- (void)scrollWheel:(NSEvent *)e {
    if (fabs(e.scrollingDeltaY) < 0.8) return;
    int next = self.parentDepth + (e.scrollingDeltaY > 0 ? 1 : -1);
    if (next < 0) next = 0;
    if (next > 8) next = 8;
    if (next != self.parentDepth) { self.parentDepth = next; [self probeAtMouse]; }
}

- (void)keyDown:(NSEvent *)e {
    if (e.keyCode == 53) { if (self.onCancel) self.onCancel(); return; }
    if (e.keyCode == 126) { if (self.parentDepth < 8) { self.parentDepth++; [self probeAtMouse]; } return; }
    if (e.keyCode == 125) { if (self.parentDepth > 0) { self.parentDepth--; [self probeAtMouse]; } return; }
}

- (void)mouseDown:(NSEvent *)e {
    self.downLocal = [self convertPoint:e.locationInWindow fromView:nil];
    if (!self.axTrusted && NSPointInRect(self.downLocal, self.axBtnRect)) {
        if (self.onCancel) self.onCancel();
        blurb_mac_request_ax();
        blurb_mac_open_privacy_pane(1);
        return;
    }
    if (NSPointInRect(self.downLocal, self.doneBtnRect)) {
        if (self.onCancel) self.onCancel();
        return;
    }
    self.curLocal = self.downLocal;
    self.dragging = NO;
}

- (void)mouseDragged:(NSEvent *)e {
    self.curLocal = [self convertPoint:e.locationInWindow fromView:nil];
    if (hypot(self.curLocal.x - self.downLocal.x, self.curLocal.y - self.downLocal.y) > 6.0) {
        self.dragging = YES;
        self.hasHighlight = YES;
        self.metaLabel = @"Selected Region";
        [self setNeedsDisplay:YES];
    }
}

- (void)mouseUp:(NSEvent *)e {
    self.curLocal = [self convertPoint:e.locationInWindow fromView:nil];
    if (self.dragging) {
        self.dragging = NO;
        CGFloat x0 = fmin(self.downLocal.x, self.curLocal.x), y0 = fmin(self.downLocal.y, self.curLocal.y);
        CGFloat w = fabs(self.curLocal.x - self.downLocal.x), h = fabs(self.curLocal.y - self.downLocal.y);
        if (w >= 8.0 && h >= 8.0 && self.onCommit) {
            NSString *m = [NSString stringWithFormat:@"%@ · Region", self.appLabel ?: @"App"];
            self.onCommit(NSMakeRect(x0, y0, w, h), m, NO);
        }
        return;
    }
    if (self.hasHighlight && self.highlightLocal.size.width >= 10.0 && self.highlightLocal.size.height >= 10.0 && self.onCommit) {
        NSString *m = [NSString stringWithFormat:@"%@ · %@", self.appLabel ?: @"App", self.metaLabel ?: @"Element"];
        self.onCommit(self.highlightLocal, m, YES);
        return;
    }
    if (self.onCommit) {
        NSRect fallback = NSIntersectionRect(self.bounds, NSMakeRect(round(self.curLocal.x - 150.0), round(self.curLocal.y - 95.0), 300.0, 190.0));
        NSString *m = [NSString stringWithFormat:@"%@ · Focus Frame", self.appLabel ?: @"Desktop"];
        self.onCommit(fallback, m, NO);
    }
}

- (void)drawRect:(NSRect)dirty {
    (void)dirty;
    NSRect b = self.bounds;
    [[NSColor colorWithSRGBRed:0.02 green:0.02 blue:0.04 alpha:0.12] setFill];
    NSRectFillUsingOperation(b, NSCompositingOperationSourceOver);

    NSRect box = NSZeroRect;
    if (self.dragging) {
        box = NSMakeRect(fmin(self.downLocal.x, self.curLocal.x), fmin(self.downLocal.y, self.curLocal.y),
                         fabs(self.curLocal.x - self.downLocal.x), fabs(self.curLocal.y - self.downLocal.y));
    } else if (self.hasHighlight) {
        box = self.highlightLocal;
    }

    if (box.size.width >= 6.0 && box.size.height >= 6.0) {
        NSBezierPath *hl = [NSBezierPath bezierPathWithRoundedRect:box xRadius:8.0 yRadius:8.0];
        [blurb_rgb_color(0xCE4559u, 0.14) setFill];
        [hl fill];
        [blurb_rgb_color(0xCE4559u, 0.96) setStroke];
        hl.lineWidth = 2.0;
        [hl stroke];

        // Floating element label tag right above the highlighted element
        NSString *tag = [NSString stringWithFormat:@"%@ · %.0f×%.0f", self.metaLabel ?: @"Element", box.size.width, box.size.height];
        NSDictionary *ta = @{ NSFontAttributeName: [NSFont systemFontOfSize:11.0 weight:NSFontWeightSemibold], NSForegroundColorAttributeName: [NSColor whiteColor] };
        NSSize ts = [tag sizeWithAttributes:ta];
        CGFloat tw = ceil(ts.width + 18.0), th = 22.0;
        CGFloat tx = fmax(10.0, fmin(box.origin.x, b.size.width - tw - 10.0));
        CGFloat ty = (NSMaxY(box) + th + 6.0 < b.size.height - 46.0) ? (NSMaxY(box) + 6.0) : fmax(10.0, box.origin.y - th - 6.0);
        NSBezierPath *tp = [NSBezierPath bezierPathWithRoundedRect:NSMakeRect(tx, ty, tw, th) xRadius:11.0 yRadius:11.0];
        [[NSColor colorWithSRGBRed:0.05 green:0.05 blue:0.08 alpha:0.90] setFill]; [tp fill];
        [blurb_rgb_color(0xCE4559u, 0.78) setStroke]; tp.lineWidth = 0.9; [tp stroke];
        [tag drawAtPoint:NSMakePoint(tx + 9.0, ty + round((th - ts.height) * 0.5)) withAttributes:ta];
    }

    // Top-center floating UI Mode status pill + explicit Accessibility status + clickable "Allow AX" / "Done"
    NSString *hud = self.axTrusted
        ? [NSString stringWithFormat:@"UI Mode · Element Snap Allowed · %@ · Click or Drag · Scroll: Parent", self.appLabel ?: @"Hover"]
        : @"UI Mode · Drag/Click Mode · Allow Accessibility for Web & App Element Snap";
    NSDictionary *ha = @{ NSFontAttributeName: [NSFont systemFontOfSize:12.0 weight:NSFontWeightMedium], NSForegroundColorAttributeName: [NSColor whiteColor] };
    NSSize hs = [hud sizeWithAttributes:ha];
    CGFloat axW = self.axTrusted ? 0.0 : 76.0;
    CGFloat doneW = 54.0;
    CGFloat extraW = doneW + (axW > 0.0 ? (axW + 6.0) : 0.0);
    CGFloat hw = ceil(hs.width + 40.0 + extraW + 10.0), hh = 34.0;
    NSRect hr = NSMakeRect(round((b.size.width - hw) * 0.5), b.size.height - hh - 46.0, hw, hh);
    NSBezierPath *hp = [NSBezierPath bezierPathWithRoundedRect:hr xRadius:17.0 yRadius:17.0];
    [[NSColor colorWithSRGBRed:0.04 green:0.04 blue:0.07 alpha:0.93] setFill]; [hp fill];
    NSColor *rimCol = self.axTrusted
        ? [NSColor colorWithSRGBRed:0.13 green:0.78 blue:0.46 alpha:0.65]
        : [NSColor colorWithSRGBRed:0.96 green:0.62 blue:0.04 alpha:0.72];
    [rimCol setStroke]; hp.lineWidth = 1.0; [hp stroke];
    [(self.axTrusted ? [NSColor colorWithSRGBRed:0.20 green:0.83 blue:0.60 alpha:1.0]
                     : [NSColor colorWithSRGBRed:0.98 green:0.75 blue:0.14 alpha:1.0]) setFill];
    [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(hr.origin.x + 13.0, hr.origin.y + 13.0, 8.0, 8.0)] fill];
    [hud drawAtPoint:NSMakePoint(hr.origin.x + 28.0, hr.origin.y + round((hh - hs.height) * 0.5)) withAttributes:ha];

    self.doneBtnRect = NSMakeRect(NSMaxX(hr) - doneW - 6.0, hr.origin.y + 5.0, doneW, hh - 10.0);
    [blurb_rgb_color(0xCE4559u, self.hoverDone ? 1.0 : 0.88) setFill];
    [[NSBezierPath bezierPathWithRoundedRect:self.doneBtnRect xRadius:12.0 yRadius:12.0] fill];
    NSDictionary *da = @{ NSFontAttributeName: [NSFont systemFontOfSize:11.0 weight:NSFontWeightSemibold], NSForegroundColorAttributeName: [NSColor whiteColor] };
    NSSize ds = [@"Done" sizeWithAttributes:da];
    [@"Done" drawAtPoint:NSMakePoint(self.doneBtnRect.origin.x + round((doneW - ds.width) * 0.5), self.doneBtnRect.origin.y + round((self.doneBtnRect.size.height - ds.height) * 0.5)) withAttributes:da];

    if (!self.axTrusted) {
        self.axBtnRect = NSMakeRect(self.doneBtnRect.origin.x - axW - 6.0, hr.origin.y + 5.0, axW, hh - 10.0);
        [[NSColor colorWithSRGBRed:0.96 green:0.62 blue:0.04 alpha:(self.hoverAxBtn ? 1.0 : 0.86)] setFill];
        [[NSBezierPath bezierPathWithRoundedRect:self.axBtnRect xRadius:12.0 yRadius:12.0] fill];
        NSDictionary *aa = @{ NSFontAttributeName: [NSFont systemFontOfSize:11.0 weight:NSFontWeightSemibold], NSForegroundColorAttributeName: [NSColor colorWithWhite:0.05 alpha:1.0] };
        NSSize asz = [@"Allow AX" sizeWithAttributes:aa];
        [@"Allow AX" drawAtPoint:NSMakePoint(self.axBtnRect.origin.x + round((axW - asz.width) * 0.5), self.axBtnRect.origin.y + round((self.axBtnRect.size.height - asz.height) * 0.5)) withAttributes:aa];
    } else {
        self.axBtnRect = NSZeroRect;
    }
}
@end

static NSPanel *g_ui_panel = nil;
static BlurbUiInspectorView *g_ui_view = nil;

static void close_ui_inspector(void) {
    if (g_ui_panel) [g_ui_panel orderOut:nil];
    blurb_bar_wake_app();
}

uint64_t blurb_mac_ui_picker_open(void) {
    if (atomic_load(&g_ui_state) == 1u) return 1;
    atomic_store(&g_ui_state, 1u);
    blurb_bar_main_async(^{
        NSScreen *scr = blurb_bar_cursor_screen();
        NSRect fr = scr ? scr.frame : NSMakeRect(0, 0, 1512, 982);
        CGDirectDisplayID did = (CGDirectDisplayID)[scr.deviceDescription[@"NSScreenNumber"] unsignedIntValue];
        if (!g_ui_panel) {
            g_ui_panel = [[NSPanel alloc] initWithContentRect:fr styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
            g_ui_panel.opaque = NO;
            g_ui_panel.backgroundColor = [NSColor clearColor];
            g_ui_panel.hasShadow = NO;
            g_ui_panel.level = NSPopUpMenuWindowLevel + 2;
            g_ui_panel.collectionBehavior = NSWindowCollectionBehaviorCanJoinAllSpaces | NSWindowCollectionBehaviorFullScreenAuxiliary;
            g_ui_panel.acceptsMouseMovedEvents = YES;
            g_ui_view = [[BlurbUiInspectorView alloc] initWithFrame:NSMakeRect(0, 0, fr.size.width, fr.size.height)];
            g_ui_view.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
            g_ui_panel.contentView = g_ui_view;
        }
        [g_ui_panel setFrame:fr display:YES];
        g_ui_view.frame = NSMakeRect(0, 0, fr.size.width, fr.size.height);
        g_ui_view.parentDepth = 0;
        g_ui_view.dragging = NO;
        g_ui_view.hasHighlight = NO;
        g_ui_view.onCancel = ^{
            atomic_store(&g_ui_state, 3u);
            close_ui_inspector();
        };
        g_ui_view.onCommit = ^(NSRect localRect, NSString *meta, BOOL isElement) {
            // Add clean 14pt visual margin around AX-snapped elements so the agent sees surrounding context
            NSRect r = isElement ? NSIntersectionRect(g_ui_view.bounds, NSInsetRect(localRect, -14.0, -14.0)) : localRect;
            // Convert AppKit bottom-left view coords -> top-left display-relative points for ScreenCaptureKit
            double rx = r.origin.x;
            double ry = fr.size.height - (r.origin.y + r.size.height);
            g_ui_did = (uint64_t)did;
            g_ui_rect[0] = rx; g_ui_rect[1] = ry; g_ui_rect[2] = r.size.width; g_ui_rect[3] = r.size.height;
            const char *u = meta.UTF8String ?: "UI Element";
            size_t n = strlen(u); if (n >= sizeof(g_ui_meta)) n = sizeof(g_ui_meta) - 1;
            memcpy(g_ui_meta, u, n); g_ui_meta[n] = '\0'; g_ui_meta_len = (uint32_t)n;
            close_ui_inspector();
            atomic_store(&g_ui_state, 2u);
            blurb_bar_wake_app();
        };
        [NSApp activateIgnoringOtherApps:YES];
        [g_ui_panel makeKeyAndOrderFront:nil];
        [g_ui_panel makeFirstResponder:g_ui_view];
        [g_ui_view probeAtMouse];
    });
    return 1;
}

uint64_t blurb_mac_ui_picker_poll(
    uint64_t *out_display_id, uint64_t did_cap,
    double *out_rect, uint64_t rect_cap,
    uint8_t *out_meta, uint64_t meta_cap,
    uint64_t *out_meta_len, uint64_t len_cap
) {
    uint32_t st = atomic_load(&g_ui_state);
    if (st == 2u) {
        if (out_display_id && did_cap >= 1) out_display_id[0] = g_ui_did;
        if (out_rect && rect_cap >= 4) { for (int i = 0; i < 4; i++) out_rect[i] = g_ui_rect[i]; }
        uint64_t n = g_ui_meta_len;
        if (out_meta && meta_cap > 0 && n > 0) { if (n > meta_cap) n = meta_cap; memcpy(out_meta, g_ui_meta, (size_t)n); }
        else n = 0;
        if (out_meta_len && len_cap >= 1) out_meta_len[0] = n;
        atomic_store(&g_ui_state, 0u);
        return 2u;
    }
    if (st == 3u) { atomic_store(&g_ui_state, 0u); return 3u; }
    return (uint64_t)st;
}
