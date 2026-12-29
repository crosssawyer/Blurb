#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>
#import <QuartzCore/QuartzCore.h>
#include <math.h>
#include "blurb_host.h"
#include "floating_bar_views.h"

// Default minimal square Floating Stack Card for Blurb Blood.
// - True macOS 26 Clear Liquid Glass (`style = 1`) continuous squircle (`224x156`) inside a
//   dock-aware transparent stage (`412x336`) so fanned cards, Note drawer, and the Expandable
//   Clear Liquid Glass Burst Tray (`1/N`) never clip off any screen edge.
// - Mouse & keyboard first (zero touchpad needed): ‹ › hover chevrons, mouse wheel cycling,
//   click `1/N` (or `E`) for the Burst Tray, Smart `×` pops active snap off multi-card bursts,
//   and explicit per-card `Pin` (`P`) keeps selected snaps alive across auto-hide!

static const CGFloat kStackStageW = 412.0;
static const CGFloat kStackPadY = 90.0;
static const CGFloat kStackCardW = 224.0;
static const CGFloat kStackCardH = 156.0;
static const CGFloat kStackRad = 16.0;

NS_ASSUME_NONNULL_BEGIN
@interface BlurbFloatingStackController : NSObject <NSTextFieldDelegate>
@property (nonatomic, strong, nullable) BlurbFloatingPanel *panel;
@property (nonatomic, strong, nullable) BlurbStackStageView *stage;
@property (nonatomic, strong, nullable) NSView *backCard1;
@property (nonatomic, strong, nullable) NSView *backCard2;
@property (nonatomic, strong, nullable) NSView *cardGlass;
@property (nonatomic, strong, nullable) NSView *cardInner;
@property (nonatomic, strong, nullable) BlurbBarThumbView *thumb;
@property (nonatomic, strong, nullable) NSView *framedBar;
@property (nonatomic, strong, nullable) NSTextField *framedTitle;
@property (nonatomic, strong, nullable) NSView *framedSeam;
@property (nonatomic, strong, nullable) NSView *flashOverlay;
@property (nonatomic, strong, nullable) NSView *gripStrip;
@property (nonatomic, strong, nullable) NSView *hoverChrome;
@property (nonatomic, strong, nullable) BlurbBarButton *btnClose;
@property (nonatomic, strong, nullable) BlurbDockStripView *dockStrip;
@property (nonatomic, strong, nullable) BlurbBarButton *btnPin;
@property (nonatomic, strong, nullable) BlurbBarButton *btnPrev;
@property (nonatomic, strong, nullable) BlurbBarButton *btnNext;
@property (nonatomic, strong, nullable) BlurbBarButton *btnCopy;
@property (nonatomic, strong, nullable) BlurbBarButton *btnNote;
@property (nonatomic, strong, nullable) BlurbBarButton *btnEdit;
@property (nonatomic, strong, nullable) BlurbBarButton *btnCycle;
@property (nonatomic, strong, nullable) BlurbActionBadgeView *badge;
@property (nonatomic, strong, nullable) NSView *noteDrawerGlass;
@property (nonatomic, strong, nullable) NSView *noteDrawerInner;
@property (nonatomic, strong, nullable) BlurbPaddedTextField *noteWell;
@property (nonatomic, strong, nullable) BlurbBarButton *btnNoteSend;
@property (nonatomic, strong, nullable) NSView *trayGlass;
@property (nonatomic, strong, nullable) BlurbBurstTrayView *trayView;
@property (nonatomic, assign) BOOL glassLight;
@property (nonatomic, assign) BOOL framedStyle;
@property (nonatomic, assign) uint64_t finishMode;
@property (nonatomic, assign) uint32_t accentHex;
@property (nonatomic, assign) uint64_t itemId;
@property (nonatomic, copy) NSString *pngPath;
@property (nonatomic, assign) uint64_t dockIdx; // 0=TL, 1=Mid, 2=TR, 3=BL, 4=BR
@property (nonatomic, assign) uint64_t stackCount;
@property (nonatomic, assign) uint64_t stackIdx;
@property (nonatomic, assign) uint64_t autoHideSecs;
@property (nonatomic, assign) BOOL pinnedHold;
@property (nonatomic, assign) BOOL hovered;
@property (nonatomic, assign) BOOL noteOpen;
@property (nonatomic, assign) BOOL trayOpen;
@property (nonatomic, strong, nullable) NSTimer *hideTimer;
@end
NS_ASSUME_NONNULL_END

@implementation BlurbFloatingStackController

+ (instancetype)shared {
    static BlurbFloatingStackController *s_inst = nil;
    static dispatch_once_t once;
    dispatch_once(&once, ^{ s_inst = [[BlurbFloatingStackController alloc] init]; });
    return s_inst;
}

- (CGFloat)cardXForDock:(uint64_t)dock {
    if (dock == 0 || dock == 3) return 28.0;                              // Left docks -> tray extends right
    if (dock == 1) return round((kStackStageW - kStackCardW) * 0.5);      // Mid -> centered
    return kStackStageW - 28.0 - kStackCardW;                             // Right docks -> tray extends left
}

- (NSPoint)originForDock:(uint64_t)dock onScreen:(NSScreen *)scr {
    NSRect vf = scr ? scr.visibleFrame : NSMakeRect(0, 0, 1512, 944);
    CGFloat cx = [self cardXForDock:dock];
    CGFloat topY = NSMaxY(vf) - (kStackPadY + kStackCardH) - 12.0;
    CGFloat botY = vf.origin.y + 16.0 - kStackPadY;
    switch (dock) {
        case 0: return NSMakePoint(vf.origin.x + 18.0 - cx, topY);
        case 1: return NSMakePoint(vf.origin.x + round((vf.size.width - kStackStageW) * 0.5), topY);
        case 2: return NSMakePoint(NSMaxX(vf) - 18.0 - (cx + kStackCardW), topY);
        case 3: return NSMakePoint(vf.origin.x + 18.0 - cx, botY);
        default: return NSMakePoint(NSMaxX(vf) - 18.0 - (cx + kStackCardW), botY);
    }
}

- (uint64_t)nearestDockForOrigin:(NSPoint)orig onScreen:(NSScreen *)scr {
    NSRect vf = scr ? scr.visibleFrame : NSMakeRect(0, 0, 1512, 944);
    CGFloat cx = [self cardXForDock:self.dockIdx];
    CGFloat ch = kStackCardH + kStackPadY * 2.0;
    CGFloat nx = (orig.x + cx + kStackCardW * 0.5 - vf.origin.x) / fmax(1.0, vf.size.width);
    CGFloat ny = (orig.y + ch * 0.5 - vf.origin.y) / fmax(1.0, vf.size.height);
    const CGFloat ax[5] = { 0.14, 0.50, 0.86, 0.16, 0.84 };
    const CGFloat ay[5] = { 0.84, 0.86, 0.84, 0.16, 0.16 };
    uint64_t best = 4; CGFloat bestD = 1e9;
    for (uint64_t i = 0; i < 5; i++) {
        CGFloat d = (nx - ax[i]) * (nx - ax[i]) + (ny - ay[i]) * (ny - ay[i]);
        if (d < bestD) { bestD = d; best = i; }
    }
    return best;
}

