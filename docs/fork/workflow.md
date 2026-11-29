# Fork Local Build & Verification Workflow

## Release Build & Local Install (Linux)
- Build with:
  ```bash
  cargo build --release -p zed -p cli
  ```
  Debug builds exhibit mouse selection lag on high-polling external mice. Avoid `./script/install-linux` (it pulls musl/remote-server builds).
- Symlink binaries per `docs/src/development/linux.md`:
  - `target/release/cli` → `~/.local/bin/zed`
  - `target/release/zed` → `~/.local/libexec/zed-editor` (or `~/.local/lib/zed/zed-editor`)

## Linker Flags
- Keep `export RUSTFLAGS="-C link-arg=-fuse-ld=mold"` in `~/.bashrc` rather than modifying `.cargo/config.toml`.

## Verification Commands
- **Fork check (compile + keymaps + upstream diff footprint)**:
  ```bash
  ./script/fork-check
  ```
  Pass `--diff-only` for a fast diff-footprint check without running `cargo`.
- **Targeted tests**:
  ```bash
  cargo test -p git_ui --lib jetbrains
  ```
  Run `cargo test -p <crate>` for any crate touched or involved in an upstream merge conflict.
- **Linting**:
  ```bash
  ./script/clippy -p <crate>
  ```
  Always use `./script/clippy` rather than bare `cargo clippy`.
