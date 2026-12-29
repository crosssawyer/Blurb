#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>
#import <QuartzCore/QuartzCore.h>
#include <math.h>
#include "blurb_host.h"
#include "floating_bar_views.h"

// Native macOS Floating Capture HUD: Clear Liquid Glass capsules (Bottom/Top, Standard/Compact)
// + authentic pitch-black #000000 MacBook Notch pop-out with concave bezel ears & webcam clearance.

NS_ASSUME_NONNULL_BEGIN
@interface BlurbFloatingBarController : NSObject <NSTextFieldDelegate>
@property (nonatomic, strong, nullable) BlurbFloatingPanel *panel;
@property (nonatomic, strong, nullable) NSView *surfaceView;
@property (nonatomic, strong, nullable) BlurbNotchShellView *notchShell;
@property (nonatomic, strong, nullable) BlurbIslandShellView *islandShell;
@property (nonatomic, strong, nullable) BlurbBarDragBody *content;
@property (nonatomic, assign) BOOL surfaceIsNotch;
@property (nonatomic, assign) BOOL lightGlass;
@property (nonatomic, assign) BOOL compactMode;
@property (nonatomic, assign) uint64_t finishMode;
@property (nonatomic, assign) uint32_t accentHex;
@property (nonatomic, assign) CGFloat notchW;
@property (nonatomic, assign) CGFloat notchH;
@property (nonatomic, strong, nullable) BlurbBarThumbView *thumbView;
@property (nonatomic, strong, nullable) NSView *thumbFlash;
@property (nonatomic, strong, nullable) NSTextField *titleLbl;
@property (nonatomic, strong, nullable) NSTextField *subLbl;
@property (nonatomic, strong, nullable) NSTextField *notchBrandLbl;
@property (nonatomic, strong, nullable) NSView *notchPulseDot;
@property (nonatomic, strong, nullable) NSTextField *notchStatusLbl;
@property (nonatomic, strong, nullable) NSView *seamView;
@property (nonatomic, strong, nullable) BlurbBarButton *btnStack;
@property (nonatomic, strong, nullable) BlurbBarButton *btnNote;
@property (nonatomic, strong, nullable) BlurbBarButton *btnTodo;
@property (nonatomic, strong, nullable) BlurbBarButton *btnAnnotate;
@property (nonatomic, strong, nullable) BlurbBarButton *btnPin;
@property (nonatomic, strong, nullable) BlurbBarButton *btnClose;
@property (nonatomic, strong, nullable) BlurbPaddedTextField *noteWell;
@property (nonatomic, strong, nullable) BlurbBarButton *btnSaveNote;
@property (nonatomic, strong, nullable) BlurbBarButton *btnCancelNote;
@property (nonatomic, strong, nullable) NSView *toastDot;
@property (nonatomic, strong, nullable) NSTextField *toastLbl;
@property (nonatomic, strong, nullable) BlurbBarButton *btnToastInbox;

@property (nonatomic, assign) uint64_t itemId;
@property (nonatomic, copy) NSString *pngPath;
@property (nonatomic, copy) NSString *dimsText;
@property (nonatomic, copy) NSString *srcText;
@property (nonatomic, assign) uint64_t posMode; // 0=Bottom, 1=Top, 2=Notch
@property (nonatomic, assign) uint64_t autoHideSecs;
@property (nonatomic, assign) uint64_t stackCount;
@property (nonatomic, assign) uint64_t stackIdx;
@property (nonatomic, assign) BOOL pinnedHold;
@property (nonatomic, assign) BOOL noteMode;
@property (nonatomic, assign) BOOL toastMode;
@property (nonatomic, assign) BOOL hovered;
@property (nonatomic, assign) BOOL hasCustomOrigin;
@property (nonatomic, assign) NSPoint customOrigin;
@property (nonatomic, strong, nullable) NSTimer *hideTimer;
@end
NS_ASSUME_NONNULL_END

@implementation BlurbFloatingBarController

+ (instancetype)shared {
    static BlurbFloatingBarController *s_inst = nil;
    static dispatch_once_t once;
    dispatch_once(&once, ^{ s_inst = [[BlurbFloatingBarController alloc] init]; });
    return s_inst;
}

- (void)refreshNotchGeometryForScreen:(NSScreen *)scr {
    CGFloat nw = 192.0, nh = 34.0;
    blurb_bar_notch_geometry(scr, &nw, &nh);
    self.notchW = nw;
    self.notchH = nh;
}

- (BOOL)isNotchMode { return self.posMode == 2; }

