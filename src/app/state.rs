use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use iced::widget::text_editor;
use iced_highlighter::Settings as HighlightSettings;

use crate::config::PersistedSettings;
use crate::extensions::Extension;
use crate::highlight::default_settings;
use crate::models::file_tree::FileNode;
use crate::models::open_tab::OpenTab;
use crate::packages::{CompletionSuggestion, Diagnostic, MethodFlow, PackageRegistry};
use crate::widgets::sidebar::SidebarItem;

const INITIAL_SIDEBAR_WIDTH: f32 = 184.0;
const MIN_EDITOR_FONT_SIZE: u16 = 10;
const MAX_EDITOR_FONT_SIZE: u16 = 28;
const INITIAL_PANEL_HEIGHT: f32 = 166.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelTab {
    Problems,
    Output,
    DebugConsole,
    Terminal,
    LogicGraph,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    TextEditor,
    Appearance,
    Workspace,
}

#[derive(Debug, Clone)]
pub struct ExplorerContextMenu {
    pub path: PathBuf,
    pub is_folder: bool,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone)]
pub enum ExplorerDialogKind {
    CreateFile { parent: PathBuf },
    RenameFile { path: PathBuf },
    DeleteFile { path: PathBuf },
}

/// Keyboard shortcuts that work regardless of which widget has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Save,
    SaveAs,
    OpenFile,
    NewFile,
    RunJava,
    CloseTab,
}

/// What happens when the user confirms a [`ConfirmDialog`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmAction {
    CloseTab(usize),
    CloseWindow,
}

/// A modal question with a confirm and a cancel button.
#[derive(Debug, Clone)]
pub struct ConfirmDialog {
    pub title: String,
    pub message: String,
    pub confirm_label: String,
    pub action: ConfirmAction,
}

#[derive(Debug, Clone)]
pub struct ExplorerDialog {
    pub kind: ExplorerDialogKind,
    pub input: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProcessUsage {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
}

pub struct AppState {
    pub editor: text_editor::Content,
    pub editor_undo: Vec<text_editor::Content>,
    pub editor_redo: Vec<text_editor::Content>,
    pub editor_scroll_offset: f32,
    pub editor_viewport_height: f32,
    pub sidebar_open: bool,
    pub sidebar_width: f32,
    pub window_width: f32,
    pub sidebar_resizing: bool,
    pub sidebar_resize_origin_x: Option<f32>,
    pub sidebar_resize_origin_width: f32,
    pub panel_height: f32,
    pub window_height: f32,
    pub panel_resizing: bool,
    pub panel_resize_origin_y: Option<f32>,
    pub panel_resize_origin_height: f32,
    pub selected_sidebar: SidebarItem,
    pub show_settings: bool,
    pub settings_section: SettingsSection,
    pub settings_search: String,
    pub editor_font_size: u16,
    pub editor_word_wrap: bool,
    pub show_panel: bool,
    pub active_panel: PanelTab,
    pub file_tree: Vec<FileNode>,
    pub show_file_menu: bool,
    pub show_new_file_menu: bool,
    pub explorer_pointer: (f32, f32),
    pub explorer_context_menu: Option<ExplorerContextMenu>,
    pub explorer_dialog: Option<ExplorerDialog>,
    pub confirm_dialog: Option<ConfirmDialog>,
    pub selected_package: Option<String>,
    pub extensions: Vec<Extension>,
    pub search_query: String,
    // Syntax highlighting
    pub active_file_path: Option<PathBuf>,
    pub highlight_settings: HighlightSettings,
    // Tabs
    pub open_tabs: Vec<OpenTab>,
    pub active_tab_index: usize,
    // Terminal
    pub terminal_parser: vt100::Parser,
    pub terminal_rows: u16,
    pub terminal_cols: u16,
    pub terminal_last_byte_was_cr: bool,
    pub terminal_pid: Option<u32>,
    pub terminal_pty: Option<Arc<Mutex<Box<dyn portable_pty::MasterPty + Send>>>>,
    pub terminal_writer: Option<Arc<Mutex<Box<dyn std::io::Write + Send>>>>,
    pub workspace_root: Option<PathBuf>,
    pub status_message: Option<String>,
    pub packages: PackageRegistry,
    pub problems: Vec<Diagnostic>,
    pub output: Vec<u8>,
    pub resource_processes: Vec<ProcessUsage>,
    pub completion_suggestions: Vec<CompletionSuggestion>,
    pub completion_prefix_len: usize,
    // Derived logic graph for the active file
    pub method_flows: Vec<MethodFlow>,
    pub selected_flow_method: usize,
}

impl AppState {
    pub fn has_workspace_or_open_file(&self) -> bool {
        self.workspace_root.is_some() || !self.open_tabs.is_empty()
    }

