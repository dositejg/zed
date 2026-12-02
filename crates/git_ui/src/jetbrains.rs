use crate::{
    commit_view::{CommitView, OpenFileAtHead},
    diff_multibuffer::DiffMultibuffer,
    solo_diff_view::SoloDiffView,
    staged_diff::StagedDiff,
};
use editor::{Editor, SplittableEditor, actions::OpenExcerpts};
use git::repository::RepoPath;
use gpui::{App, Entity, FocusHandle, Focusable as _, WeakEntity, Window};
use language::{Point, ToPoint as _};
use project::{Project, ProjectPath};
use ui::{IconButton, IconName, IconSize, Tooltip, prelude::*};
use util::ResultExt as _;
use workspace::Workspace;

pub(crate) fn open_project_path_at_point(
    workspace: WeakEntity<Workspace>,
    project_path: ProjectPath,
    target_point: Option<Point>,
    window: &mut Window,
    cx: &mut App,
) {
    window.defer(cx, move |window, cx| {
        let Some(open_task) = workspace
            .update(cx, |workspace, cx| {
                workspace.open_path(project_path, None, true, window, cx)
            })
            .log_err()
        else {
            return;
        };
        window
            .spawn(cx, async move |cx| {
                let item = open_task.await?;
                if let Some(point) = target_point
                    && let Some(editor) = item.downcast::<Editor>()
                {
                    editor.update_in(cx, |editor, window, cx| {
                        if let Some(buffer_snapshot) =
                            editor.buffer().read(cx).snapshot(cx).as_singleton()
                        {
                            let clamped =
                                buffer_snapshot.point_from_external_input(point.row, point.column);
                            editor.go_to_singleton_buffer_point(clamped, window, cx);
                        }
                    })?;
                }
                anyhow::Ok(())
            })
            .detach_and_log_err(cx);
    });
}

pub(crate) fn cursor_point_in_splittable_editor(
    splittable: &SplittableEditor,
    cx: &App,
) -> Option<Point> {
    let focused = splittable.focused_editor();
    if let Some(lhs_editor) = splittable.lhs_editor()
        && focused.entity_id() == lhs_editor.entity_id()
    {
        let lhs = lhs_editor.read(cx);
        let head = lhs.selections.newest_anchor().head();
        let lhs_snapshot = lhs.buffer().read(cx).snapshot(cx);
        let (lhs_anchor, lhs_buf_snapshot) = lhs_snapshot.anchor_to_buffer_anchor(head)?;
        let base_point = lhs_anchor.to_point(lhs_buf_snapshot);
        let diff = lhs_snapshot.diff_for_buffer_id(lhs_anchor.buffer_id)?;
        let rhs_buffer_id = diff.buffer_id();
        let rhs_multibuffer = splittable.rhs_editor().read(cx).buffer().read(cx);
        let rhs_buffer = rhs_multibuffer.buffer(rhs_buffer_id)?;
        let rhs_diff = rhs_multibuffer.diff_for(rhs_buffer_id)?;
        let rhs_snapshot = rhs_buffer.read(cx).snapshot();
        return Some(
            rhs_diff
                .read(cx)
                .snapshot(cx)
                .base_text_point_to_buffer_point(base_point, &rhs_snapshot),
        );
    }

    let rhs = splittable.rhs_editor().read(cx);
    let head = rhs.selections.newest_anchor().head();
    let rhs_snapshot = rhs.buffer().read(cx).snapshot(cx);
    let (rhs_anchor, rhs_buf_snapshot) = rhs_snapshot.anchor_to_buffer_anchor(head)?;
    Some(rhs_anchor.to_point(rhs_buf_snapshot))
}

impl SoloDiffView {
    pub(crate) fn can_open_source_file(&self, cx: &App) -> bool {
        let deleted_in_status = self
            .repository
            .read(cx)
            .status_for_path(&self.repo_path)
            .is_some_and(|entry| entry.status.is_deleted());
        let deleted_on_disk = self
            .loaded_diff_buffer
            .main_buffer
            .read(cx)
            .file()
            .is_some_and(|file| file.disk_state().is_deleted());
        !deleted_in_status && !deleted_on_disk
    }

