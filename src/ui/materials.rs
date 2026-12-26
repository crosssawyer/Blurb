//! Shared GPU WGSL live surface finishes (`HudFinish`) for Blurb's Capture pill,
//! Notch / Floating HUD housing, and Settings Appearance previews.
//!
//! All shaders are pure analytic WGSL (zero texture fetches, <0.05 ms on Apple Silicon GPU)
//! and prewarmed asynchronously at boot via `App::prewarm_shaders` so overlays stay instant.

use std::sync::OnceLock;

use rune::{Color, El, ElementShader, Live, ShaderSpec, el};

use crate::model::HudFinish;

/// Real Titanium / Inconel Afterburner on dark brushed metal:
/// - Machined dark brushed-titanium housing with subtle nozzle-petal seam geometry
/// - Permanent concentric heat-temper oxidation markings burned into the metal around the
///   anchored central exhaust throat (gunmetal -> sapphire cobalt -> royal violet -> copper bronze -> straw gold)
/// - Anchored supersonic afterburner plume (ZERO cursor teleporting): standing feathered Mach
///   compression pulses, chemiluminescent blue-violet outer burn, and rising thermal shimmer
/// - Smoothly damped viewing-angle anisotropic reflection tilting gently across the brushed
///   titanium & iridescent heat-temper bands as you move your pointer
/// Uniform slots:
/// - `rune_param(0u)`, `rune_param(1u)`: pointer x, y (logical px)
/// - `rune_param(2u)`: display/surface width (logical px; <= 1.0 falls back to auto-sweep)
/// - `rune_param(3u)`: `intensity` multiplier (`1.0` pill, `0.95` notch, `0.52` dragging)
/// - `rune_param(4u)`: `animated` (`1.0` live motion, `0.0` static preview swatch)
/// - `rune_param(5u)`: `arrive_pulse` (`0.0` steady state, `1.0 -> 0.0` arrival ignition flare)
const TITANIUM_AFTERBURNER_WGSL: &str = r#"
fn hash11(p: f32) -> f32 {
    return fract(sin(p * 127.1 + 311.7) * 43758.5453123);
}

