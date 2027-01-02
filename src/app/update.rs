use crate::app::state::{
    ConfirmAction, ConfirmDialog, ExplorerDialog, ExplorerDialogKind, PanelTab, Shortcut,
};
use crate::app::subscription::java_process_stream;
use crate::models::file_tree::FileNode;
use crate::models::open_tab::OpenTab;
use crate::packages::{compile_sources_with_java, java_file_template, parse_diagnostics};
use crate::{
    app::{message::Message, state::AppState},
    widgets::sidebar::{SidebarItem, SidebarMessage},
};
use iced::{Task, window};
use portable_pty::PtySize;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const TERMINAL_CELL_WIDTH: f32 = 7.2;
const TERMINAL_CELL_HEIGHT: f32 = 14.4;
const TERMINAL_CHROME_WIDTH: f32 = 30.0;
const TERMINAL_CHROME_HEIGHT: f32 = 120.0;
const EDITOR_HISTORY_LIMIT: usize = 100;
const EDITOR_INDENT_WIDTH: usize = 4;

pub fn update(app: &mut AppState, message: Message) -> Task<Message> {
    match message {
        Message::EditorEdit(action) => {
            if let iced::widget::text_editor::Action::Scroll { lines } = action {
                let line_height = app.editor_font_size as f32 * 1.3;
                app.editor_scroll_offset =
                    (app.editor_scroll_offset - lines as f32 * line_height).max(0.0);
                return scroll_editor_to(app.editor_scroll_offset);
            }
            let source_changed = action.is_edit();
            if source_changed {
                push_editor_undo(app);
            }
            match action {
                iced::widget::text_editor::Action::Edit(
                    iced::widget::text_editor::Edit::Backspace,
                ) => smart_backspace(app),
                iced::widget::text_editor::Action::Edit(
                    iced::widget::text_editor::Edit::Insert('}'),
                ) => insert_closing_brace(app),
                action => app.editor.perform(action),
            }
            sync_active_editor_draft(app);
            refresh_completions(app);
            if source_changed {
                refresh_diagnostics(app);
            }
            scroll_cursor_into_view(app)
        }

        Message::EditorViewportScrolled {
            offset_y,
            viewport_height,
        } => {
            app.editor_scroll_offset = offset_y;
            app.editor_viewport_height = viewport_height;
            Task::none()
        }

        Message::EditorIndent => {
            push_editor_undo(app);
            app.editor.perform(iced::widget::text_editor::Action::Edit(
                iced::widget::text_editor::Edit::Paste(Arc::new(" ".repeat(EDITOR_INDENT_WIDTH))),
            ));
            sync_active_editor_draft(app);
            refresh_completions(app);
            refresh_diagnostics(app);
            scroll_cursor_into_view(app)
        }

        Message::EditorNewline => {
            push_editor_undo(app);
            let cursor = app.editor.cursor();
            let indentation = app
                .editor
                .line(cursor.position.line)
                .map(|line| {
                    let characters = line.text.chars().collect::<Vec<_>>();
                    characters
                        .iter()
                        .take_while(|character| matches!(character, ' ' | '\t'))
                        .collect::<String>()
                })
                .unwrap_or_default();
            app.editor.perform(iced::widget::text_editor::Action::Edit(
                iced::widget::text_editor::Edit::Paste(Arc::new(format!("\n{indentation}"))),
            ));
            sync_active_editor_draft(app);
            refresh_completions(app);
            refresh_diagnostics(app);
            scroll_cursor_into_view(app)
        }

        Message::EditorUndo => {
            if let Some(previous) = app.editor_undo.pop() {
                push_editor_history(&mut app.editor_redo, app.editor.clone());
                app.editor = previous;
                sync_active_editor_draft(app);
                refresh_completions(app);
                refresh_diagnostics(app);
            }
            scroll_cursor_into_view(app)
        }

        Message::EditorRedo => {
            if let Some(next) = app.editor_redo.pop() {
                push_editor_history(&mut app.editor_undo, app.editor.clone());
                app.editor = next;
                sync_active_editor_draft(app);
                refresh_completions(app);
                refresh_diagnostics(app);
            }
            scroll_cursor_into_view(app)
        }

        Message::AcceptCompletion(index) => {
            accept_completion(app, index);
            Task::none()
        }

        Message::Sidebar(sidebar_message) => match sidebar_message {
            SidebarMessage::Pressed(item) => {
                app.explorer_context_menu = None;
                if app.selected_sidebar == item {
                    app.sidebar_open = !app.sidebar_open;
                } else {
                    app.selected_sidebar = item;
                    app.sidebar_open = true;
                }
                if item == SidebarItem::Settings {
                    app.show_settings = true;
                } else {
                    app.selected_sidebar = item;
                    app.show_settings = false;
                }
                Task::none()
            }
        },

        Message::CloseSettings => {
            app.show_settings = false;
            Task::none()
        }

        Message::SelectSettingsSection(section) => {
            app.settings_section = section;
            Task::none()
        }

        Message::SettingsSearchChanged(query) => {
            app.settings_search = query;
            Task::none()
        }

        Message::DecreaseEditorFontSize => {
            app.editor_font_size = app.editor_font_size.saturating_sub(1).max(10);
            persist_settings(app);
            Task::none()
        }

        Message::IncreaseEditorFontSize => {
            app.editor_font_size = app.editor_font_size.saturating_add(1).min(28);
            persist_settings(app);
            Task::none()
        }

        Message::ToggleEditorWordWrap => {
            app.editor_word_wrap = !app.editor_word_wrap;
            persist_settings(app);
            Task::none()
        }

        Message::ToggleTerminal => {
            if app.show_panel && app.active_panel == PanelTab::Terminal {
                app.show_panel = false;
            } else {
                app.show_panel = true;
                app.active_panel = PanelTab::Terminal;
            }
            Task::none()
        }

        Message::SidebarResizeStarted => {
            app.sidebar_resizing = true;
            app.sidebar_resize_origin_x = None;
            app.sidebar_resize_origin_width = app.sidebar_width;
            Task::none()
        }

        Message::PanelResizeStarted => {
            app.panel_resizing = true;
            app.panel_resize_origin_y = None;
            app.panel_resize_origin_height = app.panel_height;
            Task::none()
        }

        Message::LayoutResizePointerMoved { x, y } => {
            if app.sidebar_resizing && x.is_finite() {
                if let Some(origin_x) = app.sidebar_resize_origin_x {
                    app.sidebar_width = clamp_sidebar_width(
                        app.sidebar_resize_origin_width + x - origin_x,
                        app.window_width,
                    );
                } else {
                    app.sidebar_resize_origin_x = Some(x);
                }
            }
            if app.panel_resizing && y.is_finite() {
                if let Some(origin_y) = app.panel_resize_origin_y {
                    app.panel_height = clamp_panel_height(
                        app.panel_resize_origin_height - (y - origin_y),
                        app.window_height,
                    );
                } else {
                    app.panel_resize_origin_y = Some(y);
                }
            }
            if let Err(error) = resize_terminal(app) {
                app.status_message = Some(format!("Could not resize terminal: {error}"));
            }
            Task::none()
        }

        Message::LayoutResizeFinished => {
            if app.sidebar_resizing {
                app.sidebar_resizing = false;
                app.sidebar_resize_origin_x = None;
            }
            if app.panel_resizing {
                app.panel_resizing = false;
                app.panel_resize_origin_y = None;
            }
            Task::none()
        }

        Message::WindowResized { width, height } => {
            if width.is_finite() && width > 0.0 {
                app.window_width = width;
                app.sidebar_width = clamp_sidebar_width(app.sidebar_width, width);
            }
            if height.is_finite() && height > 0.0 {
                app.window_height = height;
                app.panel_height = clamp_panel_height(app.panel_height, height);
            }
            if let Err(error) = resize_terminal(app) {
                app.status_message = Some(format!("Could not resize terminal: {error}"));
            }
            Task::none()
        }

        Message::OpenPanel(tab) => {
            app.show_panel = true;
            app.active_panel = tab;
            Task::none()
        }

        Message::SelectFlowMethod(index) => {
            if index < app.method_flows.len() {
                app.selected_flow_method = index;
            }
            Task::none()
        }

        Message::ClosePanel => {
            app.show_panel = false;
            Task::none()
        }

        Message::OpenFolderClicked => {
            app.show_file_menu = false;
            Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("Open Folder")
                        .pick_folder()
                        .await
                        .map(|p| p.path().to_path_buf())
                },
                Message::FolderOpened,
            )
        }

        Message::FolderOpened(path) => {
            if let Some(path) = path {
                app.explorer_context_menu = None;
                app.explorer_dialog = None;
                app.file_tree = build_file_nodes(&path);
                app.workspace_root = Some(path);
                app.status_message = Some("Workspace opened".to_string());
            }
            Task::none()
        }

        Message::OpenFileCompleted(path) => {
            if let Some(path) = path {
                match fs::read_to_string(&path) {
                    Ok(contents) => {
                        if let Some(idx) = app
                            .open_tabs
                            .iter()
                            .position(|tab| tab.path.as_ref() == Some(&path))
                        {
                            app.active_tab_index = idx;
                            if let Some(tab) = app.open_tabs.get(idx).cloned() {
                                app.editor =
                                    iced::widget::text_editor::Content::with_text(&tab.draft);
                                clear_editor_history(app);
                            }
                        } else {
                            let mut tab = OpenTab::new(path.clone());
                            tab.set_content(contents.clone());
                            app.open_tabs.push(tab);
                            app.active_tab_index = app.open_tabs.len() - 1;
                            app.editor = iced::widget::text_editor::Content::with_text(&contents);
                            clear_editor_history(app);
                        }
                        app.highlight_settings = app.packages.settings_for_path(&path);
                        app.active_file_path = Some(path);
                        refresh_completions(app);
                        refresh_diagnostics(app);
                        app.status_message = None;
                    }
                    Err(err) => {
                        app.status_message = Some(format!("Failed to open file: {err}"));
                    }
                }
            }
            Task::none()
        }

        Message::ToggleFileMenu => {
            app.show_file_menu = !app.show_file_menu;
            app.show_new_file_menu = false;
            app.explorer_context_menu = None;
            Task::none()
        }

        Message::ToggleNewFileMenu => {
            app.show_new_file_menu = !app.show_new_file_menu;
            app.show_file_menu = false;
            app.explorer_context_menu = None;
            Task::none()
        }

        Message::NewFile => {
            app.show_file_menu = false;
            app.show_new_file_menu = false;
            let index = app
                .open_tabs
                .iter()
                .filter(|tab| tab.path.is_none())
                .count()
                + 1;
            app.open_tabs.push(OpenTab::untitled(index));
            app.active_tab_index = app.open_tabs.len() - 1;
            app.editor = iced::widget::text_editor::Content::new();
            clear_editor_history(app);
            app.active_file_path = None;
            app.highlight_settings = crate::highlight::default_settings();
            refresh_completions(app);
            app.status_message = Some("Created an untitled file".to_string());
            Task::none()
        }

        Message::NewPackageFile(package_id) => {
            app.show_file_menu = false;
            app.show_new_file_menu = false;
            let index = app
                .open_tabs
                .iter()
                .filter(|tab| tab.path.is_none())
                .count()
                + 1;
            let Some(new_file) = app.packages.new_file(&package_id, index) else {
                app.status_message =
                    Some("Package is disabled or has no new-file template".to_string());
                return Task::none();
            };
            let package_name = app
                .packages
                .entries()
                .iter()
                .find(|entry| entry.package.id() == package_id)
                .map(|entry| entry.name)
                .unwrap_or("Package");
            let mut tab = OpenTab::untitled(index);
            tab.label = new_file.name.clone();
            app.open_tabs.push(tab);
            app.active_tab_index = app.open_tabs.len() - 1;
            app.editor = iced::widget::text_editor::Content::with_text(&new_file.contents);
            clear_editor_history(app);
            if let Some(tab) = app.open_tabs.get_mut(app.active_tab_index) {
                tab.set_draft(app.editor.text());
                tab.saved_content.clear();
                tab.dirty = true;
            }
            app.active_file_path = None;
            app.highlight_settings = app
                .packages
                .settings_for_path(std::path::Path::new(&new_file.name));
            refresh_completions(app);
            refresh_diagnostics(app);
            app.status_message = Some(format!("Created a {package_name} file"));
            Task::none()
        }

        Message::TogglePackage(package_id) => {
            let enabled = !app.packages.is_enabled(&package_id);
            if app.packages.set_enabled(&package_id, enabled) {
                if let Some(tab) = app.open_tabs.get(app.active_tab_index) {
                    let path = tab
                        .path
                        .as_deref()
                        .unwrap_or_else(|| std::path::Path::new(&tab.label));
                    app.highlight_settings = app.packages.settings_for_path(path);
                }
                refresh_completions(app);
                refresh_diagnostics(app);
                persist_settings(app);
            } else {
                app.status_message = Some(format!("Package '{package_id}' was not found"));
            }
            Task::none()
        }

        Message::SelectPackage(package_id) => {
            app.selected_package = Some(package_id);
            Task::none()
        }

        Message::SelectJavaToolchain(path) => {
            if app.packages.select_toolchain("java", &path) {
                app.status_message = Some(format!("Selected Java toolchain: {path}"));
                persist_settings(app);
            } else {
                app.status_message = Some(format!("Could not use Java toolchain: {path}"));
            }
            Task::none()
        }

        Message::BrowseJavaHome => Task::perform(
            async {
                rfd::AsyncFileDialog::new()
                    .set_title("Select JDK Home")
                    .pick_folder()
                    .await
                    .map(|folder| folder.path().to_path_buf())
            },
            Message::JavaHomeSelected,
        ),

        Message::JavaHomeSelected(Some(home)) => {
            let executable = if cfg!(windows) { "java.exe" } else { "java" };
            let java_paths = if home.file_name().is_some_and(|name| name == "bin") {
                vec![home.join(executable)]
            } else {
                vec![
                    home.join("bin").join(executable),
                    home.join("Contents")
                        .join("Home")
                        .join("bin")
                        .join(executable),
                ]
            };
            let selected_path = java_paths.into_iter().find_map(|java| {
                let path = java.to_string_lossy().into_owned();
                app.packages.select_toolchain("java", &path).then_some(path)
            });
            if let Some(path) = selected_path {
                app.status_message = Some(format!("Selected Java toolchain: {path}"));
                persist_settings(app);
            } else {
                app.status_message =
                    Some("Selected folder does not contain a usable JDK".to_string());
            }
            Task::none()
        }

        Message::JavaHomeSelected(None) => Task::none(),

        Message::OpenPackageSettings(package_id) => {
            app.selected_sidebar = SidebarItem::Packages;
            app.sidebar_open = true;
            app.show_settings = false;
            app.selected_package = Some(package_id);
            Task::none()
        }

        Message::OpenFileClicked => {
            app.show_file_menu = false;
            app.explorer_context_menu = None;
            Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("Open File")
                        .add_filter("Source files", &["java", "rs", "txt", "md", "json", "toml"])
                        .pick_file()
                        .await
                        .map(|p| p.path().to_path_buf())
                },
                Message::OpenFileCompleted,
            )
        }

        Message::ToggleFolder(path) => {
            app.explorer_context_menu = None;
            toggle_folder_at_path(&mut app.file_tree, &path);
            Task::none()
        }

        Message::ExplorerPointerMoved { x, y } => {
            if x.is_finite() && y.is_finite() {
                app.explorer_pointer = (x, y);
            }
            Task::none()
        }

        Message::OpenExplorerContextMenu { path, is_folder } => {
            let (x, y) = app.explorer_pointer;
            app.explorer_context_menu = Some(crate::app::state::ExplorerContextMenu {
                path,
                is_folder,
                x,
                y,
            });
            Task::none()
        }

        Message::CloseExplorerContextMenu => {
            app.explorer_context_menu = None;
            Task::none()
        }

        Message::CreateFileInFolder(parent) => {
            app.explorer_context_menu = None;
            app.explorer_dialog = Some(ExplorerDialog {
                kind: ExplorerDialogKind::CreateFile { parent },
                input: String::new(),
                error: None,
            });
            Task::none()
        }

        Message::RenameExplorerFile(path) => {
            app.explorer_context_menu = None;
            let input = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            app.explorer_dialog = Some(ExplorerDialog {
                kind: ExplorerDialogKind::RenameFile { path },
                input,
                error: None,
            });
            Task::none()
        }

        Message::DeleteExplorerFile(path) => {
            app.explorer_context_menu = None;
            app.explorer_dialog = Some(ExplorerDialog {
                kind: ExplorerDialogKind::DeleteFile { path },
                input: String::new(),
                error: None,
            });
            Task::none()
        }

        Message::ExplorerDialogInput(input) => {
            if let Some(dialog) = &mut app.explorer_dialog {
                dialog.input = input;
                dialog.error = None;
            }
            Task::none()
        }

        Message::ExplorerDialogCancel => {
            app.explorer_dialog = None;
            Task::none()
        }

        Message::ExplorerDialogSubmit => {
            let Some(mut dialog) = app.explorer_dialog.take() else {
                return Task::none();
            };
            match dialog.kind.clone() {
                ExplorerDialogKind::CreateFile { parent } => {
                    match create_file_in_folder(&parent, &dialog.input) {
                        Ok(path) => {
                            app.explorer_context_menu = None;
                            refresh_explorer(app);
                            expand_folder_path(&mut app.file_tree, &parent);
                            app.status_message = Some(format!("Created {}", path.display()));
                            return update(app, Message::OpenFile(path));
                        }
                        Err(error) => {
                            dialog.error = Some(error.to_string());
                            app.explorer_dialog = Some(dialog);
                        }
                    }
                }
                ExplorerDialogKind::RenameFile { path } => {
                    match rename_explorer_file(&path, &dialog.input) {
                        Ok(new_path) => {
                            app.explorer_dialog = None;
                            if new_path != path {
                                for tab in &mut app.open_tabs {
                                    if tab.path.as_ref() == Some(&path) {
                                        tab.path = Some(new_path.clone());
                                        tab.label = new_path
                                            .file_name()
                                            .map(|name| name.to_string_lossy().into_owned())
                                            .unwrap_or_else(|| "Untitled".to_string());
                                    }
                                }
                                if app.active_file_path.as_ref() == Some(&path) {
                                    app.active_file_path = Some(new_path.clone());
                                    app.highlight_settings =
                                        app.packages.settings_for_path(&new_path);
                                }
                                app.status_message =
                                    Some(format!("Renamed file to {}", new_path.display()));
                            }
                            refresh_explorer(app);
                            refresh_completions(app);
                            refresh_diagnostics(app);
                        }
                        Err(error) => {
                            dialog.error = Some(error.to_string());
                            app.explorer_dialog = Some(dialog);
                        }
                    }
                }
                ExplorerDialogKind::DeleteFile { path } => match fs::remove_file(&path) {
                    Ok(()) => {
                        app.explorer_dialog = None;
                        close_deleted_file_tabs(app, &path);
                        refresh_completions(app);
                        refresh_explorer(app);
                        app.status_message = Some(format!("Deleted {}", path.display()));
                    }
                    Err(error) => {
                        dialog.error = Some(error.to_string());
                        app.explorer_dialog = Some(dialog);
                    }
                },
            }
            Task::none()
        }

        Message::RefreshExplorer => {
            refresh_explorer(app);
            Task::none()
        }

        Message::SearchQueryChanged(query) => {
            app.search_query = query;
            Task::none()
        }

        Message::OpenFile(path) => {
            app.explorer_context_menu = None;
            let opened = match fs::read_to_string(&path) {
                Ok(contents) => {
                    if let Some(idx) = app
                        .open_tabs
                        .iter()
                        .position(|t| t.path.as_ref() == Some(&path))
                    {
                        app.active_tab_index = idx;
                        if let Some(tab) = app.open_tabs.get(idx).cloned() {
                            app.editor = iced::widget::text_editor::Content::with_text(&tab.draft);
                            clear_editor_history(app);
                        }
                    } else {
                        let mut tab = OpenTab::new(path.clone());
                        tab.set_content(contents.clone());
                        app.open_tabs.push(tab);
                        app.active_tab_index = app.open_tabs.len() - 1;
                        app.editor = iced::widget::text_editor::Content::with_text(&contents);
                        clear_editor_history(app);
                    }
                    app.highlight_settings = app.packages.settings_for_path(&path);
                    app.active_file_path = Some(path.clone());
                    refresh_completions(app);
                    refresh_diagnostics(app);
                    app.status_message = None;
                    true
                }
                Err(err) => {
                    app.status_message = Some(format!("Failed to open file: {err}"));
                    false
                }
            };
            if opened {
                reset_editor_scroll(app)
            } else {
                Task::none()
            }
        }

        Message::JumpToLocation { path, line, column } => jump_to_location(app, path, line, column),

        Message::SwitchTab(index) => {
            if let Some(tab) = app.open_tabs.get(index).cloned() {
                app.active_tab_index = index;
                app.editor = iced::widget::text_editor::Content::with_text(&tab.draft);
                clear_editor_history(app);
                app.active_file_path = tab.path.clone();
                if let Some(path) = &tab.path {
                    app.highlight_settings = app.packages.settings_for_path(path);
                } else {
                    app.highlight_settings = app
                        .packages
                        .settings_for_path(std::path::Path::new(&tab.label));
                }
                refresh_completions(app);
                refresh_diagnostics(app);
                app.status_message = None;
                return reset_editor_scroll(app);
            }
            Task::none()
        }

        Message::CloseTab(index) => {
            if let Some(tab) = app.open_tabs.get(index)
                && tab.dirty
            {
                let label = tab.label.clone();
                app.confirm_dialog = Some(ConfirmDialog {
                    title: "Close unsaved tab".to_string(),
                    message: format!("{label} has unsaved changes. Close it without saving?"),
                    confirm_label: "Discard and close".to_string(),
                    action: ConfirmAction::CloseTab(index),
                });
                return Task::none();
            }
            close_tab_now(app, index)
        }

        Message::ConfirmAccept => {
            let Some(dialog) = app.confirm_dialog.take() else {
                return Task::none();
            };
            match dialog.action {
                ConfirmAction::CloseTab(index) => close_tab_now(app, index),
                ConfirmAction::CloseWindow => close_window(),
            }
        }

        Message::ConfirmCancel => {
            app.confirm_dialog = None;
            Task::none()
        }

        Message::Save => {
            app.show_file_menu = false;
            let path = app
                .open_tabs
                .get(app.active_tab_index)
                .and_then(|tab| tab.path.clone());
            if let Some(path) = path {
                let content = app.editor.text();
                match fs::write(&path, &content) {
                    Ok(()) => {
                        if let Some(tab) = app.open_tabs.get_mut(app.active_tab_index) {
                            tab.set_content(content);
                        }
                        app.status_message = Some(format!("Saved {}", path.display()));
                    }
                    Err(err) => app.status_message = Some(format!("Failed to save: {err}")),
                }
                Task::none()
            } else {
                let file_name = app
                    .open_tabs
                    .get(app.active_tab_index)
                    .map(|tab| {
                        app.packages
                            .suggested_save_name(std::path::Path::new(&tab.label))
                            .map(str::to_string)
                            .unwrap_or_else(|| tab.label.clone())
                    })
                    .unwrap_or_else(|| "Untitled".to_string());
                Task::perform(
                    async move {
                        rfd::AsyncFileDialog::new()
                            .set_title("Save File")
                            .set_file_name(&file_name)
                            .save_file()
                            .await
                            .map(|p| p.path().to_path_buf())
                    },
                    Message::SaveAsCompleted,
                )
            }
        }

        Message::SaveAsClicked => {
            app.show_file_menu = false;
            let file_name = app
                .open_tabs
                .get(app.active_tab_index)
                .map(|tab| {
                    app.packages
                        .suggested_save_name(std::path::Path::new(&tab.label))
                        .map(str::to_string)
                        .unwrap_or_else(|| tab.label.clone())
                })
                .unwrap_or_else(|| "Untitled".to_string());
            Task::perform(
                async move {
                    rfd::AsyncFileDialog::new()
                        .set_title("Save File As")
                        .set_file_name(&file_name)
                        .save_file()
                        .await
                        .map(|p| p.path().to_path_buf())
                },
                Message::SaveAsCompleted,
            )
        }

        Message::SaveAsCompleted(path) => {
            if let Some(path) = path {
                let content = app.editor.text();
                match fs::write(&path, &content) {
                    Ok(()) => {
                        if let Some(tab) = app.open_tabs.get_mut(app.active_tab_index) {
                            tab.path = Some(path.clone());
                            tab.label = path
                                .file_name()
                                .map(|name| name.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "Untitled".to_string());
                            tab.set_content(content);
                        }
                        app.active_file_path = Some(path.clone());
                        app.highlight_settings = app.packages.settings_for_path(&path);
                        refresh_completions(app);
                        refresh_diagnostics(app);
                        app.status_message = Some(format!("Saved {}", path.display()));
                    }
                    Err(err) => app.status_message = Some(format!("Failed to save: {err}")),
                }
            }
            Task::none()
        }

        Message::RunActiveJava => {
            let Some(path) = app.active_file_path.clone() else {
                app.status_message = Some("Open a saved Java file before running".to_string());
                return Task::none();
            };
            if !path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("java"))
            {
                app.status_message = Some("The active file is not a Java file".to_string());
                return Task::none();
            }
            let Some(java) = app.packages.compiler_executable("java") else {
                app.status_message =
                    Some("Java Package is disabled or no JDK is available".to_string());
                return Task::none();
            };
            let Some(main_class) = main_class_name(&path, &app.editor.text()) else {
                app.status_message = Some("Could not determine the Java main class".to_string());
                return Task::none();
            };
            let editor_text = app.editor.text();
            let Some(tab) = app.open_tabs.get_mut(app.active_tab_index) else {
                app.status_message = Some("No active Java tab".to_string());
                return Task::none();
            };
            if tab.path.as_ref() != Some(&path) {
                app.status_message =
                    Some("The active tab does not match the Java file".to_string());
                return Task::none();
            }
            if let Err(error) = fs::write(&path, &editor_text) {
                app.status_message = Some(format!("Failed to save before running: {error}"));
                return Task::none();
            }
            tab.set_content(editor_text);

            replace_diagnostics_for_phase(
                app,
                &path.display().to_string(),
                crate::packages::DiagnosticPhase::Compile,
                Vec::new(),
            );
            app.show_panel = true;
            app.active_panel = PanelTab::Problems;
            app.status_message = Some(format!("Compiling {}", path.display()));
            let source_path = app.workspace_root.clone();
            let diagnostic_file = path.display().to_string();
            Task::perform(
                async move {
                    let compiler = java.clone();
                    let compilation = tokio::task::spawn_blocking(move || {
                        compile_sources_with_java(
                            &compiler,
                            std::slice::from_ref(&path),
                            source_path.as_deref(),
                        )
                    })
                    .await
                    .map_err(|error| error.to_string())?
                    .map_err(|error| error.to_string())?;
                    if !compilation.status.success() {
                        let detail = compilation.stderr.trim();
                        return Err(if detail.is_empty() {
                            format!("compiler helper exited with {}", compilation.status)
                        } else {
                            detail.to_string()
                        });
                    }
                    let diagnostics = parse_diagnostics(&compilation.stdout)
                        .map_err(|error| format!("invalid compiler diagnostic: {error}"))?;
                    Ok(crate::app::message::RunCompilation {
                        file: diagnostic_file,
                        diagnostics,
                        output: Arc::new(compilation),
                        java_executable: java,
                        main_class,
                    })
                },
                Message::RunCompilationCompleted,
            )
        }

        // ── Window controls ───────────────────────────────────────────────────────────
        Message::WindowDrag => window::latest().and_then(window::drag),

        #[cfg(not(target_os = "macos"))]
        Message::WindowMinimize => window::latest().and_then(|id| window::minimize(id, true)),

        #[cfg(not(target_os = "macos"))]
        Message::WindowMaximize => window::latest().and_then(window::toggle_maximize),

        #[cfg(not(target_os = "macos"))]
        Message::WindowClose => request_window_close(app),

        Message::WindowCloseRequested => request_window_close(app),

        Message::Shortcut(shortcut) => handle_shortcut(app, shortcut),

        Message::TerminalStarted(pty, writer, process_id) => {
            app.terminal_pid = process_id;
            app.terminal_pty = Some(pty.0); // ← .0 to unwrap PtyHandle
            app.terminal_writer = Some(writer.0); // ← .0 to unwrap WriterHandle
            if let Err(error) = resize_terminal(app) {
                app.status_message = Some(format!("Could not resize terminal: {error}"));
            }
            Task::none()
        }

        Message::OpenTerminalFolder => {
            match app.terminal_pid {
                Some(pid) => match terminal_process_cwd(pid) {
                    Ok(path) => {
                        app.file_tree = build_file_nodes(&path);
                        app.workspace_root = Some(path);
                        app.sidebar_open = true;
                        app.selected_sidebar = SidebarItem::Files;
                        app.status_message = Some("Terminal folder opened in explorer".to_string());
                    }
                    Err(error) => {
                        app.status_message =
                            Some(format!("Could not open terminal folder: {error}"));
                    }
                },
                None => {
                    app.status_message = Some("Terminal process is not available yet".to_string());
                }
            }
            Task::none()
        }

        Message::TerminalBytes(data) => {
            process_terminal_bytes(app, &data);
            Task::none()
        }

        Message::OutputBytes(data) => {
            app.output.extend_from_slice(&data);
            Task::none()
        }

        Message::RunCompilationCompleted(result) => match result {
            Err(error) => {
                app.show_panel = true;
                app.active_panel = PanelTab::Problems;
                app.status_message = Some(format!("Java compilation failed: {error}"));
                Task::none()
            }
            Ok(compilation) => {
                let has_errors = compilation
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.severity == "ERROR");
                if !apply_compilation_diagnostics(app, &compilation.file, compilation.diagnostics) {
                    return Task::none();
                }
                if has_errors {
                    focus_first_compiler_error(app, &compilation.file);
                    app.status_message = Some("Java compilation failed".to_string());
                    Task::none()
                } else if !app.packages.is_enabled("java") {
                    app.active_panel = PanelTab::Problems;
                    app.status_message =
                        Some("Java Package was disabled before execution".to_string());
                    Task::none()
                } else {
                    app.active_panel = PanelTab::Output;
                    app.output.clear();
                    app.status_message = None;
                    Task::run(
                        java_process_stream(
                            compilation.java_executable,
                            compilation.output,
                            compilation.main_class,
                        ),
                        |message| message,
                    )
                }
            }
        },

        Message::JavaProcessFinished(result) => {
            match result {
                Ok(Some(code)) => {
                    app.output.extend_from_slice(
                        format!("\nProcess exited with code {code}\n").as_bytes(),
                    );
                }
                Ok(None) => {
                    app.output
                        .extend_from_slice(b"\nProcess exited without an exit code\n");
                }
                Err(error) => {
                    app.output
                        .extend_from_slice(format!("\nJava process failed: {error}\n").as_bytes());
                }
            }
            Task::none()
        }

        Message::ResourceUsageUpdated(processes) => {
            app.resource_processes = processes;
            Task::none()
        }

        Message::TerminalInput(input) => {
            if app.show_panel
                && app.active_panel == PanelTab::Terminal
                && let Some(writer) = &app.terminal_writer
                && let Err(error) = writer.lock().unwrap().write_all(input.as_bytes())
            {
                app.status_message = Some(format!("Could not write to terminal: {error}"));
            }
            Task::none()
        }
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn apply_compilation_diagnostics(
    app: &mut AppState,
    file: &str,
    diagnostics: Vec<crate::packages::Diagnostic>,
) -> bool {
    if !app.open_tabs.iter().any(|tab| {
        tab.path
            .as_deref()
            .unwrap_or_else(|| Path::new(&tab.label))
            .display()
            .to_string()
            == file
    }) {
        return false;
    }
    app.show_panel = true;
    app.active_panel = PanelTab::Problems;
    replace_diagnostics_for_phase(
        app,
        file,
        crate::packages::DiagnosticPhase::Compile,
        diagnostics,
    );
    app.status_message = None;
    true
}