- (NSRect)noteDrawerFrameForDock:(uint64_t)dock {
    CGFloat cx = [self cardXForDock:dock];
    CGFloat dw = 248.0, dh = 40.0;
    CGFloat dx = (dock == 2 || dock == 4) ? (cx + kStackCardW - dw) : ((dock == 0 || dock == 3) ? cx : round(cx + (kStackCardW - dw) * 0.5));
    CGFloat dy = (dock >= 3) ? (kStackPadY + kStackCardH + 10.0) : (kStackPadY - dh - 10.0);
    return NSMakeRect(dx, dy, dw, dh);
}

- (NSRect)trayFrameForDock:(uint64_t)dock {
    NSUInteger n = self.trayView ? self.trayView.burstCount : 0;
    if (n < 1) n = (NSUInteger)fmax(1, fmin(6, self.stackCount));
    if (n > 6) n = 6;
    CGFloat tw = fmax(304.0, fmin(386.0, (CGFloat)n * 62.0 + 14.0));
    CGFloat th = 78.0;
    CGFloat cx = [self cardXForDock:dock];
    CGFloat dx = (dock == 2 || dock == 4) ? (cx + kStackCardW - tw) : ((dock == 0 || dock == 3) ? cx : round((kStackStageW - tw) * 0.5));
    CGFloat dy = (dock >= 3) ? (kStackPadY + kStackCardH + 8.0) : (kStackPadY - th - 8.0);
    return NSMakeRect(dx, dy, tw, th);
}

- (void)syncCardPositionsForDock:(uint64_t)dock {
    CGFloat cx = [self cardXForDock:dock];
    NSRect cardF = NSMakeRect(cx, kStackPadY, kStackCardW, kStackCardH);
    self.backCard2.frame = cardF;
    self.backCard1.frame = cardF;
    self.cardGlass.frame = cardF;
    self.noteDrawerGlass.frame = [self noteDrawerFrameForDock:dock];
    NSRect tf = [self trayFrameForDock:dock];
    self.trayGlass.frame = tf;
    self.trayView.frame = NSMakeRect(0, 0, tf.size.width, tf.size.height);
    NSRect tr = NSInsetRect(cardF, -6.0, -6.0);
    if (self.trayOpen && self.trayGlass.superview) tr = NSUnionRect(tr, NSInsetRect(tf, -4.0, -4.0));
    self.stage.trackingRect = tr;
    [self.stage updateTrackingAreas];
}

- (void)rebuildGlassSurfacesLight:(BOOL)light {
    self.glassLight = light;
    if (self.cardGlass) { [self.cardGlass removeFromSuperview]; self.cardGlass = nil; }
    if (self.noteDrawerGlass) { [self.noteDrawerGlass removeFromSuperview]; self.noteDrawerGlass = nil; }
    if (self.trayGlass) { [self.trayGlass removeFromSuperview]; self.trayGlass = nil; }

    NSRect cardF = NSMakeRect([self cardXForDock:self.dockIdx], kStackPadY, kStackCardW, kStackCardH);
    self.cardInner = self.cardInner ?: [[NSView alloc] initWithFrame:NSMakeRect(0, 0, kStackCardW, kStackCardH)];
    self.cardGlass = blurb_bar_glass_card(self.cardInner, cardF, kStackRad, light, light ? 0.24 : 0.48, 18.0, -8.0);
    [self.stage addSubview:self.cardGlass];

    NSRect dF = [self noteDrawerFrameForDock:self.dockIdx];
    self.noteDrawerInner = self.noteDrawerInner ?: [[NSView alloc] initWithFrame:NSMakeRect(0, 0, dF.size.width, dF.size.height)];
    self.noteDrawerGlass = blurb_bar_glass_card(self.noteDrawerInner, dF, dF.size.height * 0.5, light, light ? 0.22 : 0.42, 14.0, -4.0);
    self.noteDrawerGlass.hidden = !self.noteOpen; self.noteDrawerInner.hidden = !self.noteOpen;
    self.noteDrawerGlass.alphaValue = self.noteOpen ? 1.0 : 0.0;
    if (self.noteOpen) [self.stage addSubview:self.noteDrawerGlass];

    NSRect tF = [self trayFrameForDock:self.dockIdx];
    self.trayView = self.trayView ?: [[BlurbBurstTrayView alloc] initWithFrame:NSMakeRect(0, 0, tF.size.width, tF.size.height)];
    self.trayView.lightMode = light; self.trayView.accentHex = self.accentHex ? self.accentHex : 0xCE4559u;
    self.trayGlass = blurb_bar_glass_card(self.trayView, tF, 16.0, light, light ? 0.22 : 0.44, 14.0, -4.0);
    self.trayGlass.hidden = !self.trayOpen; self.trayView.hidden = !self.trayOpen;
    self.trayGlass.alphaValue = self.trayOpen ? 1.0 : 0.0;
    if (self.trayOpen) [self.stage addSubview:self.trayGlass];

    if (self.noteWell) [self.noteWell applyLightMode:light];
    if (self.btnNoteSend) { self.btnNoteSend.lightMode = light; self.btnNoteSend.accentHex = self.accentHex ? self.accentHex : 0xCE4559u; [self.btnNoteSend setNeedsDisplay:YES]; }
}

