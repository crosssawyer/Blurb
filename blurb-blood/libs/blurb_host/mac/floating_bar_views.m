#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>
#import <ImageIO/ImageIO.h>
#import <QuartzCore/QuartzCore.h>
#include <math.h>
#include "floating_bar_views.h"

NSColor *blurb_rgb_color(uint32_t hex, CGFloat alpha) {
    CGFloat r = (CGFloat)((hex >> 16) & 0xFFu) / 255.0;
    CGFloat g = (CGFloat)((hex >> 8) & 0xFFu) / 255.0;
    CGFloat b = (CGFloat)(hex & 0xFFu) / 255.0;
    return [NSColor colorWithSRGBRed:r green:g blue:b alpha:alpha];
}

void blurb_bar_kvc_set(NSView *v, NSString *key, id _Nullable val) {
    NSString *selName = [NSString stringWithFormat:@"set%@%@:",
        [[key substringToIndex:1] uppercaseString], [key substringFromIndex:1]];
    if (![v respondsToSelector:NSSelectorFromString(selName)]) return;
    @try { [v setValue:val forKey:key]; } @catch (NSException *ex) { (void)ex; }
}

// True macOS 26 Clear Liquid Glass (`style = 1`) with crystal-clear refractive tint!
NSView *blurb_bar_make_glass(NSView *content, CGFloat rad, BOOL lightMode, BOOL *outLiquid) {
    if (outLiquid) *outLiquid = NO;
    if (@available(macOS 26.0, *)) {
        Class cls = NSClassFromString(@"NSGlassEffectView");
        if (cls && [cls isSubclassOfClass:[NSView class]]) {
            NSView *gv = [[cls alloc] initWithFrame:content.bounds];
            gv.appearance = [NSAppearance appearanceNamed:lightMode ? NSAppearanceNameVibrantLight : NSAppearanceNameVibrantDark];
            blurb_bar_kvc_set(gv, @"style", @(1)); // Clear refractive Liquid Glass
            blurb_bar_kvc_set(gv, @"cornerRadius", @(rad));
            NSColor *tint = lightMode
                ? [NSColor colorWithSRGBRed:0.97 green:0.97 blue:0.99 alpha:0.42]
                : [NSColor colorWithSRGBRed:0.04 green:0.04 blue:0.07 alpha:0.28];
            blurb_bar_kvc_set(gv, @"tintColor", tint);
            blurb_bar_kvc_set(gv, @"contentView", content);
            if (content.superview) {
                content.wantsLayer = YES;
                content.layer.cornerRadius = rad;
                content.layer.cornerCurve = kCACornerCurveContinuous;
                content.layer.borderWidth = 0.5;
                content.layer.borderColor = (lightMode
                    ? [NSColor colorWithWhite:1.0 alpha:0.42]
                    : [NSColor colorWithWhite:1.0 alpha:0.22]).CGColor;
                if (outLiquid) *outLiquid = YES;
                return gv;
            }
        }
    }
    NSVisualEffectView *vev = [[NSVisualEffectView alloc] initWithFrame:content.bounds];
    vev.appearance = [NSAppearance appearanceNamed:lightMode ? NSAppearanceNameAqua : NSAppearanceNameDarkAqua];
    vev.material = lightMode ? NSVisualEffectMaterialPopover : NSVisualEffectMaterialHUDWindow;
    vev.blendingMode = NSVisualEffectBlendingModeBehindWindow;
    vev.state = NSVisualEffectStateActive;
    vev.wantsLayer = YES;
    vev.layer.cornerRadius = rad;
    vev.layer.cornerCurve = kCACornerCurveContinuous;
    vev.layer.masksToBounds = YES;
    content.wantsLayer = YES;
    content.layer.backgroundColor = (lightMode
        ? [NSColor colorWithSRGBRed:0.97 green:0.97 blue:0.99 alpha:0.62]
        : [NSColor colorWithSRGBRed:0.05 green:0.05 blue:0.08 alpha:0.56]).CGColor;
    content.layer.cornerRadius = rad;
    content.layer.cornerCurve = kCACornerCurveContinuous;
    content.layer.borderWidth = 0.5;
    content.layer.borderColor = (lightMode
        ? [NSColor colorWithWhite:1.0 alpha:0.45]
        : [NSColor colorWithWhite:1.0 alpha:0.22]).CGColor;
    [vev addSubview:content];
    return vev;
}