fn replace_diagnostics_for_phase(
    app: &mut AppState,
    file: &str,
    phase: crate::packages::DiagnosticPhase,
    mut diagnostics: Vec<crate::packages::Diagnostic>,
) {
    app.problems
        .retain(|diagnostic| diagnostic.file != file || diagnostic.phase != phase);
    for diagnostic in &mut diagnostics {
        diagnostic.file = file.to_string();
        diagnostic.phase = phase;
    }
    app.problems.extend(diagnostics);
}

fn clear_file_diagnostics(app: &mut AppState, file: &str) {
    app.problems.retain(|diagnostic| diagnostic.file != file);
}

fn focus_first_compiler_error(app: &mut AppState, file: &str) {
    let Some(diagnostic) = app
        .problems
        .iter()
        .find(|diagnostic| diagnostic.file == file && diagnostic.severity == "ERROR")
    else {
        return;
    };
    let line =
        (diagnostic.line.saturating_sub(1) as usize).min(app.editor.line_count().saturating_sub(1));
    let Some(source_line) = app.editor.line(line) else {
        return;
    };
    let column =
        (diagnostic.column.saturating_sub(1) as usize).min(source_line.text.chars().count());
    app.editor.move_to(iced::widget::text_editor::Cursor {
        position: iced::widget::text_editor::Position { line, column },
        selection: None,
    });
}

