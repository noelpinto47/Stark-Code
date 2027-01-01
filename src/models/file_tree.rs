use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum FileNode {
    File {
        name: String,
        path: PathBuf,
    },
    Folder {
        name: String,
        path: PathBuf,
        expanded: bool,
        children: Vec<FileNode>,
    },
}
