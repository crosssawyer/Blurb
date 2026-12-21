//! SnapNote — Native Rune GPU screenshot, privacy redaction, quick-note & agent-native to-do HUD.

#![forbid(unsafe_code)]

mod capture;
mod mcp;
mod store;
mod ui;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if mcp::try_run_cli(&args) {
        return;
    }
    ui::run_gui();
}