- (void)ensurePanelForLight:(BOOL)light {
    if (self.panel) {
        if (self.glassLight != light) [self rebuildGlassSurfacesLight:light];
        return;
    }
    CGFloat ch = kStackCardH + kStackPadY * 2.0;
    NSRect initF = NSMakeRect(0, 0, kStackStageW, ch);
    BlurbFloatingPanel *p = blurb_bar_make_panel(initF, NO, NSPopUpMenuWindowLevel);

    __weak typeof(self) ws = self;
    p.onKey = ^BOOL(NSEvent *ev) {
        __strong typeof(ws) ss = ws;
        if (!ss) return NO;
        if (ev.keyCode == 53) {
            if (ss.noteOpen) [ss closeNoteDrawerAnimated:YES];
            else if (ss.trayOpen) [ss closeBurstTrayAnimated:YES];
            else { [ss hideAnimated:YES]; blurb_bar_enqueue_event(8, ss.itemId, nil); }
            return YES;
        }
        if (ss.noteOpen) return NO;
        if (ev.keyCode == 51) { [ss triggerSmartClose]; return YES; }
        if (ev.keyCode == 123) { [ss triggerCycleDelta:-1]; return YES; }
        if (ev.keyCode == 124 || ev.keyCode == 48 || ev.keyCode == 49) { [ss triggerCycleDelta:1]; return YES; }
        NSString *chStr = ev.charactersIgnoringModifiers.lowercaseString;
        if ([chStr isEqualToString:@"e"]) { [ss toggleBurstTray]; return YES; }
        if ([chStr isEqualToString:@"g"]) { [ss triggerCopyAgent]; return YES; }
        if ([chStr isEqualToString:@"u"]) { [ss closeBurstTrayAnimated:NO]; blurb_bar_enqueue_event(15, ss.itemId, nil); return YES; }
        if ([chStr isEqualToString:@"n"]) { [ss openNoteDrawer]; return YES; }
        if ([chStr isEqualToString:@"t"]) { [ss triggerTodo]; return YES; }
        if ([chStr isEqualToString:@"p"]) { [ss togglePin]; return YES; }
        if ([chStr isEqualToString:@"c"]) { [ss triggerCopy]; return YES; }
        if ([chStr isEqualToString:@"a"]) { [ss triggerAnnotate]; return YES; }
        if (chStr.length == 1 && [chStr characterAtIndex:0] >= '1' && [chStr characterAtIndex:0] <= '5') {
            [ss pushToDock:(uint64_t)([chStr characterAtIndex:0] - '1')]; return YES;
        }
        return NO;
    };

    BlurbStackStageView *st = [[BlurbStackStageView alloc] initWithFrame:initF];
    st.wantsLayer = YES;
    st.onHover = ^(BOOL hov) {
        __strong typeof(ws) ss = ws;
        if (!ss) return;
        ss.hovered = hov;
        if (hov) [ss cancelTimer]; else [ss rescheduleTimer];
        [ss updateHoverChromeAnimated:YES];
        [ss updateBackFanAnimated:YES];
    };
    st.onWheelStep = ^(NSInteger delta) {
        __strong typeof(ws) ss = ws;
        if (ss && ss.stackCount > 1) [ss triggerCycleDelta:delta];
    };
    st.onDragMove = ^(NSPoint nextOrigin, CGFloat vx) {
        __strong typeof(ws) ss = ws;
        if (!ss) return;
        [ss cancelTimer];
        [ss.panel setFrameOrigin:nextOrigin];
        CGFloat tilt = fmax(-0.12, fmin(0.12, -vx * 0.00011));
        [ss applyCardTransformScale:1.035 tilt:tilt dx:0 dy:0 animated:NO];
    };
    st.onDragEnd = ^(NSPoint finalOrigin) {
        __strong typeof(ws) ss = ws;
        if (!ss) return;
        NSScreen *scr = blurb_bar_cursor_screen();
        ss.dockIdx = [ss nearestDockForOrigin:finalOrigin onScreen:scr];
        ss.dockStrip.activeDock = ss.dockIdx;
        [ss.dockStrip setNeedsDisplay:YES];
        [ss syncCardPositionsForDock:ss.dockIdx];
        NSPoint target = [ss originForDock:ss.dockIdx onScreen:scr];
        [ss applyCardTransformScale:1.0 tilt:0.0 dx:0 dy:0 animated:YES];
        [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) {
            ctx.duration = 0.34;
            ctx.timingFunction = [CAMediaTimingFunction functionWithControlPoints:0.22f :1.16f :0.36f :1.0f];
            [ss.panel.animator setFrameOrigin:target];
        } completionHandler:nil];
        blurb_bar_haptic(NSHapticFeedbackPatternAlignment);
        blurb_bar_enqueue_event(9, ss.dockIdx, nil);
        [ss updateBackFanAnimated:YES];
        [ss rescheduleTimer];
    };
    self.stage = st;
    p.contentView = st;

    NSRect cardF = NSMakeRect([self cardXForDock:self.dockIdx], kStackPadY, kStackCardW, kStackCardH);
    self.backCard2 = [[NSView alloc] initWithFrame:cardF];
    self.backCard2.wantsLayer = YES; self.backCard2.layer.cornerRadius = kStackRad;
    self.backCard2.layer.cornerCurve = kCACornerCurveContinuous;
    self.backCard2.layer.backgroundColor = [NSColor colorWithSRGBRed:0.10 green:0.11 blue:0.14 alpha:0.64].CGColor;
    self.backCard2.layer.borderWidth = 0.75; self.backCard2.layer.borderColor = [NSColor colorWithWhite:1.0 alpha:0.14].CGColor;
    [st addSubview:self.backCard2];

    self.backCard1 = [[NSView alloc] initWithFrame:cardF];
    self.backCard1.wantsLayer = YES; self.backCard1.layer.cornerRadius = kStackRad;
    self.backCard1.layer.cornerCurve = kCACornerCurveContinuous;
    self.backCard1.layer.backgroundColor = [NSColor colorWithSRGBRed:0.12 green:0.13 blue:0.16 alpha:0.78].CGColor;
    self.backCard1.layer.borderWidth = 0.75; self.backCard1.layer.borderColor = [NSColor colorWithWhite:1.0 alpha:0.18].CGColor;
    [st addSubview:self.backCard1];

    [self rebuildGlassSurfacesLight:light];

    self.trayView.onSelectItem = ^(uint64_t iid) { blurb_bar_enqueue_event(11, iid, nil); };
    self.trayView.onPopItem = ^(uint64_t iid) { blurb_bar_enqueue_event(10, iid, nil); };
    self.trayView.onCopyAgent = ^{ [ws triggerCopyAgent]; };
    self.trayView.onPickNext = ^{
        __strong typeof(ws) ss = ws;
        if (ss) [ss closeBurstTrayAnimated:NO];
        blurb_bar_enqueue_event(15, 0, nil);
    };
    self.trayView.onClearUnpinned = ^{
        __strong typeof(ws) ss = ws;
        if (ss) [ss closeBurstTrayAnimated:YES];
        blurb_bar_enqueue_event(12, 0, nil);
    };

    self.thumb = [[BlurbBarThumbView alloc] initWithFrame:NSMakeRect(2, 2, kStackCardW - 4, kStackCardH - 4)];
    self.thumb.layer.cornerRadius = kStackRad - 2.0; self.thumb.layer.borderWidth = 0.0;
    self.thumb.onClick = ^{ [ws triggerCopy]; };
    self.thumb.onPullOffset = ^(CGFloat dx, CGFloat dy, BOOL active) {
        __strong typeof(ws) ss = ws;
        if (!ss) return;
        if (active) [ss applyCardTransformScale:1.01 tilt:0.0 dx:fmax(-3.5, fmin(3.5, dx * 0.10)) dy:fmax(-3.5, fmin(3.5, dy * 0.10)) animated:NO];
        else [ss applyCardTransformScale:1.0 tilt:0.0 dx:0 dy:0 animated:YES];
    };
    self.thumb.onPopOff = ^(CGFloat nx, CGFloat ny) {
        __strong typeof(ws) ss = ws;
        if (!ss) return;
        [ss applyCardTransformScale:0.97 tilt:0.0 dx:-nx * 4.0 dy:-ny * 4.0 animated:NO];
        [ss applyCardTransformScale:1.0 tilt:0.0 dx:0 dy:0 animated:YES];
    };
    [self.cardInner addSubview:self.thumb];

    self.framedBar = [[NSView alloc] initWithFrame:NSMakeRect(0, kStackCardH - 28, kStackCardW, 28)];
    self.framedBar.wantsLayer = YES; self.framedBar.hidden = YES;
    [self.cardInner addSubview:self.framedBar];
    self.framedTitle = [NSTextField labelWithString:@"Blurb"];
    self.framedTitle.font = [NSFont systemFontOfSize:11.0 weight:NSFontWeightSemibold];
    self.framedTitle.textColor = [NSColor colorWithWhite:1.0 alpha:0.86];
    self.framedTitle.frame = NSMakeRect(38, 6, kStackCardW - 76, 16);
    self.framedTitle.alignment = NSTextAlignmentCenter;
    [self.framedBar addSubview:self.framedTitle];
    self.framedSeam = [[NSView alloc] initWithFrame:NSMakeRect(0, 0, kStackCardW, 0.75)];
    self.framedSeam.wantsLayer = YES;
    self.framedSeam.layer.backgroundColor = [NSColor colorWithWhite:1.0 alpha:0.14].CGColor;
    [self.framedBar addSubview:self.framedSeam];

    self.flashOverlay = [[NSView alloc] initWithFrame:NSMakeRect(2, 2, kStackCardW - 4, kStackCardH - 4)];
    self.flashOverlay.wantsLayer = YES; self.flashOverlay.layer.cornerRadius = kStackRad - 2.0;
    self.flashOverlay.layer.cornerCurve = kCACornerCurveContinuous;
    self.flashOverlay.layer.backgroundColor = [NSColor whiteColor].CGColor;
    self.flashOverlay.alphaValue = 0.0; self.flashOverlay.hidden = YES;
    [self.cardInner addSubview:self.flashOverlay];

    self.gripStrip = [[NSView alloc] initWithFrame:NSMakeRect(0, kStackCardH - 36, kStackCardW, 36)];
    [self.cardInner addSubview:self.gripStrip];

    self.hoverChrome = [[NSView alloc] initWithFrame:NSMakeRect(0, 0, kStackCardW, kStackCardH)];
    self.hoverChrome.wantsLayer = YES; self.hoverChrome.alphaValue = 0.0;
    [self.cardInner addSubview:self.hoverChrome];

    self.btnClose = blurb_bar_add_btn(self.hoverChrome, NSMakeRect(8, kStackCardH - 34, 26, 26), nil, @"xmark", NO, NO, YES, @"Pop snap / Dismiss (Esc)", ^{ [ws triggerSmartClose]; });
    self.dockStrip = [[BlurbDockStripView alloc] initWithFrame:NSMakeRect(round((kStackCardW - 104.0) * 0.5), kStackCardH - 33, 104, 24)];
    self.dockStrip.toolTip = @"Push stack to any screen corner (1-5)";
    self.dockStrip.onPickDock = ^(uint64_t nextDock) { if (ws) [ws pushToDock:nextDock]; };
    [self.hoverChrome addSubview:self.dockStrip];
    self.btnPin = blurb_bar_add_btn(self.hoverChrome, NSMakeRect(kStackCardW - 34, kStackCardH - 34, 26, 26), nil, @"pin", NO, NO, YES, @"Keep in Stack (P)", ^{ [ws togglePin]; });

    // Mouse-first Prev / Next chevrons on card flanks (zero touchpad needed!)
    self.btnPrev = blurb_bar_add_btn(self.hoverChrome, NSMakeRect(6, round((kStackCardH - 28.0) * 0.5), 22, 28), nil, @"chevron.left", NO, NO, YES, @"Previous snap (←)", ^{ [ws triggerCycleDelta:-1]; });
    self.btnNext = blurb_bar_add_btn(self.hoverChrome, NSMakeRect(kStackCardW - 28, round((kStackCardH - 28.0) * 0.5), 22, 28), nil, @"chevron.right", NO, NO, YES, @"Next snap (→)", ^{ [ws triggerCycleDelta:1]; });

    self.btnCopy = blurb_bar_add_btn(self.hoverChrome, NSMakeRect(8, 8, 56, 26), @"Copy", nil, NO, NO, YES, @"Copy PNG (C)", ^{ [ws triggerCopy]; });
    self.btnNote = blurb_bar_add_btn(self.hoverChrome, NSMakeRect(68, 8, 58, 26), @"Note", @"square.and.pencil", NO, NO, YES, @"Attach quick note (N)", ^{ [ws openNoteDrawer]; });
    self.btnCycle = blurb_bar_add_btn(self.hoverChrome, NSMakeRect(kStackCardW - 76, 8, 38, 26), nil, nil, NO, NO, YES, @"Expand Burst Tray (E)", ^{ [ws toggleBurstTray]; });
    self.btnEdit = blurb_bar_add_btn(self.hoverChrome, NSMakeRect(kStackCardW - 34, 8, 26, 26), nil, @"pencil", NO, NO, YES, @"Annotate & Blur (A)", ^{ [ws triggerAnnotate]; });

    self.badge = [[BlurbActionBadgeView alloc] initWithFrame:NSZeroRect];
    [self.cardInner addSubview:self.badge];

    self.noteWell = [[BlurbPaddedTextField alloc] initWithFrame:NSMakeRect(5, 5, 202, 30)];
    self.noteWell.field.placeholderString = @"Add note (#tags)…";
    self.noteWell.field.delegate = self;
    [self.noteWell applyLightMode:light];
    [self.noteDrawerInner addSubview:self.noteWell];
    self.btnNoteSend = blurb_bar_add_btn(self.noteDrawerInner, NSMakeRect(212, 6, 30, 28), nil, @"arrow.up", YES, NO, NO, @"Save to To-Dos (Return)", ^{ [ws submitNoteDrawer]; });

    self.panel = p;
    [self syncCardPositionsForDock:self.dockIdx];
}

