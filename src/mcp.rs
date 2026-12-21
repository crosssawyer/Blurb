//! Agent-native CLI subcommands and stdio JSON-RPC 2.0 MCP server for SnapNote.
//!
//! Any AI coding agent (Antigravity, OpenCode, Claude Code, scripts) can run:
//!   - `snapnote mcp` to connect over Model Context Protocol
//!   - `snapnote add "Fix rail alert card #rail" [--image path.png]`
//!   - `snapnote list [--status open|done|all] [--tag rail] [--json]`
//!   - `snapnote done <id>` / `snapnote reopen <id>` / `snapnote rm <id>`
//!   - `snapnote notify "Message for the notch HUD"`

use std::io::{self, BufRead, Write};
use std::path::Path;

use rune_json::{Value, parse_owned, to_string, to_string_pretty};

use crate::imaging::png_dimensions_from_file;
use crate::ipc::send_ipc;
use crate::storage::{
    copy_external_image_into_media, delete_item_files, load_store, save_store,
};

/// Returns `true` if a CLI/MCP subcommand was handled (so the GUI should not launch).
pub fn try_run_cli(args: &[String]) -> bool {
    let Some(cmd) = args.get(1).map(String::as_str) else {
        return false;
    };
    match cmd {
        "mcp" => {
            run_mcp_server();
            true
        }
        "add" => {
            cli_add(&args[2..]);
            true
        }
        "list" | "ls" => {
            cli_list(&args[2..]);
            true
        }
        "done" => {
            cli_set_done(&args[2..], true);
            true
        }
        "reopen" => {
            cli_set_done(&args[2..], false);
            true
        }
        "rm" | "delete" => {
            cli_remove(&args[2..]);
            true
        }
        "notify" => {
            let msg = args[2..].join(" ");
            if !msg.is_empty() {
                send_ipc(&format!("notify {msg}"));
                println!("Sent notch notification: {msg}");
            }
            true
        }
        "snap" => {
            send_ipc("snap");
            true
        }
        "note" => {
            send_ipc("note");
            true
        }
        "inbox" => {
            send_ipc("inbox");
            true
        }
        "--help" | "-h" | "help" => {
            print_help();
            true
        }
        _ => false,
    }
}

fn print_help() {
    println!(
        "SnapNote — Rune screenshot, annotation, quick-note & agent to-do HUD\n\
         \n\
         USAGE:\n\
           snapnote                               Launch notch HUD, capture overlay & tray app\n\
           snapnote add <text> [--image <png>]    Add a note/to-do (auto-extracts #tags)\n\
           snapnote list [--status open|done|all] [--tag <t>] [--json]\n\
           snapnote done <id>                     Mark to-do complete\n\
           snapnote reopen <id>                   Reopen a completed to-do\n\
           snapnote rm <id>                       Delete a to-do\n\
           snapnote notify <message>              Pulse the notch pill with an agent toast\n\
           snapnote mcp                           Run stdio JSON-RPC 2.0 MCP server for agents\n"
    );
}

fn cli_add(args: &[String]) {
    let mut parts = Vec::new();
    let mut image: Option<String> = None;
    let mut extra_tags = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--image" if i + 1 < args.len() => {
                image = Some(args[i + 1].clone());
                i += 2;
            }
            "--tag" if i + 1 < args.len() => {
                extra_tags.push(args[i + 1].clone());
                i += 2;
            }
            other => {
                parts.push(other.to_owned());
                i += 1;
            }
        }
    }
    let blurb = parts.join(" ");
    let mut store = load_store();
    let next_id = store.next_id.max(1);
    let (raw_path, img_path, dims) = if let Some(src) = image {
        match copy_external_image_into_media(Path::new(&src), next_id) {
            Ok((raw, exported)) => {
                let dims = png_dimensions_from_file(&exported).unwrap_or((0, 0));
                (
                    Some(raw.to_string_lossy().into_owned()),
                    Some(exported.to_string_lossy().into_owned()),
                    dims,
                )
            }
            Err(e) => {
                eprintln!("Warning: could not attach image {src}: {e}");
                (None, None, (0, 0))
            }
        }
    } else {
        (None, None, (0, 0))
    };
    let item = store.add_item(blurb, extra_tags, Some("CLI".into()), img_path, raw_path, dims, true);
    if let Err(e) = save_store(&store) {
        eprintln!("Failed to save store: {e}");
        std::process::exit(1);
    }
    send_ipc("reload");
    send_ipc(&format!("notify Added #{}: {}", item.id, item.display_title()));
    println!("{}", to_string_pretty(&item.to_json()).unwrap_or_default());
}

