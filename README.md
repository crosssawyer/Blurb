# Blurb `v0.1.0`

A fast, tactile native macOS screenshot, privacy-redaction, quick-note, and AI-agent-native to-do HUD built in Rust with Anomaly's **Rune** GPU UI framework (`#![forbid(unsafe_code)]`).

## Install on macOS

1. Download **`Blurb-v0.1.0-macos-arm64.dmg`** from [Releases](https://github.com/crosssawyer/Blurb/releases).
2. Open the `.dmg` and drag **Blurb** into **Applications**.
3. **First launch (macOS Gatekeeper):** Because v0.1.0 is ad-hoc signed rather than notarized with a paid Apple Developer ID certificate, macOS flags downloaded apps on first open:
   - Open **Blurb** once, then go to **System Settings → Privacy & Security**, scroll down, and click **Open Anyway** (only needed once).
   - *Or* run `xattr -dr com.apple.quarantine /Applications/Blurb.app` in Terminal.
4. On your first screenshot, macOS will ask for **Screen Recording** permission for **Blurb** (and **Accessibility** if needed for global shortcuts).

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
- **Agent-Native CLI & MCP Server:** Built-in `blurb mcp` stdio JSON-RPC 2.0 server and CLI subcommands connected to the running HUD via Unix-socket IPC.

## Build from Source & Package `.dmg`

Clone with submodules (pulls Anomaly's `rune` into `vendor/rune`):

```bash
git clone --recurse-submodules https://github.com/crosssawyer/Blurb.git
cd Blurb
./scripts/package-dmg.sh
```

That compiles `target/release/blurb`, generates `AppIcon.icns`, signs `dist/Blurb.app`, and creates `dist/Blurb-v0.1.0-macos-arm64.dmg`. *(Pass `SIGN_IDENTITY="Developer ID Application: ..."` to sign with an Apple Developer certificate.)*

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

The CLI lives inside the app bundle at `/Applications/Blurb.app/Contents/MacOS/blurb` (or `./target/release/blurb` when built from source):

```bash
blurb add "Check PTC corridor telemetry spike #rail #exec"
blurb list [--status open|done|snaps|all] [--tag rail] [--json]
blurb done 1
blurb notify "Finished triaging 3 rail captures"
blurb mcp
```
