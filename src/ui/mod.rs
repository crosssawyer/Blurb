//! Modular Rune presentation & runtime layer for Blurb.

pub mod actions;
pub mod annotate;
pub mod capture_overlay;
pub mod drawer;
pub mod icons;
pub mod materials;
pub mod notch;
pub mod onboarding;
pub mod pin_overlay;
pub mod previews;
pub mod runtime;
pub mod settings;
pub mod theme;

pub use runtime::run_gui;
