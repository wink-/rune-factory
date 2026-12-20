# Workspaces and revisions

In PowerShell on Windows, prepend Rustup in each shell before direct Cargo calls.

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
cargo --version
rustc -Vv
```

## Two CLIs

`rf` on `PATH` is the installed CLI. `cargo build --locked -p factory-cli` produces a second one at `<root>/target/debug/rf` from the checkout. Run `rf --version` on both before relying on either. They can share a Rune pin while the installed build embeds older samples and component sources or lacks a new command. In a Factory checkout, use the workspace build for embedded sources and unreleased commands, and say which build a result came from.

The global `rune` CLI behind `rune pins check` and `rf doctor` is installed once per machine, at one revision. Reinstalling it for one checkout changes it for every worktree, including a sibling pinned to another revision. Run `rf doctor` in each affected checkout before and after, and report the change.

## Select a project layout

For an existing repository, `rf discover` reads frozen Cargo metadata and scans immediate directories plus `crates/*` and `apps/*` for excluded UI manifests. Use `--manifest-path` for other layouts. `rf doctor --project` checks project resolution while plain `rf doctor` checks Factory's tools. A different resolved pin is supported. Literal scene names and tooling feature declarations are hints. Check how the application dispatches its flags before any launch, including a help probe.

Preview an optional profile with `rf adopt --dry-run`. Only `rf adopt` creates `.rune-factory.json`. For a trusted app, `rf check --manifest-path <file>` and `rf verify --manifest-path <file>` run locked Cargo checks and tests respectively. Add `--bin <name>` to narrow the target. An explicit `--check-script <file.ps1>` runs that script with no Factory arguments. Keep the app's own gate for special flags. For read-only work use existing captures and skip builds, scripts and profile writes.

Use `rf api Type::member` or `rf api Cx --methods` with the UI manifest. `rf api --diff <full-sha>..<full-sha>` compares cached declarations without upgrading. Check source for conditional APIs, generated methods and re-exports. Read the sample or component's `requires` and `rev` fields before reusing it.

For a new Factory app, run `rf new desk-watch` from its parent, then work in `desk-watch`. The root workspace builds the core and CLI. The excluded `crates/desk-watch-studio` has its own workspace and lockfile. Its dependency on the core is one-way. Keep GPU, text and UI dependencies in Studio. Preserve `#![forbid(unsafe_code)]` at every crate root. Build a shared change against both lockfiles.

For a small standalone app without Factory, use `rune new my-app --rev <40-character-sha>`. Read [Rune's CLI](https://github.com/anomalyco/rune/blob/dev/crates/rune-cli/README.md) at the chosen revision. If the CLI is missing, a pinned installation uses `cargo install --locked --git https://github.com/anomalyco/rune --rev <sha> rune-cli`. Use the repository's toolchain. The Factory sample was verified on Windows on Rust 1.99.1 with Rune `d8452f85de5887ea20a6bed4a20c79f641682170`, and before that with Rune `8aff10c78deeaf4ed558d179a70cfb9a8c8eb007`.

## Check or update a pin

`rf api <identifier> --manifest-path <ui-manifest> --json` reads the workspace's frozen metadata and locked git SHA. It searches committed sources in Cargo's matching checkout. Use `cargo fetch --locked` in Studio if missing. A query with `--rev <sha>` overrides discovery. A `Type::member` lookup searches one crate, `rune` unless `--crate` names another; from Rune `d8452f8` on, `El`, `Cx` and `Tx` are defined in `rune-el`. Outside a Cargo project, the fallback is the bundled revision. For forks, vendored sources or path overrides, inspect the project's resolved checkout directly.

For an upstream review, run `rf upstream --json` and inspect its compare URL. A newer `dev` commit is a candidate. With a reviewed, trusted full SHA, `rf trial <sha>` tests **two copies of the bundled template** in `build/upstream`. It repins only the scratch candidate. Read the resulting `trial.json`, both sets of evidence and any changed images. Cargo executes dependency code. Use a trusted workspace and revision. A successful trial covers the template on that host. If the pin needs changes in the starter, pass them as `--starter-patch FILE`, a `git diff` of `templates/desktop-app`, and read a comparison across two pins as a report: it fails on any changed pixel. Verify the user's actual project independently before adopting a new revision.

- Locate the UI workspace root through `cargo metadata --format-version 1 --no-deps --manifest-path <ui-manifest>`. The patch table belongs at this workspace root. Cargo does not inherit it from Rune.
- Run `rune pins check` there. If the project intentionally uses a mirror or a local checkout, keep its arrangement and verify the dependency graph directly.
- On a requested upgrade, inspect the target revision's root manifest and changelog. Preview `rune pins sync --rev <sha> --dry-run`, then sync, review the manifest, `.rune-pin.json` and lockfile together. Every upstream Rune dependency and patch shares the same URL and revision. Investigate unused patches and duplicate versions. Avoid copying the patch list from a different app.
- Align workspace versions, update the app changelog and verify both workspaces with locked builds. In a Factory checkout run the repository gate to retest the embedded template.

Recover missing APIs by reading `crates/rune/README.md`, `examples/README.md`, and the corresponding implementation and tests under the exact checkout in Cargo's git cache. Reference [upstream](https://github.com/anomalyco/rune) using the pinned SHA in place of `dev`.
