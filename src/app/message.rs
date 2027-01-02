use crate::app::state::{PanelTab, ProcessUsage, SettingsSection, Shortcut};
use crate::packages::{CompilationOutput, Diagnostic};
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
    EditorViewportScrolled {
        offset_y: f32,
        viewport_height: f32,
    },
    EditorIndent,
    EditorNewline,
    EditorUndo,
    EditorRedo,
    CloseSettings,
    SelectSettingsSection(SettingsSection),
    SettingsSearchChanged(String),
    DecreaseEditorFontSize,
    IncreaseEditorFontSize,
    ToggleEditorWordWrap,
    ToggleTerminal,
    OpenPanel(PanelTab),
    SelectFlowMethod(usize),
    ClosePanel,
    ToggleFileMenu,
    ToggleNewFileMenu,
    NewFile,
    NewPackageFile(String),
    TogglePackage(String),
    SelectPackage(String),
    SelectJavaToolchain(String),
    BrowseJavaHome,
    JavaHomeSelected(Option<PathBuf>),
    OpenPackageSettings(String),
    OpenFileClicked,
    OpenFolderClicked,
    FolderOpened(Option<PathBuf>),
    OpenFileCompleted(Option<PathBuf>),
    ToggleFolder(Vec<usize>),
    ExplorerPointerMoved {
        x: f32,
        y: f32,
    },
    OpenExplorerContextMenu {
        path: PathBuf,
        is_folder: bool,
    },
    CloseExplorerContextMenu,
    CreateFileInFolder(PathBuf),
    RenameExplorerFile(PathBuf),
    DeleteExplorerFile(PathBuf),
    ExplorerDialogInput(String),
    ExplorerDialogSubmit,
    ExplorerDialogCancel,
    RefreshExplorer,
    SearchQueryChanged(String),
    OpenFile(PathBuf),
    JumpToLocation {
        path: PathBuf,
        line: usize,
        column: usize,
    },
    SwitchTab(usize),
    CloseTab(usize),
    Save,
    SaveAsClicked,
    SaveAsCompleted(Option<PathBuf>),
    RunActiveJava,
    SidebarResizeStarted,
    PanelResizeStarted,
    LayoutResizePointerMoved {
        x: f32,
        y: f32,
    },
    LayoutResizeFinished,
    WindowResized {
        width: f32,
        height: f32,
    },
    WindowDrag,
    #[cfg(not(target_os = "macos"))]
    WindowMinimize,
    #[cfg(not(target_os = "macos"))]
    WindowMaximize,
    #[cfg(not(target_os = "macos"))]
    WindowClose,
    TerminalBytes(Vec<u8>),
    OutputBytes(Vec<u8>),
    TerminalInput(String),
    TerminalStarted(PtyHandle, WriterHandle, Option<u32>),
    OpenTerminalFolder,
    RunCompilationCompleted(Result<RunCompilation, String>),
    JavaProcessFinished(Result<Option<i32>, String>),
    ResourceUsageUpdated(Vec<ProcessUsage>),
    AcceptCompletion(usize),
    Shortcut(Shortcut),
    ConfirmAccept,
    ConfirmCancel,
    WindowCloseRequested,
}

#[derive(Debug, Clone)]
pub struct RunCompilation {
    pub file: String,
    pub diagnostics: Vec<Diagnostic>,
    pub output: Arc<CompilationOutput>,
    pub java_executable: String,
    pub main_class: String,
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
