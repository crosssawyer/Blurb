# Blurb `v0.1.0`

A fast, tactile native macOS screenshot, privacy-redaction, quick-note, and AI-agent-native to-do HUD built in Rust with Anomaly's **Rune** GPU UI framework (`#![forbid(unsafe_code)]`).

## Highlights

- **Bottom, Top & MacBook Notch Pop-Out (Live Previewable):**
  - Choose between a floating **Bottom** pill, floating **Top** pill, or an authentic **MacBook Notch** pop-out flush at `y = 0` with GPU-antialiased concave bezel ears and automatic camera-housing clearance.
  - Supports both **Standard** and **Compact** (single-line pill / Dynamic Island sideways wings) styles, plus live preview directly inside **Settings → General**.
- **Instant Region Capture → Immediate Clipboard:** Press `⌥⇧S` (adjustable) to open a prewarmed transparent GPU reticle, drag any region, and copy straight to clipboard with a 5-second auto-hide preview (pauses on hover).
- **Opt-In To-Dos (No Screenshot Clutter):** Screenshots stay in your clipboard and **Snaps** history until you choose to promote one — press `N` to attach a blurb (`#tags`), `T` to add straight to To-Dos, or `A` to open the Annotation & Privacy Blur Studio.
- **Privacy Redaction & Annotation Studio:** Anti-aliased Arrows (`1`), Boxes (`2`), irreversible pixelation Privacy Blurs (`3`), and Highlights (`4`) baked off-thread before clipboard or MCP agents see the PNG.
- **Tactile Hardware Themes & Live Typography:** Switch live between **Charcoal**, **Stone**, and **Matte Clay** surfaces (1:1 bead-blasted matte micro-grain + continuous corners) and **Geist + SF Mono** (default), **SF Mono**, **Geist**, or **Geist Mono**.
- **Adjustable Live Keybinds:** Rebind every global shortcut and post-capture HUD key live in **Settings → Shortcuts** with macOS conflict detection and one-click Reset.
- **Clean Local Storage & Auto-Cleanup:** Saves screenshots to `~/Documents/Blurb/Screenshots/` and notes to `~/Documents/Blurb/notes.json`, with automatic 7-day cleanup (`7d` / `30d` / `90d` / `Never`) and an **Open Folder** shortcut.
- **Agent-Native CLI & MCP Server:** Built-in `snapnote mcp` stdio JSON-RPC 2.0 server and CLI subcommands connected to the running HUD via Unix-socket IPC.

## Quick Start

Clone with submodules (pulls Anomaly's `rune` into `vendor/rune`):

```bash
git clone --recurse-submodules https://github.com/crosssawyer/Blurb.git
cd Blurb
cargo build --release
./target/release/snapnote
```

*(Pass `--open` to launch directly into the Inbox window.)*

> **macOS Permissions:** On first capture, macOS will prompt for **Screen Recording** permission for your terminal or binary (and **Accessibility** if needed for global shortcuts).

## Default Shortcuts *(all customizable in Settings → Shortcuts)*

| Shortcut | Action |
| --- | --- |
| `⌥⇧S` | Capture screen region → immediate clipboard copy → preview HUD |
| `⌥⇧N` | Quick note straight to To-Dos |
| `⌥⇧T` | Toggle Blurb Inbox window |
| `N` *(after capture)* | Attach note & add capture to To-Dos |
| `T` *(after capture)* | Add capture straight to To-Dos |
| `A` *(after capture)* | Open Annotation & Privacy Blur Studio |
| `⌘,` | Open Settings |

## CLI & Agent MCP Usage

```bash
snapnote add "Check PTC corridor telemetry spike #rail #exec"
snapnote list [--status open|done|snaps|all] [--tag rail] [--json]
snapnote done 1
snapnote notify "Finished triaging 3 rail captures"
snapnote mcp
```
