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

fn install_panic_log_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(home) = std::env::var_os("HOME") {
            let dir = std::path::PathBuf::from(home).join("Library/Application Support/Blurb");
            let _ = std::fs::create_dir_all(&dir);
            let bt = std::backtrace::Backtrace::force_capture();
            let _ = std::fs::write(
                dir.join("last-panic.log"),
                format!("{info}\n\n{bt}\n"),
            );
        }
        default_hook(info);
    }));
}

fn main() {
    install_panic_log_hook();
    let args: Vec<String> = std::env::args().collect();
    if mcp::try_run_cli(&args) {
        return;
    }
    ui::run_gui();
}