    /// Apply stored preferences on top of the defaults.
    pub fn apply_persisted(&mut self, settings: &PersistedSettings) {
        if let Some(font_size) = settings.editor_font_size {
            self.editor_font_size = font_size.clamp(MIN_EDITOR_FONT_SIZE, MAX_EDITOR_FONT_SIZE);
        }
        if let Some(word_wrap) = settings.editor_word_wrap {
            self.editor_word_wrap = word_wrap;
        }
        if let Some(enabled) = settings.java_enabled {
            self.packages.set_enabled("java", enabled);
        }
        if let Some(toolchain) = settings.java_toolchain.as_deref() {
            self.packages.select_toolchain("java", toolchain);
        }
    }

    /// Snapshot of the preferences that are written to disk.
    pub fn persisted_snapshot(&self) -> PersistedSettings {
        PersistedSettings {
            editor_font_size: Some(self.editor_font_size),
            editor_word_wrap: Some(self.editor_word_wrap),
            java_enabled: Some(self.packages.is_enabled("java")),
            java_toolchain: self.packages.active_toolchain("java"),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        let mut app = Self {
            editor: text_editor::Content::new(),
            editor_undo: Vec::new(),
            editor_redo: Vec::new(),
            editor_scroll_offset: 0.0,
            editor_viewport_height: 0.0,
            sidebar_open: true,
            sidebar_width: INITIAL_SIDEBAR_WIDTH,
            window_width: 1200.0,
            sidebar_resizing: false,
            sidebar_resize_origin_x: None,
            sidebar_resize_origin_width: INITIAL_SIDEBAR_WIDTH,
            panel_height: INITIAL_PANEL_HEIGHT,
            window_height: 680.0,
            panel_resizing: false,
            panel_resize_origin_y: None,
            panel_resize_origin_height: INITIAL_PANEL_HEIGHT,
            selected_sidebar: SidebarItem::Files,
            show_settings: false,
            settings_section: SettingsSection::TextEditor,
            settings_search: String::new(),
            editor_font_size: 14,
            editor_word_wrap: true,
            show_panel: false,
            active_panel: PanelTab::Terminal,
            file_tree: Vec::new(),
            show_file_menu: false,
            show_new_file_menu: false,
            explorer_pointer: (0.0, 0.0),
            explorer_context_menu: None,
            explorer_dialog: None,
            confirm_dialog: None,
            selected_package: Some("java".to_string()),
            extensions: Vec::new(),
            search_query: String::new(),
            active_file_path: None,
            highlight_settings: default_settings(),
            open_tabs: Vec::new(),
            active_tab_index: 0,
            terminal_parser: vt100::Parser::new(24, 80, 1000),
            terminal_rows: 24,
            terminal_cols: 80,
            terminal_last_byte_was_cr: false,
            terminal_pid: None,
            terminal_pty: None,
            terminal_writer: None,
            workspace_root: None,
            status_message: None,
            packages: PackageRegistry::with_java(),
            problems: Vec::new(),
            output: Vec::new(),
            resource_processes: Vec::new(),
            completion_suggestions: Vec::new(),
            completion_prefix_len: 0,
            method_flows: Vec::new(),
            selected_flow_method: 0,
        };
        if !cfg!(test) {
            app.apply_persisted(&crate::config::load());
        }
        app
    }
}

#[cfg(test)]
mod tests {
    use super::{AppState, INITIAL_PANEL_HEIGHT, INITIAL_SIDEBAR_WIDTH};
    use crate::models::open_tab::OpenTab;
    use std::path::PathBuf;

    #[test]
    fn panel_starts_collapsed() {
        assert!(!AppState::default().show_panel);
    }

    #[test]
    fn workspace_or_open_file_presence_controls_empty_startup_state() {
        let mut app = AppState::default();
        assert!(!app.has_workspace_or_open_file());

        app.workspace_root = Some(PathBuf::from("/workspace"));
        assert!(app.has_workspace_or_open_file());

        app.workspace_root = None;
        app.open_tabs.push(OpenTab::untitled(1));
        assert!(app.has_workspace_or_open_file());
    }

    #[test]
    fn panels_start_at_compact_content_sized_dimensions() {
        let app = AppState::default();

        assert_eq!(app.sidebar_width, INITIAL_SIDEBAR_WIDTH);
        assert_eq!(app.panel_height, INITIAL_PANEL_HEIGHT);
    }
}
