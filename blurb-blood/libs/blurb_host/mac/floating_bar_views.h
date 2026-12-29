#ifndef BLURB_FLOATING_BAR_VIEWS_H
#define BLURB_FLOATING_BAR_VIEWS_H

#import <AppKit/AppKit.h>
#import <QuartzCore/QuartzCore.h>
#include <stdint.h>

NS_ASSUME_NONNULL_BEGIN

CASpringAnimation *blurb_bar_spring(NSString *key, double dur, double bounce, id from, id to);
NSImage *blurb_bar_load_thumb(NSString *path);
NSColor *blurb_rgb_color(uint32_t hex, CGFloat alpha);
void blurb_bar_enqueue_event(uint64_t action, uint64_t item_id, NSString * _Nullable text);
void blurb_bar_wake_app(void);
void blurb_bar_kvc_set(NSView *v, NSString *key, id _Nullable val);
NSView *blurb_bar_make_glass(NSView *content, CGFloat rad, BOOL lightMode, BOOL *outLiquid);
BOOL blurb_stack_try_open_note(uint64_t item_id);
NSString *blurb_bar_str(const uint8_t * _Nullable p, uint64_t n);
BOOL blurb_bar_write_view_png(NSView *v, NSString *dst, NSColor * _Nullable pillBg);
NSScreen * _Nullable blurb_bar_cursor_screen(void);
void blurb_bar_notch_geometry(NSScreen * _Nullable scr, CGFloat *outW, CGFloat *outH);
NSColor *blurb_bar_finish_rim_color(uint64_t finishMode, uint32_t accentHex, BOOL lightMode);
void blurb_bar_haptic(NSHapticFeedbackPattern pat);
void blurb_bar_main_async(dispatch_block_t blk);
@class BlurbBarButton;
@class BlurbFloatingPanel;
BlurbFloatingPanel *blurb_bar_make_panel(NSRect frame, BOOL hasShadow, NSInteger level);
BlurbBarButton *blurb_bar_add_btn(NSView *parent, NSRect frame, NSString * _Nullable label, NSString * _Nullable sym, BOOL primary, BOOL subtle, BOOL puck, NSString * _Nullable tip, void (^onPress)(void));
NSView *blurb_bar_glass_card(NSView *inner, NSRect frame, CGFloat rad, BOOL light, CGFloat shadowOp, CGFloat shadowRad, CGFloat shadowDy);
void blurb_bar_spring_pop(NSView *v, CGFloat dy, CGFloat scale, double dur, double bounce, NSString *key);
void blurb_bar_draw_symbol(NSString *name, CGFloat pt, NSFontWeight w, NSColor *fg, NSRect box);

@interface BlurbStackStageView : NSView
@property (nonatomic, assign) NSRect trackingRect;
@property (nonatomic, assign) BOOL hovered;
@property (nonatomic, assign) BOOL draggingCard;
@property (nonatomic, assign) NSPoint dragStartScreen;
@property (nonatomic, assign) NSPoint lastScreen;
@property (nonatomic, assign) NSPoint winStartOrigin;
@property (nonatomic, assign) double lastDragTime;
@property (nonatomic, copy, nullable) void (^onHover)(BOOL hov);
@property (nonatomic, copy, nullable) void (^onDragMove)(NSPoint nextOrigin, CGFloat vx);
@property (nonatomic, copy, nullable) void (^onDragEnd)(NSPoint finalOrigin);
@property (nonatomic, copy, nullable) void (^onWheelStep)(NSInteger delta);
@property (nonatomic, assign) double lastWheelTime;
@property (nonatomic, strong, nullable) NSTrackingArea *ta;
@end

@interface BlurbBarButton : NSView
@property (nonatomic, copy, nullable) NSString *label;
@property (nonatomic, copy, nullable) NSString *keyHint;
@property (nonatomic, copy, nullable) NSString *symbolName;
@property (nonatomic, assign) uint32_t accentHex;
@property (nonatomic, assign) BOOL lightMode;
@property (nonatomic, assign) BOOL primary;
@property (nonatomic, assign) BOOL active;
@property (nonatomic, assign) BOOL subtle;
@property (nonatomic, assign) BOOL puck;
@property (nonatomic, assign) BOOL hovered;
@property (nonatomic, assign) BOOL pressed;
@property (nonatomic, copy, nullable) void (^onPress)(void);
@property (nonatomic, strong, nullable) NSTrackingArea *ta;
@end

// Sleek frosted 5-zone corner push strip ([TL, Mid, TR, BL, BR]) for Floating Stack hover chrome
@interface BlurbDockStripView : NSView
@property (nonatomic, assign) uint64_t activeDock;
@property (nonatomic, assign) uint32_t accentHex;
@property (nonatomic, assign) NSInteger hoverIdx;
@property (nonatomic, copy, nullable) void (^onPickDock)(uint64_t dockIdx);
@property (nonatomic, strong, nullable) NSTrackingArea *ta;
@end

