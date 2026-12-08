# Scoop

Манифест `tgen.json` — шаблон. После релиза подставь `hash` из
`tgen-cli-x86_64-pc-windows-msvc.zip.sha256`:

```powershell
scoop install https://raw.githubusercontent.com/nevermind477/scoop-bucket/main/tgen.json
```

Или локально:

```powershell
scoop install .\packaging\scoop\tgen.json
```