CASpringAnimation *blurb_bar_spring(NSString *key, double dur, double bounce, id from, id to) {
    CASpringAnimation *s = [CASpringAnimation animationWithKeyPath:key];
    s.mass = 1.0;
    double w = 2.0 * M_PI / dur;
    s.stiffness = w * w;
    s.damping = 4.0 * M_PI * (1.0 - bounce) / dur;
    s.fromValue = from;
    s.toValue = to;
    s.duration = fmin(s.settlingDuration, 0.9);
    return s;
}

static NSImage *bar_demo_thumb_image(NSSize sz) {
    return [NSImage imageWithSize:sz flipped:NO drawingHandler:^BOOL(NSRect r) {
        NSGradient *bg = [[NSGradient alloc] initWithStartingColor:[NSColor colorWithSRGBRed:0.11 green:0.16 blue:0.22 alpha:1.0]
                                                       endingColor:[NSColor colorWithSRGBRed:0.17 green:0.11 blue:0.23 alpha:1.0]];
        [bg drawInRect:r angle:-25.0];
        NSRect card = NSInsetRect(r, r.size.width * 0.13, r.size.height * 0.15);
        [[NSColor colorWithSRGBRed:0.07 green:0.08 blue:0.11 alpha:0.96] setFill];
        [[NSBezierPath bezierPathWithRoundedRect:card xRadius:4.0 yRadius:4.0] fill];
        NSRect bar = NSMakeRect(card.origin.x + 6.0, NSMaxY(card) - 10.0, card.size.width * 0.50, 3.6);
        [[NSColor colorWithSRGBRed:0.81 green:0.27 blue:0.35 alpha:0.92] setFill];
        [[NSBezierPath bezierPathWithRoundedRect:bar xRadius:1.8 yRadius:1.8] fill];
        NSBezierPath *wave = [NSBezierPath bezierPath];
        CGFloat x0 = card.origin.x + 6.0;
        CGFloat x1 = NSMaxX(card) - 6.0;
        CGFloat cy = card.origin.y + card.size.height * 0.42;
        CGFloat amp = card.size.height * 0.22;
        for (int i = 0; i <= 40; i++) {
            CGFloat t = (CGFloat)i / 40.0;
            CGFloat x = x0 + (x1 - x0) * t;
            CGFloat y = cy + amp * sin(t * M_PI * 3.2);
            if (i == 0) [wave moveToPoint:NSMakePoint(x, y)];
            else [wave lineToPoint:NSMakePoint(x, y)];
        }
        [[NSColor colorWithSRGBRed:0.22 green:0.88 blue:0.66 alpha:1.0] setStroke];
        wave.lineWidth = 2.0;
        wave.lineCapStyle = NSLineCapStyleRound;
        [wave stroke];
        return YES;
    }];
}

NSImage *blurb_bar_load_thumb(NSString *path) {
    if (path.length > 0 && [[NSFileManager defaultManager] fileExistsAtPath:path]) {
        NSURL *url = [NSURL fileURLWithPath:path];
        CGImageSourceRef src = CGImageSourceCreateWithURL((__bridge CFURLRef)url, NULL);
        if (src) {
            NSDictionary *opts = @{
                (__bridge NSString *)kCGImageSourceCreateThumbnailFromImageAlways: @YES,
                (__bridge NSString *)kCGImageSourceCreateThumbnailWithTransform: @YES,
                (__bridge NSString *)kCGImageSourceThumbnailMaxPixelSize: @(480),
            };
            CGImageRef cg = CGImageSourceCreateThumbnailAtIndex(src, 0, (__bridge CFDictionaryRef)opts);
            CFRelease(src);
            if (cg) {
                NSImage *img = [[NSImage alloc] initWithCGImage:cg size:NSZeroSize];
                CGImageRelease(cg);
                if (img) return img;
            }
        }
    }
    return bar_demo_thumb_image(NSMakeSize(288, 200));
}

void blurb_bar_draw_symbol(NSString *name, CGFloat pt, NSFontWeight w, NSColor *fg, NSRect box) {
    NSImage *sym = [NSImage imageWithSystemSymbolName:name accessibilityDescription:nil];
    if (!sym) return;
    NSImageSymbolConfiguration *cfg = [NSImageSymbolConfiguration configurationWithPointSize:pt weight:w];
    sym = [sym imageWithSymbolConfiguration:cfg] ?: sym;
    NSImage *tinted = [NSImage imageWithSize:sym.size flipped:NO drawingHandler:^BOOL(NSRect rr) {
        [sym drawInRect:rr];
        [fg setFill];
        NSRectFillUsingOperation(rr, NSCompositingOperationSourceAtop);
        return YES;
    }];
    NSSize s = tinted.size;
    [tinted drawInRect:NSMakeRect(round(box.origin.x + (box.size.width - s.width) * 0.5),
                                  round(box.origin.y + (box.size.height - s.height) * 0.5), s.width, s.height)];
}