    pub(crate) fn open_source_file(&self, window: &mut Window, cx: &mut App) {
        if !self.can_open_source_file(cx) {
            return;
        }
        let editor = self.editor.read(cx);
        let is_empty = editor.rhs_editor().read(cx).buffer().read(cx).is_empty();
        if !is_empty {
            let focused_editor = editor.focused_editor().clone();
            focused_editor.update(cx, |editor, cx| {
                editor.open_excerpts(&OpenExcerpts, window, cx);
            });
            return;
        }

        let project_path = self
            .repository
            .read(cx)
            .repo_path_to_project_path(&self.repo_path, cx)
            .or_else(|| {
                let file = self.loaded_diff_buffer.main_buffer.read(cx).file()?;
                Some(ProjectPath {
                    worktree_id: file.worktree_id(cx),
                    path: file.path().clone(),
                })
            });

        if let Some(project_path) = project_path {
            open_project_path_at_point(self.workspace.clone(), project_path, None, window, cx);
        }
    }
}

pub(crate) fn solo_diff_jump_to_source_button(
    solo_diff: &Entity<SoloDiffView>,
    cx: &App,
) -> IconButton {
    let focus_handle = solo_diff.focus_handle(cx);
    let can_open = solo_diff.read(cx).can_open_source_file(cx);
    let weak_solo_diff = solo_diff.downgrade();

    IconButton::new("solo-diff-jump-to-source", IconName::FileCode)
        .icon_size(IconSize::Small)
        .disabled(!can_open)
        .tooltip(Tooltip::for_action_title_in(
            "Jump to Source",
            &OpenExcerpts,
            &focus_handle,
        ))
        .on_click(move |_, window, cx| {
            if let Some(solo_diff) = weak_solo_diff.upgrade() {
                solo_diff.update(cx, |solo_diff, cx| {
                    solo_diff.open_source_file(window, cx);
                });
            }
        })
}

impl CommitView {
    pub(crate) fn source_file_target(&self, cx: &App) -> Option<(ProjectPath, Option<Point>)> {
        let splittable = self.editor.read(cx);
        let repo_path = splittable
            .focused_editor()
            .read(cx)
            .active_buffer(cx)
            .and_then(|buffer| buffer.read(cx).file().map(|file| file.path().clone()))
            .or_else(|| {
                splittable
                    .rhs_editor()
                    .read(cx)
                    .active_buffer(cx)
                    .and_then(|buffer| buffer.read(cx).file().map(|file| file.path().clone()))
            })
            .map(|rel_path| RepoPath::from_rel_path(&rel_path))
            .or_else(|| self.file_filter.clone())?;

        let project_path = self
            .repository
            .read(cx)
            .repo_path_to_project_path(&repo_path, cx)?;
        self.project.read(cx).entry_for_path(&project_path, cx)?;
        let target_point = cursor_point_in_splittable_editor(splittable, cx);
        Some((project_path, target_point))
    }

    pub(crate) fn open_source_file_at_head(&self, window: &mut Window, cx: &mut App) {
        if let Some((project_path, target_point)) = self.source_file_target(cx) {
            open_project_path_at_point(
                self.workspace.clone(),
                project_path,
                target_point,
                window,
                cx,
            );
        }
    }
}

pub(crate) fn commit_view_jump_to_source_button(
    commit_view: &Entity<CommitView>,
    cx: &App,
) -> IconButton {
    let focus_handle = commit_view.focus_handle(cx);
    let can_open = commit_view.read(cx).source_file_target(cx).is_some();
    let weak_commit_view = commit_view.downgrade();

    IconButton::new("commit-view-jump-to-source", IconName::FileCode)
        .icon_size(IconSize::Small)
        .disabled(!can_open)
        .tooltip(Tooltip::for_action_title_in(
            "Jump to Source",
            &OpenFileAtHead,
            &focus_handle,
        ))
        .on_click(move |_, window, cx| {
            if let Some(commit_view) = weak_commit_view.upgrade() {
                commit_view.update(cx, |commit_view, cx| {
                    commit_view.open_source_file_at_head(window, cx);
                });
            }
        })
}

