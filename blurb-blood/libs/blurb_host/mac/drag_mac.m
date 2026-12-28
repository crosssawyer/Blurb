#import <AppKit/AppKit.h>
#import <Foundation/Foundation.h>
#include "blurb_host.h"

@interface BlurbDragSource : NSObject <NSDraggingSource>
@end

@implementation BlurbDragSource
- (NSDragOperation)draggingSession:(NSDraggingSession *)session
sourceOperationMaskForDraggingContext:(NSDraggingContext)context {
    (void)session;
    (void)context;
    return NSDragOperationCopy;
}
@end

static BlurbDragSource *g_drag_source = nil;

uint64_t blurb_mac_start_file_drag(const uint8_t *path, uint64_t path_len) {
    if (!path || path_len == 0) return 0;
    @autoreleasepool {
        NSString *p = [[NSString alloc] initWithBytes:path length:(NSUInteger)path_len encoding:NSUTF8StringEncoding];
        if (!p || p.length == 0 || ![[NSFileManager defaultManager] fileExistsAtPath:p]) return 0;
        NSURL *url = [NSURL fileURLWithPath:p];
        if (!url) return 0;

        __block uint64_t ok = 0;
        dispatch_block_t start_drag = ^{
            NSWindow *win = [NSApp keyWindow];
            if (!win) {
                NSPoint mouse = [NSEvent mouseLocation];
                for (NSWindow *w in [NSApp windows]) {
                    if (w.isVisible && NSPointInRect(mouse, w.frame)) {
                        win = w;
                        break;
                    }
                }
            }
            if (!win || !win.contentView) return;
            NSEvent *ev = [NSApp currentEvent];
            if (!ev) return;

            if (!g_drag_source) {
                g_drag_source = [[BlurbDragSource alloc] init];
            }

            NSImage *img = [[NSImage alloc] initWithContentsOfURL:url];
            NSDraggingItem *item = [[NSDraggingItem alloc] initWithPasteboardWriter:url];
            NSPoint pt = [win.contentView convertPoint:ev.locationInWindow fromView:nil];
            NSSize sz = NSMakeSize(120.0, 80.0);
            if (img && img.size.width > 0 && img.size.height > 0) {
                CGFloat aspect = img.size.width / img.size.height;
                if (aspect > 1.0) {
                    sz = NSMakeSize(132.0, 132.0 / aspect);
                } else {
                    sz = NSMakeSize(96.0 * aspect, 96.0);
                }
            }
            NSRect frame = NSMakeRect(pt.x - sz.width * 0.5, pt.y - sz.height * 0.5, sz.width, sz.height);
            [item setDraggingFrame:frame contents:img];
            [win.contentView beginDraggingSessionWithItems:@[item] event:ev source:g_drag_source];
            ok = 1;
        };

        if ([NSThread isMainThread]) start_drag();
        else dispatch_sync(dispatch_get_main_queue(), start_drag);
        return ok;
    }
}