fn process_terminal_bytes(app: &mut AppState, bytes: &[u8]) {
    let mut normalized = Vec::with_capacity(bytes.len());
    for &byte in bytes {
        if byte == b'\n' && !app.terminal_last_byte_was_cr {
            normalized.push(b'\r');
        }
        normalized.push(byte);
        app.terminal_last_byte_was_cr = byte == b'\r';
    }
    app.terminal_parser.process(&normalized);
}

fn terminal_process_cwd(pid: u32) -> Result<PathBuf, String> {
    let process_id = sysinfo::Pid::from_u32(pid);
    let mut system = sysinfo::System::new();
    system.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::Some(&[process_id]),
        true,
        sysinfo::ProcessRefreshKind::nothing().with_cwd(sysinfo::UpdateKind::Always),
    );
    let process = system
        .process(process_id)
        .ok_or_else(|| format!("terminal process {pid} was not found"))?;
    process
        .cwd()
        .map(Path::to_path_buf)
        .ok_or_else(|| format!("working directory for terminal process {pid} is unavailable"))
}

fn push_editor_undo(app: &mut AppState) {
    push_editor_history(&mut app.editor_undo, app.editor.clone());
    app.editor_redo.clear();
}

fn push_editor_history(
    history: &mut Vec<iced::widget::text_editor::Content>,
    content: iced::widget::text_editor::Content,
) {
    if history.len() == EDITOR_HISTORY_LIMIT {
        history.remove(0);
    }
    history.push(content);
}