- (void)applyCardTransformScale:(CGFloat)sc tilt:(CGFloat)rad dx:(CGFloat)dx dy:(CGFloat)dy animated:(BOOL)anim {
    CALayer *l = self.cardGlass.layer;
    if (!l) return;
    CGSize sz = self.cardGlass.bounds.size;
    CATransform3D xf = CATransform3DMakeTranslation(sz.width * 0.5 + dx, sz.height * 0.5 + dy, 0.0);
    xf = CATransform3DRotate(xf, rad, 0.0, 0.0, 1.0);
    xf = CATransform3DScale(xf, sc, sc, 1.0);
    xf = CATransform3DTranslate(xf, -sz.width * 0.5, -sz.height * 0.5, 0.0);
    id from = [NSValue valueWithCATransform3D:l.presentationLayer ? l.presentationLayer.transform : l.transform];
    [CATransaction begin]; [CATransaction setDisableActions:YES]; l.transform = xf; [CATransaction commit];
    if (anim) [l addAnimation:blurb_bar_spring(@"transform", 0.30, 0.28, from, [NSValue valueWithCATransform3D:xf]) forKey:@"pose"];
}

- (void)applyFramedLayout {
    BOOL fr = self.framedStyle; self.framedBar.hidden = !fr;
    if (fr) {
        self.framedTitle.textColor = self.glassLight ? [NSColor colorWithWhite:0.08 alpha:0.90] : [NSColor colorWithWhite:1.0 alpha:0.88];
        self.framedSeam.layer.backgroundColor = (self.glassLight ? [NSColor colorWithWhite:0.0 alpha:0.12] : [NSColor colorWithWhite:1.0 alpha:0.16]).CGColor;
        self.framedTitle.stringValue = self.stackCount > 1 ? [NSString stringWithFormat:@"Blurb  ·  %llu/%llu", self.stackIdx + 1, self.stackCount] : @"Blurb";
        self.thumb.frame = NSMakeRect(4, 4, kStackCardW - 8, kStackCardH - 34); self.thumb.layer.cornerRadius = 11.0;
        self.btnClose.frame = NSMakeRect(6, kStackCardH - 25, 22, 22); self.btnPin.frame = NSMakeRect(kStackCardW - 28, kStackCardH - 25, 22, 22);
        self.dockStrip.frame = NSMakeRect(round((kStackCardW - 104.0) * 0.5), kStackCardH - 54, 104, 24);
    } else {
        self.thumb.frame = NSMakeRect(2, 2, kStackCardW - 4, kStackCardH - 4); self.thumb.layer.cornerRadius = kStackRad - 2.0;
        self.btnClose.frame = NSMakeRect(8, kStackCardH - 34, 26, 26); self.btnPin.frame = NSMakeRect(kStackCardW - 34, kStackCardH - 34, 26, 26);
        self.dockStrip.frame = NSMakeRect(round((kStackCardW - 104.0) * 0.5), kStackCardH - 33, 104, 24);
    }
    self.flashOverlay.frame = self.thumb.frame;
    if (self.cardInner.layer) {
        self.cardInner.layer.borderColor = blurb_bar_finish_rim_color(self.finishMode, self.accentHex, self.glassLight).CGColor;
        self.cardInner.layer.borderWidth = (self.finishMode == 0) ? 0.5 : 1.0;
    }
}

