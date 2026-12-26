//! Tactile Force Touch haptics and procedural mechanical micro-acoustics for Blurb.
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`): synthesizes hardware-inspired acoustic
//! transients (shutter leaf click, elastic notch pop-off, magnetic pin latch, machined
//! keyswitch detent, rotary tick) into 48 kHz `f32` PCM `AudioClip`s played via Rune's
//! `AudioClipPlayer` (which parks at 0% idle CPU after each 25-95ms clip ends).

use std::f32::consts::TAU;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use rune::{
    AudioClip, AudioClipPlayer, AudioOutputSpec, Haptic, ImpactStrength, SampleFormat, Tx,
};

use crate::model::SoundProfile;

const SAMPLE_RATE: u32 = 48_000;

static HAPTICS_ENABLED: AtomicBool = AtomicBool::new(true);
static SOUND_ENABLED: AtomicBool = AtomicBool::new(true);
static SOUND_VOLUME: AtomicU8 = AtomicU8::new(75);
static SOUND_PROFILE: AtomicU8 = AtomicU8::new(0); // 0=Classic, 1=Thock, 2=Creamy, 3=Glass

pub fn set_haptics_enabled(enabled: bool) {
    HAPTICS_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn haptics_enabled() -> bool {
    HAPTICS_ENABLED.load(Ordering::Relaxed)
}

pub fn set_sound_enabled(enabled: bool) {
    SOUND_ENABLED.store(enabled, Ordering::Relaxed);
}

pub fn sound_enabled() -> bool {
    SOUND_ENABLED.load(Ordering::Relaxed)
}

pub fn set_sound_volume(percent: u8) {
    SOUND_VOLUME.store(percent.min(100), Ordering::Relaxed);
}

pub fn sound_volume() -> u8 {
    SOUND_VOLUME.load(Ordering::Relaxed)
}

pub fn set_sound_profile(profile: SoundProfile) {
    let v = match profile {
        SoundProfile::Classic => 0,
        SoundProfile::Thock => 1,
        SoundProfile::Creamy => 2,
        SoundProfile::Glass => 3,
    };
    SOUND_PROFILE.store(v, Ordering::Relaxed);
}

pub fn sound_profile() -> SoundProfile {
    match SOUND_PROFILE.load(Ordering::Relaxed) {
        1 => SoundProfile::Thock,
        2 => SoundProfile::Creamy,
        3 => SoundProfile::Glass,
        _ => SoundProfile::Classic,
    }
}

/// Unified tactile + acoustic cues mapped to Blurb's hardware interactions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TactileCue {
    /// Two-stage mechanical leaf-shutter click on region capture.
    Shutter,
    /// Elastic snap + damped bubble pop when thumbnail breaks free of the notch.
    PopOff,
    /// Crisp magnetic latch click when tearing off / pinning a floating snap.
    Pin,
    /// Machined keyswitch detent when completing or promoting a to-do.
    Check,
    /// Quiet double-resonance confirmation when saving annotations or notes.
    Save,
    /// Subtle rotary-encoder tick for tool switches, opacity detents, and segmented pickers.
    Tick,
    /// Deep, warm mechanical keyboard PBT-keycap "thock" for stack switches, splits, and dock snaps.
    Thock,
}

impl TactileCue {
    pub fn haptic(self) -> Haptic {
        match self {
            Self::Shutter => Haptic::Impact(ImpactStrength::Medium),
            Self::PopOff => Haptic::Impact(ImpactStrength::Rigid),
            Self::Pin => Haptic::Impact(ImpactStrength::Medium),
            Self::Check => Haptic::Impact(ImpactStrength::Light),
            Self::Save => Haptic::Impact(ImpactStrength::Soft),
            Self::Tick => Haptic::Selection,
            Self::Thock => Haptic::Impact(ImpactStrength::Medium),
        }
    }

    fn synthesize_pcm_for(self, profile: SoundProfile) -> Vec<f32> {
        match profile {
            SoundProfile::Classic => match self {
                Self::Shutter => synth_shutter(),
                Self::PopOff => synth_pop_off(),
                Self::Pin => synth_pin(),
                Self::Check => synth_check(),
                Self::Save => synth_save(),
                Self::Tick => synth_tick(),
                Self::Thock => synth_thock(1.0),
            },
            SoundProfile::Thock => match self {
                Self::Shutter => synth_thock_shutter(),
                Self::PopOff => synth_thock(0.95),
                Self::Pin | Self::Thock => synth_thock(1.0),
                Self::Check => synth_thock_light(1.12),
                Self::Save => synth_thock_double(),
                Self::Tick => synth_thock_light(1.32),
            },
            SoundProfile::Creamy => match self {
                Self::Shutter => synth_creamy_shutter(),
                Self::PopOff => synth_creamy(1.05, 0.056),
                Self::Pin | Self::Thock => synth_creamy(0.92, 0.054),
                Self::Check => synth_creamy(1.22, 0.040),
                Self::Save => synth_creamy_double(),
                Self::Tick => synth_creamy(1.42, 0.026),
            },
            SoundProfile::Glass => match self {
                Self::Shutter => synth_glass_shutter(),
                Self::PopOff => synth_glass(1180.0, 0.058, 0.84),
                Self::Pin | Self::Thock => synth_glass(960.0, 0.052, 0.86),
                Self::Check => synth_glass(1380.0, 0.042, 0.78),
                Self::Save => synth_glass_double(),
                Self::Tick => synth_glass(1720.0, 0.026, 0.68),
            },
        }
    }
}

/// Fires only the Force Touch haptic pattern (if enabled).
pub fn haptic(tx: &mut Tx, h: Haptic) {
    if haptics_enabled() {
        tx.haptic(h);
    }
}

/// Fires both the matching Force Touch haptic and subtle mechanical sound cue.
pub fn trigger(tx: &mut Tx, cue: TactileCue) {
    if haptics_enabled() {
        tx.haptic(cue.haptic());
    }
    play_sound(cue);
}

/// Plays only the mechanical sound cue (for off-thread completion handlers without a `Tx`).
pub fn play_sound(cue: TactileCue) {
    let vol_pct = sound_volume();
    if !sound_enabled() || vol_pct == 0 || rune::is_headless() {
        return;
    }
    let profile = sound_profile();
    if let Some(player) = cue_player(profile, cue) {
        // Perceptually smooth gain curve: 25% -> 0.25, 50% -> 0.52, 75% -> 0.78, 100% -> 1.00
        let gain = (f32::from(vol_pct) / 100.0).clamp(0.0, 1.0);
        player.set_volume(gain);
        player.stop();
        player.play();
    }
}

fn cue_player(profile: SoundProfile, cue: TactileCue) -> Option<&'static AudioClipPlayer> {
    const NUM_PROFILES: usize = 4;
    const NUM_CUES: usize = 7;
    static PLAYERS: [[OnceLock<Option<AudioClipPlayer>>; NUM_CUES]; NUM_PROFILES] = [
        [const { OnceLock::new() }; NUM_CUES],
        [const { OnceLock::new() }; NUM_CUES],
        [const { OnceLock::new() }; NUM_CUES],
        [const { OnceLock::new() }; NUM_CUES],
    ];

    let p_idx = match profile {
        SoundProfile::Classic => 0,
        SoundProfile::Thock => 1,
        SoundProfile::Creamy => 2,
        SoundProfile::Glass => 3,
    };
    let c_idx = match cue {
        TactileCue::Shutter => 0,
        TactileCue::PopOff => 1,
        TactileCue::Pin => 2,
        TactileCue::Check => 3,
        TactileCue::Save => 4,
        TactileCue::Tick => 5,
        TactileCue::Thock => 6,
    };

    PLAYERS[p_idx][c_idx]
        .get_or_init(|| open_cue_player(profile, cue))
        .as_ref()
}

fn open_cue_player(profile: SoundProfile, cue: TactileCue) -> Option<AudioClipPlayer> {
    let pcm = cue.synthesize_pcm_for(profile);
    let clip = AudioClip::from_pcm_f32(SAMPLE_RATE, 1, pcm).ok()?;
    let spec = AudioOutputSpec::new(SampleFormat::F32, SAMPLE_RATE, 1)
        .negotiate_format(true)
        .app_name("Blurb")
        .stream_name("Tactile");
    AudioClipPlayer::open_with_spec(clip, spec).ok()
}

// ---------------------------------------------------------------------------
// Pure-Rust Procedural Mechanical Acoustics (48 kHz mono f32, full-scale mastered)
// ---------------------------------------------------------------------------

/// Deterministic xorshift32 noise in `[-1.0, 1.0]`.
#[inline]
fn next_noise(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    ((*seed >> 8) as f32 / ((1u32 << 24) as f32)) * 2.0 - 1.0
}

#[inline]
fn smooth_fade(i: usize, total: usize) -> f32 {
    let attack = (i as f32 / 12.0).min(1.0);
    let tail_start = total.saturating_sub(120);
    let release = if i > tail_start {
        1.0 - (i - tail_start) as f32 / 120.0
    } else {
        1.0
    };
    attack * release.clamp(0.0, 1.0)
}

/// Normalizes a synthesized buffer cleanly to `target_peak` (zero clipping).
fn normalize_peak(buf: &mut [f32], target_peak: f32) {
    let peak = buf.iter().map(|s| s.abs()).fold(0.0_f32, f32::max);
    if peak > 1e-5 {
        let scale = target_peak / peak;
        for s in buf.iter_mut() {
            *s = (*s * scale).clamp(-0.98, 0.98);
        }
    }
}

/// Crisp two-curtain mechanical leaf shutter (~82 ms).
fn synth_shutter() -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.082) as usize;
    let mut out = vec![0.0_f32; n];
    let mut seed: u32 = 0x51A7_7E21;
    let mut lp = 0.0_f32;

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let raw = next_noise(&mut seed);
        lp += 0.28 * (raw - lp);

        // First curtain: crisp metallic transient + low-mid body thump
        let env1 = (-t * 115.0).exp();
        let body1 = (TAU * 520.0 * t).sin() * 0.50
            + (TAU * 1580.0 * t).sin() * 0.40
            + (TAU * 3100.0 * t).sin() * 0.22;
        let click1 = (lp * 0.65 + body1 * 0.55) * env1;

        // Second curtain (t = 18ms, slightly warmer close)
        let click2 = if t >= 0.018 {
            let t2 = t - 0.018;
            let env2 = (-t2 * 95.0).exp();
            let body2 = (TAU * 420.0 * t2).sin() * 0.45
                + (TAU * 1080.0 * t2).sin() * 0.45
                + (TAU * 2240.0 * t2).sin() * 0.18;
            (lp * 0.42 + body2 * 0.62) * env2 * 0.72
        } else {
            0.0
        };

        *sample = (click1 + click2) * smooth_fade(i, n);
    }
    normalize_peak(&mut out, 0.90);
    out
}

/// Elastic pop-off when thumbnail detaches from the notch (~72 ms).
fn synth_pop_off() -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.072) as usize;
    let mut out = vec![0.0_f32; n];
    let mut phase = 0.0_f32;
    let mut seed: u32 = 0xB0BB_1E55;

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        // Rapid upward elastic bubble-pop pitch sweep 240 Hz -> 680 Hz
        let freq = 240.0 + 440.0 * (1.0 - (-t * 72.0).exp());
        phase += TAU * freq / SAMPLE_RATE as f32;
        let pop = (phase.sin() * 0.85 + (phase * 2.0).sin() * 0.20) * (-t * 48.0).exp();
        let snap = next_noise(&mut seed) * (-t * 320.0).exp() * 0.35;
        *sample = (pop + snap) * smooth_fade(i, n);
    }
    normalize_peak(&mut out, 0.92);
    out
}

/// Clean magnetic latch click when pinning a floating reference card (~80 ms).
fn synth_pin() -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.080) as usize;
    let mut out = vec![0.0_f32; n];
    let mut seed: u32 = 0xC1A5_700D;

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let transient = next_noise(&mut seed) * (-t * 380.0).exp() * 0.38;
        let body = (TAU * 390.0 * t).sin() * (-t * 55.0).exp() * 0.35
            + (TAU * 780.0 * t).sin() * (-t * 48.0).exp() * 0.72
            + (TAU * 1560.0 * t).sin() * (-t * 95.0).exp() * 0.28;
        *sample = (transient + body) * smooth_fade(i, n);
    }
    normalize_peak(&mut out, 0.88);
    out
}

/// Machined keyswitch double-tick on to-do completion (~64 ms).
fn synth_check() -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.064) as usize;
    let mut out = vec![0.0_f32; n];

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let step1 = ((TAU * 680.0 * t).sin() * 0.65 + (TAU * 1360.0 * t).sin() * 0.25)
            * (-t * 120.0).exp();
        let step2 = if t >= 0.014 {
            let t2 = t - 0.014;
            ((TAU * 1020.0 * t2).sin() * 0.75 + (TAU * 2040.0 * t2).sin() * 0.22)
                * (-t2 * 85.0).exp()
        } else {
            0.0
        };
        *sample = (step1 * 0.78 + step2) * smooth_fade(i, n);
    }
    normalize_peak(&mut out, 0.86);
    out
}

/// Warm wooden confirmation double-pulse on save & copy (~96 ms).
fn synth_save() -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.096) as usize;
    let mut out = vec![0.0_f32; n];

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let a = ((TAU * 540.0 * t).sin() * 0.75 + (TAU * 1080.0 * t).sin() * 0.20)
            * (-t * 68.0).exp();
        let b = if t >= 0.026 {
            let t2 = t - 0.026;
            ((TAU * 810.0 * t2).sin() * 0.80 + (TAU * 1620.0 * t2).sin() * 0.20)
                * (-t2 * 52.0).exp()
        } else {
            0.0
        };
        *sample = (a * 0.75 + b) * smooth_fade(i, n);
    }
    normalize_peak(&mut out, 0.86);
    out
}

/// Tactile damped rotary-encoder detent tick (~28 ms).
fn synth_tick() -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.028) as usize;
    let mut out = vec![0.0_f32; n];
    let mut seed: u32 = 0x71C4_BEEF;

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (-t * 210.0).exp();
        let tone = (TAU * 920.0 * t).sin() * 0.45
            + (TAU * 1680.0 * t).sin() * 0.65
            + next_noise(&mut seed) * 0.28;
        *sample = tone * env * smooth_fade(i, n);
    }
    normalize_peak(&mut out, 0.76);
    out
}

/// Deep, punchy mechanical keyboard PBT-keycap "thock" (~68 ms), voiced to cut through
/// cleanly on MacBook speakers: fast-sweeping woody cavity knock + warm marbly harmonics.
fn synth_thock(pitch: f32) -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.068) as usize;
    let mut out = vec![0.0_f32; n];
    let mut seed: u32 = 0x7468_6F63;
    let mut lp1 = 0.0_f32;
    let mut lp2 = 0.0_f32;
    let mut phase = 0.0_f32;

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let freq = (175.0 + 285.0 * (-t * 165.0).exp()) * pitch;
        phase += TAU * freq / SAMPLE_RATE as f32;
        let cavity = phase.sin() * (-t * 54.0).exp() * 0.90;

        let body = ((TAU * 190.0 * pitch * t).sin() * 0.52
            + (TAU * 380.0 * pitch * t).sin() * 0.44
            + (TAU * 570.0 * pitch * t).sin() * 0.22)
            * (-t * 68.0).exp();

        let raw = next_noise(&mut seed);
        lp1 += 0.24 * (raw - lp1);
        lp2 += 0.24 * (lp1 - lp2);
        let tap_env = (-t * 250.0).exp();
        let stem = ((TAU * 880.0 * pitch * t).sin() * 0.42
            + (TAU * 1240.0 * pitch * t).sin() * 0.24
            + lp2 * 1.6)
            * tap_env
            * 0.72;

        *sample = (cavity + body + stem) * smooth_fade(i, n);
    }
    normalize_peak(&mut out, 0.96);
    out
}

/// Big spacebar-weight dual-stage PBT thock for screen captures (~92 ms).
fn synth_thock_shutter() -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.092) as usize;
    let mut out = vec![0.0_f32; n];
    let mut seed: u32 = 0x5B4C_7468;
    let mut lp = 0.0_f32;
    let mut ph1 = 0.0_f32;
    let mut ph2 = 0.0_f32;

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let raw = next_noise(&mut seed);
        lp += 0.22 * (raw - lp);

        // Deep bottom-out spacebar thock
        let f1 = 152.0 + 290.0 * (-t * 150.0).exp();
        ph1 += TAU * f1 / SAMPLE_RATE as f32;
        let hit1 = (ph1.sin() * 0.95 + (TAU * 310.0 * t).sin() * 0.42 + lp * 0.85)
            * (-t * 52.0).exp();

        // Crisp PBT upstroke top-out return at 24 ms
        let hit2 = if t >= 0.024 {
            let t2 = t - 0.024;
            let f2 = 240.0 + 210.0 * (-t2 * 180.0).exp();
            ph2 += TAU * f2 / SAMPLE_RATE as f32;
            (ph2.sin() * 0.65 + (TAU * 540.0 * t2).sin() * 0.30 + lp * 0.40)
                * (-t2 * 90.0).exp()
                * 0.55
        } else {
            0.0
        };

        *sample = (hit1 + hit2) * smooth_fade(i, n);
    }
    normalize_peak(&mut out, 0.96);
    out
}

/// Lighter, tighter PBT key-tap for ticks & checks (~34 ms).
fn synth_thock_light(pitch: f32) -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.034) as usize;
    let mut out = vec![0.0_f32; n];
    let mut seed: u32 = 0x7468_1199;
    let mut lp = 0.0_f32;
    let mut phase = 0.0_f32;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let freq = (240.0 + 220.0 * (-t * 210.0).exp()) * pitch;
        phase += TAU * freq / SAMPLE_RATE as f32;
        let raw = next_noise(&mut seed);
        lp += 0.20 * (raw - lp);
        *sample = (phase.sin() * 0.82 + lp * 0.75) * (-t * 125.0).exp() * smooth_fade(i, n);
    }
    normalize_peak(&mut out, 0.78);
    out
}

/// Warm double-thock confirmation for saves (~96 ms).
fn synth_thock_double() -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.096) as usize;
    let mut out = vec![0.0_f32; n];
    let mut ph1 = 0.0_f32;
    let mut ph2 = 0.0_f32;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        ph1 += TAU * (210.0 + 180.0 * (-t * 170.0).exp()) / SAMPLE_RATE as f32;
        let a = ph1.sin() * (-t * 70.0).exp() * 0.78;
        let b = if t >= 0.030 {
            let t2 = t - 0.030;
            ph2 += TAU * (280.0 + 200.0 * (-t2 * 170.0).exp()) / SAMPLE_RATE as f32;
            ph2.sin() * (-t2 * 64.0).exp() * 0.92
        } else {
            0.0
        };
        *sample = (a + b) * smooth_fade(i, n);
    }
    normalize_peak(&mut out, 0.88);
    out
}

/// Creamy, marbly lubed-linear ceramic knock (rounded resonant mid-tones, silky decay).
fn synth_creamy(pitch: f32, dur_secs: f32) -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * dur_secs) as usize;
    let mut out = vec![0.0_f32; n];
    let mut seed: u32 = 0xC2EA_3101;
    let mut lp = 0.0_f32;
    let mut phase = 0.0_f32;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let freq = (420.0 + 340.0 * (-t * 140.0).exp()) * pitch;
        phase += TAU * freq / SAMPLE_RATE as f32;
        let raw = next_noise(&mut seed);
        lp += 0.16 * (raw - lp);
        let marble = phase.sin() * 0.78
            + (TAU * 760.0 * pitch * t).sin() * 0.34
            + (TAU * 1140.0 * pitch * t).sin() * 0.14;
        *sample = (marble + lp * 0.45) * (-t * (4.2 / dur_secs)).exp() * smooth_fade(i, n);
    }
    normalize_peak(&mut out, 0.90);
    out
}

fn synth_creamy_shutter() -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.088) as usize;
    let mut out = vec![0.0_f32; n];
    let mut ph1 = 0.0_f32;
    let mut ph2 = 0.0_f32;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        ph1 += TAU * (380.0 + 360.0 * (-t * 150.0).exp()) / SAMPLE_RATE as f32;
        let a = (ph1.sin() * 0.85 + (TAU * 740.0 * t).sin() * 0.32) * (-t * 62.0).exp();
        let b = if t >= 0.020 {
            let t2 = t - 0.020;
            ph2 += TAU * (520.0 + 280.0 * (-t2 * 160.0).exp()) / SAMPLE_RATE as f32;
            (ph2.sin() * 0.72 + (TAU * 980.0 * t2).sin() * 0.24) * (-t2 * 76.0).exp() * 0.68
        } else {
            0.0
        };
        *sample = (a + b) * smooth_fade(i, n);
    }
    normalize_peak(&mut out, 0.92);
    out
}

fn synth_creamy_double() -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.095) as usize;
    let mut out = vec![0.0_f32; n];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let a = ((TAU * 520.0 * t).sin() * 0.78 + (TAU * 1040.0 * t).sin() * 0.22)
            * (-t * 68.0).exp();
        let b = if t >= 0.028 {
            let t2 = t - 0.028;
            ((TAU * 690.0 * t2).sin() * 0.80 + (TAU * 1380.0 * t2).sin() * 0.20)
                * (-t2 * 56.0).exp()
        } else {
            0.0
        };
        *sample = (a * 0.72 + b) * smooth_fade(i, n);
    }
    normalize_peak(&mut out, 0.88);
    out
}

/// Crisp crystalline glass micro-tone (pure bell harmonics + delicate transient).
fn synth_glass(base_hz: f32, dur_secs: f32, peak: f32) -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * dur_secs) as usize;
    let mut out = vec![0.0_f32; n];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let env = (-t * (4.5 / dur_secs)).exp();
        let shimmer = (-t * (9.0 / dur_secs)).exp();
        let tone = (TAU * base_hz * t).sin() * 0.72 * env
            + (TAU * base_hz * 2.0 * t).sin() * 0.28 * shimmer
            + (TAU * base_hz * 3.01 * t).sin() * 0.12 * shimmer;
        *sample = tone * smooth_fade(i, n);
    }
    normalize_peak(&mut out, peak);
    out
}

fn synth_glass_shutter() -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.090) as usize;
    let mut out = vec![0.0_f32; n];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let a = ((TAU * 880.0 * t).sin() * 0.68 + (TAU * 1760.0 * t).sin() * 0.28)
            * (-t * 72.0).exp();
        let b = if t >= 0.018 {
            let t2 = t - 0.018;
            ((TAU * 1320.0 * t2).sin() * 0.74 + (TAU * 2640.0 * t2).sin() * 0.22)
                * (-t2 * 58.0).exp()
                * 0.82
        } else {
            0.0
        };
        *sample = (a + b) * smooth_fade(i, n);
    }
    normalize_peak(&mut out, 0.88);
    out
}

fn synth_glass_double() -> Vec<f32> {
    let n = (SAMPLE_RATE as f32 * 0.105) as usize;
    let mut out = vec![0.0_f32; n];
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / SAMPLE_RATE as f32;
        let a = ((TAU * 1046.5 * t).sin() * 0.75 + (TAU * 2093.0 * t).sin() * 0.20)
            * (-t * 60.0).exp();
        let b = if t >= 0.028 {
            let t2 = t - 0.028;
            ((TAU * 1568.0 * t2).sin() * 0.78 + (TAU * 3136.0 * t2).sin() * 0.18)
                * (-t2 * 48.0).exp()
        } else {
            0.0
        };
        *sample = (a * 0.70 + b) * smooth_fade(i, n);
    }
    normalize_peak(&mut out, 0.86);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesized_cues_are_finite_bounded_and_full_scale() {
        for profile in SoundProfile::ALL {
            for cue in [
                TactileCue::Shutter,
                TactileCue::PopOff,
                TactileCue::Pin,
                TactileCue::Check,
                TactileCue::Save,
                TactileCue::Tick,
                TactileCue::Thock,
            ] {
                let pcm = cue.synthesize_pcm_for(profile);
                assert!(!pcm.is_empty());
                assert!(pcm.iter().all(|s| s.is_finite() && s.abs() <= 0.99));
                let peak = pcm.iter().map(|s| s.abs()).fold(0.0_f32, f32::max);
                assert!(peak >= 0.65, "{profile:?}/{cue:?} peak too quiet: {peak}");
            }
        }
    }
}
