#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>
#include <mach-o/dyld.h>
#include <mach/mach_time.h>
#include <os/lock.h>
#include <string.h>
#include <sys/time.h>
#include <time.h>
#include "blurb_host.h"

static NSString *blurb_str_from_bytes(const uint8_t *bytes, uint64_t len) {
    if (!bytes || len == 0) return @"";
    return [[NSString alloc] initWithBytes:bytes length:(NSUInteger)len encoding:NSUTF8StringEncoding] ?: @"";
}

uint64_t blurb_mac_now_ns(void) {
    static mach_timebase_info_data_t tb = {0, 0};
    if (tb.denom == 0) {
        mach_timebase_info(&tb);
    }
    uint64_t t = mach_absolute_time();
    return (uint64_t)(((__uint128_t)t * tb.numer) / tb.denom);
}

uint64_t blurb_mac_epoch_ms(void) {
    struct timeval tv;
    gettimeofday(&tv, NULL);
    return (uint64_t)tv.tv_sec * 1000ULL + (uint64_t)(tv.tv_usec / 1000);
}

void blurb_mac_sleep_ms(uint64_t ms) {
    if (ms == 0) return;
    struct timespec ts;
    ts.tv_sec = (time_t)(ms / 1000ULL);
    ts.tv_nsec = (long)((ms % 1000ULL) * 1000000ULL);
    nanosleep(&ts, NULL);
}

uint64_t blurb_mac_pb_write_png_file(const uint8_t *path, uint64_t path_len) {
    @autoreleasepool {
        NSString *p = blurb_str_from_bytes(path, path_len);
        if (p.length == 0) return 0;
        NSData *png = [NSData dataWithContentsOfFile:p];
        if (!png || png.length == 0) return 0;
        NSPasteboard *pb = [NSPasteboard generalPasteboard];
        [pb clearContents];
        BOOL ok = [pb setData:png forType:NSPasteboardTypePNG];
        NSImage *img = [[NSImage alloc] initWithData:png];
        if (img) {
            NSData *tiff = [img TIFFRepresentation];
            if (tiff) {
                [pb setData:tiff forType:NSPasteboardTypeTIFF];
            }
        }
        return ok ? 1 : 0;
    }
}

uint64_t blurb_mac_pb_write_text(const uint8_t *utf8, uint64_t len) {
    @autoreleasepool {
        NSString *s = blurb_str_from_bytes(utf8, len);
        NSPasteboard *pb = [NSPasteboard generalPasteboard];
        [pb clearContents];
        return [pb setString:s forType:NSPasteboardTypeString] ? 1 : 0;
    }
}

uint64_t blurb_mac_frontmost_app_name(uint8_t *out, uint64_t cap) {
    if (!out || cap == 0) return 0;
    @autoreleasepool {
        NSRunningApplication *app = [[NSWorkspace sharedWorkspace] frontmostApplication];
        NSString *name = app.localizedName ?: @"";
        const char *utf8 = name.UTF8String;
        if (!utf8) return 0;
        uint64_t n = (uint64_t)strlen(utf8);
        if (n > cap) n = cap;
        memcpy(out, utf8, (size_t)n);
        return n;
    }
}

uint64_t blurb_mac_haptic(uint64_t kind) {
    @autoreleasepool {
        NSHapticFeedbackPattern pat = NSHapticFeedbackPatternGeneric;
        if (kind == 1) pat = NSHapticFeedbackPatternAlignment;
        else if (kind == 2) pat = NSHapticFeedbackPatternLevelChange;
        [[NSHapticFeedbackManager defaultPerformer] performFeedbackPattern:pat
                                                           performanceTime:NSHapticFeedbackPerformanceTimeNow];
        return 1;
    }
}

uint64_t blurb_mac_set_dock_visible(uint64_t visible) {
    @autoreleasepool {
        dispatch_block_t blk = ^{
            [NSApplication sharedApplication];
            NSApplicationActivationPolicy policy = visible
                ? NSApplicationActivationPolicyRegular
                : NSApplicationActivationPolicyAccessory;
            [NSApp setActivationPolicy:policy];
        };
        if ([NSThread isMainThread]) blk();
        else dispatch_async(dispatch_get_main_queue(), blk);
        return 1;
    }
}

