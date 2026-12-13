# Pulse development

- Use Rustup. In Windows PowerShell start each Cargo shell with `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"`.
- Keep the CLI and core independent of Rune. Studio is its own excluded workspace with a separate lockfile. Keep versions and CHANGELOG.md aligned and retain the unsafe-code ban.
- Use `rf check` while editing core logic. Run `rf verify` for a shared change or UI change and view the resulting screenshots. The equivalent scripts are documented in README.md.
- Use `rf api <identifier>` for the locked Rune source. Search example code with `rf samples <terms>`. When examples change run `rf gallery` and inspect the snapshots and source in `build/gallery.html`.
- Keep all unattended verification offline. No interactive app, tray startup, device access or `rune dev`. Use the runtime tests, `--list-scenes`, `--version`, `--snap <file.png> --scene <name>` or `--tree <temp-file> --scene <name>` with cleanup. Preserve the Rune tooling feature.
- Keep external checks and approved baselines read-only. Package through the verified script. Do not hand-roll release archives.