- (void)applySurfaceForNotch:(BOOL)isNotch light:(BOOL)light accent:(uint32_t)acc finish:(uint64_t)fin {
    BOOL needRebuild = (self.panel != nil && self.surfaceIsNotch != isNotch);
    self.surfaceIsNotch = isNotch;
    self.lightGlass = light;
    self.accentHex = acc ? acc : 0xCE4559u;
    self.finishMode = fin;

    if (needRebuild && self.content) {
        [self.content removeFromSuperview];
        NSRect b = self.panel.contentView.bounds;
        self.content.frame = b;
        self.content.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
        self.content.layer.cornerRadius = 0.0;
        self.content.layer.masksToBounds = NO;
        self.content.layer.borderWidth = 0.0;
        self.content.layer.backgroundColor = [NSColor clearColor].CGColor;
        if (isNotch) {
            BlurbNotchShellView *ns = [[BlurbNotchShellView alloc] initWithFrame:b];
            ns.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
            [ns addSubview:self.content];
            self.notchShell = ns;
            self.islandShell = nil;
            self.surfaceView = ns;
        } else {
            BlurbIslandShellView *isv = [[BlurbIslandShellView alloc] initWithFrame:b];
            isv.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
            [isv addSubview:self.content];
            self.islandShell = isv;
            self.notchShell = nil;
            self.surfaceView = isv;
        }
        self.panel.contentView = self.surfaceView;
    }

    if (self.panel) {
        self.panel.level = isNotch ? (NSMainMenuWindowLevel + 4) : NSPopUpMenuWindowLevel;
        self.panel.hasShadow = !isNotch;
    }

    BOOL effLight = isNotch ? NO : light;
    if (self.notchShell) {
        self.notchShell.accentHex = self.accentHex;
        self.notchShell.finishMode = fin;
        [self.notchShell setNeedsDisplay:YES];
    } else if (self.islandShell) {
        self.islandShell.lightMode = effLight;
        self.islandShell.accentHex = self.accentHex;
        self.islandShell.finishMode = fin;
        [self.islandShell setNeedsDisplay:YES];
    }

    NSColor *ink = effLight ? [NSColor colorWithWhite:0.08 alpha:0.94] : [NSColor colorWithWhite:0.97 alpha:0.96];
    NSColor *sub = effLight ? [NSColor colorWithWhite:0.10 alpha:0.50] : [NSColor colorWithWhite:1.0 alpha:0.52];
    self.titleLbl.textColor = ink;
    self.subLbl.textColor = sub;
    self.toastLbl.textColor = ink;
    self.seamView.layer.backgroundColor = (effLight ? [NSColor colorWithWhite:0.0 alpha:0.10] : [NSColor colorWithWhite:1.0 alpha:0.14]).CGColor;
    [self.noteWell applyLightMode:effLight];
    NSArray<BlurbBarButton *> *btns = @[self.btnStack, self.btnNote, self.btnTodo, self.btnAnnotate,
                                        self.btnPin, self.btnClose, self.btnSaveNote, self.btnCancelNote, self.btnToastInbox];
    for (BlurbBarButton *b in btns) {
        if (!b) continue;
        b.lightMode = effLight;
        b.accentHex = self.accentHex;
        [b setNeedsDisplay:YES];
    }
}