// Properly padded, vertically centered glass text input (zero text colliding with pill borders!)
@interface BlurbPaddedTextField : NSView
@property (nonatomic, strong) NSTextField *field;
@property (nonatomic, assign) BOOL lightMode;
- (void)applyLightMode:(BOOL)light;
@end

// Animated spring feedback badge (e.g. "✓ Copied", "✓ Added to To-Dos", "Pinned")
@interface BlurbActionBadgeView : NSView
@property (nonatomic, copy) NSString *symbolName;
@property (nonatomic, copy) NSString *text;
@property (nonatomic, assign) uint32_t accentHex;
- (void)showSymbol:(NSString *)sym text:(NSString *)txt accent:(uint32_t)acc inHostBounds:(NSRect)hostB;
@end

// Draggable thumbnail with Rune-style half-tension rubber pull-away animation before OS file drag!
@interface BlurbBarThumbView : NSView <NSDraggingSource>
@property (nonatomic, strong, nullable) NSImage *thumbImage;
@property (nonatomic, copy) NSString *filePath;
@property (nonatomic, copy, nullable) void (^onClick)(void);
@property (nonatomic, copy, nullable) void (^onPullOffset)(CGFloat dx, CGFloat dy, BOOL active);
@property (nonatomic, copy, nullable) void (^onPopOff)(CGFloat dirX, CGFloat dirY);
@property (nonatomic, assign) NSPoint downPt;
@property (nonatomic, assign) BOOL pulling;
@property (nonatomic, assign) BOOL dragStarted;
@property (nonatomic, assign) BOOL hovered;
@property (nonatomic, strong, nullable) NSTrackingArea *ta;
@end

@interface BlurbBarDragBody : NSView
@property (nonatomic, assign) BOOL draggingWin;
@property (nonatomic, assign) NSPoint dragStartScreen;
@property (nonatomic, assign) NSPoint winStartOrigin;
@property (nonatomic, copy, nullable) void (^onMoved)(NSPoint newOrigin);
@property (nonatomic, copy, nullable) void (^onHoverChanged)(BOOL hovering);
@property (nonatomic, strong, nullable) NSTrackingArea *ta;
@end

@interface BlurbFloatingPanel : NSPanel
@property (nonatomic, assign) BOOL allowsKey;
@property (nonatomic, copy, nullable) BOOL (^onKey)(NSEvent *event);
@end

// Authentic MacBook hardware Notch shell: pitch-black #000000 housing with concave top bezel ears!
@interface BlurbNotchShellView : NSView
@property (nonatomic, assign) CGFloat earRadius;
@property (nonatomic, assign) CGFloat bottomRadius;
@property (nonatomic, assign) uint32_t accentHex;
@property (nonatomic, assign) uint64_t finishMode;
@end

// Floating Dynamic Island shell (Bottom & Top HUD): mirrors the sculpted obsidian Notch aesthetic!
@interface BlurbIslandShellView : NSView
@property (nonatomic, assign) BOOL lightMode;
@property (nonatomic, assign) uint32_t accentHex;
@property (nonatomic, assign) uint64_t finishMode;
@end

// Expandable Clear Liquid Glass Burst Tray (mouse + keyboard friendly, up to 6 simultaneous snaps!)
@interface BlurbBurstTrayView : NSView
@property (nonatomic, assign) BOOL lightMode;
@property (nonatomic, assign) uint32_t accentHex;
@property (nonatomic, assign) uint64_t activeItemId;
@property (nonatomic, assign) NSInteger hoverIdx;
@property (nonatomic, assign) BOOL hoverClear;
@property (nonatomic, assign) BOOL hoverAgent;
@property (nonatomic, assign) BOOL hoverPick;
@property (nonatomic, copy, nullable) void (^onSelectItem)(uint64_t itemId);
@property (nonatomic, copy, nullable) void (^onPopItem)(uint64_t itemId);
@property (nonatomic, copy, nullable) void (^onClearUnpinned)(void);
@property (nonatomic, copy, nullable) void (^onCopyAgent)(void);
@property (nonatomic, copy, nullable) void (^onPickNext)(void);
@property (nonatomic, strong, nullable) NSTrackingArea *ta;
- (void)setBurstIds:(NSArray<NSNumber *> *)ids pinned:(NSArray<NSNumber *> *)pins thumbs:(NSArray<NSImage *> *)thumbs;
- (NSUInteger)burstCount;
@end

NS_ASSUME_NONNULL_END

#endif
