use iced::{
    Color, Length,
    widget::{Svg, svg},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    File,
    FileCode,
    FileText,
    Folder,
    FolderOpen,
    FolderPlus,
    Files,
    GitBranch,
    Search,
    Bug,
    Package,
    Settings,
    Save,
    Terminal,
    X,
    ChevronDown,
    ChevronRight,
    ChevronLeft,
    Refresh,
    CircleX,
    Triangle,
    Play,
    CircleCheck,
    CircleDot,
    ArrowLeftRight,
    Type,
    Palette,
    CodeXml,
    FilePlus,
    Plus,
    Minus,
}

pub fn icon<'a>(icon: Icon, color: Color, size: f32) -> Svg<'a> {
    let bytes: &'static [u8] = match icon {
        Icon::File => include_bytes!("../../assets/icons/lucide/file.svg"),
        Icon::FileCode => include_bytes!("../../assets/icons/lucide/file-code.svg"),
        Icon::FileText => include_bytes!("../../assets/icons/lucide/file-text.svg"),
        Icon::Folder => include_bytes!("../../assets/icons/lucide/folder.svg"),
        Icon::FolderOpen => include_bytes!("../../assets/icons/lucide/folder-open.svg"),
        Icon::FolderPlus => include_bytes!("../../assets/icons/lucide/folder-plus.svg"),
        Icon::Files => include_bytes!("../../assets/icons/lucide/files.svg"),
        Icon::GitBranch => include_bytes!("../../assets/icons/lucide/git-branch.svg"),
        Icon::Search => include_bytes!("../../assets/icons/lucide/search.svg"),
        Icon::Bug => include_bytes!("../../assets/icons/lucide/bug.svg"),
        Icon::Package => include_bytes!("../../assets/icons/lucide/package.svg"),
        Icon::Settings => include_bytes!("../../assets/icons/lucide/settings.svg"),
        Icon::Save => include_bytes!("../../assets/icons/lucide/save.svg"),
        Icon::Terminal => include_bytes!("../../assets/icons/lucide/terminal.svg"),
        Icon::X => include_bytes!("../../assets/icons/lucide/x.svg"),
        Icon::ChevronDown => include_bytes!("../../assets/icons/lucide/chevron-down.svg"),
        Icon::ChevronRight => include_bytes!("../../assets/icons/lucide/chevron-right.svg"),
        Icon::ChevronLeft => include_bytes!("../../assets/icons/lucide/chevron-left.svg"),
        Icon::Refresh => include_bytes!("../../assets/icons/lucide/refresh-cw.svg"),
        Icon::CircleX => include_bytes!("../../assets/icons/lucide/circle-x.svg"),
        Icon::Triangle => include_bytes!("../../assets/icons/lucide/triangle.svg"),
        Icon::Play => include_bytes!("../../assets/icons/lucide/play.svg"),
        Icon::CircleCheck => include_bytes!("../../assets/icons/lucide/circle-check.svg"),
        Icon::CircleDot => include_bytes!("../../assets/icons/lucide/circle-dot.svg"),
        Icon::ArrowLeftRight => include_bytes!("../../assets/icons/lucide/arrow-left-right.svg"),
        Icon::Type => include_bytes!("../../assets/icons/lucide/type.svg"),
        Icon::Palette => include_bytes!("../../assets/icons/lucide/palette.svg"),
        Icon::CodeXml => include_bytes!("../../assets/icons/lucide/code-xml.svg"),
        Icon::FilePlus => include_bytes!("../../assets/icons/lucide/file-plus.svg"),
        Icon::Plus => include_bytes!("../../assets/icons/lucide/plus.svg"),
        Icon::Minus => include_bytes!("../../assets/icons/lucide/minus.svg"),
    };

    svg(svg::Handle::from_memory(bytes))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
}

pub fn file_icon(_name: &str) -> Icon {
    Icon::File
}

#[cfg(test)]
mod tests {
    use super::{Icon, file_icon};

    #[test]
    fn text_files_use_the_generic_file_icon() {
        assert_eq!(file_icon("notes.txt"), Icon::File);
    }

    #[test]
    fn unregistered_files_use_the_generic_icon() {
        assert_eq!(file_icon("source.java"), Icon::File);
        assert_eq!(file_icon("notes.txt"), Icon::File);
    }
}