- (void)ensurePanelNotch:(BOOL)isNotch light:(BOOL)light accent:(uint32_t)acc finish:(uint64_t)fin {
    if (self.panel) {
        [self applySurfaceForNotch:isNotch light:light accent:acc finish:fin];
        return;
    }
    self.surfaceIsNotch = isNotch;
    self.lightGlass = light;
    self.accentHex = acc ? acc : 0xCE4559u;
    self.finishMode = fin;
    NSRect initRect = NSMakeRect(0, 0, 446, 54);
    BlurbFloatingPanel *p = blurb_bar_make_panel(initRect, !isNotch, isNotch ? (NSMainMenuWindowLevel + 4) : NSPopUpMenuWindowLevel);

    __weak typeof(self) ws = self;
    p.onKey = ^BOOL(NSEvent *ev) {
        __strong typeof(ws) ss = ws;
        if (!ss) return NO;
        if (ev.keyCode == 53) {
            if (ss.noteMode) { ss.noteMode = NO; [ss layoutAnimated:YES]; [ss rescheduleTimer]; }
            else { [ss hideAnimated:YES]; blurb_bar_enqueue_event(8, ss.itemId, nil); }
            return YES;
        }
        if (ss.noteMode || ss.toastMode) return NO;
        if (ev.keyCode == 48 || ev.keyCode == 49 || ev.keyCode == 124) {
            if (ss.stackCount > 1) { [ss pulseBarScale:0.96]; blurb_bar_enqueue_event(5, ss.itemId, nil); return YES; }
            return NO;
        }
        if (ev.keyCode == 123) {
            if (ss.stackCount > 1) { [ss pulseBarScale:0.96]; blurb_bar_enqueue_event(13, ss.itemId, nil); return YES; }
            return NO;
        }
        NSString *ch = ev.charactersIgnoringModifiers.lowercaseString;
        if ([ch isEqualToString:@"n"]) { [ss enterNoteMode]; return YES; }
        if ([ch isEqualToString:@"t"]) { [ss triggerTodo]; return YES; }
        if ([ch isEqualToString:@"c"]) { [ss triggerCopy]; return YES; }
        if ([ch isEqualToString:@"p"]) { [ss togglePin]; return YES; }
        if ([ch isEqualToString:@"a"]) { [ss triggerAnnotate]; return YES; }
        return NO;
    };

    BlurbBarDragBody *body = [[BlurbBarDragBody alloc] initWithFrame:initRect];
    body.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    body.onMoved = ^(NSPoint pt) {
        __strong typeof(ws) ss = ws;
        if (!ss || [ss isNotchMode]) return;
        ss.hasCustomOrigin = YES;
        ss.customOrigin = pt;
    };
    body.onHoverChanged = ^(BOOL hov) {
        __strong typeof(ws) ss = ws;
        if (!ss) return;
        ss.hovered = hov;
        if (hov) [ss cancelTimer]; else [ss rescheduleTimer];
    };
    self.content = body;
    if (isNotch) {
        BlurbNotchShellView *ns = [[BlurbNotchShellView alloc] initWithFrame:initRect];
        ns.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
        [ns addSubview:body];
        self.notchShell = ns;
        self.surfaceView = ns;
    } else {
        BlurbIslandShellView *isv = [[BlurbIslandShellView alloc] initWithFrame:initRect];
        isv.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
        [isv addSubview:body];
        self.islandShell = isv;
        self.surfaceView = isv;
    }
    p.contentView = self.surfaceView;

    self.thumbView = [[BlurbBarThumbView alloc] initWithFrame:NSMakeRect(10, 9, 48, 36)];
    self.thumbView.layer.cornerRadius = 11.0;
    self.thumbView.toolTip = @"Click to copy · Pull away to drag PNG";
    self.thumbView.onClick = ^{ [ws triggerCopy]; };
    self.thumbView.onPullOffset = ^(CGFloat dx, CGFloat dy, BOOL active) {
        __strong typeof(ws) ss = ws;
        if (!ss || !ss.surfaceView.layer) return;
        if (active) {
            CGFloat tx = fmax(-3.0, fmin(3.0, dx * 0.09));
            CGFloat ty = fmax(-3.0, fmin(3.0, dy * 0.09));
            [CATransaction begin]; [CATransaction setDisableActions:YES];
            ss.surfaceView.layer.transform = CATransform3DMakeTranslation(tx, ty, 0.0);
            [CATransaction commit];
        } else {
            id from = [NSValue valueWithCATransform3D:ss.surfaceView.layer.presentationLayer ? ss.surfaceView.layer.presentationLayer.transform : ss.surfaceView.layer.transform];
            ss.surfaceView.layer.transform = CATransform3DIdentity;
            [ss.surfaceView.layer addAnimation:blurb_bar_spring(@"transform", 0.28, 0.34, from, [NSValue valueWithCATransform3D:CATransform3DIdentity]) forKey:@"tug"];
        }
    };
    self.thumbView.onPopOff = ^(CGFloat nx, CGFloat ny) {
        __strong typeof(ws) ss = ws;
        if (!ss || !ss.surfaceView.layer) return;
        CATransform3D recoil = CATransform3DMakeTranslation(-nx * 4.0, -ny * 4.0, 0.0);
        ss.surfaceView.layer.transform = CATransform3DIdentity;
        [ss.surfaceView.layer addAnimation:blurb_bar_spring(@"transform", 0.32, 0.42, [NSValue valueWithCATransform3D:recoil], [NSValue valueWithCATransform3D:CATransform3DIdentity]) forKey:@"recoil"];
    };
    [body addSubview:self.thumbView];

    self.thumbFlash = [[NSView alloc] initWithFrame:NSMakeRect(10, 9, 48, 36)];
    self.thumbFlash.wantsLayer = YES;
    self.thumbFlash.layer.cornerRadius = 11.0;
    self.thumbFlash.layer.cornerCurve = kCACornerCurveContinuous;
    self.thumbFlash.layer.backgroundColor = [NSColor whiteColor].CGColor;
    self.thumbFlash.alphaValue = 0.0;
    self.thumbFlash.hidden = YES;
    [body addSubview:self.thumbFlash];

    // Subtle Notch top-bezel flank indicators (left & right of the physical MacBook webcam!)
    self.notchBrandLbl = [NSTextField labelWithString:@"Blurb"];
    self.notchBrandLbl.font = [NSFont systemFontOfSize:11.0 weight:NSFontWeightSemibold];
    self.notchBrandLbl.textColor = [NSColor colorWithWhite:1.0 alpha:0.55];
    [body addSubview:self.notchBrandLbl];

    self.notchPulseDot = [[NSView alloc] initWithFrame:NSZeroRect];
    self.notchPulseDot.wantsLayer = YES;
    self.notchPulseDot.layer.cornerRadius = 3.0;
    self.notchPulseDot.layer.backgroundColor = [NSColor colorWithSRGBRed:0.22 green:0.86 blue:0.64 alpha:1.0].CGColor;
    [body addSubview:self.notchPulseDot];

    self.notchStatusLbl = [NSTextField labelWithString:@"Copied"];
    self.notchStatusLbl.font = [NSFont systemFontOfSize:11.0 weight:NSFontWeightMedium];
    self.notchStatusLbl.textColor = [NSColor colorWithWhite:1.0 alpha:0.72];
    [body addSubview:self.notchStatusLbl];

    self.titleLbl = [NSTextField labelWithString:@"Copied"];
    self.titleLbl.font = [NSFont systemFontOfSize:12.5 weight:NSFontWeightMedium];
    self.titleLbl.lineBreakMode = NSLineBreakByTruncatingTail;
    [body addSubview:self.titleLbl];

    self.subLbl = [NSTextField labelWithString:@"840×520"];
    self.subLbl.font = [NSFont monospacedDigitSystemFontOfSize:10.5 weight:NSFontWeightRegular];
    self.subLbl.lineBreakMode = NSLineBreakByTruncatingTail;
    [body addSubview:self.subLbl];

    self.seamView = [[NSView alloc] initWithFrame:NSZeroRect];
    self.seamView.wantsLayer = YES;
    [body addSubview:self.seamView];

    self.btnStack = blurb_bar_add_btn(body, NSZeroRect, nil, nil, NO, YES, NO, @"Cycle recent captures (Space)", ^{ blurb_bar_enqueue_event(5, ws.itemId, nil); });
    self.btnNote = blurb_bar_add_btn(body, NSZeroRect, @"Note", @"square.and.pencil", YES, NO, NO, @"Attach quick note (N)", ^{ [ws enterNoteMode]; });
    self.btnTodo = blurb_bar_add_btn(body, NSZeroRect, nil, @"checkmark.circle", NO, YES, NO, @"Save to To-Dos (T)", ^{ [ws triggerTodo]; });
    self.btnAnnotate = blurb_bar_add_btn(body, NSZeroRect, nil, @"pencil.tip.crop.circle", NO, YES, NO, @"Annotate & Privacy Blur (A)", ^{ [ws triggerAnnotate]; });
    self.btnPin = blurb_bar_add_btn(body, NSZeroRect, nil, @"pin", NO, YES, NO, @"Hold on screen (P)", ^{ [ws togglePin]; });
    self.btnClose = blurb_bar_add_btn(body, NSZeroRect, nil, @"xmark", NO, YES, NO, @"Pop snap / Dismiss (Esc)", ^{
        __strong typeof(ws) ss = ws;
        if (!ss) return;
        if (ss.stackCount > 1 && ss.itemId > 0) { [ss pulseBarScale:0.95]; blurb_bar_enqueue_event(10, ss.itemId, nil); }
        else { [ss hideAnimated:YES]; blurb_bar_enqueue_event(8, ss.itemId, nil); }
    });

    self.noteWell = [[BlurbPaddedTextField alloc] initWithFrame:NSZeroRect];
    self.noteWell.field.placeholderString = @"Add a note (#tags)…";
    self.noteWell.field.delegate = self;
    [body addSubview:self.noteWell];

    self.btnSaveNote = blurb_bar_add_btn(body, NSZeroRect, @"Save", nil, YES, NO, NO, nil, ^{ [ws submitNote]; });
    self.btnCancelNote = blurb_bar_add_btn(body, NSZeroRect, nil, @"xmark", NO, YES, NO, nil, ^{
        __strong typeof(ws) ss = ws;
        if (!ss) return;
        if (ss.itemId == 0) { [ss hideAnimated:YES]; blurb_bar_enqueue_event(8, 0, nil); }
        else { ss.noteMode = NO; [ss layoutAnimated:YES]; [ss rescheduleTimer]; }
    });

    self.toastDot = [[NSView alloc] initWithFrame:NSZeroRect];
    self.toastDot.wantsLayer = YES;
    self.toastDot.layer.cornerRadius = 3.5;
    [body addSubview:self.toastDot];

    self.toastLbl = [NSTextField labelWithString:@""];
    self.toastLbl.font = [NSFont systemFontOfSize:12.5 weight:NSFontWeightMedium];
    self.toastLbl.lineBreakMode = NSLineBreakByTruncatingTail;
    [body addSubview:self.toastLbl];

    self.btnToastInbox = blurb_bar_add_btn(body, NSZeroRect, @"Inbox", nil, NO, YES, NO, nil, ^{ [ws hideAnimated:YES]; blurb_bar_enqueue_event(7, ws.itemId, nil); });

    self.panel = p;
    [self applySurfaceForNotch:isNotch light:light accent:acc finish:fin];
}

