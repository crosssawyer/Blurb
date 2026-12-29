<p align="center">
  <img src="docs/screenshots/icon.png" width="96" height="96" alt="Blurb App Icon" />
</p>

<h1 align="center">Blurb</h1>

<p align="center">
  A fast, native screenshot, UI-inspector, privacy-redaction, quick-note &amp; agent-ready to-do HUD.<br/>
  Built in <strong>Blood</strong> with native macOS <strong>Clear Liquid Glass</strong> / AppKit &amp; <strong>Windows 11</strong> Win32 backends.
</p>

<p align="center">
  <a href="https://github.com/crosssawyer/Blurb/releases/latest"><strong>Download v1.0.0</strong></a>
  &nbsp;·&nbsp;
  macOS 13+ (Apple Silicon) &amp; Windows 11 (x64)
  &nbsp;·&nbsp;
  UI Mode &amp; Copy for Agent
  &nbsp;·&nbsp;
  Built-in MCP Server
</p>

<p align="center">
  <img src="docs/screenshots/hero-notch.png" width="760" alt="Blurb v1.0.0 MacBook Notch Pop-Out HUD" />
</p>

---

## Install

### macOS (Apple Silicon)
1. Download **`Blurb-v1.0.0-macos-arm64.dmg`** (or `.zip`) from [Releases](https://github.com/crosssawyer/Blurb/releases/latest).
2. Open the `.dmg` and drag **Blurb** into **Applications**.
3. On first launch, Blurb opens a 4-step **Setup Wizard** to pick your preview style (**Floating Stack** or **Classic HUD / Notch**), grant Screen Recording &amp; Accessibility permissions, and test pulling a capture straight into any app.

### Windows 11 (x64)
1. Download **`Blurb-v1.0.0-windows-x64.zip`** from [Releases](https://github.com/crosssawyer/Blurb/releases/latest).
2. Extract and run `blurb.exe` — ships with native Win32 Obsidian Acrylic Floating Stack, Sculpted Obsidian Island HUD, global hotkeys, and system tray.

---

## Look & Feel

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/floating-stack.png" alt="Clear Liquid Glass Floating Stack, UI Mode &amp; Expandable Burst Tray" /><br/>
      <sub><strong>Floating Stack, Burst Tray &amp; UI Mode</strong> — Clear Liquid Glass card, expandable burst tray with <em>Copy for Agent</em>, 5-corner hover dock, and Sculpted Obsidian Island HUD.</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/inbox.png" alt="Blurb To-Do &amp; Captures Inbox (Obsidian)" /><br/>
      <sub><strong>Inbox, UI Mode &amp; Copy for Agent</strong> — multi-select any captures + notes, see captured element metadata, and paste a Markdown bundle straight into your AI agent.</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/annotate.png" alt="Annotation &amp; Privacy Redaction Studio" /><br/>
      <sub><strong>Annotation &amp; Privacy Blur</strong> — arrows, boxes, highlights, and irreversible block-pixelated privacy blurs baked off-thread.</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/settings.png" alt="Native Sidebar Settings" /><br/>
      <sub><strong>Live Preview Settings</strong> — switch between Floating Stack, MacBook Notch, Top/Bottom Island, 5 screen docks, 5 themes, and 4 procedural sound packs with instant live preview.</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/wizard.png" alt="Interactive 4-Step Setup Wizard" /><br/>
      <sub><strong>Interactive Setup Wizard</strong> — configure preview style, permissions, and pull-away drag in 30 seconds.</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/inbox-porcelain.png" alt="Blurb Porcelain Light Mode &amp; GPU Prism Toast" /><br/>
      <sub><strong>Porcelain Light Mode &amp; GPU Prism Toasts</strong> — crisp daylight theme with real Metal GPU Liquid Glass notifications and spring-animated search (<code>⌘F</code>).</sub>
    </td>
  </tr>
</table>

---

## Highlights

- **Clear Liquid Glass Floating Stack &amp; Expandable Burst Tray** — Minimal `224×156` default floating preview card with magnetic 5-corner snapping (`1`–`5` or hover strip), mouse-first `‹ ›` chevrons and wheel cycling, per-card explicit **Pin** (`P`), smart pop-off (`×`), and an expandable Clear Liquid Glass Burst Tray (`E`) capped to active-session bursts.
- **OS-Wide Hybrid UI Mode (`⌥⇧U`)** — Hover any native macOS app, browser, or Electron window to magnetically snap to live accessibility elements (scroll or `↑` / `↓` to step up/down the container tree), or drag any region/video frame seamlessly. Clicking captures the element, pins it to your burst, and springs open the Quick Note pill for typing or dictation; pressing `Return` saves and re-arms UI Mode for the next click; `Esc` opens the Burst Tray ready to export.
- **Copy for Agent Everywhere** — Click **✦ Copy for Agent** (`G`) in the Burst Tray or multi-select items in the Inbox to copy a clean, token-efficient Markdown review bundle (local PNG paths, app, element role/label, dimensions, and your notes) ready for `⌘V` into Antigravity, Claude Code, Cursor, or Codex.
- **Sculpted MacBook Notch &amp; Dynamic Island HUD** — Authentic pitch-black `#000000` hardware notch housing flush at `y = 0` with concave bezel ears and webcam clearance, plus matching Sculpted Obsidian Island pills for Top &amp; Bottom placements in Standard or Compact density.
- **GPU Liquid Glass Prism Toasts &amp; Spring Search** — Real Metal GPU chromatic-rim toast notifications with animated countdown filament and spring-expanding Inbox &amp; Settings search (`⌘F`).
- **Pull-Away Drag &amp; Privacy Blur** — Grab any thumbnail with half-tension pull-away resistance to drop the PNG directly into Slack, Mail, Keynote, GitHub, or Finder, or press `A` to add arrows, boxes, highlights, and irreversible pixelation.
- **Force Touch Haptics &amp; 4 Procedural Sound Packs** — Native trackpad detents paired with real-time 48 kHz procedural audio (**Classic**, **Thock**, **Creamy**, **Glass**).
- **Agent-Native CLI &amp; MCP Server** — Built-in stdio JSON-RPC 2.0 `blurb mcp` server (`list_blurbs`, `get_review_bundle`, `add_blurb`, `complete_blurb`, `delete_blurb`, `notify_hud`) synced live to the HUD over Unix-socket IPC.
- **Ultra-Lean Footprint** — `~2.4 MB` native macOS bundle, `~0.0%` idle CPU, event-driven wakeup.

---

## Default Shortcuts

*Every shortcut is customizable in **Settings → Shortcuts**.*

| Shortcut | Action |
| --- | --- |
| `⌥⇧S` | Capture region → copy PNG to clipboard → show Floating Stack / HUD |
| `⌥⇧U` | **UI Mode** — hybrid OS element inspector &amp; rapid visual review loop |
| `⌥⇧N` | Quick note straight to To-Dos |
| `⌥⇧T` | Toggle Inbox window |
| `N` / `T` / `A` / `C` / `P` | *(After capture)* Quick Note · Add to To-Dos · Annotate &amp; Blur · Copy PNG · Keep in Stack |
| `E` / `G` / `←` `→` / `1`–`5` | *(Floating Stack)* Expand Burst Tray · **Copy for Agent** · Cycle burst · Push to screen corner |
| `⌘F` / `⌘,` | Search Inbox · Open Settings |

---

## CLI &amp; Agent MCP

The CLI binary lives at `/Applications/Blurb.app/Contents/MacOS/blurb`:

```bash
blurb add "Check corridor telemetry spike #rail #exec"
blurb list [--status open|done|snaps|all] [--tag rail] [--json]
blurb done 1
blurb notify "Triaged 3 captures"
blurb mcp
```

Add Blurb to any MCP client (Antigravity, Claude Code, Cursor, Codex):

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

```bash
git clone https://github.com/crosssawyer/Blurb.git
cd Blurb/blurb-blood
./scripts/test.sh
./scripts/build.sh --dev
```

For a release DMG &amp; ZIP bundle on macOS:

```bash
./scripts/build.sh --release --dmg
```

Outputs `dist/Blurb.app`, `dist/Blurb-v1.0.0-macos-arm64.dmg`, and `dist/Blurb-v1.0.0-macos-arm64.zip`. Automated macOS &amp; Windows 11 release artifacts are built via [`.github/workflows/release.yml`](.github/workflows/release.yml).