- (void)updateHoverChromeAnimated:(BOOL)anim {
    CGFloat target = (self.hovered || self.framedStyle || self.trayOpen) ? 1.0 : 0.0;
    BOOL multi = self.stackCount > 1;
    self.btnPrev.hidden = !multi; self.btnNext.hidden = !multi; self.btnCycle.hidden = !multi;
    if (!anim) { self.hoverChrome.alphaValue = target; self.dockStrip.alphaValue = self.hovered ? 1.0 : 0.0; return; }
    [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) {
        ctx.duration = self.hovered ? 0.14 : 0.22;
        self.hoverChrome.animator.alphaValue = target;
        self.dockStrip.animator.alphaValue = self.hovered ? 1.0 : 0.0;
    } completionHandler:nil];
}

- (void)updateBackFanAnimated:(BOOL)anim {
    self.backCard1.hidden = self.stackCount < 2;
    self.backCard2.hidden = self.stackCount < 3;
    CGFloat fan = self.hovered ? 1.35 : 1.0;
    CGFloat dirX = (self.dockIdx == 0 || self.dockIdx == 3) ? 1.0 : ((self.dockIdx == 1) ? 0.0 : -1.0);
    CGFloat dirY = (self.dockIdx == 3 || self.dockIdx == 4) ? 1.0 : -1.0;
    NSView *backs[2] = { self.backCard1, self.backCard2 };
    for (int i = 0; i < 2; i++) {
        NSView *bv = backs[i];
        if (bv.hidden || !bv.layer) continue;
        CGFloat d = (CGFloat)(i + 1);
        CGFloat dx = (dirX == 0.0 ? (i == 0 ? -5.0 : 6.0) : dirX * 7.0 * d) * fan;
        CGFloat dy = dirY * 6.5 * d * fan;
        CGFloat rot = (i == 0 ? 0.032 : -0.042) * fan;
        CGFloat sc = 1.0 - 0.045 * d;
        CGSize sz = bv.bounds.size;
        CATransform3D xf = CATransform3DMakeTranslation(sz.width * 0.5 + dx, sz.height * 0.5 + dy, 0.0);
        xf = CATransform3DRotate(xf, rot, 0.0, 0.0, 1.0);
        xf = CATransform3DScale(xf, sc, sc, 1.0);
        xf = CATransform3DTranslate(xf, -sz.width * 0.5, -sz.height * 0.5, 0.0);
        id from = [NSValue valueWithCATransform3D:bv.layer.presentationLayer ? bv.layer.presentationLayer.transform : bv.layer.transform];
        [CATransaction begin]; [CATransaction setDisableActions:YES]; bv.layer.transform = xf; [CATransaction commit];
        if (anim) [bv.layer addAnimation:blurb_bar_spring(@"transform", 0.30, 0.24, from, [NSValue valueWithCATransform3D:xf]) forKey:@"fan"];
    }
}

- (void)cancelTimer { if (self.hideTimer) { [self.hideTimer invalidate]; self.hideTimer = nil; } }

- (void)rescheduleTimer {
    [self cancelTimer];
    if (self.pinnedHold || self.hovered || self.noteOpen || self.trayOpen || self.autoHideSecs == 0) return;
    __weak typeof(self) ws = self;
    self.hideTimer = [NSTimer scheduledTimerWithTimeInterval:(double)self.autoHideSecs repeats:NO block:^(NSTimer *t) {
        (void)t;
        __strong typeof(ws) ss = ws;
        if (ss && !ss.pinnedHold && !ss.hovered && !ss.noteOpen && !ss.trayOpen) {
            [ss hideAnimated:YES];
            blurb_bar_enqueue_event(8, ss.itemId, nil);
        }
    }];
}

- (void)toggleBurstTray {
    if (self.trayOpen) [self closeBurstTrayAnimated:YES];
    else [self openBurstTray];
}

- (void)openBurstTray {
    if (!self.panel || !self.panel.isVisible || self.trayView.burstCount == 0) return;
    [self closeNoteDrawerAnimated:NO];
    self.trayOpen = YES; self.btnCycle.active = YES; [self.btnCycle setNeedsDisplay:YES];
    [self cancelTimer]; [self syncCardPositionsForDock:self.dockIdx];
    if (!self.trayGlass.superview) [self.stage addSubview:self.trayGlass];
    self.trayGlass.hidden = NO; self.trayView.hidden = NO; self.trayGlass.alphaValue = 0.0;
    [self.trayView setNeedsDisplay:YES];
    blurb_bar_spring_pop(self.trayGlass, (self.dockIdx >= 3) ? -14.0 : 14.0, 0.88, 0.30, 0.28, @"tray");
    [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) { ctx.duration = 0.16; self.trayGlass.animator.alphaValue = 1.0; } completionHandler:nil];
    blurb_bar_haptic(NSHapticFeedbackPatternGeneric);
}

