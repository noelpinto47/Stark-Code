use crate::app::state::{PanelTab, SettingsSection};
use crate::widgets::sidebar::SidebarMessage;
use iced::widget::text_editor;
use portable_pty::MasterPty;
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub enum Message {
    Sidebar(SidebarMessage),
    EditorEdit(text_editor::Action),
    CloseSettings,
    SelectSettingsSection(SettingsSection),
    SettingsSearchChanged(String),
    DecreaseEditorFontSize,
    IncreaseEditorFontSize,
    ToggleEditorWordWrap,
    ToggleTerminal,
    OpenPanel(PanelTab),
    ClosePanel,
    ToggleFileMenu,
    NewFile,
    NewJavaFile,
    OpenFileClicked,
    OpenFolderClicked,
    FolderOpened(Option<PathBuf>),
    OpenFileCompleted(Option<PathBuf>),
    ToggleFolder(Vec<usize>),
    RefreshExplorer,
    SearchQueryChanged(String),
    OpenFile(PathBuf),
    SwitchTab(usize),
    CloseTab(usize),
    Save,
    SaveAsClicked,
    SaveAsCompleted(Option<PathBuf>),
    WindowDrag,
    #[cfg(not(target_os = "macos"))]
    WindowMinimize,
    #[cfg(not(target_os = "macos"))]
    WindowMaximize,
    #[cfg(not(target_os = "macos"))]
    WindowClose,
    TerminalOutput(String),
    ClearTerminal,
    TerminalInputChanged(String),
    TerminalInputSubmit,
    TerminalStarted(PtyHandle, WriterHandle),
}

#[derive(Clone)]
pub struct PtyHandle(pub Arc<Mutex<Box<dyn MasterPty + Send>>>);

impl fmt::Debug for PtyHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PtyHandle(<MasterPty>)")
    }
}

#[derive(Clone)]
pub struct WriterHandle(pub Arc<Mutex<Box<dyn std::io::Write + Send>>>);

impl fmt::Debug for WriterHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "WriterHandle(<Write>)")
    }
}
