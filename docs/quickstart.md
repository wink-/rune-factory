# Rune Factory on Windows

Try [the gallery](https://wink-.github.io/rune-factory/) in your browser, or build your own desktop app with the steps below. The live Dispatch grid uses sample data. Changes last until you reload the page.

## Start with the Windows x64 download

1. Install Git, PowerShell 7.3+, Rustup and the Visual Studio C++ build tools with the Windows SDK.
2. Unzip the [latest Windows archive](https://github.com/wink-/rune-factory/releases/latest) into a new directory. Open PowerShell in that directory.
3. Set up the pinned tools and create your first app. The commands below target this checkout. For an older release archive, run `.\rf.exe doctor` first and use the Rune revision it reports.

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
rustup toolchain install 1.99.1 --profile minimal --component rustfmt,clippy
cargo +1.99.1 install --locked --git https://github.com/anomalyco/rune --rev 8aff10c78deeaf4ed558d179a70cfb9a8c8eb007 rune-cli
.\rf.exe doctor
.\rf.exe demo desk-watch
```

Use a new name each time. The first build needs network access and can take several minutes. The command checks both workspaces and renders the overview without opening a desktop window. To skip rendering, use `.\rf.exe demo desk-watch --no-render`.

## Inspect the result

```powershell
Set-Location desk-watch
..\rf.exe inspect --scene overview --key theme --json
..\rf.exe gallery
```

Look for the checked theme switch, then open `build/gallery.html` for searchable examples and Rust source. Change a label in `crates/desk-watch-studio/src/views.rs` and run `..\rf.exe verify` to test the app again. Only verify projects you trust. The CLI executes their build and verification scripts.

Add the folder containing `rf.exe` to your PATH to use `rf` from other folders. The archive also includes the optional Rune Builder skill. Copy `rune-builder` into your Codex skills directory if you have no existing copy. For an existing installation, follow the [source update instructions](https://github.com/wink-/rune-factory#install).

The starter includes a copy of the MIT license. Dependencies have their own licenses. See `THIRD-PARTY-NOTICES.txt` in the archive.