uint64_t blurb_mac_activate_app(void) {
    @autoreleasepool {
        dispatch_block_t blk = ^{
            [NSApplication sharedApplication];
            [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
            [NSApp activateIgnoringOtherApps:YES];
            for (NSWindow *w in [NSApp windows]) {
                if (w.level == NSNormalWindowLevel && w.canBecomeKeyWindow) {
                    [w makeKeyAndOrderFront:nil];
                    [w orderFrontRegardless];
                    break;
                }
            }
        };
        if ([NSThread isMainThread]) blk();
        else dispatch_async(dispatch_get_main_queue(), blk);
        return 1;
    }
}

uint64_t blurb_mac_attach_console(void) {
    return 1;
}

uint64_t blurb_mac_is_windows(void) {
    return 0;
}

uint64_t blurb_mac_exe_dir(uint8_t *out, uint64_t cap) {
    if (!out || cap == 0) return 0;
    char buf[1024] = {0};
    uint32_t sz = (uint32_t)sizeof(buf);
    if (_NSGetExecutablePath(buf, &sz) != 0) return 0;
    char *slash = strrchr(buf, '/');
    if (slash) *slash = '\0';
    uint64_t n = (uint64_t)strlen(buf);
    if (n > cap) n = cap;
    memcpy(out, buf, (size_t)n);
    return n;
}

uint64_t blurb_mac_open_privacy_pane(uint64_t kind) {
    @autoreleasepool {
        NSString *urlStr = @"x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture";
        if (kind == 1) {
            urlStr = @"x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";
        } else if (kind == 2) {
            urlStr = @"x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent";
        }
        NSURL *url = [NSURL URLWithString:urlStr];
        if (!url) return 0;
        return [[NSWorkspace sharedWorkspace] openURL:url] ? 1 : 0;
    }
}

uint64_t blurb_mac_reveal_path(const uint8_t *path, uint64_t len, uint64_t select_file) {
    @autoreleasepool {
        NSString *p = blurb_str_from_bytes(path, len);
        if (p.length == 0) return 0;
        NSURL *url = [NSURL fileURLWithPath:p];
        if (!url) return 0;
        if (select_file) {
            [[NSWorkspace sharedWorkspace] activateFileViewerSelectingURLs:@[url]];
            return 1;
        }
        return [[NSWorkspace sharedWorkspace] openURL:url] ? 1 : 0;
    }
}

uint64_t blurb_mac_open_url(const uint8_t *url, uint64_t len) {
    @autoreleasepool {
        NSString *s = blurb_str_from_bytes(url, len);
        NSURL *u = [NSURL URLWithString:s];
        if (!u) return 0;
        return [[NSWorkspace sharedWorkspace] openURL:u] ? 1 : 0;
    }
}

uint64_t blurb_mac_screen_cap_trusted(void) {
    return CGPreflightScreenCaptureAccess() ? 1 : 0;
}

uint64_t blurb_mac_ax_trusted(void) {
    return AXIsProcessTrusted() ? 1 : 0;
}

uint64_t blurb_mac_request_screen_cap(void) {
    return CGRequestScreenCaptureAccess() ? 1 : 0;
}

uint64_t blurb_mac_request_ax(void) {
    @autoreleasepool {
        NSDictionary *opts = @{ (__bridge NSString *)kAXTrustedCheckOptionPrompt: @YES };
        return AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)opts) ? 1 : 0;
    }
}

