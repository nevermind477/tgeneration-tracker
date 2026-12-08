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

## TODO

- `dist` / GitHub Releases (shell, PowerShell, Homebrew, MSI).
- `.deb` / `.rpm` через `cargo-deb` / `cargo-generate-rpm`.
- Scoop / WinGet.
- SHA256 для prebuilt-бинарей.