@implementation BlurbBarButton
- (instancetype)initWithFrame:(NSRect)f {
    self = [super initWithFrame:f];
    if (self) {
        self.wantsLayer = YES;
        self.layer.cornerCurve = kCACornerCurveContinuous;
        self.accentHex = 0xCE4559u;
    }
    return self;
}
- (BOOL)acceptsFirstMouse:(NSEvent *)e { (void)e; return YES; }
- (void)updateTrackingAreas {
    [super updateTrackingAreas];
    if (self.ta) [self removeTrackingArea:self.ta];
    self.ta = [[NSTrackingArea alloc] initWithRect:self.bounds
                                           options:NSTrackingMouseEnteredAndExited | NSTrackingActiveAlways | NSTrackingInVisibleRect
                                             owner:self
                                          userInfo:nil];
    [self addTrackingArea:self.ta];
}
- (void)mouseEntered:(NSEvent *)e { (void)e; self.hovered = YES; [self setNeedsDisplay:YES]; }
- (void)mouseExited:(NSEvent *)e { (void)e; self.hovered = NO; self.pressed = NO; [self animateScale:1.0]; [self setNeedsDisplay:YES]; }
- (void)animateScale:(CGFloat)sc {
    if (!self.layer) return;
    CGSize sz = self.bounds.size;
    CATransform3D xf = CATransform3DIdentity;
    if (fabs(sc - 1.0) > 0.001) {
        xf = CATransform3DMakeTranslation(sz.width * 0.5, sz.height * 0.5, 0.0);
        xf = CATransform3DScale(xf, sc, sc, 1.0);
        xf = CATransform3DTranslate(xf, -sz.width * 0.5, -sz.height * 0.5, 0.0);
    }
    id from = [NSValue valueWithCATransform3D:self.layer.presentationLayer ? self.layer.presentationLayer.transform : self.layer.transform];
    self.layer.transform = xf;
    [self.layer addAnimation:blurb_bar_spring(@"transform", 0.22, 0.26, from, [NSValue valueWithCATransform3D:xf]) forKey:@"press"];
}
- (void)mouseDown:(NSEvent *)e { (void)e; self.pressed = YES; [self animateScale:0.93]; [self setNeedsDisplay:YES]; }
- (void)mouseUp:(NSEvent *)e {
    NSPoint pt = [self convertPoint:e.locationInWindow fromView:nil];
    BOOL inside = NSPointInRect(pt, self.bounds);
    self.pressed = NO;
    [self animateScale:1.0];
    [self setNeedsDisplay:YES];
    if (inside && self.onPress) self.onPress();
}
- (void)drawRect:(NSRect)dirty {
    (void)dirty;
    NSRect b = self.bounds;
    CGFloat r = b.size.height * 0.5;
    NSBezierPath *path = [NSBezierPath bezierPathWithRoundedRect:NSInsetRect(b, 0.5, 0.5) xRadius:r yRadius:r];
    uint32_t acc = self.accentHex ? self.accentHex : 0xCE4559u;
    BOOL lm = self.lightMode;

    if (self.puck) {
        NSColor *fill = self.active ? blurb_rgb_color(acc, 0.92)
                      : (self.pressed ? [NSColor colorWithWhite:0.06 alpha:0.86]
                                      : (self.hovered ? [NSColor colorWithWhite:0.14 alpha:0.82]
                                                      : [NSColor colorWithWhite:0.06 alpha:0.66]));
        [fill setFill];
        [path fill];
        [[NSColor colorWithWhite:1.0 alpha:self.hovered ? 0.36 : 0.22] setStroke];
        path.lineWidth = 0.65;
        [path stroke];
    } else if (self.primary) {
        CGFloat a = self.pressed ? 0.84 : (self.hovered ? 1.0 : 0.94);
        [blurb_rgb_color(acc, a) setFill];
        [path fill];
        [[NSColor colorWithWhite:1.0 alpha:0.24] setStroke];
        path.lineWidth = 0.5;
        [path stroke];
    } else if (self.active) {
        [blurb_rgb_color(acc, lm ? 0.16 : 0.26) setFill];
        [path fill];
        [blurb_rgb_color(acc, 0.65) setStroke];
        path.lineWidth = 0.5;
        [path stroke];
    } else if (self.subtle) {
        if (self.hovered || self.pressed) {
            NSColor *w = lm ? [NSColor colorWithWhite:0.0 alpha:self.pressed ? 0.14 : 0.08]
                            : [NSColor colorWithWhite:1.0 alpha:self.pressed ? 0.20 : 0.12];
            [w setFill];
            [path fill];
        }
    } else {
        NSColor *fill = lm
            ? [NSColor colorWithWhite:0.0 alpha:self.pressed ? 0.12 : (self.hovered ? 0.08 : 0.05)]
            : [NSColor colorWithWhite:1.0 alpha:self.pressed ? 0.18 : (self.hovered ? 0.13 : 0.07)];
        [fill setFill];
        [path fill];
    }

    NSColor *fg;
    if (self.puck || self.primary) fg = [NSColor whiteColor];
    else if (self.active) fg = blurb_rgb_color(acc, 1.0);
    else if (lm) fg = [NSColor colorWithWhite:0.08 alpha:self.subtle ? (self.hovered ? 0.96 : 0.70) : 0.92];
    else fg = [NSColor colorWithWhite:1.0 alpha:self.subtle ? (self.hovered ? 0.98 : 0.78) : 0.94];

    if (self.symbolName.length > 0 && self.label.length == 0) {
        blurb_bar_draw_symbol(self.symbolName, 13.0, NSFontWeightMedium, fg, b);
        return;
    }

    NSDictionary *lblAttr = @{
        NSFontAttributeName: [NSFont systemFontOfSize:12.0 weight:NSFontWeightMedium],
        NSForegroundColorAttributeName: fg,
    };
    NSSize lsz = self.label.length > 0 ? [self.label sizeWithAttributes:lblAttr] : NSZeroSize;
    CGFloat symW = self.symbolName.length > 0 ? 14.0 : 0.0;
    CGFloat gap = (self.symbolName.length > 0 && self.label.length > 0) ? 4.0 : 0.0;
    CGFloat totW = symW + gap + lsz.width;
    CGFloat x = round((b.size.width - totW) * 0.5);
    if (self.symbolName.length > 0) {
        blurb_bar_draw_symbol(self.symbolName, 11.5, NSFontWeightMedium, fg, NSMakeRect(x, 0, symW, b.size.height));
        x += symW + gap;
    }
    if (self.label.length > 0) {
        [self.label drawAtPoint:NSMakePoint(x, round((b.size.height - lsz.height) * 0.5)) withAttributes:lblAttr];
    }
}
@end

