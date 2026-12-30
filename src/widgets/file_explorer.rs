use iced::{
    Background, Border, Color, Element, Length, Shadow, alignment,
    widget::{button, column, container, row, scrollable, text},
};
use std::path::Path;

use crate::{app::message::Message, app::state::AppState, models::file_tree::FileNode};

const EXPLORER_BG: Color = Color::from_rgb8(27, 27, 29);
const EXPLORER_HEADER_BG: Color = Color::from_rgb8(27, 27, 29);
const TEXT_PRIMARY: Color = Color::from_rgb8(221, 221, 224);
const TEXT_MUTED: Color = Color::from_rgb8(144, 144, 150);
const FILE_COLOR: Color = Color::from_rgb8(198, 198, 204);

pub fn view(app: &AppState) -> Element<'_, Message> {
    let heading = container(
        row![
            text("EXPLORER")
                .size(11)
                .color(Color::from_rgb8(184, 184, 190)),
            iced::widget::Space::new().width(Length::Fill),
            header_action("+", Message::NewFile),
            header_action("⌕", Message::OpenFileClicked),
            header_action("↻", Message::RefreshExplorer),
        ]
        .align_y(alignment::Vertical::Center),
    )
    .height(Length::Fixed(38.0))
    .padding([0, 10])
    .style(|_theme| iced::widget::container::Style {
        background: Some(Background::Color(EXPLORER_HEADER_BG)),
        ..Default::default()
    });

    let mut content = column![heading].spacing(0);
    if let Some(root) = app.workspace_root.as_ref() {
        let root_name = root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.display().to_string());
        content = content.push(
            container(
                row![
                    text("⌄").size(12).color(TEXT_MUTED),
                    text(root_name)
                        .size(12)
                        .color(Color::from_rgb8(214, 214, 220)),
                ]
                .spacing(7)
                .align_y(alignment::Vertical::Center),
            )
            .height(Length::Fixed(28.0))
            .padding([0, 12]),
        );
        content = content.push(
            scrollable(render_nodes(
                &app.file_tree,
                0,
                vec![],
                app.active_file_path.as_deref(),
            ))
            .height(Length::Fill),
        );
    } else {
        let empty_state = column![
            text("No folder open").size(14).color(TEXT_PRIMARY),
            text("Open a workspace to browse files.")
                .size(12)
                .color(TEXT_MUTED),
            button(text("Open Folder").size(12).color(Color::WHITE))
                .padding([7, 12])
                .on_press(Message::OpenFolderClicked)
                .style(|_theme, status| iced::widget::button::Style {
                    background: Some(Background::Color(if status == button::Status::Hovered {
                        Color::from_rgb8(63, 132, 224)
                    } else {
                        Color::from_rgb8(48, 116, 210)
                    })),
                    text_color: Color::WHITE,
                    border: Border {
                        radius: 5.0.into(),
                        ..Border::default()
                    },
                    shadow: Shadow::default(),
                    snap: false,
                }),
        ]
        .spacing(12)
        .align_x(alignment::Horizontal::Center);
        content = content.push(
            container(empty_state)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding([28, 16])
                .center_x(Length::Fill),
        );
    }

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(EXPLORER_BG)),
            text_color: Some(TEXT_PRIMARY),
            border: Border::default(),
            shadow: Shadow::default(),
            snap: false,
        })
        .into()
}