fn brushed_titanium_grain(px: vec2<f32>) -> f32 {
    let row_id = floor(px.y);
    let streak_a = hash11(row_id) - 0.5;
    let streak_b = hash11(row_id * 0.5 + 19.3) - 0.5;
    let micro = sin(px.x * 0.11 + row_id * 3.7) * 0.16
        + cos(px.x * 0.27 - row_id * 7.3) * 0.10;
    return streak_a * 0.52 + streak_b * 0.28 + micro;
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let uv = clamp(in.uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let px = uv * max(u_rune.pixel_size, vec2<f32>(1.0));
    let anim = clamp(rune_param(4u), 0.0, 1.0);
    let t = u_rune.time * anim + 1.45;
    let disp_w = rune_param(2u);
    let has_ptr = disp_w > 1.0;
    let cursor_nx = select(0.50, clamp(rune_param(0u) / disp_w, 0.0, 1.0), has_ptr);
    let k = clamp(rune_param(3u), 0.25, 1.4);
    let arrive = clamp(rune_param(5u), 0.0, 1.0);

    // 1. Dark brushed aerospace titanium substrate + subtle machined petal micro-grooves
    let grain = brushed_titanium_grain(px);
    var base = mix(vec3<f32>(0.072, 0.078, 0.096), vec3<f32>(0.030, 0.033, 0.043), uv.y);
    base += vec3<f32>(0.022, 0.024, 0.028) * grain;

    // Very subtle radial/vertical machined titanium nozzle-petal seam lines (hardware feel)
    let cx_centered = uv.x - 0.5;
    let petal_phase = fract(cx_centered * 9.0 + 0.5);
    let seam = exp(-pow((petal_phase - 0.5) * 42.0, 2.0)) * smoothstep(0.18, 0.92, uv.y);
    base *= 1.0 - seam * 0.18;

    // 2. Permanent concentric titanium heat-temper oxidation markings radiating from bottom center
    //    (real metallurgical temper sequence: cobalt blue -> royal violet -> copper bronze -> straw)
    let bottom_d = max(1.0 - uv.y, 0.0);
    // Subtle thermal convection distortion rising ONLY through the hot zone
    let heat_wave = sin(uv.x * 14.0 - t * 2.4 + cos(uv.y * 10.0 + t * 3.2) * 0.7) * 0.014 * anim;
    let r_heat = length(vec2<f32>(cx_centered * 1.48, bottom_d * 0.94)) + heat_wave * smoothstep(0.25, 0.95, uv.y);

    let mark_cobalt = exp(-pow((r_heat - 0.54) / 0.135, 2.0));
    let mark_violet = exp(-pow((r_heat - 0.39) / 0.110, 2.0));
    let mark_bronze = exp(-pow((r_heat - 0.25) / 0.095, 2.0));
    let mark_straw  = exp(-pow((r_heat - 0.14) / 0.080, 2.0));

    // Iridescent viewing-angle sheen (smoothly tilted by cursor, NEVER teleports the burn!)
    let view_tilt = (cursor_nx - 0.5) * 0.32 + 0.14 * sin(t * 0.62);
    let spec_x = 0.50 + view_tilt;
    let sdx = (uv.x - spec_x) - (uv.y - 0.5) * 0.14;
    let metal_spec = exp(-sdx * sdx * 11.5) * (0.86 + 0.38 * grain);

    // Thin-film oxide markings brighten like real blued titanium when light catches the brushed grain
    let oxide_catch = 0.72 + 0.52 * metal_spec;
    let temper_marks = (vec3<f32>(0.14, 0.32, 0.78) * mark_cobalt * 0.42
        + vec3<f32>(0.48, 0.18, 0.74) * mark_violet * 0.44
        + vec3<f32>(0.80, 0.40, 0.16) * mark_bronze * 0.46
        + vec3<f32>(0.96, 0.78, 0.46) * mark_straw  * 0.36) * oxide_catch;

    // 3. Anchored real supersonic afterburner plume (centered, pulsing in place — never teleports!)
    let ignite = 1.0 + arrive * 0.95;
    let thrust_breathe = (0.84 + 0.16 * sin(t * 2.1) + 0.06 * sin(t * 5.7)) * ignite;
    let turbine_hum = 0.92 + 0.08 * sin(t * 13.5) * cos(t * 8.3);

    // Outward ignition shock-ring sweeping from center across the titanium on screenshot arrival
    let ring_r = (1.0 - arrive) * 0.92;
    let ring_wave = exp(-pow((r_heat - ring_r) * 11.0, 2.0)) * arrive * (1.0 - arrive * 0.22);

    // Outward travelling supersonic exhaust shimmer radiating cleanly from the anchored throat
    let axial_wave = 0.78 + 0.22 * sin(r_heat * 26.0 - t * 6.2);
    let plasma_outer = exp(-r_heat * 3.8) * thrust_breathe * axial_wave;
    let plasma_blue = exp(-bottom_d * 3.6) * exp(-cx_centered * cx_centered * 11.5) * thrust_breathe;

    // 3 subtle anchored standing Mach compression nodes symmetrically aligned along the throat
    let m0 = exp(-bottom_d * 10.5) * exp(-cx_centered * cx_centered * 64.0) * (0.82 + 0.18 * sin(t * 4.4)) * ignite;
    let m1 = exp(-bottom_d * 8.2) * (
        exp(-pow(cx_centered - 0.095, 2.0) * 85.0) + exp(-pow(cx_centered + 0.095, 2.0) * 85.0)
    ) * (0.76 + 0.24 * sin(t * 4.4 - 1.3)) * ignite;

    // Incandescent nozzle lip glow
    let throat_hot = exp(-bottom_d * 19.0) * exp(-cx_centered * cx_centered * 28.0) * ignite;
    let throat_amber = exp(-bottom_d * 10.5) * exp(-cx_centered * cx_centered * 14.0) * ignite;

    let afterburn = (vec3<f32>(0.34, 0.56, 1.00) * (plasma_outer * 0.36 + plasma_blue * 0.42 + ring_wave * 0.88)
        + vec3<f32>(0.48, 0.24, 0.82) * plasma_outer * 0.20
        + vec3<f32>(1.00, 0.96, 0.90) * (m0 * 0.52 + throat_hot * 0.78 + ring_wave * 0.65)
        + vec3<f32>(1.00, 0.62, 0.26) * (m1 * 0.30 + throat_amber * 0.42)) * turbine_hum;

    // Brushed titanium grain reflects both overhead specular light and the afterburner glow below
    let grain_catch = 1.0 + grain * (0.26 + 0.36 * smoothstep(0.22, 1.0, uv.y));
    var rgb = base
        + vec3<f32>(0.16, 0.18, 0.22) * metal_spec * k
        + (temper_marks + afterburn) * grain_catch * k;

    // Crisp machined top bevel specular edge
    let top_bevel = exp(-uv.y * 16.0) * (0.095 + 0.06 * metal_spec);
    rgb += vec3<f32>(0.84, 0.88, 0.96) * top_bevel;

    let alpha = clamp(0.93 + (throat_hot * 0.05 + plasma_blue * 0.03) * k, 0.0, 0.99);
    return rune_from_srgb(vec4<f32>(rgb, alpha));
}
"#;

/// Dark PVD brushed obsidian metal catching a gliding liquid pearl-white bottom caustic
/// and a silky sweeping anisotropic brushed-chrome specular reflection.
const METALLIC_CAUSTIC_WGSL: &str = r#"
fn hash11(p: f32) -> f32 {
    return fract(sin(p * 127.1 + 311.7) * 43758.5453123);
}

fn brushed_pvd_grain(px: vec2<f32>) -> f32 {
    let row_id = floor(px.y);
    let streak_a = hash11(row_id) - 0.5;
    let streak_b = hash11(row_id * 0.5 + 31.7) - 0.5;
    let micro = sin(px.x * 0.10 + row_id * 4.1) * 0.16
        + cos(px.x * 0.25 - row_id * 6.9) * 0.10;
    return streak_a * 0.50 + streak_b * 0.26 + micro;
}

@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let uv = clamp(in.uv, vec2<f32>(0.0), vec2<f32>(1.0));
    let px = uv * max(u_rune.pixel_size, vec2<f32>(1.0));
    let anim = clamp(rune_param(4u), 0.0, 1.0);
    let t = u_rune.time * anim + 1.25;
    let disp_w = rune_param(2u);
    let has_ptr = disp_w > 1.0;
    let cursor_nx = select(0.50, clamp(rune_param(0u) / disp_w, 0.0, 1.0), has_ptr);
    let k = clamp(rune_param(3u), 0.25, 1.4);
    let arrive = clamp(rune_param(5u), 0.0, 1.0);

    // 1. Dark PVD brushed titanium / smoked steel interior
    let grain = brushed_pvd_grain(px);
    var base = mix(vec3<f32>(0.074, 0.080, 0.100), vec3<f32>(0.028, 0.031, 0.042), uv.y);
    base += vec3<f32>(0.022, 0.024, 0.030) * grain;

    // 2. Silky sweeping diagonal brushed-chrome reflection across the PVD surface
    let auto_spec = 0.50 + 0.26 * sin(t * 0.72 + 0.6) + 0.07 * cos(t * 1.35);
    let spec_x = select(auto_spec, mix(auto_spec, cursor_nx, 0.55), has_ptr);
    let sdx = (uv.x - spec_x) - (uv.y - 0.5) * 0.16;
    let metal_spec = exp(-sdx * sdx * 10.0) * (0.85 + 0.38 * grain);
    base += vec3<f32>(0.19, 0.21, 0.27) * metal_spec * k;

    // 3. Gliding liquid pearl-white caustic pooling along the lower rim + dual fluid waves
    let auto_fx = 0.50 + 0.22 * sin(t * 0.88) + 0.07 * cos(t * 1.62);
    let fx = select(auto_fx, mix(auto_fx, cursor_nx, 0.52), has_ptr);
    let fx2 = 0.50 - 0.20 * sin(t * 0.64 + 1.1);
    let bottom_d = max(1.0 - uv.y, 0.0);
    let dx = uv.x - fx;
    let dx2 = uv.x - fx2;

    let ripple = 0.78 + 0.22 * sin(uv.x * 9.5 - t * 2.1 + cos(uv.y * 5.0 + t * 1.3) * 0.6);
    let wash = exp(-bottom_d * 3.1) * exp(-dx * dx * 5.8) * ripple;
    let counter_wash = exp(-bottom_d * 4.2) * exp(-dx2 * dx2 * 7.5) * (0.82 + 0.18 * cos(uv.x * 11.0 + t * 1.8));
    let flank_l = exp(-bottom_d * 4.8) * exp(-pow(dx + 0.14, 2.0) * 14.0);
    let flank_r = exp(-bottom_d * 4.8) * exp(-pow(dx - 0.14, 2.0) * 14.0);
    let crest = exp(-bottom_d * 11.5) * exp(-dx * dx * 18.0) * (0.88 + 0.12 * ripple);
    let hot_lip = exp(-bottom_d * 19.5) * exp(-dx * dx * 40.0);

    // Outward pearl-silver caustic arrival wave expanding across the PVD metal on screenshot capture
    let arrive_r = (1.0 - arrive) * 0.78;
    let arrive_d = abs(abs(uv.x - 0.5) - arrive_r);
    let arrive_wave = exp(-arrive_d * arrive_d * 65.0) * arrive * (0.75 + 0.25 * smoothstep(0.15, 1.0, uv.y));
    let boost = 1.0 + arrive * 0.85;

    let caustic = (vec3<f32>(0.50, 0.60, 0.88) * wash * 0.48
        + vec3<f32>(0.42, 0.54, 0.82) * counter_wash * 0.28
        + vec3<f32>(0.42, 0.82, 0.92) * flank_l * 0.26
        + vec3<f32>(0.70, 0.50, 0.90) * flank_r * 0.24
        + vec3<f32>(0.90, 0.94, 1.00) * crest * 0.80
        + vec3<f32>(1.00, 1.00, 1.00) * hot_lip * 0.66) * boost
        + vec3<f32>(0.92, 0.96, 1.00) * arrive_wave * 0.95;

    // Brushed grain visibly catches the upward caustic reflection
    let grain_catch = 1.0 + grain * (0.26 + 0.38 * smoothstep(0.28, 1.0, uv.y));
    var rgb = base + caustic * grain_catch * k;

    // Crisp top chamfer specular highlight
    let top_bevel = exp(-uv.y * 16.0) * (0.10 + 0.07 * metal_spec);
    rgb += vec3<f32>(0.86, 0.90, 0.98) * top_bevel;

    let alpha = clamp(0.90 + (crest * 0.08 + wash * 0.04) * k, 0.0, 0.99);
    return rune_from_srgb(vec4<f32>(rgb, alpha));
}
"#;

