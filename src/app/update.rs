use crate::app::state::PanelTab;
use crate::app::subscription::java_process_stream;
use crate::models::file_tree::FileNode;
use crate::models::open_tab::OpenTab;
use crate::packages::{compile_sources_with_java, parse_diagnostics};
use crate::{
    app::{message::Message, state::AppState},
    widgets::sidebar::{SidebarItem, SidebarMessage},
};
use iced::{Task, window};
use portable_pty::PtySize;
use std::fs;
use std::path::Path;
use std::sync::Arc;

const TERMINAL_CELL_WIDTH: f32 = 7.2;
const TERMINAL_CELL_HEIGHT: f32 = 14.4;
const TERMINAL_CHROME_WIDTH: f32 = 30.0;
const TERMINAL_CHROME_HEIGHT: f32 = 120.0;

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
                if let Err(error) = crate::app::persistence::save_sidebar_width(app.sidebar_width) {
                    app.status_message = Some(format!("Could not save sidebar width: {error}"));
                }
            }
            if app.panel_resizing {
                app.panel_resizing = false;
                app.panel_resize_origin_y = None;
                if let Err(error) = crate::app::persistence::save_panel_height(app.panel_height) {
                    app.status_message = Some(format!("Could not save panel height: {error}"));
                }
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
                        app.highlight_settings = app.packages.settings_for_path(&path);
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
            app.show_new_file_menu = false;
            Task::none()
        }

        Message::ToggleNewFileMenu => {
            app.show_new_file_menu = !app.show_new_file_menu;
            app.show_file_menu = false;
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
            app.active_file_path = None;
            app.highlight_settings = crate::highlight::default_settings();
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
            if let Some(tab) = app.open_tabs.get_mut(app.active_tab_index) {
                tab.set_draft(app.editor.text());
                tab.saved_content.clear();
                tab.dirty = true;
            }
            app.active_file_path = None;
            app.highlight_settings = app
                .packages
                .settings_for_path(std::path::Path::new(&new_file.name));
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
            } else {
                app.status_message = Some(format!("Package '{package_id}' was not found"));
            }
            Task::none()
        }

        Message::SelectPackage(package_id) => {
            app.selected_package = Some(package_id);
            Task::none()
        }

        Message::OpenPackageSettings(package_id) => {
            app.selected_sidebar = SidebarItem::Packages;
            app.sidebar_open = true;
            app.show_settings = false;
            app.selected_package = Some(package_id);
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
                    app.highlight_settings = app.packages.settings_for_path(&path);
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
                    app.highlight_settings = app.packages.settings_for_path(path);
                } else {
                    app.highlight_settings = app
                        .packages
                        .settings_for_path(std::path::Path::new(&tab.label));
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
                        app.highlight_settings = app.packages.settings_for_path(path);
                    } else {
                        app.highlight_settings = app
                            .packages
                            .settings_for_path(std::path::Path::new(&tab.label));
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

            app.problems.clear();
            app.show_panel = true;
            app.active_panel = PanelTab::Problems;
            app.status_message = Some(format!("Compiling {}", path.display()));
            Task::perform(
                async move {
                    let compiler = java.clone();
                    let compilation = tokio::task::spawn_blocking(move || {
                        compile_sources_with_java(&compiler, std::slice::from_ref(&path))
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
        Message::WindowClose => window::latest().and_then(window::close),

        Message::TerminalStarted(pty, writer) => {
            app.terminal_pty = Some(pty.0); // ← .0 to unwrap PtyHandle
            app.terminal_writer = Some(writer.0); // ← .0 to unwrap WriterHandle
            if let Err(error) = resize_terminal(app) {
                app.status_message = Some(format!("Could not resize terminal: {error}"));
            }
            Task::none()
        }

        Message::TerminalBytes(data) => {
            app.terminal_parser.process(&data);
            Task::none()
        }

        Message::RunCompilationCompleted(result) => match result {
            Err(error) => {
                app.show_panel = true;
                app.active_panel = PanelTab::Problems;
                app.problems.clear();
                app.status_message = Some(format!("Java compilation failed: {error}"));
                Task::none()
            }
            Ok(compilation) => {
                let has_errors = compilation
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.severity == "ERROR");
                apply_compilation_diagnostics(app, compilation.diagnostics);
                if has_errors {
                    app.status_message = Some("Java compilation failed".to_string());
                    Task::none()
                } else if !app.packages.is_enabled("java") {
                    app.active_panel = PanelTab::Problems;
                    app.status_message =
                        Some("Java Package was disabled before execution".to_string());
                    Task::none()
                } else {
                    app.active_panel = PanelTab::Terminal;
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
                    app.terminal_parser
                        .process(format!("\nProcess exited with code {code}\n").as_bytes());
                }
                Ok(None) => {
                    app.terminal_parser
                        .process(b"\nProcess exited without an exit code\n");
                }
                Err(error) => {
                    app.terminal_parser
                        .process(format!("\nJava process failed: {error}\n").as_bytes());
                }
            }
            Task::none()
        }

        Message::ClearTerminal => {
            app.terminal_parser =
                vt100::Parser::new(app.terminal_rows, app.terminal_cols, 1000);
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

fn apply_compilation_diagnostics(
    app: &mut AppState,
    diagnostics: Vec<crate::packages::Diagnostic>,
) {
    app.show_panel = true;
    app.active_panel = PanelTab::Problems;
    app.problems = diagnostics;
    app.status_message = None;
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
        app.terminal_parser.set_size(size.rows, size.cols);
    }
    app.terminal_rows = size.rows;
    app.terminal_cols = size.cols;
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::{SidebarItem, update};
    use crate::{
        app::{
            message::Message,
            state::{AppState, PanelTab},
        },
        models::open_tab::OpenTab,
        packages::{JavaPackage, Package, compile_sources_with_java, parse_diagnostics},
    };
    use std::path::PathBuf;
    use std::sync::Arc;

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
            Message::LayoutResizePointerMoved {
                x: 0.0,
                y: 10000.0,
            },
        );
        assert_eq!(app.panel_height, 100.0);
    }

    #[test]
    fn active_jdk_action_opens_packages_with_java_selected() {
        let mut app = AppState::default();
        app.sidebar_open = false;

        let _ = update(
            &mut app,
            Message::OpenPackageSettings("java".to_string()),
        );

        assert!(app.sidebar_open);
        assert_eq!(app.selected_sidebar, SidebarItem::Packages);
        assert_eq!(app.selected_package.as_deref(), Some("java"));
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
            "public class Broken { public static void main(String[] args) { int value = ; } }\n",
        )
        .expect("write invalid Java source");
        let failed_compile = compile_sources_with_java(&java, std::slice::from_ref(&broken_source))
            .expect("compile invalid Java source");
        let diagnostics =
            parse_diagnostics(&failed_compile.stdout).expect("parse compiler diagnostics");

        let mut app = AppState::default();
        let task = update(
            &mut app,
            Message::RunCompilationCompleted(Ok(crate::app::message::RunCompilation {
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
        assert_eq!(app.problems[0].severity, "ERROR");
        assert!(!app.problems[0].message.is_empty());
        assert!(app.terminal_parser.screen().contents().trim().is_empty());

        let valid_source = source_dir.path().join("Main.java");
        std::fs::write(
            &valid_source,
            "public class Main { public static void main(String[] args) { System.out.println(\"run output\"); } }\n",
        )
        .expect("write valid Java source");
        let successful_compile =
            compile_sources_with_java(&java, &[valid_source]).expect("compile valid Java source");
        let diagnostics =
            parse_diagnostics(&successful_compile.stdout).expect("parse compiler diagnostics");
        let task = update(
            &mut app,
            Message::RunCompilationCompleted(Ok(crate::app::message::RunCompilation {
                diagnostics,
                output: Arc::new(successful_compile),
                java_executable: java,
                main_class: "Main".to_string(),
            })),
        );
        assert!(task.units() > 0);
        assert!(app.problems.is_empty());
        assert_eq!(app.active_panel, PanelTab::Terminal);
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
}
