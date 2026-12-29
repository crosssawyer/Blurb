<p align="center">
  <img src="docs/screenshots/icon.png" width="104" height="104" alt="Blurb Aperture Spark App Icon" />
</p>

<h1 align="center">Blurb</h1>

<p align="center">
  <strong>Instant native screenshots, OS-wide Web &amp; App UI Mode, privacy redaction, quick notes &amp; AI-agent context bundles.</strong><br/>
  Rewritten from the ground up in <strong>Blood</strong> with native macOS <strong>Clear Liquid Glass</strong> / AppKit &amp; <strong>Windows 11</strong> Win32 backends.
</p>

<p align="center">
  <a href="https://github.com/crosssawyer/Blurb/releases/latest"><strong>Download Latest Release</strong></a>
  &nbsp;·&nbsp;
  macOS 13+ (Apple Silicon) &amp; Windows 11 (x64)
  &nbsp;·&nbsp;
  1.5–2.7 MB Native Downloads
  &nbsp;·&nbsp;
  0.0% Idle CPU
  &nbsp;·&nbsp;
  Built-in MCP Server
</p>

<p align="center">
  <img src="docs/screenshots/hero-notch.png" width="780" alt="Blurb MacBook Notch Pop-Out HUD" />
</p>

---

## Rewritten in Blood — Why It Feels Instant

