# Blurb Blood

Native macOS screenshot, privacy-redaction, quick-note & agent-ready to-do HUD rewritten in **Blood 0.0.25**.

## Quick Start

```sh
./scripts/install-toolchain.sh  # downloads + SHA-256-verifies Blood v0.0.25 and pinned pkg/*
./scripts/bootstrap.sh          # links Blood v0.0.25 and syncs pkg/*
./scripts/test.sh               # line budget (<=800), workspace tests, blood check
./scripts/build.sh --dev        # compiles staged binary & signs isolated Blurb Dev.app
./scripts/run.sh                # launches isolated dev build
```

## Architecture Boundaries

- **`libs/blurb_host/` (thin OS shims):** macOS ObjC/C bridges (`mac/*.m`, `-fobjc-arc -Wall -Wextra -Werror`) for global `CGEventTap` hotkeys, `NSStatusBar` menu bar, CoreAudio PCM sound output, Force Touch haptics, `NSPasteboard` PNG copy, native screen capture, file drag-out, Dock visibility, and privacy pane deep links. Zero business logic.
- **`src/` (pure Blood, single `blurb` namespace):** grouped into `src/<area>/` subfolders (`model/`, `ui/`, `hud/`, `settings/`, `annotate/`, `onboarding/`, `sound/`, `host/`, `cli/`). Every `.blood` file stays `<= 800` lines.
- **`cmd/blurb/` (binary root):** wires host services and invokes `blurb.run_main()`.
- **Never fork `pkg/*`:** `pkg/` is gitignored and synced from pinned upstream `anomalyco/blood`.
