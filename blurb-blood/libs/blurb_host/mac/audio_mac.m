#import <AVFoundation/AVFoundation.h>
#import <Foundation/Foundation.h>
#include <string.h>
#include "blurb_host.h"

static AVAudioEngine *g_engine = nil;
static AVAudioPlayerNode *g_player = nil;
static AVAudioFormat *g_format = nil;
static dispatch_queue_t g_audio_q = nil;

static void blurb_audio_ensure_init(double sample_rate) {
    if (!g_audio_q) {
        g_audio_q = dispatch_queue_create("com.blurb.blood.audio", DISPATCH_QUEUE_SERIAL);
    }
    if (!g_engine) {
        g_engine = [[AVAudioEngine alloc] init];
        g_player = [[AVAudioPlayerNode alloc] init];
        g_format = [[AVAudioFormat alloc] initStandardFormatWithSampleRate:sample_rate channels:1];
        [g_engine attachNode:g_player];
        [g_engine connect:g_player to:g_engine.mainMixerNode format:g_format];
    }
}

uint64_t blurb_mac_play_pcm_f32(const float *pcm, uint64_t n_frames, uint64_t sample_rate) {
    if (!pcm || n_frames == 0 || sample_rate == 0) return 0;
    if (n_frames > 480000) n_frames = 480000; // cap at 10s safety
    double sr = (double)sample_rate;
    NSData *copy = [NSData dataWithBytes:pcm length:(NSUInteger)(n_frames * sizeof(float))];
    if (!g_audio_q) {
        g_audio_q = dispatch_queue_create("com.blurb.blood.audio", DISPATCH_QUEUE_SERIAL);
    }
    dispatch_async(g_audio_q, ^{
        @autoreleasepool {
            blurb_audio_ensure_init(sr);
            if (!g_engine.isRunning) {
                NSError *err = nil;
                if (![g_engine startAndReturnError:&err]) {
                    return;
                }
            }
            AVAudioFormat *fmt = [[AVAudioFormat alloc] initStandardFormatWithSampleRate:sr channels:1];
            AVAudioPCMBuffer *buf = [[AVAudioPCMBuffer alloc] initWithPCMFormat:fmt
                                                                  frameCapacity:(AVAudioFrameCount)n_frames];
            if (!buf) return;
            buf.frameLength = (AVAudioFrameCount)n_frames;
            float *dst = buf.floatChannelData[0];
            memcpy(dst, copy.bytes, (size_t)(n_frames * sizeof(float)));
            [g_player scheduleBuffer:buf completionHandler:nil];
            if (!g_player.isPlaying) {
                [g_player play];
            }
        }
    });
    return 1;
}