- (void)closeBurstTrayAnimated:(BOOL)anim {
    self.trayOpen = NO; self.btnCycle.active = NO; [self.btnCycle setNeedsDisplay:YES];
    if (!self.trayGlass || !self.trayGlass.superview) { [self rescheduleTimer]; return; }
    if (!anim) {
        self.trayGlass.hidden = YES; self.trayView.hidden = YES; self.trayGlass.alphaValue = 0.0;
        [self.trayGlass removeFromSuperview]; [self syncCardPositionsForDock:self.dockIdx]; [self rescheduleTimer]; return;
    }
    [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) { ctx.duration = 0.16; self.trayGlass.animator.alphaValue = 0.0; } completionHandler:^{
        if (!self.trayOpen) { self.trayGlass.hidden = YES; self.trayView.hidden = YES; [self.trayGlass removeFromSuperview]; [self syncCardPositionsForDock:self.dockIdx]; }
    }];
    [self rescheduleTimer];
}

- (void)openNoteDrawer {
    if (!self.panel || !self.panel.isVisible) return;
    [self closeBurstTrayAnimated:NO]; self.noteOpen = YES; [self cancelTimer];
    self.noteWell.field.stringValue = @"";
    self.noteDrawerGlass.frame = [self noteDrawerFrameForDock:self.dockIdx];
    if (!self.noteDrawerGlass.superview) [self.stage addSubview:self.noteDrawerGlass];
    self.noteDrawerGlass.hidden = NO; self.noteDrawerInner.hidden = NO; self.noteDrawerGlass.alphaValue = 0.0;
    blurb_bar_spring_pop(self.noteDrawerGlass, (self.dockIdx >= 3) ? -14.0 : 14.0, 0.88, 0.32, 0.30, @"drawer");
    [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) { ctx.duration = 0.16; self.noteDrawerGlass.animator.alphaValue = 1.0; } completionHandler:nil];
    [self applyCardTransformScale:1.025 tilt:0.0 dx:0 dy:(self.dockIdx >= 3 ? -2.0 : 2.0) animated:NO];
    [self applyCardTransformScale:1.0 tilt:0.0 dx:0 dy:0 animated:YES];
    blurb_bar_haptic(NSHapticFeedbackPatternGeneric);
    [NSApp activateIgnoringOtherApps:YES]; [self.panel makeKeyAndOrderFront:nil]; [self.panel makeFirstResponder:self.noteWell.field];
}

- (void)closeNoteDrawerAnimated:(BOOL)anim {
    self.noteOpen = NO;
    if (!self.noteDrawerGlass || !self.noteDrawerGlass.superview) { [self rescheduleTimer]; return; }
    if (!anim) {
        self.noteDrawerGlass.hidden = YES; self.noteDrawerInner.hidden = YES; self.noteDrawerGlass.alphaValue = 0.0;
        [self.noteDrawerGlass removeFromSuperview]; [self rescheduleTimer]; return;
    }
    [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) { ctx.duration = 0.16; self.noteDrawerGlass.animator.alphaValue = 0.0; } completionHandler:^{
        if (!self.noteOpen) { self.noteDrawerGlass.hidden = YES; self.noteDrawerInner.hidden = YES; [self.noteDrawerGlass removeFromSuperview]; }
    }];
    [self.panel makeFirstResponder:self.stage]; [self rescheduleTimer];
}

- (void)submitNoteDrawer {
    NSString *txt = [self.noteWell.field.stringValue stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
    [self closeNoteDrawerAnimated:YES];
    if (txt.length > 0) {
        blurb_bar_enqueue_event(1, self.itemId, txt);
        [self applyCardTransformScale:1.06 tilt:-0.018 dx:0 dy:0 animated:NO];
        [self applyCardTransformScale:1.0 tilt:0.0 dx:0 dy:0 animated:YES];
        blurb_bar_haptic(NSHapticFeedbackPatternAlignment);
        [self.badge showSymbol:@"checkmark.circle.fill" text:@"Saved to To-Dos" accent:self.accentHex inHostBounds:self.cardInner.bounds];
    }
}

- (BOOL)control:(NSControl *)control textView:(NSTextView *)tv doCommandBySelector:(SEL)sel {
    (void)control; (void)tv;
    if (sel == @selector(insertNewline:)) { [self submitNoteDrawer]; return YES; }
    if (sel == @selector(cancelOperation:)) { [self closeNoteDrawerAnimated:YES]; return YES; }
    return NO;
}

- (void)triggerSmartClose {
    if (self.stackCount > 1 && self.itemId > 0) {
        [self applyCardTransformScale:0.92 tilt:-0.04 dx:0 dy:0 animated:NO];
        [self applyCardTransformScale:1.0 tilt:0.0 dx:0 dy:0 animated:YES];
        blurb_bar_haptic(NSHapticFeedbackPatternGeneric);
        blurb_bar_enqueue_event(10, self.itemId, nil);
    } else {
        [self hideAnimated:YES];
        blurb_bar_enqueue_event(8, self.itemId, nil);
    }
}

- (void)triggerCopy {
    blurb_bar_enqueue_event(4, self.itemId, nil);
    self.btnCopy.label = @"Copied"; [self.btnCopy setNeedsDisplay:YES];
    self.flashOverlay.hidden = NO; self.flashOverlay.alphaValue = 0.52;
    [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) {
        ctx.duration = 0.24; self.flashOverlay.animator.alphaValue = 0.0;
    } completionHandler:^{ self.flashOverlay.hidden = YES; }];
    [self applyCardTransformScale:0.96 tilt:0.0 dx:0 dy:0 animated:NO];
    [self applyCardTransformScale:1.0 tilt:0.0 dx:0 dy:0 animated:YES];
    blurb_bar_haptic(NSHapticFeedbackPatternGeneric);
    [self.badge showSymbol:@"doc.on.doc.fill" text:@"Copied" accent:self.accentHex inHostBounds:self.cardInner.bounds];
    __weak typeof(self) ws = self;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(1.15 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
        if (ws) { ws.btnCopy.label = @"Copy"; [ws.btnCopy setNeedsDisplay:YES]; }
    });
}

- (void)triggerCopyAgent {
    blurb_bar_enqueue_event(14, self.itemId, nil);
    [self applyCardTransformScale:1.05 tilt:-0.015 dx:0 dy:0 animated:NO];
    [self applyCardTransformScale:1.0 tilt:0.0 dx:0 dy:0 animated:YES];
    blurb_bar_haptic(NSHapticFeedbackPatternAlignment);
    [self.badge showSymbol:@"sparkles" text:@"Copied for Agent" accent:self.accentHex inHostBounds:self.cardInner.bounds];
}

- (void)triggerTodo {
    blurb_bar_enqueue_event(2, self.itemId, nil);
    [self applyCardTransformScale:1.07 tilt:-0.024 dx:0 dy:0 animated:NO];
    [self applyCardTransformScale:1.0 tilt:0.0 dx:0 dy:0 animated:YES];
    blurb_bar_haptic(NSHapticFeedbackPatternAlignment);
    [self.badge showSymbol:@"checkmark.circle.fill" text:@"Added to To-Dos" accent:self.accentHex inHostBounds:self.cardInner.bounds];
}