@implementation BlurbDockStripView
- (instancetype)initWithFrame:(NSRect)f {
    self = [super initWithFrame:f];
    if (self) {
        self.wantsLayer = YES;
        self.hoverIdx = -1;
        self.accentHex = 0xCE4559u;
    }
    return self;
}
- (BOOL)acceptsFirstMouse:(NSEvent *)e { (void)e; return YES; }
- (void)updateTrackingAreas {
    [super updateTrackingAreas];
    if (self.ta) [self removeTrackingArea:self.ta];
    self.ta = [[NSTrackingArea alloc] initWithRect:self.bounds
                                           options:NSTrackingMouseMoved | NSTrackingMouseEnteredAndExited | NSTrackingActiveAlways | NSTrackingInVisibleRect
                                             owner:self
                                          userInfo:nil];
    [self addTrackingArea:self.ta];
}
- (NSInteger)indexAtPoint:(NSPoint)pt {
    CGFloat pad = 5.0;
    CGFloat slotW = (self.bounds.size.width - pad * 2.0) / 5.0;
    if (pt.x < pad || pt.x > self.bounds.size.width - pad) return -1;
    NSInteger ix = (NSInteger)floor((pt.x - pad) / slotW);
    return (ix >= 0 && ix < 5) ? ix : -1;
}
- (void)mouseMoved:(NSEvent *)e {
    NSInteger ix = [self indexAtPoint:[self convertPoint:e.locationInWindow fromView:nil]];
    if (ix != self.hoverIdx) { self.hoverIdx = ix; [self setNeedsDisplay:YES]; }
}
- (void)mouseExited:(NSEvent *)e { (void)e; self.hoverIdx = -1; [self setNeedsDisplay:YES]; }
- (void)mouseDown:(NSEvent *)e {
    NSInteger ix = [self indexAtPoint:[self convertPoint:e.locationInWindow fromView:nil]];
    if (ix >= 0 && ix < 5) {
        self.activeDock = (uint64_t)ix;
        [self setNeedsDisplay:YES];
        if (self.onPickDock) self.onPickDock((uint64_t)ix);
    }
}
- (void)drawRect:(NSRect)dirty {
    (void)dirty;
    NSRect b = self.bounds;
    NSBezierPath *pill = [NSBezierPath bezierPathWithRoundedRect:NSInsetRect(b, 0.5, 0.5) xRadius:b.size.height * 0.5 yRadius:b.size.height * 0.5];
    [[NSColor colorWithWhite:0.06 alpha:0.72] setFill];
    [pill fill];
    [[NSColor colorWithWhite:1.0 alpha:0.20] setStroke];
    pill.lineWidth = 0.65;
    [pill stroke];

    const CGFloat dx[5] = { 1.5, 5.0, 8.5, 1.5, 8.5 };
    const CGFloat dy[5] = { 6.5, 6.5, 6.5, 1.5, 1.5 };
    CGFloat pad = 5.0;
    CGFloat slotW = (b.size.width - pad * 2.0) / 5.0;
    uint32_t acc = self.accentHex ? self.accentHex : 0xCE4559u;

    for (int i = 0; i < 5; i++) {
        BOOL on = ((uint64_t)i == self.activeDock);
        BOOL hov = (i == self.hoverIdx);
        CGFloat cx = pad + slotW * ((CGFloat)i + 0.5);
        CGFloat cy = b.size.height * 0.5;
        NSRect mon = NSMakeRect(round(cx - 7.0), round(cy - 5.5), 14.0, 11.0);
        NSBezierPath *mp = [NSBezierPath bezierPathWithRoundedRect:mon xRadius:2.4 yRadius:2.4];
        if (on) {
            [blurb_rgb_color(acc, 0.28) setFill];
            [mp fill];
            [blurb_rgb_color(acc, 0.90) setStroke];
        } else {
            [[NSColor colorWithWhite:1.0 alpha:hov ? 0.16 : 0.05] setFill];
            [mp fill];
            [[NSColor colorWithWhite:1.0 alpha:hov ? 0.58 : 0.24] setStroke];
        }
        mp.lineWidth = 0.75;
        [mp stroke];

        NSRect dot = NSMakeRect(mon.origin.x + dx[i], mon.origin.y + dy[i], 4.0, 3.0);
        NSBezierPath *dp = [NSBezierPath bezierPathWithRoundedRect:dot xRadius:1.0 yRadius:1.0];
        if (on) [blurb_rgb_color(acc, 1.0) setFill];
        else [[NSColor colorWithWhite:1.0 alpha:hov ? 0.92 : 0.55] setFill];
        [dp fill];
    }
}
@end

