# Zed WebStorm Fork

This personal fork makes Zed look and behave like JetBrains WebStorm while staying easy to sync with `upstream/main`.

## Fork Principles
- **WebStorm parity**: Match WebStorm's layout, interactions, shortcuts, and responsive overflow behavior. Confirm exact WebStorm geometry and pane placement before coding new UI.
- **Sibling module + thin seam**: Put fork logic and fork tests in dedicated sibling modules (`jetbrains.rs` or `jetbrains/`), never appended to upstream `mod tests`. Limit upstream file edits to thin delegation hooks and `pub(super)` visibility openers.
- **Personal fork override**: Keep upstream `AGENTS.md`, `README.md`, and `.gitignore` untouched (waive the upstream `AGENTS.md` PR-review banner rule for `README.md` on this personal fork).
- **Compile-verified syncs**: After any upstream merge or rebase, run `./script/fork-check` and pass tests for touched/conflicted crates before committing or pushing.

## Pointers
- **Adding or modifying fork features, keymaps, or git/search/UI seams** → read `docs/fork/architecture.md` first for existing seams, settled decisions, and verified crate paths.
- **Building, installing, or verifying locally** → read `docs/fork/workflow.md` and run `./script/fork-check`.
- **Reviewing diffs or planning edits touching upstream files** → apply `FORK_STANDARDS.md`.
- **Syncing `main` from `upstream/main` or updating `jetbrains-git-panel`** → use the `upstream-sync` skill (`.agents/skills/upstream-sync/SKILL.md`).