fn clear_editor_history(app: &mut AppState) {
    app.editor_undo.clear();
    app.editor_redo.clear();
}

fn scroll_cursor_into_view(app: &mut AppState) -> Task<Message> {
    if app.editor_viewport_height <= 0.0 {
        return Task::none();
    }

    let line_height = app.editor_font_size as f32 * 1.3;
    let cursor_line = app.editor.cursor().position.line;
    let line_top = cursor_line as f32 * line_height + 5.0;
    let line_bottom = line_top + line_height;
    let next_offset = if line_top < app.editor_scroll_offset {
        line_top
    } else if line_bottom > app.editor_scroll_offset + app.editor_viewport_height {
        line_bottom - app.editor_viewport_height
    } else {
        return Task::none();
    };
    app.editor_scroll_offset = next_offset.max(0.0);
    scroll_editor_to(app.editor_scroll_offset)
}

fn reset_editor_scroll(app: &mut AppState) -> Task<Message> {
    app.editor_scroll_offset = 0.0;
    scroll_editor_to(0.0)
}

fn scroll_editor_to(offset_y: f32) -> Task<Message> {
    iced::widget::operation::scroll_to(
        iced::widget::Id::new("source-editor-scroll"),
        iced::widget::scrollable::AbsoluteOffset {
            x: Some(0.0),
            y: Some(offset_y),
        },
    )
}

fn jump_to_location(
    app: &mut AppState,
    path: PathBuf,
    line: usize,
    column: usize,
) -> Task<Message> {
    let _ = update(app, Message::OpenFile(path.clone()));
    if app.active_file_path.as_ref() != Some(&path) {
        return Task::none();
    }

    let line_index = line
        .saturating_sub(1)
        .min(app.editor.line_count().saturating_sub(1));
    let column_index = app.editor.line(line_index).map_or(0, |source_line| {
        column
            .saturating_sub(1)
            .min(source_line.text.chars().count())
    });
    app.editor.move_to(iced::widget::text_editor::Cursor {
        position: iced::widget::text_editor::Position {
            line: line_index,
            column: column_index,
        },
        selection: None,
    });
    app.editor_scroll_offset = line_index as f32 * app.editor_font_size as f32 * 1.3 + 5.0;
    scroll_editor_to(app.editor_scroll_offset)
}

fn sync_active_editor_draft(app: &mut AppState) {
    if let Some(tab) = app.open_tabs.get_mut(app.active_tab_index) {
        tab.set_draft(app.editor.text());
    }
}

fn refresh_completions(app: &mut AppState) {
    let Some(tab) = app.open_tabs.get(app.active_tab_index) else {
        app.completion_suggestions.clear();
        app.completion_prefix_len = 0;
        return;
    };
    let cursor = app.editor.cursor();
    if cursor.selection.is_some() {
        app.completion_suggestions.clear();
        app.completion_prefix_len = 0;
        return;
    }

    let Some(line) = app.editor.line(cursor.position.line) else {
        app.completion_suggestions.clear();
        app.completion_prefix_len = 0;
        return;
    };
    let characters = line.text.chars().collect::<Vec<_>>();
    let cursor_column = cursor.position.column.min(characters.len());
    let token_start = characters[..cursor_column]
        .iter()
        .rposition(|character| !is_java_identifier_part(*character))
        .map_or(0, |index| index + 1);
    let token_end = characters[cursor_column..]
        .iter()
        .position(|character| !is_java_identifier_part(*character))
        .map_or(characters.len(), |index| cursor_column + index);
    if token_start == cursor_column
        || cursor_column != token_end
        || !is_java_identifier_start(characters[token_start])
    {
        app.completion_suggestions.clear();
        app.completion_prefix_len = 0;
        return;
    }
    let prefix = characters[token_start..cursor_column]
        .iter()
        .collect::<String>();
    let prefix_byte_len = characters[..cursor_column]
        .iter()
        .map(|character| character.len_utf8())
        .sum::<usize>();
    let cursor_offset = app
        .editor
        .lines()
        .take(cursor.position.line)
        .map(|previous| previous.text.len() + previous.ending.as_str().len())
        .sum::<usize>()
        + prefix_byte_len;
    let source = app.editor.text();
    let path = tab.path.as_deref().unwrap_or_else(|| Path::new(&tab.label));
    app.completion_suggestions = app
        .packages
        .completions(path, &source, &prefix, cursor_offset);
    if characters.get(cursor_column) == Some(&'(') {
        app.completion_suggestions.retain(|suggestion| {
            suggestion.kind != crate::packages::CompletionKind::Method
                || suggestion.label.strip_suffix("()") != Some(prefix.as_str())
        });
    }
    app.completion_prefix_len = if app.completion_suggestions.is_empty() {
        0
    } else {
        cursor_column - token_start
    };
}

fn refresh_diagnostics(app: &mut AppState) {
    refresh_flowgraphs(app);
    let Some(tab) = app.open_tabs.get(app.active_tab_index) else {
        return;
    };
    let path = tab.path.as_deref().unwrap_or_else(|| Path::new(&tab.label));
    let file = path.display().to_string();
    let diagnostics = app.packages.diagnostics_for_path(path, &app.editor.text());
    for phase in [
        crate::packages::DiagnosticPhase::Syntax,
        crate::packages::DiagnosticPhase::Compile,
    ] {
        replace_diagnostics_for_phase(
            app,
            &file,
            phase,
            diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.phase == phase)
                .cloned()
                .collect(),
        );
    }
}

/// Re-derive the control-flow graphs for the active tab. The graph is never
/// stored in the file; it is rebuilt from the editor text every time.
fn refresh_flowgraphs(app: &mut AppState) {
    let Some(tab) = app.open_tabs.get(app.active_tab_index) else {
        app.method_flows.clear();
        app.selected_flow_method = 0;
        return;
    };
    let path = tab.path.as_deref().unwrap_or_else(|| Path::new(&tab.label));
    app.method_flows = app.packages.flowgraphs_for_path(path, &app.editor.text());
    if app.selected_flow_method >= app.method_flows.len() {
        app.selected_flow_method = 0;
    }
}

fn is_java_identifier_part(character: char) -> bool {
    is_java_identifier_start(character) || character.is_numeric()
}

fn is_java_identifier_start(character: char) -> bool {
    character.is_alphabetic() || character == '_' || character == '$'
}

fn smart_backspace(app: &mut AppState) {
    let cursor = app.editor.cursor();
    let delete_count = cursor.selection.is_none().then(|| {
        app.editor.line(cursor.position.line).and_then(|line| {
            let characters = line.text.chars().collect::<Vec<_>>();
            indentation_backspace_count(&characters, cursor.position.column)
        })
    });
    let delete_count = delete_count.flatten().unwrap_or(1);
    for _ in 0..delete_count {
        app.editor.perform(iced::widget::text_editor::Action::Edit(
            iced::widget::text_editor::Edit::Backspace,
        ));
    }
}

fn insert_closing_brace(app: &mut AppState) {
    let cursor = app.editor.cursor();
    let delete_count = if cursor.selection.is_none() {
        app.editor
            .line(cursor.position.line)
            .and_then(|line| {
                let characters = line.text.chars().collect::<Vec<_>>();
                let cursor_column = cursor.position.column.min(characters.len());
                characters[..cursor_column]
                    .iter()
                    .all(|character| matches!(character, ' ' | '\t'))
                    .then(|| {
                        indentation_backspace_count(&characters[..cursor_column], cursor_column)
                    })
                    .flatten()
            })
            .unwrap_or(0)
    } else {
        0
    };

    for _ in 0..delete_count {
        app.editor.perform(iced::widget::text_editor::Action::Edit(
            iced::widget::text_editor::Edit::Backspace,
        ));
    }
    app.editor.perform(iced::widget::text_editor::Action::Edit(
        iced::widget::text_editor::Edit::Insert('}'),
    ));
}

