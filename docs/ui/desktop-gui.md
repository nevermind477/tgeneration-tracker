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
binary, so a plain `cargo build -p tgen-gui` works without Node. Rebuild the UI
after changing Svelte sources:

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
cd crates/tgen-gui/src-tauri
npx @tauri-apps/cli@2 build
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