- (NSSize)targetSize {
    if ([self isNotchMode]) {
        CGFloat nh = self.notchH > 0 ? self.notchH : 34.0;
        CGFloat nw = self.notchW > 0 ? self.notchW : 192.0;
        if (self.toastMode) return NSMakeSize(344, nh + 40);
        if (self.noteMode) return NSMakeSize(496, nh + 56);
        if (self.compactMode) return NSMakeSize(nw + 322, fmax(36.0, nh)); // Sideways Dynamic Island wings!
        CGFloat w = self.stackCount > 1 ? 504 : 472;
        return NSMakeSize(w, nh + 56);
    }
    if (self.toastMode) return NSMakeSize(320, 44);
    if (self.noteMode) return NSMakeSize(468, 54);
    if (self.compactMode) return NSMakeSize(self.stackCount > 1 ? 236 : 198, 38);
    return NSMakeSize(self.stackCount > 1 ? 470 : 430, 54);
}

- (NSPoint)anchorOriginForSize:(NSSize)sz {
    NSScreen *scr = blurb_bar_cursor_screen();
    NSRect vf = scr ? scr.visibleFrame : NSMakeRect(0, 0, 1512, 944);
    NSRect fr = scr ? scr.frame : vf;
    if ([self isNotchMode]) {
        // Flush to the physical top edge of the MacBook display (dead-center on hardware notch!)
        CGFloat cx = fr.origin.x + round((fr.size.width - sz.width) * 0.5);
        return NSMakePoint(cx, NSMaxY(fr) - sz.height);
    }
    if (self.hasCustomOrigin) {
        CGFloat cx = fmax(fr.origin.x + 12.0, fmin(self.customOrigin.x, NSMaxX(fr) - sz.width - 12.0));
        CGFloat cy = fmax(fr.origin.y + 12.0, fmin(self.customOrigin.y, NSMaxY(fr) - sz.height - 12.0));
        return NSMakePoint(cx, cy);
    }
    CGFloat cx = vf.origin.x + round((vf.size.width - sz.width) * 0.5);
    if (self.posMode == 1) return NSMakePoint(cx, NSMaxY(vf) - sz.height - 14.0);
    return NSMakePoint(cx, vf.origin.y + 16.0);
}