fn cli_list(args: &[String]) {
    let mut status = "open";
    let mut tag: Option<String> = None;
    let mut as_json = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--status" if i + 1 < args.len() => {
                status = args[i + 1].as_str();
                i += 2;
            }
            "--tag" if i + 1 < args.len() => {
                tag = Some(args[i + 1].trim_start_matches('#').to_lowercase());
                i += 2;
            }
            "--json" => {
                as_json = true;
                i += 1;
            }
            _ => i += 1,
        }
    }
    let store = load_store();
    let filtered: Vec<_> = store
        .items
        .iter()
        .filter(|it| match status {
            "done" => it.is_todo && it.done,
            "snaps" => it.has_image(),
            "all" => true,
            _ => it.is_todo && !it.done,
        })
        .filter(|it| tag.as_ref().is_none_or(|t| it.tags.contains(t)))
        .collect();
    if as_json {
        let arr = Value::Array(filtered.iter().map(|i| i.to_json()).collect());
        println!("{}", to_string_pretty(&arr).unwrap_or_default());
        return;
    }
    if filtered.is_empty() {
        println!("No matching notes or captures.");
        return;
    }
    for it in filtered {
        let check = if it.done { "[x]" } else { "[ ]" };
        let snap = if it.has_image() { " [snap]" } else { "" };
        let tags = if it.tags.is_empty() {
            String::new()
        } else {
            format!(" ({})", it.tags.iter().map(|t| format!("#{t}")).collect::<Vec<_>>().join(" "))
        };
        println!("{check} #{:<3} {}{snap}{tags}", it.id, it.display_title());
        if let Some(img) = &it.image_path {
            println!("          image: {img}");
        }
    }
}

fn cli_set_done(args: &[String], done: bool) {
    let Some(id) = args.first().and_then(|s| s.parse::<u64>().ok()) else {
        eprintln!("Provide a numeric note id.");
        std::process::exit(1);
    };
    let mut store = load_store();
    if let Some(item) = store.items.iter_mut().find(|i| i.id == id) {
        item.done = done;
        let title = item.display_title();
        let _ = save_store(&store);
        send_ipc("reload");
        println!("{} #{id}: {title}", if done { "Completed" } else { "Reopened" });
    } else {
        eprintln!("Note #{id} not found.");
        std::process::exit(1);
    }
}

fn cli_remove(args: &[String]) {
    let Some(id) = args.first().and_then(|s| s.parse::<u64>().ok()) else {
        eprintln!("Provide a numeric note id.");
        std::process::exit(1);
    };
    let mut store = load_store();
    let before = store.items.len();
    if let Some(item) = store.items.iter().find(|i| i.id == id) {
        delete_item_files(item);
    }
    store.items.retain(|i| i.id != id);
    if store.items.len() < before {
        let _ = save_store(&store);
        send_ipc("reload");
        println!("Removed #{id}");
    } else {
        eprintln!("Note #{id} not found.");
        std::process::exit(1);
    }
}

// ---------------------------------------------------------------------------
// Stdio JSON-RPC 2.0 Model Context Protocol (MCP) Server
// ---------------------------------------------------------------------------

fn obj_get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v.as_object()?
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, val)| val)
}

fn mcp_tool(name: &str, description: &str, properties: Vec<(&str, &str, &str)>, required: &[&str]) -> Value {
    let prop_entries = properties
        .into_iter()
        .map(|(k, ty, desc)| {
            (
                k.to_owned(),
                Value::Object(vec![
                    ("type".into(), Value::String(ty.into())),
                    ("description".into(), Value::String(desc.into())),
                ]),
            )
        })
        .collect();
    Value::Object(vec![
        ("name".into(), Value::String(name.into())),
        ("description".into(), Value::String(description.into())),
        (
            "inputSchema".into(),
            Value::Object(vec![
                ("type".into(), Value::String("object".into())),
                ("properties".into(), Value::Object(prop_entries)),
                (
                    "required".into(),
                    Value::Array(required.iter().map(|r| Value::String((*r).into())).collect()),
                ),
            ]),
        ),
    ])
}

