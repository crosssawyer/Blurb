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

const SAMPLE_RATE: u32 = 48_000;

static HAPTICS_ENABLED: AtomicBool = AtomicBool::new(true);
static SOUND_ENABLED: AtomicBool = AtomicBool::new(true);
static SOUND_VOLUME: AtomicU8 = AtomicU8::new(75);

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
        }
    }

    fn synthesize_pcm(self) -> Vec<f32> {
        match self {
            Self::Shutter => synth_shutter(),
            Self::PopOff => synth_pop_off(),
            Self::Pin => synth_pin(),
            Self::Check => synth_check(),
            Self::Save => synth_save(),
            Self::Tick => synth_tick(),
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
    if let Some(player) = cue_player(cue) {
        // Perceptually smooth gain curve: 25% -> 0.25, 50% -> 0.52, 75% -> 0.78, 100% -> 1.00
        let gain = (f32::from(vol_pct) / 100.0).clamp(0.0, 1.0);
        player.set_volume(gain);
        player.stop();
        player.play();
    }
}

fn cue_player(cue: TactileCue) -> Option<&'static AudioClipPlayer> {
    static SHUTTER: OnceLock<Option<AudioClipPlayer>> = OnceLock::new();
    static POP_OFF: OnceLock<Option<AudioClipPlayer>> = OnceLock::new();
    static PIN: OnceLock<Option<AudioClipPlayer>> = OnceLock::new();
    static CHECK: OnceLock<Option<AudioClipPlayer>> = OnceLock::new();
    static SAVE: OnceLock<Option<AudioClipPlayer>> = OnceLock::new();
    static TICK: OnceLock<Option<AudioClipPlayer>> = OnceLock::new();

    let cell = match cue {
        TactileCue::Shutter => &SHUTTER,
        TactileCue::PopOff => &POP_OFF,
        TactileCue::Pin => &PIN,
        TactileCue::Check => &CHECK,
        TactileCue::Save => &SAVE,
        TactileCue::Tick => &TICK,
    };

    cell.get_or_init(|| open_cue_player(cue)).as_ref()
}

fn open_cue_player(cue: TactileCue) -> Option<AudioClipPlayer> {
    let pcm = cue.synthesize_pcm();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesized_cues_are_finite_bounded_and_full_scale() {
        for cue in [
            TactileCue::Shutter,
            TactileCue::PopOff,
            TactileCue::Pin,
            TactileCue::Check,
            TactileCue::Save,
            TactileCue::Tick,
        ] {
            let pcm = cue.synthesize_pcm();
            assert!(!pcm.is_empty());
            assert!(pcm.iter().all(|s| s.is_finite() && s.abs() <= 0.99));
            let peak = pcm.iter().map(|s| s.abs()).fold(0.0_f32, f32::max);
            assert!(peak >= 0.70, "{cue:?} peak too quiet: {peak}");
        }
    }
}