- (void)layoutSubviewsForSize:(NSSize)sz {
    self.surfaceView.frame = NSMakeRect(0, 0, sz.width, sz.height);
    self.content.frame = NSMakeRect(0, 0, sz.width, sz.height);
    BOOL notch = [self isNotchMode];
    BOOL cmp = self.compactMode;
    CGFloat ear = notch ? 12.0 : 0.0;
    CGFloat nh = (notch && self.notchH > 0) ? self.notchH : 34.0;
    CGFloat nw = (notch && self.notchW > 0) ? self.notchW : 192.0;

    if (notch && self.notchShell) {
        self.notchShell.earRadius = 12.0;
        self.notchShell.bottomRadius = (cmp && !self.noteMode && !self.toastMode) ? 14.0 : 20.0;
        [self.notchShell setNeedsDisplay:YES];
    } else if (self.islandShell) {
        [self.islandShell setNeedsDisplay:YES];
    }

    BOOL showCap = !self.toastMode && !self.noteMode;
    BOOL showNote = !self.toastMode && self.noteMode;
    BOOL showToast = self.toastMode;
    BOOL notchFlank = notch && !(showCap && cmp);

    self.notchBrandLbl.hidden = !notchFlank;
    self.notchStatusLbl.hidden = !notchFlank;
    self.notchPulseDot.hidden = !(notchFlank || (!notch && showCap && !cmp));
    if (notchFlank) {
        CGFloat topMidY = sz.height - nh + round((nh - 15.0) * 0.5);
        self.notchBrandLbl.frame = NSMakeRect(ear + 16, topMidY, 64, 15);
        self.notchStatusLbl.frame = NSMakeRect(sz.width - ear - 56, topMidY, 44, 15);
        self.notchPulseDot.frame = NSMakeRect(sz.width - ear - 66, sz.height - nh + round((nh - 6.0) * 0.5), 6, 6);
    }

    self.thumbView.hidden = showToast || (showNote && self.itemId == 0);
    self.titleLbl.hidden = !showCap || (cmp && !notch);
    self.subLbl.hidden = !showCap || cmp;
    self.seamView.hidden = !showCap || cmp;
    self.btnStack.hidden = !showCap || self.stackCount <= 1;
    self.btnNote.hidden = !showCap;
    self.btnTodo.hidden = !showCap;
    self.btnAnnotate.hidden = !showCap;
    self.btnPin.hidden = !showCap;
    self.btnClose.hidden = !showCap;

    self.noteWell.hidden = !showNote;
    self.btnSaveNote.hidden = !showNote;
    self.btnCancelNote.hidden = !showNote;

    self.toastDot.hidden = !showToast;
    self.toastLbl.hidden = !showToast;
    self.btnToastInbox.hidden = !showToast;

    // Deck vertical bounds (below hardware webcam when in Notch Standard/Note/Toast)
    CGFloat deckY = 0.0;
    CGFloat deckH = notch ? (sz.height - nh) : sz.height;
    CGFloat padL = ear + 10.0;
    CGFloat padR = ear + 10.0;

    if (showToast) {
        self.toastDot.frame = NSMakeRect(padL + 6, deckY + round((deckH - 7) * 0.5), 7, 7);
        self.btnToastInbox.frame = NSMakeRect(sz.width - padR - 54, deckY + round((deckH - 28) * 0.5), 54, 28);
        self.toastLbl.frame = NSMakeRect(padL + 20, deckY + round((deckH - 18) * 0.5), sz.width - padL - padR - 82, 18);
        return;
    }
    if (showNote) {
        CGFloat x = padL + 4;
        if (self.itemId > 0) { self.thumbView.frame = NSMakeRect(padL, deckY + round((deckH - 36) * 0.5), 48, 36); self.thumbView.layer.cornerRadius = 10.0; x = padL + 58; }
        self.btnCancelNote.frame = NSMakeRect(sz.width - padR - 28, deckY + round((deckH - 28) * 0.5), 28, 28);
        self.btnSaveNote.frame = NSMakeRect(sz.width - padR - 92, deckY + round((deckH - 32) * 0.5), 58, 32);
        self.noteWell.frame = NSMakeRect(x, deckY + round((deckH - 34) * 0.5), sz.width - x - padR - 100, 34);
        return;
    }

    // 1. Notch + Compact: Sideways Dynamic Island wings flanking the physical camera notch!
    if (notch && cmp) {
        CGFloat h = sz.height;
        CGFloat cy24 = round((h - 24) * 0.5);
        CGFloat cy22 = round((h - 22) * 0.5);
        self.thumbView.frame = NSMakeRect(ear + 10, cy22, 30, 22);
        self.thumbView.layer.cornerRadius = 6.0;
        CGFloat leftEnd = round((sz.width - nw) * 0.5) - 6.0;
        self.titleLbl.frame = NSMakeRect(ear + 46, round((h - 15) * 0.5), fmax(40.0, leftEnd - (ear + 46) - (self.stackCount > 1 ? 34.0 : 0.0)), 15);
        if (self.stackCount > 1) {
            self.btnStack.label = [NSString stringWithFormat:@"%llu/%llu", self.stackIdx + 1, self.stackCount];
            self.btnStack.frame = NSMakeRect(leftEnd - 34, cy22, 34, 22);
        }
        // Right wing (right of webcam)
        self.btnNote.label = nil; self.btnNote.primary = YES;
        CGFloat rx = sz.width - ear - 8;
        self.btnClose.frame = NSMakeRect(rx - 24, cy24, 24, 24); rx -= 25;
        self.btnPin.frame = NSMakeRect(rx - 24, cy24, 24, 24); rx -= 25;
        self.btnAnnotate.frame = NSMakeRect(rx - 24, cy24, 24, 24); rx -= 25;
        self.btnTodo.frame = NSMakeRect(rx - 24, cy24, 24, 24); rx -= 27;
        self.btnNote.frame = NSMakeRect(rx - 26, cy24, 26, 24);
        [self.btnNote setNeedsDisplay:YES];
        return;
    }

    // 2. Floating Pill + Compact (Bottom / Top): ultra-sleek 38pt single-line micro-pill!
    if (cmp) {
        self.thumbView.frame = NSMakeRect(7, 7, 32, 24);
        self.thumbView.layer.cornerRadius = 9.0;
        self.btnNote.label = nil; self.btnNote.primary = YES;
        CGFloat cy = round((sz.height - 26) * 0.5);
        CGFloat rx = sz.width - 7;
        self.btnClose.frame = NSMakeRect(rx - 26, cy, 26, 26); rx -= 27;
        self.btnPin.frame = NSMakeRect(rx - 26, cy, 26, 26); rx -= 27;
        self.btnAnnotate.frame = NSMakeRect(rx - 26, cy, 26, 26); rx -= 27;
        self.btnTodo.frame = NSMakeRect(rx - 26, cy, 26, 26); rx -= 29;
        self.btnNote.frame = NSMakeRect(rx - 28, cy, 28, 26); rx -= 32;
        if (self.stackCount > 1) {
            self.btnStack.label = [NSString stringWithFormat:@"%llu/%llu", self.stackIdx + 1, self.stackCount];
            self.btnStack.frame = NSMakeRect(rx - 34, round((sz.height - 24) * 0.5), 34, 24);
        }
        [self.btnNote setNeedsDisplay:YES];
        return;
    }

    // 3. Standard (Bottom / Top Clear Glass Capsule OR Notch Drop-Down Tray!)
    self.btnNote.label = @"Note"; self.btnNote.primary = YES;
    [self.btnNote setNeedsDisplay:YES];
    self.thumbView.frame = NSMakeRect(padL, deckY + round((deckH - 36) * 0.5), 48, 36);
    self.thumbView.layer.cornerRadius = 11.0;
    CGFloat rx = sz.width - padR;
    self.btnClose.frame = NSMakeRect(rx - 28, deckY + round((deckH - 28) * 0.5), 28, 28); rx -= 30;
    self.btnPin.frame = NSMakeRect(rx - 28, deckY + round((deckH - 28) * 0.5), 28, 28); rx -= 30;
    self.btnAnnotate.frame = NSMakeRect(rx - 28, deckY + round((deckH - 28) * 0.5), 28, 28); rx -= 30;
    self.btnTodo.frame = NSMakeRect(rx - 28, deckY + round((deckH - 28) * 0.5), 28, 28); rx -= 34;
    self.btnNote.frame = NSMakeRect(rx - 72, deckY + round((deckH - 30) * 0.5), 72, 30); rx -= 80;
    if (self.stackCount > 1) {
        self.btnStack.label = [NSString stringWithFormat:@"%llu/%llu", self.stackIdx + 1, self.stackCount];
        self.btnStack.frame = NSMakeRect(rx - 36, deckY + round((deckH - 26) * 0.5), 36, 26); rx -= 42;
    }
    self.seamView.frame = NSMakeRect(rx - 4, deckY + round((deckH - 22) * 0.5), 0.75, 22);
    CGFloat lx = padL + 58;
    CGFloat lw = fmax(56.0, rx - 12 - lx);
    if (!notch) {
        // Mirror Notch's emerald pulse dot beside "Copied" on Top & Bottom islands!
        self.notchPulseDot.frame = NSMakeRect(lx, deckY + round(deckH * 0.5) + 6, 6, 6);
        self.titleLbl.frame = NSMakeRect(lx + 11, deckY + round(deckH * 0.5) + 1, fmax(44.0, lw - 11), 16);
    } else {
        self.titleLbl.frame = NSMakeRect(lx, deckY + round(deckH * 0.5) + 1, lw, 16);
    }
    self.subLbl.frame = NSMakeRect(lx, deckY + round(deckH * 0.5) - 16, lw, 15);
}