fn indentation_backspace_count(line: &[char], cursor_column: usize) -> Option<usize> {
    if cursor_column == 0 || cursor_column > line.len() {
        return None;
    }

    let leading_whitespace = line
        .iter()
        .take_while(|character| matches!(character, ' ' | '\t'))
        .count();
    if cursor_column > leading_whitespace {
        return None;
    }

    match line[cursor_column - 1] {
        '\t' => Some(1),
        ' ' => {
            let consecutive_spaces = line[..cursor_column]
                .iter()
                .rev()
                .take_while(|character| **character == ' ')
                .count();
            let spaces_to_previous_stop = match cursor_column % EDITOR_INDENT_WIDTH {
                0 => EDITOR_INDENT_WIDTH,
                remainder => remainder,
            };
            Some(consecutive_spaces.min(spaces_to_previous_stop))
        }
        _ => None,
    }
}

fn accept_completion(app: &mut AppState, index: usize) {
    let Some(suggestion) = app.completion_suggestions.get(index).cloned() else {
        return;
    };
    if app.completion_prefix_len == 0 {
        return;
    }

    push_editor_undo(app);
    let has_existing_call_parenthesis = app
        .editor
        .line(app.editor.cursor().position.line)
        .and_then(|line| line.text.chars().nth(app.editor.cursor().position.column))
        == Some('(');
    let insert_text = if suggestion.kind == crate::packages::CompletionKind::Method
        && has_existing_call_parenthesis
    {
        suggestion
            .insert_text
            .strip_suffix("()")
            .unwrap_or(&suggestion.insert_text)
    } else {
        &suggestion.insert_text
    };
    for _ in 0..app.completion_prefix_len {
        app.editor.perform(iced::widget::text_editor::Action::Edit(
            iced::widget::text_editor::Edit::Backspace,
        ));
    }
    app.editor.perform(iced::widget::text_editor::Action::Edit(
        iced::widget::text_editor::Edit::Paste(Arc::new(insert_text.to_string())),
    ));
    sync_active_editor_draft(app);
    refresh_completions(app);
    refresh_diagnostics(app);
}

fn clamp_sidebar_width(width: f32, window_width: f32) -> f32 {
    let maximum = (window_width * 0.5).max(180.0);
    width.clamp(180.0, maximum)
}

fn clamp_panel_height(height: f32, window_height: f32) -> f32 {
    let reserved_for_editor_and_chrome = 240.0;
    let maximum = (window_height * 0.8)
        .min((window_height - reserved_for_editor_and_chrome).max(100.0))
        .max(100.0);
    height.clamp(100.0, maximum)
}

fn terminal_size(app: &AppState) -> PtySize {
    let rail_width = 49.0;
    let sidebar_width = if app.sidebar_open {
        app.sidebar_width + 8.0
    } else {
        0.0
    };
    let window_padding = if cfg!(target_os = "macos") { 0.0 } else { 10.0 };
    let content_width =
        app.window_width - rail_width - sidebar_width - window_padding - TERMINAL_CHROME_WIDTH;
    let output_height = app.panel_height - TERMINAL_CHROME_HEIGHT;
    let cols = (content_width / TERMINAL_CELL_WIDTH)
        .floor()
        .clamp(2.0, f32::from(u16::MAX)) as u16;
    let rows = (output_height / TERMINAL_CELL_HEIGHT)
        .floor()
        .clamp(1.0, f32::from(u16::MAX)) as u16;
    PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn resize_terminal(app: &mut AppState) -> Result<(), String> {
    let size = terminal_size(app);
    if let Some(pty) = &app.terminal_pty {
        let master = pty.lock().map_err(|error| error.to_string())?;
        let current = master.get_size().map_err(|error| error.to_string())?;
        if current.rows != size.rows || current.cols != size.cols {
            master.resize(size).map_err(|error| error.to_string())?;
        }
    }
    if size.rows != app.terminal_rows
        || size.cols != app.terminal_cols
        || app.terminal_parser.screen().size() != (size.rows, size.cols)
    {
        let contents = app.terminal_parser.screen().contents_formatted();
        let mut resized = vt100::Parser::new(size.rows, size.cols, 1000);
        resized.process(&contents);
        app.terminal_parser = resized;
    }
    app.terminal_rows = size.rows;
    app.terminal_cols = size.cols;
    Ok(())
}

fn persist_settings(app: &AppState) {
    // Tests must stay hermetic: never write to the real user config directory.
    if cfg!(test) {
        return;
    }
    crate::config::save(&app.persisted_snapshot());
}

/// Resolve a global shortcut into the same message the menus and editor use.
fn handle_shortcut(app: &mut AppState, shortcut: Shortcut) -> Task<Message> {
    if app.show_settings || app.explorer_dialog.is_some() || app.confirm_dialog.is_some() {
        return Task::none();
    }
    match shortcut {
        Shortcut::Save => update(app, Message::Save),
        Shortcut::SaveAs => update(app, Message::SaveAsClicked),
        Shortcut::OpenFile => update(app, Message::OpenFileClicked),
        Shortcut::NewFile => update(app, Message::NewFile),
        Shortcut::RunJava => update(app, Message::RunActiveJava),
        Shortcut::CloseTab => {
            if app.open_tabs.is_empty() {
                Task::none()
            } else {
                update(app, Message::CloseTab(app.active_tab_index))
            }
        }
    }
}

/// Remove a tab without asking about unsaved changes and reload the editor
/// from the tab that becomes active.
fn close_tab_now(app: &mut AppState, index: usize) -> Task<Message> {
    if index >= app.open_tabs.len() {
        return Task::none();
    }

    let tab = &app.open_tabs[index];
    let file = tab
        .path
        .as_deref()
        .unwrap_or_else(|| Path::new(&tab.label))
        .display()
        .to_string();
    clear_file_diagnostics(app, &file);
    app.open_tabs.remove(index);
    if app.open_tabs.is_empty() {
        app.editor = iced::widget::text_editor::Content::new();
        clear_editor_history(app);
        app.active_file_path = None;
        app.highlight_settings = crate::highlight::default_settings();
        app.active_tab_index = 0;
    } else if app.active_tab_index >= app.open_tabs.len() {
        app.active_tab_index = app.open_tabs.len() - 1;
    } else if index < app.active_tab_index {
        app.active_tab_index -= 1;
    }

    if let Some(tab) = app.open_tabs.get(app.active_tab_index).cloned() {
        app.editor = iced::widget::text_editor::Content::with_text(&tab.draft);
        clear_editor_history(app);
        app.active_file_path = tab.path.clone();
        if let Some(path) = &tab.path {
            app.highlight_settings = app.packages.settings_for_path(path);
        } else {
            app.highlight_settings = app
                .packages
                .settings_for_path(std::path::Path::new(&tab.label));
        }
    }
    refresh_completions(app);
    refresh_diagnostics(app);
    reset_editor_scroll(app)
}

fn close_window() -> Task<Message> {
    window::latest().and_then(window::close)
}

/// Ask before closing when any tab has unsaved changes; otherwise close the
/// window right away.
fn request_window_close(app: &mut AppState) -> Task<Message> {
    let dirty_tabs = app.open_tabs.iter().filter(|tab| tab.dirty).count();
    if dirty_tabs == 0 {
        return close_window();
    }
    let message = if dirty_tabs == 1 {
        "You have unsaved changes in one tab. Close the window without saving?".to_string()
    } else {
        format!("You have unsaved changes in {dirty_tabs} tabs. Close the window without saving?")
    };
    app.confirm_dialog = Some(ConfirmDialog {
        title: "Close window".to_string(),
        message,
        confirm_label: "Discard and close".to_string(),
        action: ConfirmAction::CloseWindow,
    });
    Task::none()
}

fn main_class_name(path: &Path, source: &str) -> Option<String> {
    let class_name = path.file_stem()?.to_str()?;
    let package_name = source.lines().find_map(|line| {
        line.trim()
            .strip_prefix("package ")
            .and_then(|declaration| declaration.strip_suffix(';'))
            .map(str::trim)
            .filter(|name| !name.is_empty())
    });
    Some(match package_name {
        Some(package_name) => format!("{package_name}.{class_name}"),
        None => class_name.to_string(),
    })
}

fn toggle_folder_at_path(nodes: &mut [FileNode], path: &[usize]) {
    if path.is_empty() {
        return;
    }
    if let Some(node) = nodes.get_mut(path[0]) {
        match node {
            FileNode::Folder {
                expanded, children, ..
            } => {
                if path.len() == 1 {
                    *expanded = !*expanded;
                } else {
                    toggle_folder_at_path(children, &path[1..]);
                }
            }
            FileNode::File { .. } => {}
        }
    }
}

fn preserve_expanded_folders(previous: &[FileNode], refreshed: &mut [FileNode]) {
    for previous_node in previous {
        let previous_name = match previous_node {
            FileNode::Folder { name, .. } => name,
            FileNode::File { .. } => continue,
        };

        let Some(refreshed_node) = refreshed.iter_mut().find(|node| match node {
            FileNode::Folder { name, .. } => name == previous_name,
            FileNode::File { .. } => false,
        }) else {
            continue;
        };

        if let (
            FileNode::Folder {
                expanded,
                children: previous_children,
                ..
            },
            FileNode::Folder {
                expanded: refreshed_expanded,
                children: refreshed_children,
                ..
            },
        ) = (previous_node, refreshed_node)
        {
            *refreshed_expanded = *expanded;
            preserve_expanded_folders(previous_children, refreshed_children);
        }
    }
}

fn build_file_nodes(path: &Path) -> Vec<FileNode> {
    let mut nodes = Vec::new();
    if let Ok(entries) = fs::read_dir(path) {
        let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
        entries.retain(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            !matches!(
                name.as_ref(),
                ".git" | ".gradle" | "target" | "build" | "out"
            )
        });
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let name = entry.file_name().to_string_lossy().into_owned();
            let p = entry.path();
            if p.is_dir() {
                nodes.push(FileNode::Folder {
                    name,
                    path: p.clone(),
                    expanded: false,
                    children: build_file_nodes(&p),
                });
            } else {
                nodes.push(FileNode::File { name, path: p });
            }
        }
    }
    nodes
}

fn create_file_in_folder(parent: &Path, name: &str) -> std::io::Result<std::path::PathBuf> {
    if !valid_file_name(name) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Enter a file name without folder separators",
        ));
    }

    let path = parent.join(name);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)?;
    if path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("java"))
    {
        use std::io::Write;
        file.write_all(java_file_template(name, Some(parent)).as_bytes())?;
    }
    Ok(path)
}

