# Fork Review & Planning Standards

Use this checklist when reviewing diffs or planning edits that touch upstream-owned files.

## Conflict-Isolation Audit
- **Inline hunk budget**: Any inline hunk larger than ~15 lines in an upstream-owned file must justify why it cannot live in a sibling `jetbrains.rs` or `jetbrains/` module behind a thin delegation hook.
- **Test placement**: Fork unit and GPUI tests must live in sibling fork modules, never appended to the end of an upstream `mod tests` block.
- **Protected upstream files**: `AGENTS.md`, `README.md`, `.gitignore`, and `.cargo/config.toml` must have zero fork edits.

## WebStorm Parity Audit
- **Visual alignment & placement**: Indentation, icon spacing, badges, dock placement (e.g., full-width bottom dock), and context-menu actions match WebStorm's UI and UX.
- **Responsive overflow**: Narrow widths and short heights scroll or clip cleanly without pushing sibling panes off-screen; verify with GPUI layout tests where practical.

## Verification
- `./script/fork-check` passes cleanly (`cargo check -p zed -p cli` and `./script/check-keymaps` when keymaps changed).
- Targeted tests (`cargo test -p <crate>`) pass for touched or conflicted crates.