- (void)layoutAnimated:(BOOL)animated {
    NSSize sz = [self targetSize];
    NSPoint orig = [self anchorOriginForSize:sz];
    NSRect nextF = NSMakeRect(orig.x, orig.y, sz.width, sz.height);
    if (animated && self.panel.isVisible) {
        [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) {
            ctx.duration = 0.24;
            ctx.timingFunction = [CAMediaTimingFunction functionWithControlPoints:0.22f :1.12f :0.36f :1.0f];
            [self.panel.animator setFrame:nextF display:YES];
        } completionHandler:nil];
    } else {
        [self.panel setFrame:nextF display:YES];
    }
    [self layoutSubviewsForSize:sz];
}

- (void)cancelTimer {
    if (self.hideTimer) { [self.hideTimer invalidate]; self.hideTimer = nil; }
}

- (void)rescheduleTimer {
    [self cancelTimer];
    if (self.pinnedHold || self.noteMode || self.hovered) return;
    double secs = self.toastMode ? 2.8 : (double)self.autoHideSecs;
    if (secs <= 0.0) return;
    __weak typeof(self) ws = self;
    self.hideTimer = [NSTimer scheduledTimerWithTimeInterval:secs repeats:NO block:^(NSTimer *t) {
        (void)t;
        __strong typeof(ws) ss = ws;
        if (ss && !ss.pinnedHold && !ss.noteMode && !ss.hovered) {
            [ss hideAnimated:YES];
            blurb_bar_enqueue_event(8, ss.itemId, nil);
        }
    }];
}

- (void)pulseBarScale:(CGFloat)sc {
    if (!self.surfaceView.layer) return;
    NSSize sz = self.surfaceView.bounds.size;
    CGFloat anchorY = [self isNotchMode] ? sz.height : sz.height * 0.5;
    CATransform3D hit = CATransform3DMakeTranslation(sz.width * 0.5, anchorY, 0.0);
    hit = CATransform3DScale(hit, sc, sc, 1.0);
    hit = CATransform3DTranslate(hit, -sz.width * 0.5, -anchorY, 0.0);
    self.surfaceView.layer.transform = CATransform3DIdentity;
    [self.surfaceView.layer addAnimation:blurb_bar_spring(@"transform", 0.28, 0.34,
        [NSValue valueWithCATransform3D:hit], [NSValue valueWithCATransform3D:CATransform3DIdentity]) forKey:@"pulse"];
}

- (uint64_t)currentStyleFlags {
    return (self.lightGlass ? 1ULL : 0ULL) | (self.compactMode ? 2ULL : 0ULL) | (self.finishMode << 2);
}

- (void)presentWithSpringForce:(BOOL)forceEnter {
    BOOL wasVis = self.panel.isVisible;
    if (!wasVis) self.hovered = NO;
    [self layoutAnimated:(wasVis && !forceEnter)];
    BOOL playEnter = !wasVis || forceEnter;
    self.panel.alphaValue = (!playEnter || [self isNotchMode]) ? 1.0 : 0.0;
    [self.panel makeKeyAndOrderFront:nil];
    if (self.noteMode) [self.panel makeFirstResponder:self.noteWell.field];
    if (playEnter) {
        if ([self isNotchMode]) {
            NSSize sz = self.surfaceView.bounds.size; self.surfaceView.wantsLayer = YES;
            CATransform3D st = CATransform3DMakeTranslation(sz.width * 0.5, sz.height, 0.0);
            st = CATransform3DScale(st, self.compactMode ? 0.44 : 0.52, self.compactMode ? 1.00 : 0.34, 1.0);
            st = CATransform3DTranslate(st, -sz.width * 0.5, -sz.height, 0.0);
            [self.surfaceView.layer addAnimation:blurb_bar_spring(@"transform", 0.34, 0.24,
                [NSValue valueWithCATransform3D:st], [NSValue valueWithCATransform3D:CATransform3DIdentity]) forKey:@"enter"];
        } else {
            blurb_bar_spring_pop(self.surfaceView, (self.posMode == 1) ? 16.0 : -18.0, 0.90, 0.34, 0.24, @"enter");
            [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) { ctx.duration = 0.20; self.panel.animator.alphaValue = 1.0; } completionHandler:nil];
        }
    }
    [self rescheduleTimer];
}

- (void)presentWithSpring { [self presentWithSpringForce:NO]; }

