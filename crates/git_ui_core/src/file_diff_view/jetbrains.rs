use super::FileDiffView;
use editor::{Editor, SplittableEditor, actions::OpenExcerpts};
use gpui::{App, Entity, Focusable as _, Window};
use language::{Point, ToPoint as _};
use ui::{IconButton, IconName, IconSize, Tooltip, prelude::*};
use util::ResultExt as _;

fn cursor_point_in_file_diff(splittable: &SplittableEditor, cx: &App) -> Option<Point> {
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

impl FileDiffView {
    pub(super) fn can_open_source_file(&self, cx: &App) -> bool {
        let file_openable = self
            .new_buffer
            .read(cx)
            .file()
            .is_some_and(|file| file.can_open() && !file.disk_state().is_deleted());
        let has_workspace = self
            .editor
            .read(cx)
            .rhs_editor()
            .read(cx)
            .workspace()
            .is_some();
        file_openable && has_workspace
    }

    pub(super) fn open_source_file(&self, window: &mut Window, cx: &mut App) {
        if !self.can_open_source_file(cx) {
            return;
        }
        let Some(workspace) = self
            .editor
            .read(cx)
            .rhs_editor()
            .read(cx)
            .workspace()
            .map(|workspace| workspace.downgrade())
        else {
            return;
        };

        let target_point = cursor_point_in_file_diff(self.editor.read(cx), cx);
        let new_buffer = self.new_buffer.clone();

        window.defer(cx, move |window, cx| {
            workspace
                .update(cx, |workspace, cx| {
                    let is_project_file = new_buffer
                        .read(cx)
                        .file()
                        .is_some_and(|file| project::File::from_dyn(Some(file)).is_some());

                    let editor = if !is_project_file {
                        let pane = workspace.active_pane().clone();
                        let existing = pane.read(cx).items().enumerate().find_map(|(ix, item)| {
                            let editor = item.downcast::<Editor>()?;
                            let singleton = editor.read(cx).buffer().read(cx).as_singleton()?;
                            (singleton == new_buffer).then_some((editor, ix))
                        });
                        if let Some((editor, ix)) = existing {
                            pane.update(cx, |pane, cx| {
                                pane.activate_item(ix, true, true, window, cx);
                            });
                            editor
                        } else {
                            workspace.open_project_item::<Editor>(
                                None,
                                new_buffer.clone(),
                                true,
                                true,
                                false,
                                false,
                                window,
                                cx,
                            )
                        }
                    } else {
                        workspace.open_project_item::<Editor>(
                            None,
                            new_buffer.clone(),
                            true,
                            true,
                            false,
                            false,
                            window,
                            cx,
                        )
                    };

                    if let Some(point) = target_point {
                        editor.update(cx, |editor, cx| {
                            if let Some(buffer_snapshot) =
                                editor.buffer().read(cx).snapshot(cx).as_singleton()
                            {
                                let clamped = buffer_snapshot
                                    .point_from_external_input(point.row, point.column);
                                editor.go_to_singleton_buffer_point(clamped, window, cx);
                            }
                        });
                    }
                })
                .log_err();
        });
    }
}

pub(super) fn file_diff_jump_to_source_button(
    file_diff: &Entity<FileDiffView>,
    cx: &App,
) -> IconButton {
    let focus_handle = file_diff.focus_handle(cx);
    let can_open = file_diff.read(cx).can_open_source_file(cx);
    let weak_file_diff = file_diff.downgrade();

    IconButton::new("file-diff-jump-to-source", IconName::FileCode)
        .icon_size(IconSize::Small)
        .disabled(!can_open)
        .tooltip(Tooltip::for_action_title_in(
            "Jump to Source",
            &OpenExcerpts,
            &focus_handle,
        ))
        .on_click(move |_, window, cx| {
            if let Some(file_diff) = weak_file_diff.upgrade() {
                file_diff.update(cx, |file_diff, cx| {
                    file_diff.open_source_file(window, cx);
                });
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use project::{FakeFs, Project};
    use settings::{DiffViewStyle, SettingsStore};
    use util::path;
    use workspace::MultiWorkspace;

    fn init_test(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let settings_store = SettingsStore::test(cx);
            cx.set_global(settings_store);
            cx.update_global::<SettingsStore, _>(|store, cx| {
                store.update_user_settings(cx, |settings| {
                    settings.editor.diff_view_style = Some(DiffViewStyle::Unified);
                });
            });
            theme_settings::init(theme::LoadThemes::JustBase, cx);
            editor::init(cx);
        });
    }

    #[gpui::test]
    async fn test_file_diff_jump_to_source_opens_new_file_at_cursor(cx: &mut TestAppContext) {
        init_test(cx);

        let fs = FakeFs::new(cx.executor());
        fs.insert_tree(
            path!("/test"),
            serde_json::json!({
                "old_file.txt": "old line 0\nline 1\nold line 2\nline 3\n",
                "new_file.txt": "new line 0\nline 1\nnew line 2\nline 3\n",
            }),
        )
        .await;

        let project = Project::test(fs, [path!("/test").as_ref()], cx).await;
        let (multi_workspace, cx) =
            cx.add_window_view(|window, cx| MultiWorkspace::test_new(project, window, cx));
        let workspace = multi_workspace.read_with(cx, |mw, _| mw.workspace().clone());

        let diff_view = workspace
            .update_in(cx, |workspace, window, cx| {
                FileDiffView::open(
                    path!("/test/old_file.txt").into(),
                    path!("/test/new_file.txt").into(),
                    None,
                    workspace.weak_handle(),
                    window,
                    cx,
                )
            })
            .await
            .unwrap();
        cx.run_until_parked();

        diff_view.update_in(cx, |diff_view, window, cx| {
            assert!(diff_view.can_open_source_file(cx));
            let rhs_editor = diff_view.editor.read(cx).rhs_editor().clone();
            rhs_editor.update(cx, |editor, cx| {
                editor.go_to_singleton_buffer_point(Point::new(2, 4), window, cx);
            });
            diff_view.open_source_file(window, cx);
        });
        cx.run_until_parked();

        workspace.update(cx, |workspace, cx| {
            let active_editor = workspace
                .active_item_as::<Editor>(cx)
                .expect("new_file.txt editor should be active");
            active_editor.update(cx, |editor, cx| {
                assert!(editor.buffer().read(cx).is_singleton());
                assert!(editor.text(cx).contains("new line 2"));
                let snapshot = editor.display_snapshot(cx);
                let cursor = editor.selections.newest::<Point>(&snapshot).head();
                assert_eq!(cursor.row, 2);
            });
        });
    }
}