// Properly padded glass text well — fixes text jamming into curved corners!
@implementation BlurbPaddedTextField
- (instancetype)initWithFrame:(NSRect)f {
    self = [super initWithFrame:f];
    if (self) {
        self.wantsLayer = YES;
        self.layer.cornerCurve = kCACornerCurveContinuous;
        self.layer.borderWidth = 0.65;
        NSTextField *tf = [[NSTextField alloc] initWithFrame:NSZeroRect];
        tf.bordered = NO;
        tf.drawsBackground = NO;
        tf.backgroundColor = [NSColor clearColor];
        tf.focusRingType = NSFocusRingTypeNone;
        tf.font = [NSFont systemFontOfSize:13.0 weight:NSFontWeightRegular];
        tf.lineBreakMode = NSLineBreakByTruncatingTail;
        if ([tf.cell isKindOfClass:[NSTextFieldCell class]]) {
            ((NSTextFieldCell *)tf.cell).scrollable = YES;
            ((NSTextFieldCell *)tf.cell).usesSingleLineMode = YES;
        }
        [self addSubview:tf];
        self.field = tf;
        [self layoutFieldForSize:f.size];
        [self applyLightMode:NO];
    }
    return self;
}
- (void)layoutFieldForSize:(NSSize)sz {
    self.layer.cornerRadius = sz.height * 0.5;
    CGFloat fh = 18.0;
    CGFloat fy = round((sz.height - fh) * 0.5);
    self.field.frame = NSMakeRect(13.0, fy, fmax(20.0, sz.width - 26.0), fh);
}
- (void)setFrame:(NSRect)frame {
    [super setFrame:frame];
    [self layoutFieldForSize:frame.size];
}
- (void)applyLightMode:(BOOL)light {
    self.lightMode = light;
    self.layer.backgroundColor = (light ? [NSColor colorWithWhite:0.0 alpha:0.06] : [NSColor colorWithWhite:0.0 alpha:0.24]).CGColor;
    self.layer.borderColor = (light ? [NSColor colorWithWhite:0.0 alpha:0.14] : [NSColor colorWithWhite:1.0 alpha:0.18]).CGColor;
    self.field.textColor = light ? [NSColor colorWithWhite:0.08 alpha:0.96] : [NSColor colorWithWhite:0.98 alpha:1.0];
    NSString *ph = self.field.placeholderString ?: @"Add a note (#tags)…";
    self.field.placeholderAttributedString = [[NSAttributedString alloc]
        initWithString:ph
            attributes:@{
                NSFontAttributeName: [NSFont systemFontOfSize:13.0 weight:NSFontWeightRegular],
                NSForegroundColorAttributeName: light ? [NSColor colorWithWhite:0.10 alpha:0.42] : [NSColor colorWithWhite:1.0 alpha:0.44],
            }];
}
- (void)mouseDown:(NSEvent *)e {
    (void)e;
    [self.window makeFirstResponder:self.field];
}
@end

