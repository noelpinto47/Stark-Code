use iced::{
    Color, Length,
    widget::{Svg, svg},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    File,
    FileCode,
    FileText,
    FileBraces,
    FileTerminal,
    FileImage,
    FileSpreadsheet,
    FileArchive,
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
    CircleCheck,
    CircleDot,
    ArrowLeftRight,
    Type,
    Palette,
    CodeXml,
    FilePlus,
    Plus,
    Minus,
    Database,
}

pub fn icon<'a>(icon: Icon, color: Color, size: f32) -> Svg<'a> {
    let bytes: &'static [u8] = match icon {
        Icon::File => include_bytes!("../../assets/icons/lucide/file.svg"),
        Icon::FileCode => include_bytes!("../../assets/icons/lucide/file-code.svg"),
        Icon::FileText => include_bytes!("../../assets/icons/lucide/file-text.svg"),
        Icon::FileBraces => include_bytes!("../../assets/icons/lucide/file-braces.svg"),
        Icon::FileTerminal => include_bytes!("../../assets/icons/lucide/file-terminal.svg"),
        Icon::FileImage => include_bytes!("../../assets/icons/lucide/file-image.svg"),
        Icon::FileSpreadsheet => include_bytes!("../../assets/icons/lucide/file-spreadsheet.svg"),
        Icon::FileArchive => include_bytes!("../../assets/icons/lucide/file-archive.svg"),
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
        Icon::CircleCheck => include_bytes!("../../assets/icons/lucide/circle-check.svg"),
        Icon::CircleDot => include_bytes!("../../assets/icons/lucide/circle-dot.svg"),
        Icon::ArrowLeftRight => include_bytes!("../../assets/icons/lucide/arrow-left-right.svg"),
        Icon::Type => include_bytes!("../../assets/icons/lucide/type.svg"),
        Icon::Palette => include_bytes!("../../assets/icons/lucide/palette.svg"),
        Icon::CodeXml => include_bytes!("../../assets/icons/lucide/code-xml.svg"),
        Icon::FilePlus => include_bytes!("../../assets/icons/lucide/file-plus.svg"),
        Icon::Plus => include_bytes!("../../assets/icons/lucide/plus.svg"),
        Icon::Minus => include_bytes!("../../assets/icons/lucide/minus.svg"),
        Icon::Database => include_bytes!("../../assets/icons/lucide/database.svg"),
    };

    svg(svg::Handle::from_memory(bytes))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
}

pub fn file_icon(name: &str) -> Icon {
    match name {
        ".gitignore" | ".gitattributes" | ".gitmodules" => return Icon::FileCode,
        ".env" | ".env.local" | ".env.production" => return Icon::Settings,
        "Makefile" | "makefile" | "GNUmakefile" => return Icon::FileTerminal,
        "Dockerfile" => return Icon::Package,
        "LICENSE" | "LICENSE.md" | "LICENSE.txt" => return Icon::FileText,
        _ => {}
    }

    let extension = name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();

    match extension.as_str() {
        "rs" | "js" | "mjs" | "cjs" | "ts" | "tsx" | "jsx" | "py" | "hs" | "lhs" | "go"
        | "java" | "kt" | "kts" | "swift" | "c" | "h" | "cpp" | "cc" | "cxx" | "hpp"
        | "cs" | "rb" | "php" | "lua" | "dart" | "cabal" => Icon::FileCode,
        "html" | "htm" | "xml" => Icon::CodeXml,
        "css" | "scss" | "sass" | "less" => Icon::FileCode,
        "json" | "jsonc" => Icon::FileBraces,
        "toml" | "yaml" | "yml" | "lock" => Icon::Settings,
        "csv" => Icon::FileSpreadsheet,
        "sql" => Icon::Database,
        "md" | "mdx" | "txt" | "pdf" => Icon::FileText,
        "sh" | "bash" | "zsh" | "fish" => Icon::FileTerminal,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "icns" => {
            Icon::FileImage
        }
        "zip" | "tar" | "gz" | "bz2" | "xz" | "7z" | "rar" => Icon::FileArchive,
        _ => Icon::File,
    }
}

#[cfg(test)]
mod tests {
    use super::{Icon, file_icon};

    #[test]
    fn text_files_use_a_file_text_icon() {
        assert_eq!(file_icon("notes.txt"), Icon::FileText);
    }

    #[test]
    fn registered_extensions_do_not_use_the_generic_file_fallback() {
        let extensions = [
            "rs", "html", "htm", "css", "scss", "sass", "less", "js", "mjs", "cjs", "ts", "tsx",
            "jsx", "json", "jsonc", "toml", "yaml", "yml", "xml", "csv", "sql", "md", "mdx",
            "txt", "pdf", "sh", "bash", "zsh", "fish", "py", "hs", "lhs", "go", "java", "kt",
            "kts", "swift", "c", "h", "cpp", "cc", "cxx", "hpp", "cs", "rb", "php", "lua",
            "dart", "lock", "cabal", "png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "ico",
            "icns", "zip", "tar", "gz", "bz2", "xz", "7z", "rar",
        ];

        for extension in extensions {
            assert_ne!(
                file_icon(&format!("file.{extension}")),
                Icon::File,
                "{extension} should have a registered icon"
            );
        }
    }
}