fn mcp_tools_list() -> Value {
    Value::Object(vec![(
        "tools".into(),
        Value::Array(vec![
            mcp_tool(
                "list_notes",
                "List SnapNote to-dos and visual screenshot captures. Returns blurbs, tags, completion state, and redacted screenshot file paths.",
                vec![
                    ("status", "string", "Filter: open (default to-dos), done, snaps (screenshots), or all"),
                    ("tag", "string", "Optional hashtag filter without #"),
                    ("with_screenshots_only", "boolean", "If true, return only items with screenshots"),
                ],
                &[],
            ),
            mcp_tool(
                "get_note",
                "Fetch full details for a single SnapNote capture/to-do by ID, including its redacted screenshot path and agent notes.",
                vec![("id", "integer", "Numeric SnapNote item ID")],
                &["id"],
            ),
            mcp_tool(
                "add_note",
                "Add a new note or to-do item to SnapNote and pulse the user's notch HUD.",
                vec![
                    ("blurb", "string", "Note or to-do text (supports inline #tags)"),
                    ("tags", "string", "Optional comma-separated extra tags"),
                    ("image_path", "string", "Optional PNG screenshot path to attach"),
                ],
                &["blurb"],
            ),
            mcp_tool(
                "update_note",
                "Update a SnapNote item's blurb, done status, tags, or attach agent_notes.",
                vec![
                    ("id", "integer", "Numeric SnapNote item ID"),
                    ("blurb", "string", "Updated blurb text"),
                    ("is_todo", "boolean", "Whether this item appears in the To-Do list"),
                    ("done", "boolean", "Completion state"),
                    ("agent_notes", "string", "Notes or findings attached by the AI agent"),
                ],
                &["id"],
            ),
            mcp_tool(
                "notify_notch",
                "Send a live spring-animated notification toast to the user's SnapNote notch HUD.",
                vec![("message", "string", "Short status message to display in the notch")],
                &["message"],
            ),
        ]),
    )])
}

fn call_mcp_tool(name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "list_notes" => {
            let status = obj_get(args, "status").and_then(Value::as_str).unwrap_or("open");
            let tag = obj_get(args, "tag")
                .and_then(Value::as_str)
                .map(|s| s.trim_start_matches('#').to_lowercase());
            let snaps_only = obj_get(args, "with_screenshots_only")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let store = load_store();
            let items: Vec<Value> = store
                .items
                .iter()
                .filter(|it| match status {
                    "done" => it.is_todo && it.done,
                    "snaps" => it.has_image(),
                    "all" => true,
                    _ => it.is_todo && !it.done,
                })
                .filter(|it| tag.as_ref().is_none_or(|t| it.tags.contains(t)))
                .filter(|it| !snaps_only || it.has_image())
                .map(|it| it.to_json())
                .collect();
            Ok(Value::Array(items))
        }
        "get_note" => {
            let id = obj_get(args, "id")
                .and_then(Value::as_u64)
                .ok_or_else(|| "Missing numeric id".to_owned())?;
            let store = load_store();
            store
                .items
                .iter()
                .find(|i| i.id == id)
                .map(|i| i.to_json())
                .ok_or_else(|| format!("Note #{id} not found"))
        }
        "add_note" => {
            let blurb = obj_get(args, "blurb")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing blurb".to_owned())?
                .to_owned();
            let extra_tags: Vec<String> = obj_get(args, "tags")
                .and_then(Value::as_str)
                .map(|s| s.split(',').map(str::to_owned).collect())
                .unwrap_or_default();
            let mut store = load_store();
            let next_id = store.next_id.max(1);
            let (raw_path, img_path, dims) =
                if let Some(src) = obj_get(args, "image_path").and_then(Value::as_str) {
                    let (raw, exported) = copy_external_image_into_media(Path::new(src), next_id)
                        .map_err(|e| format!("Failed to attach image: {e}"))?;
                    let dims = png_dimensions_from_file(&exported).unwrap_or((0, 0));
                    (
                        Some(raw.to_string_lossy().into_owned()),
                        Some(exported.to_string_lossy().into_owned()),
                        dims,
                    )
                } else {
                    (None, None, (0, 0))
                };
            let item = store.add_item(blurb, extra_tags, Some("Agent".into()), img_path, raw_path, dims, true);
            save_store(&store).map_err(|e| format!("Failed to save store: {e}"))?;
            send_ipc("reload");
            send_ipc(&format!("notify Agent added: {}", item.display_title()));
            Ok(item.to_json())
        }
        "update_note" => {
            let id = obj_get(args, "id")
                .and_then(Value::as_u64)
                .ok_or_else(|| "Missing numeric id".to_owned())?;
            let mut store = load_store();
            let item = store
                .items
                .iter_mut()
                .find(|i| i.id == id)
                .ok_or_else(|| format!("Note #{id} not found"))?;
            if let Some(blurb) = obj_get(args, "blurb").and_then(Value::as_str) {
                item.blurb = blurb.trim().to_owned();
            }
            if let Some(is_todo) = obj_get(args, "is_todo").and_then(Value::as_bool) {
                item.is_todo = is_todo;
            }
            if let Some(done) = obj_get(args, "done").and_then(Value::as_bool) {
                item.done = done;
            }
            if let Some(notes) = obj_get(args, "agent_notes").and_then(Value::as_str) {
                item.agent_notes = Some(notes.to_owned());
            }
            let out = item.to_json();
            save_store(&store).map_err(|e| format!("Failed to save store: {e}"))?;
            send_ipc("reload");
            Ok(out)
        }
        "notify_notch" => {
            let msg = obj_get(args, "message")
                .and_then(Value::as_str)
                .ok_or_else(|| "Missing message".to_owned())?;
            send_ipc(&format!("notify {msg}"));
            Ok(Value::Object(vec![("sent".into(), Value::Bool(true))]))
        }
        other => Err(format!("Unknown tool: {other}")),
    }
}

