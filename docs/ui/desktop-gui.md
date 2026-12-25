# Desktop GUI (Tauri 2 + Svelte 5)

`tgen-gui` is the cross-platform desktop client. It is a thin client over the
same `tgen` CLI and core used by the Omarchy widget.

## Features

- overview: place, score, streak, solved tasks, activity heatmap;
- day details on click with contest/status and an in-contest-only mode;
- submissions list with run status/source and solution submit form;
- deadlines grouped by exact time, with countdown and algocourses links;
- tasks and public leaderboard;
- settings: student, course, filter, heatmap period, recent runs, refresh
  interval, notifications, quiet hours;
- account diagnostics from `tgen auth status`;
- ejudge login/password and API key entry through the Account tab; after
  login the daemon syncs runs and streak uses real submission timestamps.

The GUI reads Omarchy colors from
`~/.local/state/omarchy/current/theme/colors.toml` and falls back to its
built-in dark palette.

## Build

Requirements: Rust, Node.js 20.19+, and Linux `webkit2gtk-4.1` (for Linux).

```bash
./scripts/build-gui.sh
./target/debug/tgen-gui
```

Release binary:

```bash
./scripts/build-gui.sh --release
```

The UI is prebuilt into `crates/tgen-gui/ui/dist` and embedded into the Rust
binary. The Tauri app lives in its own Cargo workspace under
`crates/tgen-gui/src-tauri`, so the root workspace and cargo-dist do not pull
in GTK/WebKit. Build it with `./scripts/build-gui.sh` (or
`cargo build --manifest-path crates/tgen-gui/src-tauri/Cargo.toml`). Rebuild the
UI after changing Svelte sources:

```bash
cd crates/tgen-gui/ui
npm run build
```

## Development

Run Vite with HMR and Tauri in dev mode:

```bash
cd crates/tgen-gui/src-tauri
npx @tauri-apps/cli@2 dev --config tauri.dev.conf.json
```

The first run downloads the Tauri CLI through `npx`.

## Bundle

```bash
# CLI and daemon must be built into target/release and copied with the host triple:
TARGET="$(rustc -vV | sed -n 's/^host: //p')"
cargo build --locked --release -p tgen-cli -p tgen-daemon
cp target/release/tgen "target/release/tgen-bundle-cli-${TARGET}"
cp target/release/tgen-daemon "target/release/tgen-bundle-daemon-${TARGET}"
cd crates/tgen-gui/src-tauri
CARGO_TARGET_DIR=../../../target npx @tauri-apps/cli@2 build --config tauri.bundle.conf.json
```

Tauri creates the platform bundles (`.deb`, `.rpm`, AppImage, MSI, `.app`/DMG
depending on the host). `tgen` and `tgen-daemon` are bundled as external
binaries; the GUI falls back to an installed `tgen` in `PATH` or at
`~/.local/share/tgen/bin/tgen`.

## Security

- the webview is local; CSP allows only local assets and Tauri IPC;
- only `http(s)` URLs can be opened externally;
- settings are validated in Rust before writing `~/.config/tgen/config.toml`;
- credentials stay in keyring/env; the webview never receives passwords.