fn header_action(label: &'static str, message: Message) -> iced::widget::Button<'static, Message> {
    button(text(label).size(13).color(TEXT_MUTED))
        .on_press(message)
        .padding([3, 5])
        .style(|_theme, status| iced::widget::button::Style {
            background: (status == button::Status::Hovered)
                .then_some(Background::Color(Color::from_rgb8(46, 46, 50))),
            text_color: TEXT_PRIMARY,
            border: Border {
                radius: 4.0.into(),
                ..Border::default()
            },
            shadow: Shadow::default(),
            snap: false,
        })
}

fn render_nodes<'a>(
    nodes: &'a [FileNode],
    depth: usize,
    path: Vec<usize>,
    active_path: Option<&'a Path>,
) -> Element<'a, Message> {
    let mut col = column![] as iced::widget::Column<'_, Message>;
    for (i, node) in nodes.iter().enumerate() {
        let mut p = path.clone();
        p.push(i);
        col = col.push(render_node(node, depth, p.clone(), active_path));
        if let FileNode::Folder {
            expanded, children, ..
        } = node
        {
            if *expanded {
                col = col.push(render_nodes(children, depth + 1, p, active_path));
            }
        }
    }
    col.into()
}

fn render_node<'a>(
    node: &'a FileNode,
    depth: usize,
    path: Vec<usize>,
    active_path: Option<&'a Path>,
) -> Element<'a, Message> {
    let left_pad = (depth as u16) * 12 + 6;

    match node {
        FileNode::Folder { name, expanded, .. } => {
            let chevron = if *expanded { "⌄" } else { "›" };

            container(
                button(
                    row![
                        text(chevron).size(12).color(TEXT_MUTED),
                        text("▱").size(14).color(Color::from_rgb8(214, 174, 85)),
                        text(name).size(13).color(TEXT_PRIMARY),
                    ]
                    .spacing(7)
                    .align_y(alignment::Vertical::Center),
                )
                .padding([3, 5])
                .width(Length::Fill)
                .on_press(Message::ToggleFolder(path))
                .style(|_theme, status| iced::widget::button::Style {
                    background: match status {
                        button::Status::Hovered => {
                            Some(Background::Color(Color::from_rgb8(42, 42, 45)))
                        }
                        button::Status::Pressed => {
                            Some(Background::Color(Color::from_rgb8(52, 52, 56)))
                        }
                        _ => None,
                    },
                    text_color: TEXT_PRIMARY,
                    border: Border {
                        radius: 4.0.into(),
                        ..Border::default()
                    },
                    shadow: Shadow::default(),
                    snap: false,
                }),
            )
            .padding([0, left_pad])
            .width(Length::Fill)
            .into()
        }

        FileNode::File { name, path } => {
            let icon = file_icon(name);
            let (icon_color, label_color) = file_colors(name);
            let is_active = active_path == Some(path.as_path());

            container(
                button(
                    row![
                        text(icon).size(13).color(icon_color),
                        text(name).size(13).color(if is_active {
                            TEXT_PRIMARY
                        } else {
                            label_color
                        }),
                    ]
                    .spacing(8)
                    .align_y(alignment::Vertical::Center),
                )
                .padding([3, 5])
                .width(Length::Fill)
                .on_press(Message::OpenFile(path.clone()))
                .style(move |_theme, status| iced::widget::button::Style {
                    background: if status == button::Status::Pressed {
                        Some(Background::Color(Color::from_rgb8(58, 58, 62)))
                    } else if is_active {
                        Some(Background::Color(Color::from_rgb8(48, 48, 51)))
                    } else if status == button::Status::Hovered {
                        Some(Background::Color(Color::from_rgb8(42, 42, 45)))
                    } else {
                        None
                    },
                    text_color: TEXT_PRIMARY,
                    border: Border {
                        radius: 4.0.into(),
                        ..Border::default()
                    },
                    shadow: Shadow::default(),
                    snap: false,
                }),
            )
            .padding([0, left_pad + 18])
            .width(Length::Fill)
            .into()
        }
    }
}