- (void)hideAnimated:(BOOL)animated {
    [self cancelTimer];
    self.hovered = NO;
    if (!self.panel || !self.panel.isVisible) return;
    if (!animated) { [self.panel orderOut:nil]; return; }
    NSSize sz = self.surfaceView.bounds.size;
    CATransform3D end;
    if ([self isNotchMode]) {
        end = CATransform3DMakeTranslation(sz.width * 0.5, sz.height, 0.0);
        end = CATransform3DScale(end, 0.48, self.compactMode ? 1.0 : 0.36, 1.0);
        end = CATransform3DTranslate(end, -sz.width * 0.5, -sz.height, 0.0);
    } else {
        CGFloat dy = (self.posMode == 1) ? 12.0 : -14.0;
        end = CATransform3DMakeTranslation(sz.width * 0.5, sz.height * 0.5 + dy, 0.0);
        end = CATransform3DScale(end, 0.92, 0.92, 1.0);
        end = CATransform3DTranslate(end, -sz.width * 0.5, -sz.height * 0.5, 0.0);
    }
    [self.surfaceView.layer addAnimation:blurb_bar_spring(@"transform", 0.20, 0.0,
        [NSValue valueWithCATransform3D:CATransform3DIdentity], [NSValue valueWithCATransform3D:end]) forKey:@"exit"];
    [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) {
        ctx.duration = 0.16;
        self.panel.animator.alphaValue = 0.0;
    } completionHandler:^{
        [self.panel orderOut:nil];
        self.panel.alphaValue = 1.0;
    }];
}

- (void)enterNoteMode {
    self.noteMode = YES;
    self.toastMode = NO;
    self.noteWell.field.stringValue = @"";
    [self cancelTimer];
    [self layoutAnimated:YES];
    [self pulseBarScale:1.03];
    [NSApp activateIgnoringOtherApps:YES];
    [self.panel makeKeyAndOrderFront:nil];
    [self.panel makeFirstResponder:self.noteWell.field];
}

- (void)submitNote {
    NSString *txt = [self.noteWell.field.stringValue stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
    self.noteMode = NO;
    if (txt.length > 0) {
        blurb_bar_enqueue_event(1, self.itemId, txt);
        [self showToastMessage:@"Saved to To-Dos" isAgent:NO posMode:self.posMode accent:self.accentHex styleFlags:[self currentStyleFlags]];
        [self pulseBarScale:1.05];
    } else {
        [self hideAnimated:YES];
    }
}

- (BOOL)control:(NSControl *)control textView:(NSTextView *)tv doCommandBySelector:(SEL)sel {
    (void)control; (void)tv;
    if (sel == @selector(insertNewline:)) { [self submitNote]; return YES; }
    if (sel == @selector(cancelOperation:)) {
        if (self.itemId == 0) { [self hideAnimated:YES]; blurb_bar_enqueue_event(8, 0, nil); }
        else { self.noteMode = NO; [self layoutAnimated:YES]; [self rescheduleTimer]; }
        return YES;
    }
    return NO;
}

- (void)triggerTodo {
    blurb_bar_enqueue_event(2, self.itemId, nil);
    blurb_bar_haptic(NSHapticFeedbackPatternAlignment);
    [self showToastMessage:@"Added to To-Dos" isAgent:NO posMode:self.posMode accent:self.accentHex styleFlags:[self currentStyleFlags]];
    [self pulseBarScale:1.05];
}

- (void)triggerAnnotate { [self pulseBarScale:1.06]; [self hideAnimated:YES]; blurb_bar_enqueue_event(3, self.itemId, nil); }

- (void)triggerCopy {
    blurb_bar_enqueue_event(4, self.itemId, nil);
    self.titleLbl.stringValue = @"Copied ✓";
    self.notchStatusLbl.stringValue = @"Copied ✓";
    [self pulseBarScale:0.97];
    self.thumbFlash.frame = self.thumbView.frame;
    self.thumbFlash.layer.cornerRadius = self.thumbView.layer.cornerRadius;
    self.thumbFlash.hidden = NO;
    self.thumbFlash.alphaValue = 0.58;
    [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) {
        ctx.duration = 0.24;
        self.thumbFlash.animator.alphaValue = 0.0;
    } completionHandler:^{ self.thumbFlash.hidden = YES; }];
    blurb_bar_haptic(NSHapticFeedbackPatternGeneric);
    __weak typeof(self) ws = self;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(1.2 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
        if (ws && !ws.toastMode && !ws.noteMode) { ws.titleLbl.stringValue = @"Copied"; ws.notchStatusLbl.stringValue = @"Copied"; }
    });
}

- (void)togglePin {
    self.pinnedHold = !self.pinnedHold;
    self.btnPin.active = self.pinnedHold;
    [self.btnPin setNeedsDisplay:YES];
    [self pulseBarScale:0.96];
    blurb_bar_haptic(NSHapticFeedbackPatternAlignment);
    if (self.pinnedHold) [self cancelTimer]; else [self rescheduleTimer];
    blurb_bar_enqueue_event(6, self.itemId, nil);
}

- (void)showCaptureId:(uint64_t)iid pngPath:(NSString *)path dims:(NSString *)dims src:(NSString *)src
              posMode:(uint64_t)pos autoHide:(uint64_t)ah stackCount:(uint64_t)sc stackIdx:(uint64_t)si
               accent:(uint32_t)acc styleFlags:(uint64_t)flags {
    BOOL light = (flags & 1ULL) != 0, cmp = (flags & 2ULL) != 0;
    uint64_t fin = (flags >> 2) & 3ULL;
    BOOL switchedPos = (self.panel != nil && self.panel.isVisible && (self.posMode != pos || self.compactMode != cmp));
    [self refreshNotchGeometryForScreen:blurb_bar_cursor_screen()];
    if (self.posMode != pos) self.hasCustomOrigin = NO;
    self.posMode = pos; self.compactMode = cmp;
    [self ensurePanelNotch:(pos == 2) light:light accent:acc finish:fin];
    self.itemId = iid; self.pngPath = path ?: @"";
    self.pinnedHold = (flags & 16ULL) != 0;
    self.dimsText = dims.length > 0 ? dims : @"840×520";
    self.srcText = src.length > 0 ? src : @"Ready";
    self.autoHideSecs = ah; self.stackCount = sc; self.stackIdx = si;
    self.noteMode = NO; self.toastMode = NO;
    self.thumbView.filePath = self.pngPath;
    self.thumbView.thumbImage = blurb_bar_load_thumb(self.pngPath);
    [self.thumbView setNeedsDisplay:YES];
    self.titleLbl.stringValue = @"Copied";
    self.notchStatusLbl.stringValue = @"Copied";
    self.subLbl.stringValue = [NSString stringWithFormat:@"%@ · %@", self.dimsText, self.srcText];
    self.btnPin.active = self.pinnedHold;
    [self.btnPin setNeedsDisplay:YES];
    [self presentWithSpringForce:switchedPos];
}