- (void)triggerAnnotate {
    [self cancelTimer]; [self closeNoteDrawerAnimated:NO]; [self closeBurstTrayAnimated:NO];
    blurb_bar_enqueue_event(3, self.itemId, nil);
    [self applyCardTransformScale:1.08 tilt:0.0 dx:0 dy:0 animated:YES];
    [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) {
        ctx.duration = 0.16; self.panel.animator.alphaValue = 0.0;
    } completionHandler:^{
        [self.panel orderOut:nil]; self.panel.alphaValue = 1.0;
        [self applyCardTransformScale:1.0 tilt:0.0 dx:0 dy:0 animated:NO];
    }];
}

- (void)triggerCycleDelta:(NSInteger)delta {
    if (self.stackCount <= 1) return;
    [self applyCardTransformScale:0.93 tilt:(delta > 0 ? 0.035 : -0.035) dx:0 dy:0 animated:NO];
    [self applyCardTransformScale:1.0 tilt:0.0 dx:0 dy:0 animated:YES];
    blurb_bar_haptic(NSHapticFeedbackPatternGeneric);
    blurb_bar_enqueue_event(delta > 0 ? 5 : 13, self.itemId, nil);
}

- (void)pushToDock:(uint64_t)nextDock {
    CGFloat oldCx = [self cardXForDock:self.dockIdx];
    CGFloat newCx = [self cardXForDock:nextDock];
    self.dockIdx = nextDock;
    self.dockStrip.activeDock = nextDock; [self.dockStrip setNeedsDisplay:YES];
    // Compensate panel origin before shifting cardX so the card never jumps sideways before gliding!
    NSPoint curOrig = self.panel.frame.origin;
    [self syncCardPositionsForDock:nextDock];
    if (fabs(newCx - oldCx) > 0.5) [self.panel setFrameOrigin:NSMakePoint(curOrig.x - (newCx - oldCx), curOrig.y)];
    NSPoint target = [self originForDock:nextDock onScreen:blurb_bar_cursor_screen()];
    CGFloat dirTilt = (target.x > self.panel.frame.origin.x) ? -0.055 : ((target.x < self.panel.frame.origin.x) ? 0.055 : 0.0);
    [self applyCardTransformScale:1.03 tilt:dirTilt dx:0 dy:0 animated:NO];
    [self applyCardTransformScale:1.0 tilt:0.0 dx:0 dy:0 animated:YES];
    [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) {
        ctx.duration = 0.36;
        ctx.timingFunction = [CAMediaTimingFunction functionWithControlPoints:0.22f :1.15f :0.36f :1.0f];
        [self.panel.animator setFrameOrigin:target];
    } completionHandler:nil];
    blurb_bar_haptic(NSHapticFeedbackPatternAlignment);
    [self updateBackFanAnimated:YES];
    blurb_bar_enqueue_event(9, nextDock, nil);
}

- (void)togglePin {
    self.pinnedHold = !self.pinnedHold;
    self.btnPin.active = self.pinnedHold; [self.btnPin setNeedsDisplay:YES];
    [self applyCardTransformScale:0.93 tilt:(self.pinnedHold ? 0.025 : -0.020) dx:0 dy:0 animated:NO];
    [self applyCardTransformScale:1.0 tilt:0.0 dx:0 dy:0 animated:YES];
    blurb_bar_haptic(NSHapticFeedbackPatternAlignment);
    [self.badge showSymbol:(self.pinnedHold ? @"pin.fill" : @"pin.slash")
                      text:(self.pinnedHold ? @"Kept in Stack" : @"Unpinned")
                    accent:self.accentHex inHostBounds:self.cardInner.bounds];
    if (self.pinnedHold) [self cancelTimer]; else [self rescheduleTimer];
    blurb_bar_enqueue_event(6, self.itemId, nil);
}

- (void)hideAnimated:(BOOL)anim {
    [self cancelTimer]; [self closeNoteDrawerAnimated:NO]; [self closeBurstTrayAnimated:NO];
    self.hovered = NO; self.stage.hovered = NO; [self updateHoverChromeAnimated:NO];
    if (!self.panel || !self.panel.isVisible) return;
    if (!anim) { [self.panel orderOut:nil]; return; }
    [self applyCardTransformScale:0.90 tilt:0.0 dx:0 dy:-10.0 animated:YES];
    [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) {
        ctx.duration = 0.16; self.panel.animator.alphaValue = 0.0;
    } completionHandler:^{
        [self.panel orderOut:nil]; self.panel.alphaValue = 1.0;
        [self applyCardTransformScale:1.0 tilt:0.0 dx:0 dy:0 animated:NO];
    }];
}

- (void)setBurstIds:(NSArray<NSNumber *> *)ids pins:(NSArray<NSNumber *> *)pins paths:(NSArray<NSString *> *)paths {
    [self ensurePanelForLight:self.glassLight];
    NSMutableArray<NSImage *> *thumbs = [NSMutableArray arrayWithCapacity:ids.count];
    for (NSUInteger i = 0; i < ids.count; i++) {
        NSString *p = (i < paths.count) ? paths[i] : @"";
        [thumbs addObject:blurb_bar_load_thumb(p)];
    }
    [self.trayView setBurstIds:ids pinned:pins thumbs:thumbs];
    if (ids.count == 0 && self.trayOpen) [self closeBurstTrayAnimated:YES];
    else if (self.trayOpen) [self syncCardPositionsForDock:self.dockIdx];
}