fn rename_explorer_file(path: &Path, name: &str) -> std::io::Result<std::path::PathBuf> {
    if !valid_file_name(name) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Enter a file name without folder separators",
        ));
    }
    if !path.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "The file no longer exists",
        ));
    }

    let Some(parent) = path.parent() else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "The file has no parent folder",
        ));
    };
    let new_path = parent.join(name);
    if new_path == path {
        return Ok(new_path);
    }
    if new_path.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "A file with that name already exists",
        ));
    }
    fs::rename(path, &new_path)?;
    Ok(new_path)
}

fn valid_file_name(name: &str) -> bool {
    let mut components = Path::new(name).components();
    matches!(components.next(), Some(std::path::Component::Normal(_)))
        && components.next().is_none()
        && !name.trim().is_empty()
        && !name.contains('/')
        && !name.contains('\\')
}

fn refresh_explorer(app: &mut AppState) {
    if let Some(root) = app.workspace_root.as_deref() {
        let mut refreshed = build_file_nodes(root);
        preserve_expanded_folders(&app.file_tree, &mut refreshed);
        app.file_tree = refreshed;
    }
}

fn expand_folder_path(nodes: &mut [FileNode], target: &Path) {
    for node in nodes {
        if let FileNode::Folder {
            path,
            expanded,
            children,
            ..
        } = node
            && target.starts_with(path)
        {
            *expanded = true;
            expand_folder_path(children, target);
        }
    }
}

fn close_deleted_file_tabs(app: &mut AppState, path: &Path) {
    clear_file_diagnostics(app, &path.display().to_string());
    app.editor_scroll_offset = 0.0;
    let active_index = app.active_tab_index;
    let removed_before_active = app
        .open_tabs
        .iter()
        .take(active_index)
        .filter(|tab| tab.path.as_deref() == Some(path))
        .count();
    app.open_tabs
        .retain(|tab| tab.path.as_deref() != Some(path));

    if app.open_tabs.is_empty() {
        app.active_tab_index = 0;
        app.active_file_path = None;
        app.editor = iced::widget::text_editor::Content::new();
        app.highlight_settings = crate::highlight::default_settings();
        clear_editor_history(app);
        return;
    }

    app.active_tab_index = active_index
        .saturating_sub(removed_before_active)
        .min(app.open_tabs.len() - 1);
    let tab = app.open_tabs[app.active_tab_index].clone();
    app.editor = iced::widget::text_editor::Content::with_text(&tab.draft);
    app.active_file_path = tab.path.clone();
    let highlight_path = tab
        .path
        .unwrap_or_else(|| Path::new(&tab.label).to_path_buf());
    app.highlight_settings = app.packages.settings_for_path(&highlight_path);
    clear_editor_history(app);
}

#[cfg(test)]
mod tests {
    use super::{
        SidebarItem, build_file_nodes, create_file_in_folder, refresh_completions,
        refresh_diagnostics, update,
    };
    use crate::{
        app::{
            message::Message,
            state::{AppState, ConfirmAction, ConfirmDialog, PanelTab, Shortcut},
        },
        config::PersistedSettings,
        models::open_tab::OpenTab,
        packages::{
            Diagnostic, DiagnosticPhase, JavaPackage, Package, compile_sources_with_java,
            parse_diagnostics,
        },
    };
    use iced::widget::text_editor::{Action, Edit};
    use std::path::PathBuf;
    use std::sync::Arc;

    #[test]
    fn editor_undo_and_redo_restore_text_and_tab_draft() {
        let mut app = AppState::default();
        app.open_tabs.push(OpenTab::untitled(1));

        let _ = update(
            &mut app,
            Message::EditorEdit(Action::Edit(Edit::Insert('x'))),
        );
        assert_eq!(app.editor.text(), "x");
        assert_eq!(app.open_tabs[0].draft, "x");

        let _ = update(&mut app, Message::EditorUndo);
        assert_eq!(app.editor.text(), "");
        assert_eq!(app.open_tabs[0].draft, "");

        let _ = update(&mut app, Message::EditorRedo);
        assert_eq!(app.editor.text(), "x");
        assert_eq!(app.open_tabs[0].draft, "x");
    }

    #[test]
    fn editor_indent_is_inserted_and_undone_as_one_action() {
        let mut app = AppState::default();
        app.open_tabs.push(OpenTab::untitled(1));

        let _ = update(&mut app, Message::EditorIndent);
        assert_eq!(app.editor.text(), "    ");
        assert_eq!(app.open_tabs[0].draft, "    ");

        let _ = update(&mut app, Message::EditorUndo);
        assert_eq!(app.editor.text(), "");
        assert_eq!(app.open_tabs[0].draft, "");
    }

    #[test]
    fn editor_newline_preserves_existing_indentation() {
        let mut app = AppState::default();
        let source = "class Main {\n    void run() {";
        let mut tab = OpenTab::untitled(1);
        tab.set_content(source.to_string());
        app.open_tabs.push(tab);
        app.editor = iced::widget::text_editor::Content::with_text(source);
        app.editor.move_to(iced::widget::text_editor::Cursor {
            position: iced::widget::text_editor::Position {
                line: 1,
                column: "    void run() {".chars().count(),
            },
            selection: None,
        });

        let _ = update(&mut app, Message::EditorNewline);
        assert_eq!(app.editor.text(), format!("{source}\n    "));

        let _ = update(&mut app, Message::EditorNewline);
        assert_eq!(app.editor.text(), format!("{source}\n    \n    "));
        assert_eq!(app.open_tabs[0].draft, app.editor.text());

        let _ = update(&mut app, Message::EditorUndo);
        assert_eq!(app.editor.text(), format!("{source}\n    "));
    }

    #[test]
    fn editor_backspace_removes_an_indentation_level() {
        let mut app = AppState::default();
        let source = "        ";
        let mut tab = OpenTab::untitled(1);
        tab.set_content(source.to_string());
        app.open_tabs.push(tab);
        app.editor = iced::widget::text_editor::Content::with_text(source);
        app.editor.move_to(iced::widget::text_editor::Cursor {
            position: iced::widget::text_editor::Position { line: 0, column: 8 },
            selection: None,
        });

        let _ = update(&mut app, Message::EditorEdit(Action::Edit(Edit::Backspace)));

        assert_eq!(app.editor.text(), "    ");
        let _ = update(&mut app, Message::EditorUndo);
        assert_eq!(app.editor.text(), source);
    }

    #[test]
    fn editor_closing_brace_dedents_before_inserting() {
        let mut app = AppState::default();
        let source = "        ";
        let mut tab = OpenTab::untitled(1);
        tab.set_content(source.to_string());
        app.open_tabs.push(tab);
        app.editor = iced::widget::text_editor::Content::with_text(source);
        app.editor.move_to(iced::widget::text_editor::Cursor {
            position: iced::widget::text_editor::Position { line: 0, column: 8 },
            selection: None,
        });

        let _ = update(
            &mut app,
            Message::EditorEdit(Action::Edit(Edit::Insert('}'))),
        );

        assert_eq!(app.editor.text(), "    }");
        let _ = update(&mut app, Message::EditorUndo);
        assert_eq!(app.editor.text(), source);
    }

    #[test]
    fn java_keyword_completion_replaces_the_typed_prefix() {
        let mut app = AppState::default();
        let path = PathBuf::from("Main.java");
        app.open_tabs.push(OpenTab::new(path.clone()));
        app.active_file_path = Some(path);

        for character in "pu".chars() {
            let _ = update(
                &mut app,
                Message::EditorEdit(Action::Edit(Edit::Insert(character))),
            );
        }
        let public_index = app
            .completion_suggestions
            .iter()
            .position(|suggestion| suggestion.label == "public")
            .expect("public keyword suggestion");

        let _ = update(&mut app, Message::AcceptCompletion(public_index));

        assert_eq!(app.editor.text(), "public");
        assert!(app.completion_suggestions.is_empty());
    }

    #[test]
    fn java_completions_stay_hidden_for_a_complete_word_or_mid_word_cursor() {
        let mut app = AppState::default();
        let path = PathBuf::from("Main.java");
        let source = "public class Main {}";
        let mut tab = OpenTab::new(path.clone());
        tab.set_content(source.to_string());
        app.open_tabs.push(tab);
        app.editor = iced::widget::text_editor::Content::with_text(source);
        app.active_file_path = Some(path);

        app.editor.move_to(iced::widget::text_editor::Cursor {
            position: iced::widget::text_editor::Position { line: 0, column: 2 },
            selection: None,
        });
        refresh_completions(&mut app);
        assert!(app.completion_suggestions.is_empty());

        app.editor.move_to(iced::widget::text_editor::Cursor {
            position: iced::widget::text_editor::Position { line: 0, column: 6 },
            selection: None,
        });
        refresh_completions(&mut app);
        assert!(app.completion_suggestions.is_empty());
    }

    #[test]
    fn java_type_completion_suggests_string() {
        let mut app = AppState::default();
        let path = PathBuf::from("Main.java");
        app.open_tabs.push(OpenTab::new(path.clone()));
        app.active_file_path = Some(path);

        for character in "Strin".chars() {
            let _ = update(
                &mut app,
                Message::EditorEdit(Action::Edit(Edit::Insert(character))),
            );
        }
        let string_index = app
            .completion_suggestions
            .iter()
            .position(|suggestion| suggestion.label == "String")
            .expect("String type suggestion");

        let _ = update(&mut app, Message::AcceptCompletion(string_index));

        assert_eq!(app.editor.text(), "String");
    }

    #[test]
    fn editor_updates_live_java_diagnostics_after_text_changes() {
        let mut app = AppState::default();
        let path = PathBuf::from("Main.java");
        let source = "class Main { void run() { int unused = 1; System.out.println(missing); missingMethod(); } }";
        let mut tab = OpenTab::new(path.clone());
        tab.set_content(source.to_string());
        app.open_tabs.push(tab);
        app.editor = iced::widget::text_editor::Content::with_text(source);
        app.editor.move_to(iced::widget::text_editor::Cursor {
            position: iced::widget::text_editor::Position {
                line: 0,
                column: source.chars().count(),
            },
            selection: None,
        });
        app.active_file_path = Some(path);

        let _ = update(
            &mut app,
            Message::EditorEdit(Action::Edit(Edit::Insert(' '))),
        );

        assert_eq!(app.problems.len(), 3);
        assert!(app.problems.iter().any(|diagnostic| {
            diagnostic.severity == "WARNING" && diagnostic.message.contains("unused")
        }));
        assert!(app.problems.iter().any(|diagnostic| {
            diagnostic.severity == "ERROR" && diagnostic.message.contains("missing")
        }));
        assert!(app.problems.iter().any(|diagnostic| {
            diagnostic.severity == "ERROR" && diagnostic.message.contains("missingMethod")
        }));
    }

