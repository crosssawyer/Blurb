<p align="center">
  <img src="docs/screenshots/icon.png" width="96" height="96" alt="Blurb App Icon" />
</p>

<h1 align="center">Blurb</h1>

<p align="center">
  A fast, native macOS screenshot, privacy-redaction, quick-note &amp; agent-ready to-do HUD.<br/>
  Built in pure safe Rust (<code>#![forbid(unsafe_code)]</code>) with Anomaly's <strong>Rune</strong> GPU UI framework.
</p>

<p align="center">
  <a href="https://github.com/crosssawyer/Blurb/releases/latest"><strong>Download v0.6.0 (.dmg)</strong></a>
  &nbsp;·&nbsp;
  macOS 13+ (Apple Silicon)
  &nbsp;·&nbsp;
  Built-in MCP Server
</p>

<p align="center">
  <img src="docs/screenshots/hero-notch.png" width="600" alt="Blurb MacBook Notch Pop-Out HUD" />
</p>

---

## Install

1. Download **`Blurb-v0.6.0-macos-arm64.dmg`** from [Releases](https://github.com/crosssawyer/Blurb/releases/latest).
2. Open the `.dmg` and drag **Blurb** into **Applications**.
3. On first launch, Blurb opens a short **Setup Wizard** to choose your placement, customize shortcuts, and try pulling a capture straight out of the notch.

Local builds are ad-hoc signed unless notarized with a Developer ID certificate; if macOS blocks the first launch, allow Blurb in **System Settings → Privacy & Security** or check [Releases](https://github.com/crosssawyer/Blurb/releases) for a notarized build.

---

## Look & Feel

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/inbox.png" alt="Blurb To-Do & Captures Inbox" /><br/>
      <sub><strong>Opt-in To-Dos &amp; Captures Inbox</strong> — screenshots stay out of your to-dos until you promote them.</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/annotate.png" alt="Annotation & Privacy Redaction Studio" /><br/>
      <sub><strong>Annotation &amp; Privacy Blur</strong> — arrows, boxes, highlights, and irreversible pixelation baked off-thread.</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/settings.png" alt="Native Sidebar Settings" /><br/>
      <sub><strong>Live Position &amp; Surface Themes</strong> — Bottom, Top, or MacBook Notch · Charcoal, Stone &amp; Matte Clay.</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/wizard.png" alt="First-Run Setup Wizard" /><br/>
      <sub><strong>Interactive Setup Wizard</strong> — configure placement, shortcuts, and test drag-out in 30 seconds.</sub>
    </td>
  </tr>
</table>

---

## Highlights

- **MacBook Notch, Top, or Bottom HUD** — Flush `y = 0` MacBook notch pop-out with GPU-antialiased concave bezel ears and automatic camera clearance, or floating Top / Bottom pills in Standard or Compact density.
- **Drag-Out from Notch** — Grab any captured thumbnail right out of the notch (or Inbox) with half-tension resistance and a subtle bubble shake to drop the PNG straight into Slack, Mail, Keynote, GitHub, or Finder.
- **Instant Capture → Clipboard** — Prewarmed transparent GPU reticle (`⌥⇧S`) copies immediately to your clipboard and auto-hides after 5 seconds (pauses on hover).
- **Opt-In Blurbs & Live Privacy Redaction** — Press `N` to attach a quick note (`#tags`), `T` to save as a to-do, or `A` to add arrows, boxes, highlights, and real-time block-pixelated privacy blurs baked irreversibly off-thread.
- **Force Touch Haptics & Mechanical Acoustics** — Native macOS trackpad detents paired with pure-Rust procedural shutter, pop-off, latch, and keyswitch acoustics — independently adjustable (`Off · 25% · 50% · 75% · 100%`) in **Settings → General**.
- **Experimental Notch-Docked Pin** — Optional toggle in **Settings → Experimental** to pin a capture docked right beneath the notch as an on-top reference card.
- **Live-Adjustable Shortcuts** — Rebind every global and post-capture key live in **Settings → Shortcuts** with macOS conflict detection.
- **Clean Local Storage** — Captures live in `~/Documents/Blurb/Screenshots/` with automatic 7-day cleanup (`7d` / `30d` / `90d` / `Never`).
- **Quiet Update Checks** — Checks GitHub Releases silently in the background and shows a subtle badge when a new build is ready.
- **Agent-Native CLI & MCP** — Built-in stdio JSON-RPC 2.0 `blurb mcp` server synced live to the HUD over Unix-socket IPC.

---

## Default Shortcuts

*Every shortcut is customizable in **Settings → Shortcuts**.*

| Shortcut | Action |
| --- | --- |
| `⌥⇧S` | Capture region → copy to clipboard → show HUD |
| `⌥⇧N` | Quick note straight to To-Dos |
| `⌥⇧T` | Toggle Inbox window |
| `N` / `T` / `A` | *(After capture)* Attach note · Add to To-Dos · Annotate & redact |
| `⌘,` | Open Settings |

---

## CLI & Agent MCP

The CLI binary lives at `/Applications/Blurb.app/Contents/MacOS/blurb` (or `./target/release/blurb` when built from source):

```bash
blurb add "Check corridor telemetry spike #rail #exec"
blurb list [--status open|done|snaps|all] [--tag rail] [--json]
blurb done 1
blurb notify "Triaged 3 captures"
blurb mcp
```

---

## Build from Source

```bash
git clone --recurse-submodules https://github.com/crosssawyer/Blurb.git
cd Blurb
./scripts/package-dmg.sh
```

Builds `target/release/blurb`, generates `AppIcon.icns`, signs `dist/Blurb.app`, and packages `dist/Blurb-v0.6.0-macos-arm64.dmg`.

## Publish a notarized DMG

The Mac making the release needs a [Developer ID Application](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/) signing identity in Keychain, including the matching private key. The Apple Developer Account Holder manages this certificate. For individual memberships, the holder should sign on their own Mac.

Once per signing Mac, create an [app-specific password](https://support.apple.com/en-us/102654) and enter it at the secure prompt. Use the Apple Account authorized for the signing team and its Team ID from Apple Developer membership details. Keep credentials out of Git.

```bash
xcrun notarytool store-credentials blurb-notary --apple-id "YOUR_APPLE_EMAIL" --team-id "YOUR_TEAM_ID"
```

Run these from the repository root on the signing Mac with Xcode installed. Run `cargo fetch --locked` first on a fresh checkout to populate the offline build cache.

```bash
./scripts/package-dmg.sh --check
./scripts/package-dmg.sh --release
```

The check tests Keychain and Apple notarization access without uploading the app. If several identities appear, export `SIGN_IDENTITY` with the exact certificate name for the intended team. The release command builds Blurb, signs the app and DMG, submits the DMG to Apple, attaches the accepted ticket and checks Gatekeeper. Upload only the verified DMG printed from `dist/release/` to the matching GitHub Release. The command does not publish to GitHub.