- (void)showItemId:(uint64_t)iid pngPath:(NSString *)path dock:(uint64_t)dock autoHide:(uint64_t)ah
        stackCount:(uint64_t)sc stackIdx:(uint64_t)si accentHex:(uint32_t)acc styleFlags:(uint64_t)flags {
    BOOL light = (flags & 1ULL) != 0;
    BOOL wantTray = (flags & 32ULL) != 0;
    self.framedStyle = (flags & 2ULL) != 0;
    self.finishMode = (flags >> 2) & 3ULL;
    self.pinnedHold = (flags & 16ULL) != 0;
    [self ensurePanelForLight:light];
    BOOL wasVis = self.panel.isVisible;
    CGFloat prevCx = [self cardXForDock:self.dockIdx];
    self.itemId = iid; self.pngPath = path ?: @"";
    self.dockIdx = dock; self.autoHideSecs = ah;
    self.stackCount = sc > 0 ? sc : 1; self.stackIdx = si;
    self.accentHex = acc ? acc : 0xCE4559u;
    [self closeNoteDrawerAnimated:NO];
    if (self.trayView.burstCount == 0 && self.trayOpen) [self closeBurstTrayAnimated:NO];
    [self applyFramedLayout];
    CGFloat nextCx = [self cardXForDock:dock];
    [self syncCardPositionsForDock:dock];
    if (wasVis && fabs(nextCx - prevCx) > 0.5) {
        NSPoint co = self.panel.frame.origin;
        [self.panel setFrameOrigin:NSMakePoint(co.x - (nextCx - prevCx), co.y)];
    }

    self.trayView.activeItemId = iid; self.trayView.accentHex = self.accentHex;
    [self.trayView setNeedsDisplay:YES];
    self.btnPin.accentHex = self.accentHex; self.btnPin.active = self.pinnedHold; [self.btnPin setNeedsDisplay:YES];
    self.btnCycle.accentHex = self.accentHex; self.btnCycle.active = self.trayOpen;
    self.btnNoteSend.accentHex = self.accentHex; [self.btnNoteSend setNeedsDisplay:YES];
    self.dockStrip.accentHex = self.accentHex; self.dockStrip.activeDock = dock; [self.dockStrip setNeedsDisplay:YES];
    if (self.stackCount > 1) {
        self.btnCycle.label = [NSString stringWithFormat:@"%llu/%llu", self.stackIdx + 1, self.stackCount];
        [self.btnCycle setNeedsDisplay:YES];
    }

    self.thumb.filePath = self.pngPath;
    self.thumb.thumbImage = blurb_bar_load_thumb(self.pngPath);
    [self.thumb setNeedsDisplay:YES];

    if (!wasVis) { self.hovered = NO; self.stage.hovered = NO; [self updateHoverChromeAnimated:NO]; }
    else { [self updateHoverChromeAnimated:NO]; }
    NSPoint orig = [self originForDock:self.dockIdx onScreen:blurb_bar_cursor_screen()];
    if (!wasVis) {
        [self.panel setFrameOrigin:orig]; self.panel.alphaValue = 0.0;
        [self.panel makeKeyAndOrderFront:nil];
        [self applyCardTransformScale:0.86 tilt:0.0 dx:0 dy:(dock >= 3 ? -18.0 : 18.0) animated:NO];
        [self applyCardTransformScale:1.0 tilt:0.0 dx:0 dy:0 animated:YES];
        [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) {
            ctx.duration = 0.20; self.panel.animator.alphaValue = 1.0;
        } completionHandler:nil];
    } else {
        [self.panel makeKeyAndOrderFront:nil];
        NSPoint cur = self.panel.frame.origin;
        if (hypot(orig.x - cur.x, orig.y - cur.y) > 2.0) {
            CGFloat dirTilt = (orig.x > cur.x) ? -0.055 : ((orig.x < cur.x) ? 0.055 : 0.0);
            [self applyCardTransformScale:1.03 tilt:dirTilt dx:0 dy:0 animated:NO];
            [self applyCardTransformScale:1.0 tilt:0.0 dx:0 dy:0 animated:YES];
            [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) {
                ctx.duration = 0.34;
                ctx.timingFunction = [CAMediaTimingFunction functionWithControlPoints:0.22f :1.15f :0.36f :1.0f];
                [self.panel.animator setFrameOrigin:orig];
            } completionHandler:nil];
            blurb_bar_haptic(NSHapticFeedbackPatternAlignment);
        } else {
            [self applyCardTransformScale:0.95 tilt:0.0 dx:0 dy:0 animated:NO];
            [self applyCardTransformScale:1.0 tilt:0.0 dx:0 dy:0 animated:YES];
        }
    }
    [self updateBackFanAnimated:wasVis];
    if (wantTray) [self openBurstTray];
    else [self rescheduleTimer];
}

@end

BOOL blurb_stack_try_open_note(uint64_t item_id) {
    BlurbFloatingStackController *c = [BlurbFloatingStackController shared];
    if (!c.panel || !c.panel.isVisible) return NO;
    if (item_id > 0) c.itemId = item_id;
    [c openNoteDrawer];
    return YES;
}

uint64_t blurb_mac_stack_set_burst(const uint64_t *item_ids, uint64_t count, const uint64_t *pinned_flags, uint64_t pinned_cap, const uint8_t *paths_nl, uint64_t paths_len) {
    NSMutableArray<NSNumber *> *ids = [NSMutableArray array], *pins = [NSMutableArray array];
    uint64_t n = count > 6 ? 6 : count;
    for (uint64_t i = 0; i < n; i++) {
        [ids addObject:@(item_ids ? item_ids[i] : 0)];
        [pins addObject:@((pinned_flags && i < pinned_cap) ? pinned_flags[i] : 0ULL)];
    }
    NSString *joined = blurb_bar_str(paths_nl, paths_len);
    NSArray<NSString *> *paths = joined.length > 0 ? [joined componentsSeparatedByString:@"\n"] : @[];
    blurb_bar_main_async(^{ [[BlurbFloatingStackController shared] setBurstIds:ids pins:pins paths:paths]; });
    return 1;
}

uint64_t blurb_mac_stack_show(uint64_t item_id, const uint8_t *png_path, uint64_t png_len, uint64_t dock_idx, uint64_t auto_hide_secs, uint64_t stack_count, uint64_t stack_idx, uint64_t accent_hex, uint64_t light_glass) {
    NSString *p = blurb_bar_str(png_path, png_len);
    blurb_bar_main_async(^{ [[BlurbFloatingStackController shared] showItemId:item_id pngPath:p dock:dock_idx autoHide:auto_hide_secs stackCount:stack_count stackIdx:stack_idx accentHex:(uint32_t)accent_hex styleFlags:light_glass]; });
    return 1;
}

uint64_t blurb_mac_stack_hide(void) {
    blurb_bar_main_async(^{ [[BlurbFloatingStackController shared] hideAnimated:YES]; });
    return 1;
}

uint64_t blurb_mac_stack_snapshot(const uint8_t *out_png, uint64_t out_len, uint64_t mode) {
    NSString *dst = blurb_bar_str(out_png, out_len);
    if (dst.length == 0) return 0;
    __block uint64_t ok = 0;
    dispatch_block_t blk = ^{
        BlurbFloatingStackController *c = [BlurbFloatingStackController shared];
        BOOL lm = (mode == 1);
        uint64_t sf = (mode == 3) ? 2ULL : (lm ? 1ULL : 0ULL);
        [c setBurstIds:@[@(1), @(2), @(3)] pins:@[@(3), @(2), @(0)] paths:@[@"", @"", @""]];
        [c showItemId:1 pngPath:@"" dock:4 autoHide:0 stackCount:3 stackIdx:0 accentHex:(lm ? 0xBA2A42u : 0xCE4559u) styleFlags:(sf | 16ULL)];
        c.hovered = YES; [c updateHoverChromeAnimated:NO]; [c updateBackFanAnimated:NO];
        if (mode == 4) {
            c.trayOpen = YES; [c syncCardPositionsForDock:4];
            if (!c.trayGlass.superview) [c.stage addSubview:c.trayGlass];
            c.trayGlass.hidden = NO; c.trayView.hidden = NO; c.trayGlass.alphaValue = 1.0;
            c.btnCycle.active = YES; [c.btnCycle setNeedsDisplay:YES];
        } else if (mode == 2) {
            c.noteOpen = YES;
            if (!c.noteDrawerGlass.superview) [c.stage addSubview:c.noteDrawerGlass];
            c.noteDrawerGlass.hidden = NO; c.noteDrawerInner.hidden = NO; c.noteDrawerGlass.alphaValue = 1.0;
        }
        if (blurb_bar_write_view_png(c.stage, dst, nil)) ok = 1;
        [c hideAnimated:NO];
    };
    if ([NSThread isMainThread]) blk(); else dispatch_sync(dispatch_get_main_queue(), blk);
    return ok;
}