// Crisp animated glass feedback badge that springs into center of a capture card on hotkey press!
@implementation BlurbActionBadgeView
- (instancetype)initWithFrame:(NSRect)f {
    self = [super initWithFrame:f];
    if (self) {
        self.wantsLayer = YES;
        self.alphaValue = 0.0;
        self.hidden = YES;
        self.accentHex = 0xCE4559u;
    }
    return self;
}
- (void)showSymbol:(NSString *)sym text:(NSString *)txt accent:(uint32_t)acc inHostBounds:(NSRect)hostB {
    self.symbolName = sym ?: @"checkmark.circle.fill";
    self.text = txt ?: @"Done";
    self.accentHex = acc ? acc : 0xCE4559u;
    NSDictionary *at = @{ NSFontAttributeName: [NSFont systemFontOfSize:12.0 weight:NSFontWeightSemibold] };
    CGFloat tw = [self.text sizeWithAttributes:at].width;
    CGFloat bw = ceil(tw + 40.0);
    CGFloat bh = 30.0;
    self.frame = NSMakeRect(round((hostB.size.width - bw) * 0.5), round((hostB.size.height - bh) * 0.5), bw, bh);
    self.hidden = NO;
    self.alphaValue = 0.0;
    [self setNeedsDisplay:YES];

    CGSize sz = self.bounds.size;
    CATransform3D start = CATransform3DMakeTranslation(sz.width * 0.5, sz.height * 0.5 - 4.0, 0.0);
    start = CATransform3DScale(start, 0.78, 0.78, 1.0);
    start = CATransform3DTranslate(start, -sz.width * 0.5, -sz.height * 0.5, 0.0);
    [self.layer addAnimation:blurb_bar_spring(@"transform", 0.30, 0.32,
        [NSValue valueWithCATransform3D:start], [NSValue valueWithCATransform3D:CATransform3DIdentity]) forKey:@"bloom"];
    [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) {
        ctx.duration = 0.14;
        self.animator.alphaValue = 1.0;
    } completionHandler:nil];

    __weak typeof(self) ws = self;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(1.05 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
        __strong typeof(ws) ss = ws;
        if (!ss) return;
        [NSAnimationContext runAnimationGroup:^(NSAnimationContext *ctx) {
            ctx.duration = 0.22;
            ss.animator.alphaValue = 0.0;
        } completionHandler:^{
            if (ss.alphaValue < 0.05) ss.hidden = YES;
        }];
    });
}
- (void)drawRect:(NSRect)dirty {
    (void)dirty;
    NSRect b = self.bounds;
    NSBezierPath *pill = [NSBezierPath bezierPathWithRoundedRect:NSInsetRect(b, 0.5, 0.5) xRadius:b.size.height * 0.5 yRadius:b.size.height * 0.5];
    [[NSColor colorWithSRGBRed:0.05 green:0.05 blue:0.08 alpha:0.84] setFill];
    [pill fill];
    [blurb_rgb_color(self.accentHex, 0.65) setStroke];
    pill.lineWidth = 0.85;
    [pill stroke];
    blurb_bar_draw_symbol(self.symbolName, 12.5, NSFontWeightSemibold, blurb_rgb_color(self.accentHex, 1.0), NSMakeRect(10.0, 0.0, 16.0, b.size.height));
    NSDictionary *at = @{
        NSFontAttributeName: [NSFont systemFontOfSize:12.0 weight:NSFontWeightSemibold],
        NSForegroundColorAttributeName: [NSColor whiteColor],
    };
    NSSize ts = [self.text sizeWithAttributes:at];
    [self.text drawAtPoint:NSMakePoint(30.0, round((b.size.height - ts.height) * 0.5)) withAttributes:at];
}
@end

