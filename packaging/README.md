# Упаковка

## Arch / Omarchy

```bash
cd packaging/aur
makepkg -si
```

Или через AUR-хелпер:

```bash
yay -S tgen-git
```

Omarchy-плагин ставится отдельно:

```bash
omarchy plugin add https://github.com/nevermind477/tgeneration-tracker.git --enable
```

Desktop GUI:

```bash
cd packaging/aur/tgen-gui-git
makepkg -si
# или
yay -S tgen-gui-git
```

## Nix

```bash
nix run github:nevermind477/tgeneration-tracker#tgen
```

Или добавить в flake inputs и `pkgs.tgen`.

## Из исходников

```bash
cargo install --locked --path crates/tgen-cli
# или
./scripts/bootstrap.sh
```

## Omarchy plugin

`install.sh` собирает `tgen`/`tgen-daemon` в
`~/.local/share/tgen/bin` и копирует QML-плагин.

## GitHub Releases (dist)

Релиз создаётся тегом `v2.0.0-beta.2` (или следующим SemVer).
`dist` собирает архивы и installers:

```bash
# Linux/macOS
curl -LsSf https://github.com/nevermind477/tgeneration-tracker/releases/latest/download/tgen-cli-installer.sh | sh

# Windows
irm https://github.com/nevermind477/tgeneration-tracker/releases/latest/download/tgen-cli-installer.ps1 | iex

# Homebrew (формула в релизе)
brew install ./tgen-cli.rb

# npm
npm install -g tgen-cli
```

`tgen-daemon` имеет отдельные `tgen-daemon-installer.sh/.ps1`.
MSI для Windows — `tgen-cli-x86_64-pc-windows-msvc.msi`.

## Desktop GUI (Tauri)

```bash
./scripts/build-gui.sh --release
# или полноценные бандлы:
cd crates/tgen-gui/src-tauri
npx @tauri-apps/cli@2 build
```

GUI требует установленный `tgen` (PATH или `~/.local/share/tgen/bin/tgen`).
Tauri создаёт `.deb`, `.rpm`, AppImage, MSI или `.app` в зависимости от хоста.
Подробности — `docs/ui/desktop-gui.md`.

## Debian / RPM

Нужен `nfpm` (https://nfpm.goreleaser.com):

```bash
go install github.com/goreleaser/nfpm/v2/cmd/nfpm@latest
./packaging/build-linux.sh
```

Скрипт создаёт `dist/tgen_<version>_<arch>.deb` и
`dist/tgen-<version>.<arch>.rpm` с `tgen`, `tgen-daemon` и
systemd user unit `tgen-daemon.service`.

## systemd

```bash
systemctl --user enable --now tgen-daemon.service
```

`tgen daemon ensure` сам создаёт `~/.config/systemd/user/tgen-daemon.service`
и включает его при наличии systemd user session. На системах без systemd
остаётся fallback через `setsid`.

## Scoop / WinGet

Шаблоны в `packaging/scoop/tgen.json` и
`packaging/winget/Nevermind477.Tgen.yaml`. После релиза подставь sha256.

## TODO

- Подписанные releases.
- Публикация scoop-bucket / winget-pkgs.
