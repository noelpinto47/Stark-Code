use crate::app::state::PanelTab;
use crate::models::file_tree::FileNode;
use crate::models::open_tab::OpenTab;
use crate::{
    app::{message::Message, state::AppState},
    widgets::sidebar::{SidebarItem, SidebarMessage},
};
use iced::{Task, window};
use std::fs;
use std::path::Path;
use strip_ansi_escapes::strip_str;

pub fn update(app: &mut AppState, message: Message) -> Task<Message> {
    match message {
        Message::EditorEdit(action) => {
            app.editor.perform(action);
            if let Some(tab) = app.open_tabs.get_mut(app.active_tab_index) {
                tab.set_draft(app.editor.text());
            }
            Task::none()
        }

        Message::Sidebar(sidebar_message) => match sidebar_message {
            SidebarMessage::Pressed(item) => {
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
            Task::none()
        }

        Message::IncreaseEditorFontSize => {
            app.editor_font_size = app.editor_font_size.saturating_add(1).min(28);
            Task::none()
        }

        Message::ToggleEditorWordWrap => {
            app.editor_word_wrap = !app.editor_word_wrap;
            Task::none()
        }

        Message::ToggleTerminal => {
            app.show_panel = true;
            app.active_panel = PanelTab::Terminal;
            Task::none()
        }

        Message::OpenPanel(tab) => {
            app.show_panel = true;
            app.active_panel = tab;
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
                            }
                        } else {
                            let mut tab = OpenTab::new(path.clone());
                            tab.set_content(contents.clone());
                            app.open_tabs.push(tab);
                            app.active_tab_index = app.open_tabs.len() - 1;
                            app.editor = iced::widget::text_editor::Content::with_text(&contents);
                        }
                        app.highlight_settings = crate::highlight::settings_for_path(&path);
                        app.active_file_path = Some(path);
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
            Task::none()
        }

        Message::NewFile => {
            app.show_file_menu = false;
            let index = app
                .open_tabs
                .iter()
                .filter(|tab| tab.path.is_none())
                .count()
                + 1;
            app.open_tabs.push(OpenTab::untitled(index));
            app.active_tab_index = app.open_tabs.len() - 1;
            app.editor = iced::widget::text_editor::Content::new();
            app.active_file_path = None;
            app.highlight_settings = crate::highlight::default_settings();
            app.status_message = Some("Created an untitled file".to_string());
            Task::none()
        }

        Message::NewJavaFile => {
            app.show_file_menu = false;
            let index = app
                .open_tabs
                .iter()
                .filter(|tab| tab.path.is_none())
                .count()
                + 1;
            app.open_tabs.push(OpenTab::untitled_java(index));
            app.active_tab_index = app.open_tabs.len() - 1;
            app.editor = iced::widget::text_editor::Content::with_text(
                "public class Main {\n\n    public static void main(String[] args) {\n\n    }\n}\n",
            );
            if let Some(tab) = app.open_tabs.get_mut(app.active_tab_index) {
                tab.set_draft(app.editor.text());
                tab.saved_content.clear();
                tab.dirty = true;
            }
            app.active_file_path = None;
            app.highlight_settings = crate::highlight::Settings {
                theme: crate::highlight::Theme::Base16Ocean,
                token: "java".to_string(),
            };
            app.status_message = Some("Created a Java file".to_string());
            Task::none()
        }

        Message::OpenFileClicked => {
            app.show_file_menu = false;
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
            toggle_folder_at_path(&mut app.file_tree, &path);
            Task::none()
        }

        Message::RefreshExplorer => {
            if let Some(root) = app.workspace_root.as_deref() {
                let refreshed = build_file_nodes(root);
                let mut refreshed = refreshed;
                preserve_expanded_folders(&app.file_tree, &mut refreshed);
                app.file_tree = refreshed;
            }
            Task::none()
        }

        Message::SearchQueryChanged(query) => {
            app.search_query = query;
            Task::none()
        }

        Message::OpenFile(path) => {
            match fs::read_to_string(&path) {
                Ok(contents) => {
                    if let Some(idx) = app
                        .open_tabs
                        .iter()
                        .position(|t| t.path.as_ref() == Some(&path))
                    {
                        app.active_tab_index = idx;
                        if let Some(tab) = app.open_tabs.get(idx).cloned() {
                            app.editor = iced::widget::text_editor::Content::with_text(&tab.draft);
                        }
                    } else {
                        let mut tab = OpenTab::new(path.clone());
                        tab.set_content(contents.clone());
                        app.open_tabs.push(tab);
                        app.active_tab_index = app.open_tabs.len() - 1;
                        app.editor = iced::widget::text_editor::Content::with_text(&contents);
                    }
                    app.highlight_settings = crate::highlight::settings_for_path(&path);
                    app.active_file_path = Some(path);
                    app.status_message = None;
                }
                Err(err) => {
                    app.status_message = Some(format!("Failed to open file: {err}"));
                }
            }
            Task::none()
        }

        Message::SwitchTab(index) => {
            if let Some(tab) = app.open_tabs.get(index).cloned() {
                app.active_tab_index = index;
                app.editor = iced::widget::text_editor::Content::with_text(&tab.draft);
                app.active_file_path = tab.path.clone();
                if let Some(path) = &tab.path {
                    app.highlight_settings = crate::highlight::settings_for_path(path);
                } else if tab.label.ends_with(".java") {
                    app.highlight_settings = crate::highlight::Settings {
                        theme: crate::highlight::Theme::Base16Ocean,
                        token: "java".to_string(),
                    };
                } else {
                    app.highlight_settings = crate::highlight::default_settings();
                }
                app.status_message = None;
            }
            Task::none()
        }

        Message::CloseTab(index) => {
            if index < app.open_tabs.len() {
                if app.open_tabs[index].dirty {
                    app.status_message =
                        Some("Save the file before closing the unsaved tab".to_string());
                    return Task::none();
                }

                app.open_tabs.remove(index);
                if app.open_tabs.is_empty() {
                    app.editor = iced::widget::text_editor::Content::new();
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
                    app.active_file_path = tab.path.clone();
                    if let Some(path) = &tab.path {
                        app.highlight_settings = crate::highlight::settings_for_path(path);
                    } else if tab.label.ends_with(".java") {
                        app.highlight_settings = crate::highlight::Settings {
                            theme: crate::highlight::Theme::Base16Ocean,
                            token: "java".to_string(),
                        };
                    } else {
                        app.highlight_settings = crate::highlight::default_settings();
                    }
                }
            }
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
                Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Save File")
                            .set_file_name("Untitled.java")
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
            Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("Save File As")
                        .set_file_name("Untitled.java")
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
                        app.highlight_settings = crate::highlight::settings_for_path(&path);
                        app.status_message = Some(format!("Saved {}", path.display()));
                    }
                    Err(err) => app.status_message = Some(format!("Failed to save: {err}")),
                }
            }
            Task::none()
        }

        // ── Window controls ───────────────────────────────────────────────────────────
        Message::WindowDrag => window::latest().and_then(window::drag),

        #[cfg(not(target_os = "macos"))]
        Message::WindowMinimize => window::latest().and_then(|id| window::minimize(id, true)),

        #[cfg(not(target_os = "macos"))]
        Message::WindowMaximize => window::latest().and_then(window::toggle_maximize),

        #[cfg(not(target_os = "macos"))]
        Message::WindowClose => window::latest().and_then(window::close),

        Message::TerminalStarted(pty, writer) => {
            app.terminal_pty = Some(pty.0); // ← .0 to unwrap PtyHandle
            app.terminal_writer = Some(writer.0); // ← .0 to unwrap WriterHandle
            Task::none()
        }

        Message::TerminalOutput(data) => {
            let clean = strip_str(&data);
            app.terminal_output.push_str(&clean);
            if app.terminal_output.len() > 50_000 {
                let trim_at = app.terminal_output.len() - 50_000;
                let trim_at = app
                    .terminal_output
                    .char_indices()
                    .map(|(index, _)| index)
                    .find(|&index| index >= trim_at)
                    .unwrap_or(app.terminal_output.len());
                app.terminal_output = app.terminal_output[trim_at..].to_string();
            }
            Task::none()
        }

        Message::ClearTerminal => {
            app.terminal_output.clear();
            Task::none()
        }

        Message::TerminalInputChanged(s) => {
            app.terminal_input = s;
            Task::none()
        }

        Message::TerminalInputSubmit => {
            if let Some(writer) = &app.terminal_writer {
                let mut w = writer.lock().unwrap();
                let _ = write!(w, "{}\n", app.terminal_input);
            }
            app.terminal_input.clear();
            Task::none()
        }
    }
}

// ── Helpers ───────────────────────────────────────────────────────────────────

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