@implementation BlurbBarThumbView
- (instancetype)initWithFrame:(NSRect)f {
    self = [super initWithFrame:f];
    if (self) {
        self.wantsLayer = YES;
        self.layer.cornerRadius = 11.0;
        self.layer.cornerCurve = kCACornerCurveContinuous;
        self.layer.masksToBounds = YES;
        self.layer.borderWidth = 0.75;
        self.layer.borderColor = [NSColor colorWithWhite:1.0 alpha:0.20].CGColor;
    }
    return self;
}
- (BOOL)acceptsFirstMouse:(NSEvent *)e { (void)e; return YES; }
- (void)updateTrackingAreas {
    [super updateTrackingAreas];
    if (self.ta) [self removeTrackingArea:self.ta];
    self.ta = [[NSTrackingArea alloc] initWithRect:self.bounds
                                           options:NSTrackingMouseEnteredAndExited | NSTrackingActiveAlways | NSTrackingInVisibleRect
                                             owner:self
                                          userInfo:nil];
    [self addTrackingArea:self.ta];
}
- (void)mouseEntered:(NSEvent *)e {
    (void)e;
    self.hovered = YES;
    self.layer.borderColor = [NSColor colorWithWhite:1.0 alpha:0.46].CGColor;
    [[NSCursor openHandCursor] push];
}
- (void)mouseExited:(NSEvent *)e {
    (void)e;
    if (self.hovered) [NSCursor pop];
    self.hovered = NO;
    self.layer.borderColor = [NSColor colorWithWhite:1.0 alpha:0.20].CGColor;
}
- (void)drawRect:(NSRect)dirty {
    (void)dirty;
    if (!self.thumbImage) return;
    NSRect b = self.bounds;
    NSSize isz = self.thumbImage.size;
    if (isz.width <= 0 || isz.height <= 0) { [self.thumbImage drawInRect:b]; return; }
    CGFloat sc = fmax(b.size.width / isz.width, b.size.height / isz.height);
    CGFloat dw = isz.width * sc, dh = isz.height * sc;
    NSRect dst = NSMakeRect((b.size.width - dw) * 0.5, (b.size.height - dh) * 0.5, dw, dh);
    [self.thumbImage drawInRect:dst fromRect:NSZeroRect operation:NSCompositingOperationSourceOver fraction:1.0];
}
- (void)resetPullAnimated:(BOOL)anim {
    self.pulling = NO;
    if (self.onPullOffset) self.onPullOffset(0.0, 0.0, NO);
    if (!self.layer) return;
    id from = [NSValue valueWithCATransform3D:self.layer.presentationLayer ? self.layer.presentationLayer.transform : self.layer.transform];
    self.layer.transform = CATransform3DIdentity;
    if (anim) {
        [self.layer addAnimation:blurb_bar_spring(@"transform", 0.30, 0.34, from, [NSValue valueWithCATransform3D:CATransform3DIdentity]) forKey:@"pull"];
    }
}
- (void)mouseDown:(NSEvent *)e {
    self.downPt = [self convertPoint:e.locationInWindow fromView:nil];
    self.pulling = YES;
    self.dragStarted = NO;
}
- (void)mouseDragged:(NSEvent *)e {
    if (self.dragStarted || !self.pulling) return;
    NSPoint cur = [self convertPoint:e.locationInWindow fromView:nil];
    CGFloat dx = cur.x - self.downPt.x;
    CGFloat dy = cur.y - self.downPt.y;
    CGFloat dist = hypot(dx, dy);
    const CGFloat kPopThreshold = 32.0;

    if (dist < kPopThreshold) {
        CGFloat tension = fmin(1.0, dist / kPopThreshold);
        CGFloat px = dx * 0.48;
        CGFloat py = dy * 0.48;
        CGFloat sc = 1.0 + 0.07 * tension;
        CGFloat tilt = fmax(-1.0, fmin(1.0, dx / kPopThreshold)) * 0.06;
        CGSize sz = self.bounds.size;
        CATransform3D xf = CATransform3DMakeTranslation(sz.width * 0.5 + px, sz.height * 0.5 + py, 0.0);
        xf = CATransform3DRotate(xf, tilt, 0.0, 0.0, 1.0);
        xf = CATransform3DScale(xf, sc, sc, 1.0);
        xf = CATransform3DTranslate(xf, -sz.width * 0.5, -sz.height * 0.5, 0.0);
        [CATransaction begin];
        [CATransaction setDisableActions:YES];
        self.layer.transform = xf;
        [CATransaction commit];
        if (self.onPullOffset) self.onPullOffset(dx, dy, YES);
        return;
    }

    self.dragStarted = YES;
    [self resetPullAnimated:YES];
    [[NSHapticFeedbackManager defaultPerformer] performFeedbackPattern:NSHapticFeedbackPatternGeneric
                                                       performanceTime:NSHapticFeedbackPerformanceTimeNow];
    CGFloat nx = dist > 0.1 ? dx / dist : 0.0;
    CGFloat ny = dist > 0.1 ? dy / dist : 1.0;
    if (self.onPopOff) self.onPopOff(nx, ny);

    if (self.filePath.length == 0 || ![[NSFileManager defaultManager] fileExistsAtPath:self.filePath]) return;
    NSURL *url = [NSURL fileURLWithPath:self.filePath];
    NSDraggingItem *item = [[NSDraggingItem alloc] initWithPasteboardWriter:url];
    NSImage *dragImg = self.thumbImage ?: [[NSImage alloc] initWithContentsOfURL:url];
    [item setDraggingFrame:self.bounds contents:dragImg];
    [self beginDraggingSessionWithItems:@[item] event:e source:self];
}
- (void)mouseUp:(NSEvent *)e {
    NSPoint cur = [self convertPoint:e.locationInWindow fromView:nil];
    CGFloat dist = hypot(cur.x - self.downPt.x, cur.y - self.downPt.y);
    BOOL wasDrag = self.dragStarted;
    [self resetPullAnimated:YES];
    self.dragStarted = NO;
    if (!wasDrag && dist < 6.0 && self.onClick) self.onClick();
}
- (NSDragOperation)draggingSession:(NSDraggingSession *)session sourceOperationMaskForDraggingContext:(NSDraggingContext)context {
    (void)session; (void)context;
    return NSDragOperationCopy;
}
@end