uint64_t blurb_mac_cursor_display(double *out, uint64_t cap) {
    if (!out || cap < 7) return 0;
    @autoreleasepool {
        NSPoint loc = [NSEvent mouseLocation];
        NSScreen *target = [NSScreen mainScreen];
        for (NSScreen *scr in [NSScreen screens]) {
            if (NSPointInRect(loc, scr.frame)) {
                target = scr;
                break;
            }
        }
        if (!target) {
            target = [[NSScreen screens] firstObject];
        }
        if (!target) return 0;
        NSRect f = target.frame;
        double safeTop = 0.0;
        double hasNotch = 0.0;
        if (@available(macOS 12.0, *)) {
            NSEdgeInsets ins = target.safeAreaInsets;
            safeTop = (double)ins.top;
            if (safeTop > 4.0) hasNotch = 1.0;
        }
        out[0] = (double)f.origin.x;
        out[1] = (double)f.origin.y;
        out[2] = (double)f.size.width;
        out[3] = (double)f.size.height;
        out[4] = safeTop;
        out[5] = (double)target.backingScaleFactor;
        out[6] = hasNotch;
        return 7;
    }
}

static os_unfair_lock g_update_lock = OS_UNFAIR_LOCK_INIT;
static char g_update_tag[64] = {0};
static int g_update_state = 0; // 0=idle, 1=checking, 2=ready

uint64_t blurb_mac_update_check_start(const uint8_t *repo, uint64_t len) {
    if (!repo || len == 0) return 0;
    os_unfair_lock_lock(&g_update_lock);
    if (g_update_state == 1) {
        os_unfair_lock_unlock(&g_update_lock);
        return 0;
    }
    g_update_state = 1;
    g_update_tag[0] = '\0';
    os_unfair_lock_unlock(&g_update_lock);

    @autoreleasepool {
        NSString *r = blurb_str_from_bytes(repo, len);
        NSString *urlStr = [NSString stringWithFormat:@"https://api.github.com/repos/%@/releases/latest", r];
        NSURL *url = [NSURL URLWithString:urlStr];
        if (!url) {
            os_unfair_lock_lock(&g_update_lock);
            g_update_state = 0;
            os_unfair_lock_unlock(&g_update_lock);
            return 0;
        }
        NSMutableURLRequest *req = [NSMutableURLRequest requestWithURL:url];
        [req setValue:@"Blurb-Blood" forHTTPHeaderField:@"User-Agent"];
        [req setValue:@"application/vnd.github+json" forHTTPHeaderField:@"Accept"];
        [req setTimeoutInterval:8.0];
        NSURLSessionDataTask *task = [[NSURLSession sharedSession] dataTaskWithRequest:req
            completionHandler:^(NSData *data, NSURLResponse *resp, NSError *err) {
                char found[64] = {0};
                NSInteger code = [resp isKindOfClass:[NSHTTPURLResponse class]] ? ((NSHTTPURLResponse *)resp).statusCode : 0;
                if (!err && code == 200 && data) {
                    id obj = [NSJSONSerialization JSONObjectWithData:data options:0 error:nil];
                    if ([obj isKindOfClass:[NSDictionary class]]) {
                        NSString *tag = ((NSDictionary *)obj)[@"tag_name"];
                        if ([tag isKindOfClass:[NSString class]] && tag.length > 0) {
                            const char *u = tag.UTF8String;
                            if (u) {
                                strncpy(found, u, sizeof(found) - 1);
                                found[sizeof(found) - 1] = '\0';
                            }
                        }
                    }
                }
                os_unfair_lock_lock(&g_update_lock);
                if (found[0]) {
                    strncpy(g_update_tag, found, sizeof(g_update_tag) - 1);
                    g_update_tag[sizeof(g_update_tag) - 1] = '\0';
                } else {
                    strcpy(g_update_tag, "!err");
                }
                g_update_state = 2;
                os_unfair_lock_unlock(&g_update_lock);
            }];
        [task resume];
        return 1;
    }
}

uint64_t blurb_mac_update_check_poll(uint8_t *out, uint64_t cap) {
    if (!out || cap == 0) return 0;
    uint64_t n = 0;
    os_unfair_lock_lock(&g_update_lock);
    if (g_update_state == 2) {
        g_update_state = 0;
        n = (uint64_t)strlen(g_update_tag);
        if (n > cap) n = cap;
        if (n > 0) memcpy(out, g_update_tag, (size_t)n);
        g_update_tag[0] = '\0';
    }
    os_unfair_lock_unlock(&g_update_lock);
    return n;
}