fn run_mcp_server() {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = parse_owned(trimmed) else {
            continue;
        };
        let id = obj_get(&req, "id").cloned();
        let method = obj_get(&req, "method").and_then(Value::as_str).unwrap_or("");
        let params = obj_get(&req, "params").cloned().unwrap_or(Value::Object(Vec::new()));

        // Notifications have no id and expect no response.
        if id.is_none() {
            continue;
        }
        let id = id.unwrap();
        let response = match method {
            "initialize" => Value::Object(vec![
                ("jsonrpc".into(), Value::String("2.0".into())),
                ("id".into(), id),
                (
                    "result".into(),
                    Value::Object(vec![
                        ("protocolVersion".into(), Value::String("2024-11-05".into())),
                        (
                            "capabilities".into(),
                            Value::Object(vec![("tools".into(), Value::Object(Vec::new()))]),
                        ),
                        (
                            "serverInfo".into(),
                            Value::Object(vec![
                                ("name".into(), Value::String("snapnote".into())),
                                ("version".into(), Value::String("0.1.0".into())),
                            ]),
                        ),
                    ]),
                ),
            ]),
            "ping" => Value::Object(vec![
                ("jsonrpc".into(), Value::String("2.0".into())),
                ("id".into(), id),
                ("result".into(), Value::Object(Vec::new())),
            ]),
            "tools/list" => Value::Object(vec![
                ("jsonrpc".into(), Value::String("2.0".into())),
                ("id".into(), id),
                ("result".into(), mcp_tools_list()),
            ]),
            "tools/call" => {
                let tool_name = obj_get(&params, "name").and_then(Value::as_str).unwrap_or("");
                let tool_args = obj_get(&params, "arguments")
                    .cloned()
                    .unwrap_or(Value::Object(Vec::new()));
                let (text, is_error) = match call_mcp_tool(tool_name, &tool_args) {
                    Ok(v) => (to_string_pretty(&v).unwrap_or_default(), false),
                    Err(err) => (err, true),
                };
                Value::Object(vec![
                    ("jsonrpc".into(), Value::String("2.0".into())),
                    ("id".into(), id),
                    (
                        "result".into(),
                        Value::Object(vec![
                            (
                                "content".into(),
                                Value::Array(vec![Value::Object(vec![
                                    ("type".into(), Value::String("text".into())),
                                    ("text".into(), Value::String(text)),
                                ])]),
                            ),
                            ("isError".into(), Value::Bool(is_error)),
                        ]),
                    ),
                ])
            }
            _ => Value::Object(vec![
                ("jsonrpc".into(), Value::String("2.0".into())),
                ("id".into(), id),
                (
                    "error".into(),
                    Value::Object(vec![
                        ("code".into(), Value::Int(-32601)),
                        ("message".into(), Value::String(format!("Method not found: {method}"))),
                    ]),
                ),
            ]),
        };
        let _ = writeln!(stdout, "{}", to_string(&response).unwrap_or_default());
        let _ = stdout.flush();
    }
}
