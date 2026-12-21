//! Local Unix-socket IPC connecting Blurb's CLI/MCP server with the running GUI.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};

use crate::storage::{ensure_dirs, socket_path};

/// Messages sent from CLI / MCP processes to the running Blurb GUI via Unix socket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IpcCommand {
    Reload,
    Notify(String),
    Snap,
    QuickNote,
    OpenInbox,
}

impl IpcCommand {
    fn parse(line: &str) -> Option<Self> {
        let trimmed = line.trim();
        match trimmed {
            "reload" => Some(Self::Reload),
            "snap" => Some(Self::Snap),
            "note" => Some(Self::QuickNote),
            "inbox" => Some(Self::OpenInbox),
            _ => trimmed
                .strip_prefix("notify ")
                .map(|msg| Self::Notify(msg.to_owned())),
        }
    }
}

pub fn send_ipc(cmd: &str) {
    let path = socket_path();
    if let Ok(mut stream) = UnixStream::connect(&path) {
        let _ = writeln!(stream, "{cmd}");
    }
}

pub fn spawn_ipc_listener(on_command: impl Fn(IpcCommand) + Send + 'static) {
    let _ = ensure_dirs();
    let path = socket_path();
    let _ = fs::remove_file(&path);
    let Ok(listener) = UnixListener::bind(&path) else {
        return;
    };
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { break };
            let reader = BufReader::new(stream);
            for line in reader.lines().map_while(Result::ok) {
                if let Some(cmd) = IpcCommand::parse(&line) {
                    on_command(cmd);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ipc_protocol_lines() {
        assert_eq!(IpcCommand::parse("reload"), Some(IpcCommand::Reload));
        assert_eq!(IpcCommand::parse("snap\n"), Some(IpcCommand::Snap));
        assert_eq!(IpcCommand::parse("note"), Some(IpcCommand::QuickNote));
        assert_eq!(IpcCommand::parse("inbox"), Some(IpcCommand::OpenInbox));
        assert_eq!(
            IpcCommand::parse("notify Triaged 3 items"),
            Some(IpcCommand::Notify("Triaged 3 items".into()))
        );
        assert_eq!(IpcCommand::parse("unknown"), None);
    }
}