pub fn afterburner_shader_spec() -> &'static ShaderSpec {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    SPEC.get_or_init(|| ShaderSpec::new(TITANIUM_AFTERBURNER_WGSL))
}

pub fn metallic_caustic_shader_spec() -> &'static ShaderSpec {
    static SPEC: OnceLock<ShaderSpec> = OnceLock::new();
    SPEC.get_or_init(|| ShaderSpec::new(METALLIC_CAUSTIC_WGSL))
}

/// Returns all live material shaders for async off-thread Metal prewarming at boot.
pub fn material_prewarm_shaders() -> [ShaderSpec; 2] {
    [
        afterburner_shader_spec().clone(),
        metallic_caustic_shader_spec().clone(),
    ]
}

/// Builds a pinned GPU material layer for a housing (Capture pill, MacBook Notch, Floating HUD,
/// or static Settings swatch). Returns `None` for `HudFinish::Clean` (zero GPU overhead).
#[allow(clippy::too_many_arguments)]
pub fn material_layer(
    key: &'static str,
    finish: HudFinish,
    pointer: Option<&Live<[f32; 2]>>,
    arrive_pulse: Option<&Live<f32>>,
    display_w: f32,
    intensity: f32,
    animated: bool,
    corners: [f32; 4],
) -> Option<El> {
    let spec = match finish {
        HudFinish::Clean => return None,
        HudFinish::TitaniumAfterburner => afterburner_shader_spec().clone(),
        HudFinish::MetallicCaustic => metallic_caustic_shader_spec().clone(),
    };

    let mut shader = ElementShader::new(spec);
    if animated {
        shader = shader.with_clock();
    }
    shader = match pointer {
        Some(ptr) => shader.live_vec2(ptr),
        None => shader.uniform_vec2([display_w * 0.5, 0.0]),
    };
    shader = shader
        .uniform_f32(display_w)
        .uniform_f32(intensity)
        .uniform_f32(if animated { 1.0 } else { 0.0 });
    shader = match arrive_pulse {
        Some(pulse) => shader.live_f32(pulse),
        None => shader.uniform_f32(0.0),
    };

    Some(
        el().key(key)
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .corners(corners)
            .continuous_corners()
            .fill(Color::srgb_u8(12, 13, 18).alpha(0.94))
            .shader(shader),
    )
}

/// Subtle lower rim highlight color matched to the active finish.
pub fn finish_bottom_rim(finish: HudFinish) -> Color {
    match finish {
        HudFinish::Clean => Color::WHITE.alpha(0.10),
        HudFinish::TitaniumAfterburner => Color::srgb_u8(255, 178, 118).alpha(0.34),
        HudFinish::MetallicCaustic => Color::srgb_u8(198, 214, 248).alpha(0.30),
    }
}
