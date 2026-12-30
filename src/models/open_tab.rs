use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct OpenTab {
    pub path: Option<PathBuf>,
    pub label: String,
    pub draft: String,
    pub saved_content: String,
    pub dirty: bool,
}

impl OpenTab {
    pub fn new(path: PathBuf) -> Self {
        let label = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "untitled".to_string());
        Self {
            path: Some(path),
            label,
            draft: String::new(),
            saved_content: String::new(),
            dirty: false,
        }
    }

    pub fn untitled(index: usize) -> Self {
        Self {
            path: None,
            label: format!("Untitled-{}", index),
            draft: String::new(),
            saved_content: String::new(),
            dirty: false,
        }
    }

    pub fn untitled_java(index: usize) -> Self {
        Self {
            path: None,
            label: format!("Untitled-{}.java", index),
            draft: String::new(),
            saved_content: String::new(),
            dirty: false,
        }
    }

    pub fn set_content(&mut self, content: String) {
        self.draft = content.clone();
        self.saved_content = content;
        self.dirty = false;
    }

    pub fn set_draft(&mut self, draft: String) {
        self.dirty = draft != self.saved_content;
        self.draft = draft;
    }
}

#[cfg(test)]
mod tests {
    use super::OpenTab;

    #[test]
    fn edits_mark_a_tab_dirty() {
        let mut tab = OpenTab::untitled(1);
        tab.set_draft("class Main {}".to_string());
        assert!(tab.dirty);
    }

    #[test]
    fn reverting_to_saved_content_clears_dirty_state() {
        let mut tab = OpenTab::untitled(1);
        tab.set_content("class Main {}".to_string());
        tab.set_draft("changed".to_string());
        assert!(tab.dirty);

        tab.set_draft("class Main {}".to_string());
        assert!(!tab.dirty);
    }
}
