# Fork Architecture & Seams

Reference map for WebStorm-parity features, upstream seams, settled decisions, and verified crate paths in this fork.

## Active WebStorm Features & Seams

### 1. Git Commit Panel (Left Dock)
- **Setting**: `git_panel.layout: "jetbrains"` defined in `crates/settings_content/src/settings_content.rs` and `crates/git_ui/src/git_panel_settings.rs`.
- **Implementation & tests**: `crates/git_ui/src/git_panel/jetbrains.rs`
- **Upstream seam**: `crates/git_ui/src/git_panel.rs`
- **Settled decisions**:
  - Opt-in via `git_panel.layout` (no per-layout visual defaults forced on upstream layout).
  - `GitPanelTab::Stash` tab support.
  - Recent commit messages filtered to the current git user (`messages_by_author`).
  - Indentation constants: `JETBRAINS_CHILD_INDENT = 40.0`, `JETBRAINS_TREE_INDENT = 20.0`.

### 2. Git Bottom Dock (Log / Branches / Graph)
- **Implementation & tests**: `crates/git_ui/src/git_graph/jetbrains.rs`
  - Note: currently ~4.3k lines. When next making significant changes here, split it into `crates/git_ui/src/git_graph/jetbrains/` submodules while keeping the `git_graph.rs` seam untouched.
- **Upstream seams**: `crates/git_ui/src/git_graph.rs`, `crates/workspace/src/workspace_settings.rs` (full-width bottom dock positioned below the left dock).
- **Features**: WebStorm branch context menus (pull merge/rebase, push), ahead/behind (`↓`/`↑`) badges on local branches, push confirmation dialog, responsive scrollable commit message pane, all containing branches for selected commit, and collapse/hide dock button.

### 3. Live Git Status Sync & Left Restore Buttons
- **Files**: `crates/project/src/git_store.rs`, `crates/editor/src/git.rs`, `crates/editor/src/element.rs`, `crates/editor/src/split.rs`, `crates/git_ui/src/unstaged_diff.rs`, `crates/git_ui/src/diff_multibuffer.rs`, `crates/git_ui/src/git_panel.rs`.
- **Conflict note**: This area touches hot upstream files. Extract new helpers into sibling modules rather than growing inline hunks.

### 4. Search Everywhere & Title Bar Search Button
- **Files**: `crates/search/src/text_finder.rs`, `crates/search/src/text_finder/delegate.rs`, `crates/title_bar/src/title_bar.rs`, `crates/zed_actions/src/lib.rs`, `assets/keymaps/linux/jetbrains.json`, `assets/keymaps/macos/jetbrains.json`.

### 5. Git Backend Helpers
- **Files**: `crates/git/src/repository.rs`, `crates/fs/src/fake_git_repo.rs`.

### 6. Diff Viewer "Jump to Source" Button
- **Implementation & tests**: `crates/git_ui/src/jetbrains.rs`, `crates/git_ui_core/src/file_diff_view/jetbrains.rs`
- **Upstream seams**: `crates/git_ui/src/solo_diff_view.rs`, `crates/git_ui/src/commit_view.rs`, `crates/git_ui/src/project_diff.rs`, `crates/git_ui/src/unstaged_diff.rs`, `crates/git_ui/src/staged_diff.rs`, `crates/git_ui/src/branch_diff.rs`, `crates/git_ui_core/src/file_diff_view.rs`, `assets/keymaps/linux/jetbrains.json`, `assets/keymaps/macos/jetbrains.json`.
- **Behavior**: Adds a toolbar `IconName::FileCode` button ("Jump to Source", bound to `F4` on Linux/macOS and `Cmd+Down` on macOS) across all file/project/commit/staged/unstaged/branch diff views, opening the editable working-tree file at the current cursor line (with LHS-to-RHS line translation in split view).

## Verified Path & Import Gotchas
- **Keymaps**: `assets/keymaps/linux/jetbrains.json` and `assets/keymaps/macos/jetbrains.json` (there is no root `assets/keymaps/jetbrains.json`).
- **`IconName`**: `crates/icons/src/icons.rs` (not `crates/ui`).
- **`Checkbox`**: `crates/ui/src/components/toggle.rs` (not `checkbox.rs`).
- **`RelPath`**: `crates/path/src/rel_path.rs` (not `crates/util`).
- **`FakeFs` / fake git types**: `crates/fs/src/fs.rs`; `fake_git_repo` is private inside `fs` — import fake git types from `fs::` re-exports.
- **`.agents/` and `.gitignore`**: `.agents` is gitignored on line 11 of `.gitignore`. Stage fork skills/configs under `.agents/` once with `git add -f` rather than modifying `.gitignore`.