Blurb is natively written in **[Blood](https://github.com/anomalyco/blood)** (`pkg/ui` GPU rendering for the main app + zero-bloat native AppKit / Win32 shims for floating surfaces, capture, hotkeys, and audio). No Electron, no webview, no background polling spin loops.

| Metric | Legacy (Rust/Rune) | **Blurb (Blood)** | Upgrade |
| --- | :---: | :---: | --- |
| **Native Binary / Download** | ~15 MB bundle | **`~3.3 MB` Mach-O · `2.25 MB` macOS ZIP · `1.55 MB` Windows ZIP** | **~6× smaller** |
| **Idle CPU** | Periodic UI wakeups | **`0.0%` idle CPU** (event-driven Carbon/AppKit/Win32 sleep) | **Zero idle drain** |
| **Floating Surfaces** | Full extra GPU window contexts | **Native Clear Liquid Glass (`NSGlassEffectView`) / Win32 Acrylic** | **Fraction of VRAM/RAM** |
| **Platforms** | macOS only | **macOS (Apple Silicon) &amp; Windows 11 (x64)** | **Cross-platform native** |
| **Agent Workflow** | Manual copy/paste + basic MCP | **OS-wide UI Mode (`⌥⇧U`), Copy for Agent (`G`), `get_review_bundle` MCP** | **1-click visual context** |

---

## Install

### macOS (Apple Silicon · macOS 13+)
1. Download the latest **`macos-arm64.dmg`** (or **`macos-arm64.zip`**) from [GitHub Releases](https://github.com/crosssawyer/Blurb/releases/latest).
2. Open the `.dmg` and drag **Blurb** into **Applications**.
3. **First-time Gatekeeper note (unsigned OSS build):** If macOS says *"Blurb is damaged"* or blocks opening a browser download, clear the quarantine flag once:
   ```bash
   xattr -cr /Applications/Blurb.app
   ```
   *(Or open **System Settings → Privacy &amp; Security → Open Anyway**.)*
4. On first launch, Blurb’s 4-step **Setup Wizard** guides you through workspace mode (**To-Dos + Snaps** or **Clean Dated Snaps History Only**), preview style (**Floating Stack** or **Classic Notch / Island HUD**), 1-click **Screen Recording** &amp; **Accessibility** permissions (with live emerald confirmation), and a **UI Mode (`⌥⇧U`)** &amp; pull-away drag playground.

### Windows 11 (x64)
1. Download the latest **`windows-x64.zip`** (`~1.55 MB`) from [GitHub Releases](https://github.com/crosssawyer/Blurb/releases/latest).
2. Extract and launch **`Blurb.exe`** — ships with native Windows 11 **Obsidian Acrylic** Floating Stack, **Sculpted Obsidian Island** HUD, global hotkeys, WIC PNG capture, and system tray integration (no console window).
3. **First-time SmartScreen note:** Since public OSS builds are unsigned, click **More info → Run anyway** on first launch if Windows Defender prompts.

---

## Look &amp; Feel

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/floating-stack.png" alt="Clear Liquid Glass Floating Stack, UI Mode &amp; Expandable Burst Tray" /><br/>
      <sub><strong>Floating Stack, UI Mode &amp; Burst Tray</strong> — Clear Liquid Glass card, expandable burst tray with <em>+ Pick</em> &amp; <em>Copy for Agent</em>, 5-corner hover dock, and Sculpted Obsidian Island HUD.</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/inbox.png" alt="Blurb To-Do &amp; Captures Inbox (Obsidian)" /><br/>
      <sub><strong>Inbox, UI Mode &amp; Copy for Agent</strong> — multi-select captures + notes, view captured DOM/AX element tags, and copy a token-efficient Markdown bundle straight to your AI coding agent.</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/annotate.png" alt="Annotation &amp; Privacy Redaction Studio" /><br/>
      <sub><strong>Annotation &amp; Privacy Blur</strong> — arrows, boxes, highlights, and irreversible block-pixelated privacy blurs baked cleanly into PNGs.</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/settings.png" alt="Native Sidebar Settings" /><br/>
      <sub><strong>Live-Preview Settings</strong> — switch Floating Stack, MacBook Notch, Top/Bottom Island, 5 screen corners, 5 themes, and 4 procedural sound packs with instant live preview.</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/wizard.png" alt="Interactive 4-Step Setup Wizard" /><br/>
      <sub><strong>Interactive 4-Step Setup Wizard</strong> — choose theme, preview style, live-verified permissions, and test pull-away drag in 30 seconds.</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/inbox-porcelain.png" alt="Blurb Porcelain Light Mode &amp; GPU Prism Toast" /><br/>
      <sub><strong>Porcelain Light Mode &amp; GPU Prism Toasts</strong> — daylight surface finish with real Metal GPU Liquid Glass notifications and spring-animated search (<code>⌘F</code>).</sub>
    </td>
  </tr>
</table>

---

## Highlights

- **OS-Wide Hybrid UI Mode (`⌥⇧U`)** — Hover any native macOS app, Safari, Chrome, Arc, Brave, Edge, or Electron app (VS Code, Cursor, Slack, Discord) to magnetically snap to live UI &amp; web DOM elements (no browser extension required — wakes Chromium/Electron accessibility trees on demand). Scroll or press `↑` / `↓` to step up/down parent containers, or drag seamlessly over any video frame, canvas, or custom GPU window.
- **Copy for Agent Everywhere** — Click an element in UI Mode, type or dictate a note, hit `Return` to drop cleanly into the Burst Tray, then click **`✦ Copy for Agent`** (`G`) — or multi-select items in the Inbox. Copies clean UTF-8 Markdown with every capture’s app, element metadata, dimensions, local PNG path, and note ready to `⌘V` straight into Antigravity, Claude Code, Cursor, or Codex.
- **Clear Liquid Glass Floating Stack &amp; Expandable Burst Tray** — Minimal `224×156` default preview card with magnetic 5-corner docking (`1`–`5` or hover strip), mouse-first `‹ ›` chevrons and scroll-wheel cycling, per-card explicit **Pin** (`P`), smart pop-off (`×`), and an active-session **Burst Tray** (`E`) showing Garnet pin dots and emerald note dots.
- **Sculpted MacBook Notch &amp; Obsidian Island HUD** — Pitch-black `#000000` hardware-fused MacBook Notch pop-out flush at `y = 0` with concave bezel ears and webcam clearance, plus matching Sculpted Obsidian Island pills for Top &amp; Bottom placements in Standard or Compact density.
- **GPU Liquid Glass Prism Toasts &amp; Spring Search** — Real Metal GPU chromatic-rim in-app notifications with animated countdown filaments and spring-expanding Inbox (`⌘F`) &amp; Settings search.
- **Live Permission Verification** — Vivid emerald **`● Allowed`** badges, 1-click grant buttons (even right inside UI Mode), and instant floating HUD + haptic confirmation the moment you allow Screen Recording or Accessibility in System Settings.
- **Pull-Away File Drag &amp; Privacy Redaction** — Half-tension rubber pull-away animation lets you drag screenshots straight into Slack, Mail, Keynote, GitHub, or Finder, or press `A` for arrows, boxes, highlights, and irreversible pixelation.
- **4 Procedural 48 kHz Sound Packs &amp; Force Touch Haptics** — Real-time synthesized **Classic**, **Thock**, **Creamy**, and **Glass** acoustics paired with macOS trackpad detents.
- **Agent-Native CLI &amp; MCP Server** — Built-in stdio JSON-RPC 2.0 `blurb mcp` server (`list_blurbs`, `get_review_bundle`, `add_blurb`, `complete_blurb`, `delete_blurb`, `notify_hud`) synced live to the HUD over IPC.
- **New Aperture Spark Identity** — Minimalist notch-free icon programmatically generated at `1024×1024` via [gen_icon.py](blurb-blood/scripts/gen_icon.py) — four precision shutter blades carving a radiant negative-space neural spark.

---

## Default Shortcuts

*Every global shortcut is live-customizable in **Settings → Shortcuts**.*

| Shortcut | Action |
| --- | --- |
| `⌥⇧S` | Capture region → copy PNG to clipboard → show Floating Stack / HUD |
| `⌥⇧U` | **UI Mode** — hybrid Web &amp; App element inspector + note burst |
| `⌥⇧N` | Quick note straight to To-Dos |
| `⌥⇧T` | Toggle Inbox window |
| `N` / `T` / `A` / `C` / `P` | *(After capture)* Quick Note · Add to To-Dos · Annotate &amp; Blur · Copy PNG · Keep in Stack |
| `E` / `G` / `U` / `←` `→` / `1`–`5` | *(Floating Stack)* Burst Tray · **Copy for Agent** · Pick Next · Cycle burst · Push to corner |
| `⌘F` / `⌘,` | Search Inbox · Open Settings |

---

## CLI &amp; Agent MCP

The CLI binary lives inside the app bundle at `/Applications/Blurb.app/Contents/MacOS/blurb` (or `Blurb.exe` on Windows):

```bash
blurb add "Check corridor telemetry spike #rail #exec"
blurb list [--status open|done|snaps|all] [--tag rail] [--json]
blurb done 1
blurb notify "Triaged 3 captures"
blurb mcp
```

Connect Blurb to any MCP-compatible AI coding agent (Antigravity, Claude Code, Cursor, Codex):

```json
{
  "mcpServers": {
    "blurb": {
      "command": "/Applications/Blurb.app/Contents/MacOS/blurb",
      "args": ["mcp"]
    }
  }
}
```

---

## Build from Source

Blurb downloads and SHA-256 verifies the pinned **Blood `0.0.25`** toolchain automatically:

```bash
git clone https://github.com/crosssawyer/Blurb.git
cd Blurb/blurb-blood
./scripts/install-toolchain.sh
./scripts/bootstrap.sh
./scripts/test.sh
./scripts/build.sh --dev
```

For a release bundle on macOS:

```bash
./scripts/build.sh --release
```

Automated macOS (`arm64`) and Windows 11 (`x64`) release builds + SHA-256 checksums are built and published via [`.github/workflows/release.yml`](.github/workflows/release.yml).
