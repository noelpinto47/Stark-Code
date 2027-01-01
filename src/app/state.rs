use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use iced::widget::text_editor;
use iced_highlighter::Settings as HighlightSettings;

use crate::highlight::default_settings;
use crate::extensions::Extension;
use crate::models::file_tree::FileNode;
use crate::models::open_tab::OpenTab;
use crate::packages::{Diagnostic, PackageRegistry};
use crate::widgets::sidebar::SidebarItem;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelTab {
    Problems,
    Output,
    DebugConsole,
    Terminal,
    Ports,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    TextEditor,
    Appearance,
    Workspace,
}

pub struct AppState {
    pub editor: text_editor::Content,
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
    pub terminal_input: String,
    pub terminal_pty: Option<Arc<Mutex<Box<dyn portable_pty::MasterPty + Send>>>>,
    pub terminal_writer: Option<Arc<Mutex<Box<dyn std::io::Write + Send>>>>,
    pub workspace_root: Option<PathBuf>,
    pub status_message: Option<String>,
    pub packages: PackageRegistry,
    pub problems: Vec<Diagnostic>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            editor: text_editor::Content::new(),
            sidebar_open: true,
            sidebar_width: crate::app::persistence::load_sidebar_width().clamp(180.0, 600.0),
            window_width: 1200.0,
            sidebar_resizing: false,
            sidebar_resize_origin_x: None,
            sidebar_resize_origin_width: 184.0,
            panel_height: crate::app::persistence::load_panel_height().clamp(100.0, 440.0),
            window_height: 680.0,
            panel_resizing: false,
            panel_resize_origin_y: None,
            panel_resize_origin_height: 166.0,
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
            terminal_input: String::new(),
            terminal_pty: None,
            terminal_writer: None,
            workspace_root: None,
            status_message: None,
            packages: PackageRegistry::with_java(),
            problems: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AppState;

    #[test]
    fn panel_starts_collapsed() {
        assert!(!AppState::default().show_panel);
    }
}