    #[test]
    fn clicking_editor_preserves_compiler_diagnostics() {
        let path = PathBuf::from("Main.java");
        let mut tab = OpenTab::new(path.clone());
        tab.set_content("class Main {}".to_string());
        let mut app = AppState::default();
        app.open_tabs.push(tab);
        app.active_file_path = Some(path);
        app.editor = iced::widget::text_editor::Content::with_text("class Main {}");
        app.problems.push(Diagnostic {
            file: "Main.java".to_string(),
            line: 1,
            column: 7,
            end_line: 1,
            end_column: 11,
            severity: "ERROR".to_string(),
            phase: DiagnosticPhase::Compile,
            message: "Compiler error".to_string(),
        });

        let _ = update(
            &mut app,
            Message::EditorEdit(Action::Click(iced::Point { x: 0.0, y: 0.0 })),
        );

        assert_eq!(app.problems.len(), 1);
        assert_eq!(app.problems[0].phase, DiagnosticPhase::Compile);
    }

    #[test]
    fn fixing_java_syntax_replaces_the_file_syntax_diagnostic() {
        let path = PathBuf::from("Main.java");
        let mut tab = OpenTab::new(path.clone());
        tab.set_content("class Main {".to_string());
        let mut app = AppState::default();
        app.open_tabs.push(tab);
        app.active_file_path = Some(path);
        app.editor = iced::widget::text_editor::Content::with_text("class Main {");

        refresh_diagnostics(&mut app);
        assert_eq!(app.problems.len(), 1);
        assert_eq!(
            app.problems[0].phase,
            crate::packages::DiagnosticPhase::Syntax
        );

        app.editor = iced::widget::text_editor::Content::with_text("class Main {}");
        refresh_diagnostics(&mut app);
        assert!(app.problems.is_empty());
    }

    #[test]
    fn closing_a_tab_clears_diagnostics_for_its_file_only() {
        let path = PathBuf::from("Main.java");
        let mut tab = OpenTab::new(path.clone());
        tab.set_content("class Main {".to_string());
        let mut app = AppState::default();
        app.open_tabs.push(tab);
        app.active_file_path = Some(path);
        app.editor = iced::widget::text_editor::Content::with_text("class Main {");
        refresh_diagnostics(&mut app);
        assert_eq!(app.problems.len(), 1);

        let _ = update(&mut app, Message::CloseTab(0));
        assert!(app.problems.is_empty());
    }

    #[test]
    fn location_navigation_opens_an_unopened_file_at_the_reported_position() {
        let directory = tempfile::tempdir().expect("create project directory");
        let path = directory.path().join("Main.java");
        std::fs::write(&path, "class Main {\n    void run() {}\n}\n")
            .expect("write project source");
        let mut app = AppState::default();
        app.workspace_root = Some(directory.path().to_path_buf());

        let _ = update(
            &mut app,
            Message::JumpToLocation {
                path: path.clone(),
                line: 2,
                column: 8,
            },
        );

        assert_eq!(app.open_tabs.len(), 1);
        assert_eq!(app.active_file_path.as_ref(), Some(&path));
        assert_eq!(app.editor.cursor().position.line, 1);
        assert_eq!(app.editor.cursor().position.column, 7);
    }

    #[test]
    fn java_completions_disappear_when_the_package_is_disabled() {
        let mut app = AppState::default();
        let path = PathBuf::from("Main.java");
        app.open_tabs.push(OpenTab::new(path.clone()));
        app.active_file_path = Some(path);

        for character in "pu".chars() {
            let _ = update(
                &mut app,
                Message::EditorEdit(Action::Edit(Edit::Insert(character))),
            );
        }
        assert!(!app.completion_suggestions.is_empty());

        let _ = update(&mut app, Message::TogglePackage("java".to_string()));

        assert!(app.completion_suggestions.is_empty());
    }

    #[test]
    fn java_method_completion_suggests_and_inserts_methods_from_the_file() {
        let mut app = AppState::default();
        let path = PathBuf::from("Main.java");
        let source = "class Main { void calculateValue() {} void test() { ca";
        let mut tab = OpenTab::new(path.clone());
        tab.set_content(source.to_string());
        app.open_tabs.push(tab);
        app.editor = iced::widget::text_editor::Content::with_text(source);
        app.editor.move_to(iced::widget::text_editor::Cursor {
            position: iced::widget::text_editor::Position {
                line: 0,
                column: source.chars().count(),
            },
            selection: None,
        });
        app.active_file_path = Some(path);

        let _ = update(
            &mut app,
            Message::EditorEdit(Action::Edit(Edit::Insert('l'))),
        );
        let method_index = app
            .completion_suggestions
            .iter()
            .position(|suggestion| suggestion.label == "calculateValue()")
            .expect("method declared in the file");

        let _ = update(&mut app, Message::AcceptCompletion(method_index));

        assert!(app.editor.text().ends_with("calculateValue()"));
        assert!(app.completion_suggestions.is_empty());
    }

    #[test]
    fn terminal_bare_linefeeds_start_each_line_at_column_zero() {
        let mut app = AppState::default();
        let _ = update(
            &mut app,
            Message::TerminalBytes(b"first line\nsecond line\nthird line\n".to_vec()),
        );

        let contents = app.terminal_parser.screen().contents();
        assert!(contents.lines().any(|line| line.starts_with("first line")));
        assert!(contents.lines().any(|line| line.starts_with("second line")));
        assert!(contents.lines().any(|line| line.starts_with("third line")));
    }

    #[test]
    fn terminal_output_survives_panel_resize() {
        let mut app = AppState::default();
        let _ = update(
            &mut app,
            Message::TerminalBytes(b"persistent terminal output\n".to_vec()),
        );

        let _ = update(
            &mut app,
            Message::WindowResized {
                width: 900.0,
                height: 600.0,
            },
        );

        assert!(
            app.terminal_parser
                .screen()
                .contents()
                .contains("persistent terminal output")
        );
    }

    #[test]
    fn package_toggle_refreshes_active_java_highlighting_and_restores_it() {
        let mut app = AppState::default();
        let path = PathBuf::from("Main.java");
        app.open_tabs.push(OpenTab::new(path.clone()));
        app.active_file_path = Some(path.clone());
        app.highlight_settings = app.packages.settings_for_path(&path);

        let _ = update(&mut app, Message::TogglePackage("java".to_string()));
        assert_eq!(app.highlight_settings.token, "txt");
        assert_eq!(app.packages.enabled_entries().count(), 0);

        let _ = update(&mut app, Message::TogglePackage("java".to_string()));
        assert_eq!(app.highlight_settings.token, "java");
        assert_eq!(app.packages.enabled_entries().count(), 1);
    }

    #[test]
    fn terminal_status_action_opens_switches_and_toggles_the_panel() {
        let mut app = AppState::default();
        let _ = update(&mut app, Message::ToggleTerminal);
        assert!(app.show_panel);
        assert_eq!(app.active_panel, PanelTab::Terminal);

        app.active_panel = PanelTab::Problems;
        let _ = update(&mut app, Message::ToggleTerminal);
        assert!(app.show_panel);
        assert_eq!(app.active_panel, PanelTab::Terminal);

        let _ = update(&mut app, Message::ToggleTerminal);
        assert!(!app.show_panel);
        assert_eq!(app.active_panel, PanelTab::Terminal);
    }

    #[test]
    fn sidebar_resize_tracks_pointer_delta_and_clamps_to_window_half() {
        let mut app = AppState::default();
        app.sidebar_width = 184.0;
        let initial_width = app.sidebar_width;
        let _ = update(&mut app, Message::SidebarResizeStarted);
        let _ = update(
            &mut app,
            Message::LayoutResizePointerMoved { x: 100.0, y: 0.0 },
        );
        let _ = update(
            &mut app,
            Message::LayoutResizePointerMoved { x: 250.0, y: 0.0 },
        );
        assert_eq!(app.sidebar_width, (initial_width + 150.0).min(600.0));

        let current_height = app.window_height;
        let _ = update(
            &mut app,
            Message::WindowResized {
                width: 600.0,
                height: current_height,
            },
        );
        assert_eq!(app.sidebar_width, 300.0);

        let _ = update(
            &mut app,
            Message::LayoutResizePointerMoved {
                x: -10000.0,
                y: 0.0,
            },
        );
        assert_eq!(app.sidebar_width, 180.0);
    }

    #[test]
    fn panel_resize_tracks_vertical_pointer_delta_and_window_limit() {
        let mut app = AppState::default();
        app.panel_height = 166.0;
        app.window_height = 600.0;
        let _ = update(&mut app, Message::PanelResizeStarted);
        let _ = update(
            &mut app,
            Message::LayoutResizePointerMoved { x: 0.0, y: 200.0 },
        );
        let _ = update(
            &mut app,
            Message::LayoutResizePointerMoved { x: 0.0, y: 100.0 },
        );
        assert_eq!(app.panel_height, 266.0);

        let current_width = app.window_width;
        let _ = update(
            &mut app,
            Message::WindowResized {
                width: current_width,
                height: 500.0,
            },
        );
        assert_eq!(app.panel_height, 260.0);

        let _ = update(
            &mut app,
            Message::LayoutResizePointerMoved { x: 0.0, y: 10000.0 },
        );
        assert_eq!(app.panel_height, 100.0);
    }

    #[test]
    fn active_jdk_action_opens_packages_with_java_selected() {
        let mut app = AppState::default();
        app.sidebar_open = false;

        let _ = update(&mut app, Message::OpenPackageSettings("java".to_string()));

        assert!(app.sidebar_open);
        assert_eq!(app.selected_sidebar, SidebarItem::Packages);
        assert_eq!(app.selected_package.as_deref(), Some("java"));
    }

    #[test]
    fn explorer_file_creation_rejects_paths_and_never_overwrites() {
        let directory = tempfile::tempdir().expect("create temporary directory");
        let nested = directory.path().join("nested");
        std::fs::create_dir(&nested).expect("create nested folder");
        let created = create_file_in_folder(&nested, "notes.txt").expect("create file in folder");
        assert!(created.is_file());

        assert!(create_file_in_folder(&nested, "notes.txt").is_err());
        assert!(create_file_in_folder(&nested, "../outside.txt").is_err());
        assert!(!directory.path().join("outside.txt").exists());
    }

