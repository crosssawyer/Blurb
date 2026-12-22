//! Blurb — Native Rune GPU screenshot, privacy redaction, quick-note & agent-native to-do HUD.

#![forbid(unsafe_code)]

mod imaging;
mod ipc;
mod mcp;
mod model;
#[cfg(test)]
mod perf_tests;
mod platform;
mod sound;
mod storage;
mod ui;
mod updates;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if mcp::try_run_cli(&args) {
        return;
    }
    ui::run_gui();
}
