---
name: upstream-sync
description: >-
  Use when syncing local `main` with `upstream/main`, merging or rebasing `jetbrains-git-panel` onto `main`, or resolving upstream merge conflicts in this fork.
---

# Upstream Sync

Syncs `main` from `upstream/main`, updates `jetbrains-git-panel`, and enforces compile and test verification before committing or pushing.

## Steps

1. **Inspect repository state**
   Run `git status -sb`, `git branch -vv`, and `git remote -v`. Ensure the working tree is clean before fetching or merging.
   - *Done when*: current branch, clean tree, and `upstream` remote are confirmed.

2. **Fast-forward `main` from `upstream/main`**
   Fetch `upstream/main` and fast-forward local `main` (`git fetch upstream main && git fetch . upstream/main:main`, or checkout `main` and `git merge --ff-only upstream/main`). Push `origin main` if requested.
   - *Done when*: `main` matches `upstream/main`.

3. **Merge or rebase `jetbrains-git-panel`**
   On `jetbrains-git-panel`, run `git merge --no-edit main` (or `git rebase main` if explicitly requested).
   When resolving conflicts:
   - Keep fork logic and fork tests in sibling `jetbrains.rs` / `jetbrains/` modules and preserve thin seams in upstream files.
   - Keep `AGENTS.md`, `README.md`, `.gitignore`, and `.cargo/config.toml` free of fork edits.
   - *Done when*: all conflicts are resolved and `git diff --check` reports no conflict markers.

4. **Mandatory compile & test gate (before committing or pushing)**
   Run:
   - `./script/fork-check` (runs `cargo check -p zed -p cli`, `./script/check-keymaps` when keymaps changed, and prints the upstream diff footprint)
   - `cargo test -p <crate>` for every crate that had merge conflicts or post-merge API fixups.
   Do not commit, amend, or push while any compile error or test failure remains.
   - *Done when*: `./script/fork-check` and all relevant crate tests exit 0.

5. **Commit, push, and report**
   Commit the verified merge/fixups and push. Report resolved conflicts, any upstream API fixups, and the exact commands run with their results.
