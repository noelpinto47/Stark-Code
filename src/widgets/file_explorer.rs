use iced::{
    Background, Border, Color, Element, Length, Shadow, alignment,
    widget::{button, column, container, mouse_area, row, scrollable, text},
};
use std::path::Path;

use crate::{
    app::message::Message,
    app::state::AppState,
    models::file_tree::FileNode,
    packages::PackageRegistry,
    theme,
    widgets::icons::{self, Icon},
};

const EXPLORER_BG: Color = theme::SURFACE;
const EXPLORER_HEADER_BG: Color = theme::SURFACE;
const TEXT_PRIMARY: Color = theme::TEXT;
const TEXT_MUTED: Color = theme::TEXT_MUTED;
const FILE_COLOR: Color = theme::TEXT_MUTED;

pub fn view(app: &AppState) -> Element<'_, Message> {
    let mut header = row![
        text("EXPLORER").size(11).color(TEXT_MUTED),
        iced::widget::Space::new().width(Length::Fill),
    ]
    .align_y(alignment::Vertical::Center);
    if app.workspace_root.is_some() {
        header = header
            .push(header_action(Icon::FilePlus, Message::NewFile))
            .push(header_action(Icon::Search, Message::OpenFileClicked))
            .push(header_action(Icon::Refresh, Message::RefreshExplorer));
    }

    let heading = container(header)
        .height(Length::Fixed(36.0))
        .padding([0, 12])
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
                    icons::icon(Icon::ChevronDown, TEXT_MUTED, 13.0),
                    icons::icon(Icon::FolderOpen, theme::ACCENT, 15.0),
                    text(root_name).size(12).color(TEXT_PRIMARY),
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
                &app.packages,
            ))
            .height(Length::Fill),
        );
    } else {
        let empty_state = column![
            text("No folder open").size(14).color(TEXT_PRIMARY),
            text("Open a workspace to browse files.")
                .size(12)
                .color(TEXT_MUTED),
            button(
                row![
                    icons::icon(Icon::FolderPlus, theme::BG, 14.0),
                    text("Open Folder").size(12).color(theme::BG),
                ]
                .spacing(6)
                .align_y(alignment::Vertical::Center),
            )
            .padding([7, 12])
            .on_press(Message::OpenFolderClicked)
            .style(|_theme, _status| iced::widget::button::Style {
                background: Some(Background::Color(theme::ACCENT)),
                text_color: theme::BG,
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
                .padding([24, 12])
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

fn header_action(icon_name: Icon, message: Message) -> iced::widget::Button<'static, Message> {
    button(icons::icon(icon_name, TEXT_MUTED, 14.0))
        .on_press(message)
        .padding([4, 5])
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
    packages: &'a PackageRegistry,
) -> Element<'a, Message> {
    let mut col = column![] as iced::widget::Column<'_, Message>;
    for (i, node) in nodes.iter().enumerate() {
        let mut p = path.clone();
        p.push(i);
        col = col.push(render_node(node, depth, p.clone(), active_path, packages));
        if let FileNode::Folder {
            expanded, children, ..
        } = node
        {
            if *expanded {
                col = col.push(render_nodes(children, depth + 1, p, active_path, packages));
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
    packages: &'a PackageRegistry,
) -> Element<'a, Message> {
    let left_pad = (depth as u16) * 12 + 6;

    match node {
        FileNode::Folder {
            name,
            path: folder_path,
            expanded,
            ..
        } => {
            let folder_icon = if *expanded {
                Icon::FolderOpen
            } else {
                Icon::Folder
            };
            let chevron = if *expanded {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            };

            mouse_area(
                container(
                    button(
                        row![
                            icons::icon(chevron, TEXT_MUTED, 13.0),
                            icons::icon(folder_icon, Color::from_rgb8(214, 174, 85), 15.0),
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
                .width(Length::Fill),
            )
            .on_right_press(Message::OpenExplorerContextMenu {
                path: folder_path.clone(),
                is_folder: true,
            })
            .into()
        }

        FileNode::File { name, path } => {
            let icon = packages.file_icon(name);
            let (icon_color, label_color) = file_colors(name);
            let is_active = active_path == Some(path.as_path());

            mouse_area(
                container(
                    button(
                        row![
                            icons::icon(icon, icon_color, 15.0),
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
                .width(Length::Fill),
            )
            .on_right_press(Message::OpenExplorerContextMenu {
                path: path.clone(),
                is_folder: false,
            })
            .into()
        }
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