pub(crate) fn diff_multibuffer_jump_to_source_button(
    id: &'static str,
    diff: &Entity<DiffMultibuffer>,
    project: &Entity<Project>,
    focus_handle: &FocusHandle,
    cx: &App,
) -> IconButton {
    let diff_read = diff.read(cx);
    let can_open = !diff_read.multibuffer().read(cx).is_empty()
        && diff_read
            .active_project_path(cx)
            .is_some_and(|path| project.read(cx).entry_for_path(&path, cx).is_some());
    let weak_diff = diff.downgrade();

    IconButton::new(id, IconName::FileCode)
        .icon_size(IconSize::Small)
        .disabled(!can_open)
        .tooltip(Tooltip::for_action_title_in(
            "Jump to Source",
            &OpenExcerpts,
            focus_handle,
        ))
        .on_click(move |_, window, cx| {
            if let Some(diff) = weak_diff.upgrade() {
                let focused_editor = diff.read(cx).editor().read(cx).focused_editor().clone();
                focused_editor.update(cx, |editor, cx| {
                    editor.open_excerpts(&OpenExcerpts, window, cx);
                });
            }
        })
}

pub(crate) fn staged_diff_jump_to_source_button(
    staged_diff: &Entity<StagedDiff>,
    focus_handle: &FocusHandle,
    cx: &App,
) -> IconButton {
    let staged_diff_read = staged_diff.read(cx);
    let diff_read = staged_diff_read.diff.read(cx);
    let project = &staged_diff_read.project;
    let can_open = !diff_read.multibuffer().read(cx).is_empty()
        && diff_read
            .active_project_path(cx)
            .is_some_and(|path| project.read(cx).entry_for_path(&path, cx).is_some());
    let weak_staged_diff = staged_diff.downgrade();

    IconButton::new("staged-diff-jump-to-source", IconName::FileCode)
        .icon_size(IconSize::Small)
        .disabled(!can_open)
        .tooltip(Tooltip::for_action_title_in(
            "Jump to Source",
            &OpenExcerpts,
            focus_handle,
        ))
        .on_click(move |_, window, cx| {
            if let Some(staged_diff) = weak_staged_diff.upgrade() {
                let staged_diff_read = staged_diff.read(cx);
                let diff_read = staged_diff_read.diff.read(cx);
                if let Some(project_path) = diff_read.active_project_path(cx)
                    && staged_diff_read
                        .project
                        .read(cx)
                        .entry_for_path(&project_path, cx)
                        .is_some()
                {
                    let target_point =
                        cursor_point_in_splittable_editor(diff_read.editor().read(cx), cx);
                    open_project_path_at_point(
                        staged_diff_read.workspace.clone(),
                        project_path,
                        target_point,
                        window,
                        cx,
                    );
                }
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git_panel::GitStatusEntry;
    use editor::{SelectionEffects, ToggleSplitDiff};
    use git::{
        repository::CommitDetails,
        status::{FileStatus, StageStatus, StatusCode, TrackedStatus},
    };
    use gpui::TestAppContext;
    use multi_buffer::MultiBufferPoint;
    use project::{
        FakeFs, Fs as _,
        git_store::{CommitDiff, CommitFile, diff_buffer_list::DiffBase},
    };
    use serde_json::json;
    use settings::{DiffViewStyle, SettingsStore};
    use std::path::Path;
    use util::path;
    use workspace::MultiWorkspace;

    fn init_test(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let settings_store = SettingsStore::test(cx);
            cx.set_global(settings_store);
            cx.update_global::<SettingsStore, _>(|store, cx| {
                store.update_user_settings(cx, |settings| {
                    settings.editor.diff_view_style = Some(DiffViewStyle::Unified);
                    settings.editor.minimum_split_diff_width = Some(0.0);
                });
            });
            theme_settings::init(theme::LoadThemes::JustBase, cx);
            language_model::init(cx);
            editor::init(cx);
            crate::init(cx);
        });
    }

    #[gpui::test]
    async fn test_solo_diff_jump_to_source_opens_file_at_cursor(cx: &mut TestAppContext) {
        init_test(cx);

        let fs = FakeFs::new(cx.executor());
        fs.insert_tree(
            path!("/project"),
            json!({
                ".git": {},
                "file.txt": "line 0\nline 1 changed\nline 2\nline 3\n",
            }),
        )
        .await;
        fs.set_head_for_repo(
            Path::new(path!("/project/.git")),
            &[("file.txt", "line 0\nline 1\nline 2\nline 3\n".to_string())],
            "deadbeef",
        );

        let project = Project::test(fs, [Path::new(path!("/project"))], cx).await;
        cx.run_until_parked();
        let repository = project.read_with(cx, |project, cx| {
            project
                .active_repository(cx)
                .expect("project should have a repository")
        });

        let (multi_workspace, cx) =
            cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
        let workspace = multi_workspace.read_with(cx, |mw, _| mw.workspace().clone());

        let entry = GitStatusEntry {
            repo_path: RepoPath::new("file.txt").unwrap(),
            status: FileStatus::Tracked(TrackedStatus {
                index_status: StatusCode::Unmodified,
                worktree_status: StatusCode::Modified,
            }),
            staging: StageStatus::Unstaged,
            diff_stat: None,
        };

        let solo_diff = cx
            .update(|window, cx| {
                SoloDiffView::open_or_focus(
                    entry,
                    repository,
                    DiffBase::Head,
                    workspace.downgrade(),
                    window,
                    cx,
                )
            })
            .await
            .unwrap();
        cx.run_until_parked();

        solo_diff.update_in(cx, |solo_diff, window, cx| {
            let rhs_editor = solo_diff.editor.read(cx).rhs_editor().clone();
            rhs_editor.update(cx, |editor, cx| {
                let point = MultiBufferPoint::new(3, 3);
                editor.change_selections(SelectionEffects::no_scroll(), window, cx, |s| {
                    s.select_ranges([point..point]);
                });
            });
            solo_diff.open_source_file(window, cx);
        });
        cx.run_until_parked();

        workspace.update(cx, |workspace, cx| {
            let active_editor = workspace
                .active_item_as::<Editor>(cx)
                .expect("source file editor should be active");
            active_editor.update(cx, |editor, cx| {
                assert!(editor.buffer().read(cx).is_singleton());
                let snapshot = editor.display_snapshot(cx);
                let cursor = editor.selections.newest::<Point>(&snapshot).head();
                assert_eq!(cursor.row, 2);
                assert_eq!(cursor.column, 3);
            });
        });
    }

    #[gpui::test]
    async fn test_solo_diff_jump_to_source_from_split_lhs_translates_cursor(
        cx: &mut TestAppContext,
    ) {
        init_test(cx);

        let fs = FakeFs::new(cx.executor());
        fs.insert_tree(
            path!("/project"),
            json!({
                ".git": {},
                "file.txt": "line 0\ninserted\nline 1\nline 2\n",
            }),
        )
        .await;
        fs.set_head_for_repo(
            Path::new(path!("/project/.git")),
            &[("file.txt", "line 0\nline 1\nline 2\n".to_string())],
            "deadbeef",
        );

        let project = Project::test(fs, [Path::new(path!("/project"))], cx).await;
        cx.run_until_parked();
        let repository = project.read_with(cx, |project, cx| {
            project
                .active_repository(cx)
                .expect("project should have a repository")
        });

        let (multi_workspace, cx) =
            cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
        let workspace = multi_workspace.read_with(cx, |mw, _| mw.workspace().clone());

        let entry = GitStatusEntry {
            repo_path: RepoPath::new("file.txt").unwrap(),
            status: FileStatus::Tracked(TrackedStatus {
                index_status: StatusCode::Unmodified,
                worktree_status: StatusCode::Modified,
            }),
            staging: StageStatus::Unstaged,
            diff_stat: None,
        };

        let solo_diff = cx
            .update(|window, cx| {
                SoloDiffView::open_or_focus(
                    entry,
                    repository,
                    DiffBase::Head,
                    workspace.downgrade(),
                    window,
                    cx,
                )
            })
            .await
            .unwrap();
        cx.run_until_parked();

        let lhs_editor_id = solo_diff.update_in(cx, |solo_diff, window, cx| {
            solo_diff.editor.update(cx, |splittable, cx| {
                if !splittable.is_split() {
                    splittable.toggle_split(&ToggleSplitDiff, window, cx);
                }
                let lhs_editor = splittable
                    .lhs_editor()
                    .cloned()
                    .expect("split diff should have lhs_editor");
                lhs_editor.update(cx, |editor, cx| {
                    editor.focus_handle(cx).focus(window, cx);
                    let point = MultiBufferPoint::new(2, 0);
                    editor.change_selections(SelectionEffects::no_scroll(), window, cx, |s| {
                        s.select_ranges([point..point]);
                    });
                });
                lhs_editor.entity_id()
            })
        });
        cx.run_until_parked();

        solo_diff.update_in(cx, |solo_diff, window, cx| {
            assert_eq!(
                solo_diff.editor.read(cx).focused_editor().entity_id(),
                lhs_editor_id
            );
            solo_diff.open_source_file(window, cx);
        });
        cx.run_until_parked();

        workspace.update(cx, |workspace, cx| {
            let active_editor = workspace
                .active_item_as::<Editor>(cx)
                .expect("source file editor should be active");
            active_editor.update(cx, |editor, cx| {
                assert!(editor.buffer().read(cx).is_singleton());
                let snapshot = editor.display_snapshot(cx);
                let cursor = editor.selections.newest::<Point>(&snapshot).head();
                assert_eq!(cursor.row, 3);
            });
        });
    }

    #[gpui::test]
    async fn test_solo_diff_jump_to_source_disabled_for_deleted_file(cx: &mut TestAppContext) {
        init_test(cx);

        let fs = FakeFs::new(cx.executor());
        fs.insert_tree(
            path!("/project"),
            json!({
                ".git": {},
                "deleted.txt": "gone soon\n",
            }),
        )
        .await;
        fs.set_head_for_repo(
            Path::new(path!("/project/.git")),
            &[("deleted.txt", "gone soon\n".to_string())],
            "deadbeef",
        );

        let project = Project::test(fs.clone(), [Path::new(path!("/project"))], cx).await;
        cx.run_until_parked();
        let repository = project.read_with(cx, |project, cx| {
            project
                .active_repository(cx)
                .expect("project should have a repository")
        });

        let (multi_workspace, cx) =
            cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
        let workspace = multi_workspace.read_with(cx, |mw, _| mw.workspace().clone());

        let entry = GitStatusEntry {
            repo_path: RepoPath::new("deleted.txt").unwrap(),
            status: FileStatus::Tracked(TrackedStatus {
                index_status: StatusCode::Unmodified,
                worktree_status: StatusCode::Modified,
            }),
            staging: StageStatus::Unstaged,
            diff_stat: None,
        };

        let solo_diff = cx
            .update(|window, cx| {
                SoloDiffView::open_or_focus(
                    entry,
                    repository,
                    DiffBase::Head,
                    workspace.downgrade(),
                    window,
                    cx,
                )
            })
            .await
            .unwrap();
        cx.run_until_parked();

        fs.remove_file(Path::new(path!("/project/deleted.txt")), Default::default())
            .await
            .unwrap();
        cx.run_until_parked();

        solo_diff.read_with(cx, |solo_diff, cx| {
            assert!(!solo_diff.can_open_source_file(cx));
        });
    }

    #[gpui::test]
    async fn test_commit_view_jump_to_source_opens_working_tree_file_at_cursor(
        cx: &mut TestAppContext,
    ) {
        init_test(cx);

        let fs = FakeFs::new(cx.executor());
        fs.insert_tree(
            path!("/project"),
            json!({
                ".git": {},
                "a.txt": "line 0\nline 1\nline 2 new\nline 3\nline 4\n",
            }),
        )
        .await;
        let project = Project::test(fs, [Path::new(path!("/project"))], cx).await;
        cx.run_until_parked();
        let repository = project.read_with(cx, |project, cx| {
            project
                .active_repository(cx)
                .expect("project should have a repository")
        });

        let (multi_workspace, cx) =
            cx.add_window_view(|window, cx| MultiWorkspace::test_new(project.clone(), window, cx));
        let workspace = multi_workspace.read_with(cx, |mw, _| mw.workspace().clone());

        let commit = CommitDetails {
            sha: "0123456789abcdef0123456789abcdef01234567".into(),
            message: "Subject".into(),
            ..Default::default()
        };
        let commit_diff = CommitDiff {
            files: vec![CommitFile {
                path: RepoPath::new("a.txt").unwrap(),
                old_text: Some("line 0\nline 1\nline 2 old\nline 3\nline 4\n".to_string()),
                new_text: Some("line 0\nline 1\nline 2 new\nline 3\nline 4\n".to_string()),
                is_binary: false,
            }],
            is_shallow_boundary: false,
        };
        let commit_view = workspace.update_in(cx, |workspace, window, cx| {
            let workspace_entity = cx.entity();
            let commit_view = cx.new(|cx| {
                CommitView::new(
                    commit,
                    commit_diff,
                    repository,
                    project.clone(),
                    workspace_entity,
                    crate::commit_view::CommitViewOptions {
                        file_filter: Some(RepoPath::new("a.txt").unwrap()),
                        ..Default::default()
                    },
                    window,
                    cx,
                )
            });
            workspace.add_item_to_active_pane(
                Box::new(commit_view.clone()),
                None,
                true,
                window,
                cx,
            );
            commit_view
        });
        cx.run_until_parked();

        commit_view.update_in(cx, |commit_view, window, cx| {
            assert!(commit_view.source_file_target(cx).is_some());
            let rhs_editor = commit_view.editor.read(cx).rhs_editor().clone();
            rhs_editor.update(cx, |editor, cx| {
                let point = MultiBufferPoint::new(2, 0);
                editor.change_selections(SelectionEffects::no_scroll(), window, cx, |s| {
                    s.select_ranges([point..point]);
                });
            });
            commit_view.open_source_file_at_head(window, cx);
        });
        cx.run_until_parked();

        workspace.update(cx, |workspace, cx| {
            let active_editor = workspace
                .active_item_as::<Editor>(cx)
                .expect("editable working tree file should be active");
            active_editor.update(cx, |editor, cx| {
                assert!(editor.buffer().read(cx).is_singleton());
                assert!(!editor.read_only(cx));
                let snapshot = editor.display_snapshot(cx);
                let cursor = editor.selections.newest::<Point>(&snapshot).head();
                assert_eq!(cursor.row, 2);
            });
        });
    }

    #[gpui::test]
    async fn test_commit_view_jump_to_source_disabled_when_file_missing_at_head(
        cx: &mut TestAppContext,
    ) {
        init_test(cx);

        let fs = FakeFs::new(cx.executor());
        fs.insert_tree(
            path!("/project"),
            json!({
                ".git": {},
                "other.txt": "hello\n",
            }),
        )
        .await;
        let project = Project::test(fs, [Path::new(path!("/project"))], cx).await;
        cx.run_until_parked();
        let repository = project.read_with(cx, |project, cx| {
            project
                .active_repository(cx)
                .expect("project should have a repository")
        });

        let (multi_workspace, cx) =
            cx.add_window_view(|window, cx| MultiWorkspace::test_new(project.clone(), window, cx));
        let workspace = multi_workspace.read_with(cx, |mw, _| mw.workspace().clone());

        let commit = CommitDetails {
            sha: "0123456789abcdef0123456789abcdef01234567".into(),
            message: "Deleted file".into(),
            ..Default::default()
        };
        let commit_diff = CommitDiff {
            files: vec![CommitFile {
                path: RepoPath::new("missing.txt").unwrap(),
                old_text: Some("old\n".to_string()),
                new_text: None,
                is_binary: false,
            }],
            is_shallow_boundary: false,
        };
        let commit_view = workspace.update_in(cx, |workspace, window, cx| {
            let workspace_entity = cx.entity();
            let commit_view = cx.new(|cx| {
                CommitView::new(
                    commit,
                    commit_diff,
                    repository,
                    project.clone(),
                    workspace_entity,
                    crate::commit_view::CommitViewOptions {
                        file_filter: Some(RepoPath::new("missing.txt").unwrap()),
                        ..Default::default()
                    },
                    window,
                    cx,
                )
            });
            workspace.add_item_to_active_pane(
                Box::new(commit_view.clone()),
                None,
                true,
                window,
                cx,
            );
            commit_view
        });
        cx.run_until_parked();

        commit_view.read_with(cx, |commit_view, cx| {
            assert!(commit_view.source_file_target(cx).is_none());
        });
    }

    #[gpui::test]
    async fn test_staged_diff_jump_to_source_opens_working_tree_file(cx: &mut TestAppContext) {
        init_test(cx);

        let fs = FakeFs::new(cx.executor());
        fs.insert_tree(
            path!("/project"),
            json!({
                ".git": {},
                "main.rs": "fn main() {\n    println!(\"working\");\n}\n",
            }),
        )
        .await;
        fs.set_head_for_repo(
            Path::new(path!("/project/.git")),
            &[(
                "main.rs",
                "fn main() {\n    println!(\"head\");\n}\n".to_string(),
            )],
            "deadbeef",
        );
        fs.set_index_for_repo(
            Path::new(path!("/project/.git")),
            &[(
                "main.rs",
                "fn main() {\n    println!(\"staged\");\n}\n".to_string(),
            )],
        );

        let project = Project::test(fs, [Path::new(path!("/project"))], cx).await;
        let (multi_workspace, cx) =
            cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
        let workspace = multi_workspace.read_with(cx, |mw, _| mw.workspace().clone());
        cx.run_until_parked();

        workspace.update_in(cx, |workspace, window, cx| {
            StagedDiff::deploy_at(workspace, None, window, cx);
        });
        cx.run_until_parked();

        let staged_diff = workspace.update(cx, |workspace, cx| {
            workspace
                .active_item_as::<StagedDiff>(cx)
                .expect("StagedDiff should be active")
        });

        staged_diff.update_in(cx, |staged_diff, window, cx| {
            let diff_read = staged_diff.diff.read(cx);
            let project_path = diff_read
                .active_project_path(cx)
                .expect("staged diff should have active project path");
            let target_point = cursor_point_in_splittable_editor(diff_read.editor().read(cx), cx);
            open_project_path_at_point(
                staged_diff.workspace.clone(),
                project_path,
                target_point,
                window,
                cx,
            );
        });
        cx.run_until_parked();

        workspace.update(cx, |workspace, cx| {
            let active_editor = workspace
                .active_item_as::<Editor>(cx)
                .expect("working tree Editor should be active");
            let editor_read = active_editor.read(cx);
            assert!(editor_read.buffer().read(cx).is_singleton());
            assert!(!editor_read.read_only(cx));
            assert!(editor_read.text(cx).contains("working"));
        });
    }
}