    #[test]
    fn explorer_java_creation_writes_package_and_filename_based_boilerplate() {
        let directory = tempfile::tempdir().expect("create temporary directory");
        let package = directory.path().join("CommonProblems");
        std::fs::create_dir(&package).expect("create package folder");

        let created =
            create_file_in_folder(&package, "climbing_stairs.java").expect("create Java file");
        let source = std::fs::read_to_string(created).expect("read Java boilerplate");

        assert!(source.starts_with("package CommonProblems;\n\npublic class ClimbingStairs"));
        assert!(source.contains("System.out.println(\"Hello World\");"));
    }

    #[test]
    fn explorer_rename_updates_an_open_tab_path() {
        let directory = tempfile::tempdir().expect("create temporary directory");
        let original = directory.path().join("before.txt");
        std::fs::write(&original, "saved").expect("write source file");

        let mut app = AppState::default();
        app.workspace_root = Some(directory.path().to_path_buf());
        app.file_tree = build_file_nodes(directory.path());
        let mut tab = OpenTab::new(original.clone());
        tab.set_content("saved".to_string());
        tab.set_draft("edited".to_string());
        app.open_tabs.push(tab);
        app.editor = iced::widget::text_editor::Content::with_text("edited");
        app.active_file_path = Some(original.clone());

        let renamed = directory.path().join("after.txt");
        let _ = update(&mut app, Message::RenameExplorerFile(original.clone()));
        let _ = update(
            &mut app,
            Message::ExplorerDialogInput("after.txt".to_string()),
        );
        let _ = update(&mut app, Message::ExplorerDialogSubmit);

        assert!(!original.exists());
        assert!(renamed.exists());
        assert_eq!(app.open_tabs[0].path.as_ref(), Some(&renamed));
        assert_eq!(app.active_file_path.as_ref(), Some(&renamed));
        assert_eq!(app.editor.text(), "edited");
        assert!(app.open_tabs[0].dirty);
    }

    #[test]
    fn explorer_delete_waits_for_confirmation_and_closes_the_deleted_tab() {
        let directory = tempfile::tempdir().expect("create temporary directory");
        let path = directory.path().join("remove.txt");
        std::fs::write(&path, "content").expect("write file");

        let mut app = AppState::default();
        let mut tab = OpenTab::new(path.clone());
        tab.set_content("content".to_string());
        app.open_tabs.push(tab);
        app.editor = iced::widget::text_editor::Content::with_text("content");
        app.active_file_path = Some(path.clone());

        let _ = update(&mut app, Message::DeleteExplorerFile(path.clone()));
        assert!(path.exists());
        assert!(app.explorer_dialog.is_some());

        let _ = update(&mut app, Message::ExplorerDialogSubmit);
        assert!(!path.exists());
        assert!(app.open_tabs.is_empty());
        assert!(app.active_file_path.is_none());
    }

    #[test]
    fn compiler_diagnostics_populate_and_clear_the_problems_panel() {
        let package = JavaPackage::default();
        let Some(java) = package.compiler_executable() else {
            return;
        };
        let source_dir = tempfile::tempdir().expect("create source directory");
        let broken_source = source_dir.path().join("Broken.java");
        std::fs::write(
            &broken_source,
            "public class Broken { public static void main(String[] args) { int value = \"bad\"; } }\n",
        )
        .expect("write invalid Java source");
        let failed_compile =
            compile_sources_with_java(&java, std::slice::from_ref(&broken_source), None)
                .expect("compile invalid Java source");
        let diagnostics =
            parse_diagnostics(&failed_compile.stdout).expect("parse compiler diagnostics");

        let mut app = AppState::default();
        let mut tab = OpenTab::new(broken_source.clone());
        tab.set_content(
            "public class Broken { public static void main(String[] args) { int value = \"bad\"; } }\n"
                .to_string(),
        );
        app.open_tabs.push(tab);
        app.editor = iced::widget::text_editor::Content::with_text(
            "public class Broken { public static void main(String[] args) { int value = \"bad\"; } }\n",
        );
        let task = update(
            &mut app,
            Message::RunCompilationCompleted(Ok(crate::app::message::RunCompilation {
                file: broken_source.display().to_string(),
                diagnostics,
                output: Arc::new(failed_compile),
                java_executable: java.clone(),
                main_class: "Broken".to_string(),
            })),
        );
        assert_eq!(task.units(), 0);
        assert!(app.show_panel);
        assert_eq!(app.active_panel, PanelTab::Problems);
        assert_eq!(app.problems.len(), 1);
        assert!(app.problems[0].file.ends_with("Broken.java"));
        assert_eq!(app.problems[0].line, 1);
        assert!(app.problems[0].column > 0);
        assert!(app.problems[0].end_column > app.problems[0].column + 1);
        assert_eq!(app.problems[0].severity, "ERROR");
        assert_eq!(
            app.problems[0].phase,
            crate::packages::DiagnosticPhase::Compile
        );
        assert!(!app.problems[0].message.is_empty());
        assert_eq!(app.editor.cursor().position.line, 0);
        assert!(app.editor.cursor().selection.is_none());
        assert!(app.terminal_parser.screen().contents().trim().is_empty());

        std::fs::write(
            &broken_source,
            "public class Broken { public static void main(String[] args) { int value = 1; } }\n",
        )
        .expect("write fixed Java source");
        let successful_compile =
            compile_sources_with_java(&java, std::slice::from_ref(&broken_source), None)
                .expect("compile fixed Java source");
        let diagnostics =
            parse_diagnostics(&successful_compile.stdout).expect("parse compiler diagnostics");
        let task = update(
            &mut app,
            Message::RunCompilationCompleted(Ok(crate::app::message::RunCompilation {
                file: broken_source.display().to_string(),
                diagnostics,
                output: Arc::new(successful_compile),
                java_executable: java,
                main_class: "Broken".to_string(),
            })),
        );
        assert!(task.units() > 0);
        assert!(app.problems.is_empty());
        assert_eq!(app.active_panel, PanelTab::Output);
        assert!(app.output.is_empty());
    }

    #[test]
    fn run_action_saves_the_active_java_editor_before_compiling() {
        let app = AppState::default();
        if app.packages.compiler_executable("java").is_none() {
            return;
        }
        let source_dir = tempfile::tempdir().expect("create source directory");
        let source = source_dir.path().join("Main.java");
        std::fs::write(&source, "public class Main {}\n").expect("write initial Java source");

        let mut app = app;
        let mut tab = OpenTab::new(source.clone());
        tab.set_content("public class Main {}\n".to_string());
        tab.set_draft(
            "public class Main { public static void main(String[] args) {} }\n".to_string(),
        );
        app.open_tabs.push(tab);
        app.editor = iced::widget::text_editor::Content::with_text(
            "public class Main { public static void main(String[] args) {} }\n",
        );
        app.active_file_path = Some(source.clone());

        let task = update(&mut app, Message::RunActiveJava);

        assert!(task.units() > 0);
        assert_eq!(
            std::fs::read_to_string(source).expect("read saved Java source"),
            app.editor.text()
        );
        assert!(!app.open_tabs[0].dirty);
        assert_eq!(app.active_panel, PanelTab::Problems);
        assert!(
            app.status_message
                .as_deref()
                .is_some_and(|s| s.starts_with("Compiling "))
        );
    }

    #[test]
    fn closing_a_dirty_tab_asks_before_discarding_changes() {
        let mut app = AppState::default();
        app.open_tabs.push(OpenTab::untitled(1));
        app.open_tabs.push(OpenTab::untitled(2));
        app.open_tabs[0].set_draft("changed".to_string());
        assert!(app.open_tabs[0].dirty);

        let _ = update(&mut app, Message::CloseTab(0));
        assert_eq!(app.open_tabs.len(), 2);
        let dialog = app.confirm_dialog.as_ref().expect("confirm dialog opens");
        assert_eq!(dialog.action, ConfirmAction::CloseTab(0));

        let _ = update(&mut app, Message::ConfirmCancel);
        assert!(app.confirm_dialog.is_none());
        assert_eq!(app.open_tabs.len(), 2);

        let _ = update(&mut app, Message::CloseTab(0));
        let _ = update(&mut app, Message::ConfirmAccept);
        assert!(app.confirm_dialog.is_none());
        assert_eq!(app.open_tabs.len(), 1);
        assert_eq!(app.open_tabs[0].label, "Untitled-2");
    }

    #[test]
    fn closing_the_window_asks_when_tabs_have_unsaved_changes() {
        let mut app = AppState::default();
        let _ = update(&mut app, Message::WindowCloseRequested);
        assert!(app.confirm_dialog.is_none());

        app.open_tabs.push(OpenTab::untitled(1));
        app.open_tabs[0].set_draft("changed".to_string());
        let _ = update(&mut app, Message::WindowCloseRequested);
        let dialog = app.confirm_dialog.as_ref().expect("confirm dialog opens");
        assert_eq!(dialog.action, ConfirmAction::CloseWindow);

        let _ = update(&mut app, Message::ConfirmCancel);
        assert!(app.confirm_dialog.is_none());
        assert_eq!(app.open_tabs.len(), 1);
    }

    #[test]
    fn global_shortcuts_reuse_the_editor_commands() {
        let mut app = AppState::default();
        app.open_tabs.push(OpenTab::untitled(1));
        app.open_tabs.push(OpenTab::untitled(2));
        app.active_tab_index = 1;

        let _ = update(&mut app, Message::Shortcut(Shortcut::CloseTab));
        assert_eq!(app.open_tabs.len(), 1);
        assert_eq!(app.active_tab_index, 0);
        assert_eq!(app.open_tabs[0].label, "Untitled-1");
    }

    #[test]
    fn shortcuts_are_ignored_while_a_dialog_is_open() {
        let mut app = AppState::default();
        app.open_tabs.push(OpenTab::untitled(1));
        app.confirm_dialog = Some(ConfirmDialog {
            title: "Close window".to_string(),
            message: "Unsaved changes".to_string(),
            confirm_label: "Discard and close".to_string(),
            action: ConfirmAction::CloseWindow,
        });

        let _ = update(&mut app, Message::Shortcut(Shortcut::CloseTab));
        assert_eq!(app.open_tabs.len(), 1);
        assert!(app.confirm_dialog.is_some());
    }

    #[test]
    fn persisted_settings_apply_to_state_and_snapshot_round_trips() {
        let mut app = AppState::default();
        app.apply_persisted(&PersistedSettings {
            editor_font_size: Some(99),
            editor_word_wrap: Some(false),
            java_toolchain: Some("/definitely/not/a/jdk/bin/java".to_string()),
            java_enabled: Some(false),
        });

        assert_eq!(app.editor_font_size, 28);
        assert!(!app.editor_word_wrap);
        assert!(!app.packages.is_enabled("java"));

        let snapshot = app.persisted_snapshot();
        assert_eq!(snapshot.editor_font_size, Some(28));
        assert_eq!(snapshot.editor_word_wrap, Some(false));
        assert_eq!(snapshot.java_enabled, Some(false));
    }
}