fn file_icon(name: &str) -> &'static str {
    match name {
        ".gitignore" | ".gitattributes" | ".gitmodules" => return "◇",
        ".env" | ".env.local" | ".env.production" => return "•",
        "Makefile" | "makefile" | "GNUmakefile" => return "⌘",
        "Dockerfile" => return "▧",
        "LICENSE" | "LICENSE.md" | "LICENSE.txt" => return "§",
        _ => {}
    }

    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "rs" => "◆",
        "html" | "htm" => "<>",
        "css" | "scss" | "sass" | "less" => "#",
        "js" | "mjs" | "cjs" => "JS",
        "ts" => "TS",
        "tsx" | "jsx" => "JS",
        "json" | "jsonc" => "{ }",
        "toml" => "⚙",
        "yaml" | "yml" => "⚙",
        "xml" => "</>",
        "csv" => "▦",
        "sql" => "▤",
        "md" | "mdx" => "M↓",
        "txt" => "·",
        "pdf" => "PDF",
        "sh" | "bash" | "zsh" | "fish" => ">_",
        "py" => "Py",
        "hs" | "lhs" => "λ",
        "go" => "Go",
        "java" => "☕",
        "kt" | "kts" => "K",
        "swift" => "S",
        "c" | "h" => "C",
        "cpp" | "cc" | "cxx" | "hpp" => "C+",
        "cs" => "C#",
        "rb" => "◆",
        "php" => "PHP",
        "lua" => "λ",
        "dart" => "D",
        "lock" => "⌑",
        "cabal" => "◆",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" => "▧",
        "svg" => "◇",
        "ico" | "icns" => "▧",
        "zip" | "tar" | "gz" | "bz2" | "xz" | "7z" | "rar" => "▦",
        _ => "·",
    }
}

fn file_colors(name: &str) -> (Color, Color) {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "rs" => (
            Color::from_rgb8(255, 120, 80),
            Color::from_rgb8(255, 160, 120),
        ),
        "js" | "mjs" | "cjs" => (
            Color::from_rgb8(240, 210, 80),
            Color::from_rgb8(210, 200, 140),
        ),
        "ts" => (
            Color::from_rgb8(80, 140, 220),
            Color::from_rgb8(140, 180, 220),
        ),
        "tsx" | "jsx" => (
            Color::from_rgb8(80, 200, 210),
            Color::from_rgb8(130, 200, 210),
        ),
        "py" => (
            Color::from_rgb8(80, 160, 220),
            Color::from_rgb8(140, 190, 220),
        ),
        "hs" | "lhs" => (
            Color::from_rgb8(160, 100, 220),
            Color::from_rgb8(180, 140, 220),
        ),
        "go" => (
            Color::from_rgb8(100, 200, 220),
            Color::from_rgb8(150, 210, 220),
        ),
        "md" | "mdx" => (
            Color::from_rgb8(100, 180, 120),
            Color::from_rgb8(140, 200, 150),
        ),
        "json" | "toml" | "yaml" | "yml" => (
            Color::from_rgb8(180, 180, 100),
            Color::from_rgb8(190, 190, 140),
        ),
        "html" | "htm" => (
            Color::from_rgb8(220, 100, 80),
            Color::from_rgb8(210, 150, 130),
        ),
        "java" => (
            Color::from_rgb8(232, 150, 90),
            Color::from_rgb8(221, 181, 139),
        ),
        "css" | "scss" | "sass" => (
            Color::from_rgb8(80, 140, 220),
            Color::from_rgb8(130, 170, 220),
        ),
        "sh" | "bash" | "zsh" => (
            Color::from_rgb8(100, 200, 140),
            Color::from_rgb8(140, 200, 160),
        ),
        "lock" => (
            Color::from_rgb8(140, 140, 140),
            Color::from_rgb8(130, 130, 130),
        ),
        "pdf" => (
            Color::from_rgb8(220, 80, 80),
            Color::from_rgb8(200, 130, 130),
        ),
        "png" | "jpg" | "jpeg" | "gif" | "svg" => (
            Color::from_rgb8(180, 120, 220),
            Color::from_rgb8(190, 160, 220),
        ),
        _ => (FILE_COLOR, TEXT_MUTED),
    }
}
