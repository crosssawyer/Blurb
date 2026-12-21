# Blurb (SnapNote)

A fast, native macOS screenshot, privacy-redaction, quick-note, and AI-agent-native to-do HUD built in Rust with Anomaly's **Rune** GPU UI framework (`#![forbid(unsafe_code)]`).

## Features

- **Hotkey-Only HUD (`BOTTOM CENTER` / `TOP NOTCH`)** — Stays completely invisible until summoned. Appears at bottom-center by default (configurable to Top Notch in Settings) with 120Hz Rune spring animations and two live industrial themes: **`RAPTOR`** (matte dark graphite) and **`STAINLESS`** (brushed aluminum light).
- **Zero-Lag Region Capture → Immediate Clipboard** — Press `⌥⇧S` to open a prewarmed transparent GPU reticle immediately. Drag any region and release: only that rectangle is captured and copied straight to your clipboard.
- **Opt-In To-Dos (No Screenshot Clutter)** — Regular screenshots stay in your clipboard and **`SNAPS`** history without polluting your To-Do list. Promote a capture to your To-Do list only when you want it:
  - Press **`N`** right after capturing to attach a blurb (with `#tags`) and add it to To-Dos.
  - Press **`T`** right after capturing to add the screenshot straight to To-Dos in one keypress.
  - Press **`A`** to annotate/redact and optionally toggle **`TO-DO`** before saving.
  - Or click **`+ TO-DO`** on any past capture in the **`SNAPS`** tab.
- **Privacy Redaction & Annotation Studio** — Arrows (`1`), Boxes (`2`), destructive pixelation Privacy Blurs (`3`), and Highlights (`4`). Exported PNGs permanently bake blurs before clipboard or MCP agents ever see them.
- **In-App Settings (`⌘,`)** — Switch themes (`RAPTOR` / `STAINLESS`), HUD anchor (`BOTTOM CENTER` / `TOP NOTCH`), auto-dismiss timeout (`5S` / `8S` / `15S`), immediate clipboard copy toggle, shortcuts reference, one-click MCP JSON copy, and done-item pruning.
- **Agent-Native CLI & MCP Server** — Built-in `snapnote mcp` stdio JSON-RPC 2.0 server and CLI subcommands so AI agents can list/update to-dos, inspect redacted captures, and pulse your HUD via Unix socket IPC.

## Quick Start

Clone with submodules (pulls Anomaly's `rune` into `vendor/rune`):

```bash
git clone --recurse-submodules https://github.com/crosssawyer/Blurb.git
cd Blurb
cargo build --release
./target/release/snapnote
```

*(Pass `--open` to launch directly into the Inbox window.)*

> **macOS Permissions:** On first capture, macOS will ask for **Screen Recording** permission for your terminal / binary (and **Accessibility** if needed for global shortcuts).

## Hotkeys

| Shortcut | Action |
| --- | --- |
| `⌥⇧S` | Capture screen region → immediate clipboard copy → HUD prompt |
| `N` *(after capture)* | Attach note blurb & add capture to To-Dos |
| `T` *(after capture)* | Add captured screenshot straight to To-Do list |
| `A` *(after capture)* | Open Annotation & Privacy Redact Studio |
| `⌥⇧N` | Quick blurb note straight to To-Dos |
| `⌥⇧T` | Toggle To-Do & Visual Captures Inbox |
| `⌘,` | Open Settings |

## CLI & Agent MCP Usage

```bash
snapnote add "Check PTC corridor telemetry spike #rail #exec"
snapnote list [--status open|done|snaps|all] [--tag rail] [--json]
snapnote done 1
snapnote notify "Finished triaging 3 rail captures"
snapnote mcp
```