- (void)showToastMessage:(NSString *)msg isAgent:(BOOL)agent posMode:(uint64_t)pos accent:(uint32_t)acc styleFlags:(uint64_t)flags {
    [self refreshNotchGeometryForScreen:blurb_bar_cursor_screen()];
    self.posMode = pos;
    [self ensurePanelNotch:(pos == 2) light:((flags & 1ULL) != 0) accent:acc finish:((flags >> 2) & 3ULL)];
    self.toastMode = YES; self.noteMode = NO;
    self.toastLbl.stringValue = msg ?: @"";
    self.toastDot.layer.backgroundColor = agent
        ? blurb_rgb_color(acc ? acc : 0xCE4559u, 1.0).CGColor
        : [NSColor colorWithSRGBRed:0.22 green:0.86 blue:0.64 alpha:1.0].CGColor;
    [self presentWithSpring];
}

- (void)openQuickNoteId:(uint64_t)iid posMode:(uint64_t)pos accent:(uint32_t)acc styleFlags:(uint64_t)flags {
    [self refreshNotchGeometryForScreen:blurb_bar_cursor_screen()];
    self.posMode = pos;
    [self ensurePanelNotch:(pos == 2) light:((flags & 1ULL) != 0) accent:acc finish:((flags >> 2) & 3ULL)];
    self.itemId = iid; self.toastMode = NO; self.noteMode = YES;
    self.noteWell.field.stringValue = @"";
    [self presentWithSpring];
    [NSApp activateIgnoringOtherApps:YES];
    [self.panel makeKeyAndOrderFront:nil];
    [self.panel makeFirstResponder:self.noteWell.field];
}

@end

uint64_t blurb_mac_bar_show(
    uint64_t item_id, const uint8_t *png_path, uint64_t png_len,
    const uint8_t *dims, uint64_t dims_len, const uint8_t *src_app, uint64_t src_len,
    uint64_t pos_mode, uint64_t auto_hide_secs, uint64_t stack_count, uint64_t stack_idx,
    uint64_t accent_hex, uint64_t light_glass
) {
    NSString *p = blurb_bar_str(png_path, png_len), *d = blurb_bar_str(dims, dims_len), *s = blurb_bar_str(src_app, src_len);
    blurb_bar_main_async(^{
        [[BlurbFloatingBarController shared] showCaptureId:item_id pngPath:p dims:d src:s posMode:pos_mode
            autoHide:auto_hide_secs stackCount:stack_count stackIdx:stack_idx accent:(uint32_t)accent_hex styleFlags:light_glass];
    });
    return 1;
}

uint64_t blurb_mac_bar_show_toast(const uint8_t *msg, uint64_t msg_len, uint64_t is_agent, uint64_t pos_mode, uint64_t accent_hex, uint64_t light_glass) {
    NSString *m = blurb_bar_str(msg, msg_len);
    blurb_bar_main_async(^{
        [[BlurbFloatingBarController shared] showToastMessage:m isAgent:(is_agent != 0) posMode:pos_mode accent:(uint32_t)accent_hex styleFlags:light_glass];
    });
    return 1;
}

uint64_t blurb_mac_bar_open_note(uint64_t item_id, uint64_t pos_mode, uint64_t accent_hex, uint64_t light_glass) {
    blurb_bar_main_async(^{
        if (item_id > 0 && blurb_stack_try_open_note(item_id)) return;
        [[BlurbFloatingBarController shared] openQuickNoteId:item_id posMode:pos_mode accent:(uint32_t)accent_hex styleFlags:light_glass];
    });
    return 1;
}

uint64_t blurb_mac_bar_hide(void) {
    blurb_bar_main_async(^{ [[BlurbFloatingBarController shared] hideAnimated:YES]; });
    return 1;
}

uint64_t blurb_mac_bar_snapshot(const uint8_t *out_png, uint64_t out_len, uint64_t mode) {
    NSString *dst = blurb_bar_str(out_png, out_len);
    if (dst.length == 0) return 0;
    __block uint64_t ok = 0;
    dispatch_block_t blk = ^{
        BlurbFloatingBarController *c = [BlurbFloatingBarController shared];
        if (mode == 4 || mode == 5) {
            [c showCaptureId:1 pngPath:@"" dims:@"840×520" src:@"Chrome" posMode:2 autoHide:0
                  stackCount:2 stackIdx:0 accent:0xCE4559u styleFlags:(mode == 5 ? 2ULL : 0ULL)];
            if (blurb_bar_write_view_png(c.surfaceView, dst, nil)) ok = 1;
        } else {
            BOOL lm = (mode == 1);
            [c showCaptureId:1 pngPath:@"" dims:@"840×520" src:@"Chrome" posMode:0 autoHide:0
                  stackCount:2 stackIdx:0 accent:(lm ? 0xBA2A42u : 0xCE4559u) styleFlags:(lm ? 1ULL : (mode == 3 ? 2ULL : 0ULL))];
            if (mode == 2) { c.noteMode = YES; [c layoutAnimated:NO]; }
            if (blurb_bar_write_view_png(c.surfaceView, dst, nil)) ok = 1;
        }
        [c hideAnimated:NO];
    };
    if ([NSThread isMainThread]) blk(); else dispatch_sync(dispatch_get_main_queue(), blk);
    return ok;
}