@implementation BlurbBarDragBody
- (BOOL)acceptsFirstMouse:(NSEvent *)e { (void)e; return YES; }
- (void)updateTrackingAreas {
    [super updateTrackingAreas];
    if (self.ta) [self removeTrackingArea:self.ta];
    self.ta = [[NSTrackingArea alloc] initWithRect:self.bounds
                                           options:NSTrackingMouseEnteredAndExited | NSTrackingActiveAlways | NSTrackingInVisibleRect
                                             owner:self
                                          userInfo:nil];
    [self addTrackingArea:self.ta];
}
- (void)mouseEntered:(NSEvent *)e { (void)e; if (self.onHoverChanged) self.onHoverChanged(YES); }
- (void)mouseExited:(NSEvent *)e { (void)e; if (self.onHoverChanged) self.onHoverChanged(NO); }
- (void)mouseDown:(NSEvent *)e {
    (void)e;
    self.draggingWin = YES;
    self.dragStartScreen = [NSEvent mouseLocation];
    self.winStartOrigin = self.window.frame.origin;
}
- (void)mouseDragged:(NSEvent *)e {
    (void)e;
    if (!self.draggingWin || !self.window) return;
    NSPoint cur = [NSEvent mouseLocation];
    NSPoint next = NSMakePoint(self.winStartOrigin.x + (cur.x - self.dragStartScreen.x),
                               self.winStartOrigin.y + (cur.y - self.dragStartScreen.y));
    [self.window setFrameOrigin:next];
}
- (void)mouseUp:(NSEvent *)e {
    (void)e;
    if (self.draggingWin && self.window && self.onMoved) self.onMoved(self.window.frame.origin);
    self.draggingWin = NO;
}
@end
