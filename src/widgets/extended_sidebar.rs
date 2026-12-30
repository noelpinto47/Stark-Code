use iced::{
    Background, Border, Color, Element, Length, Shadow, alignment,
    widget::{Space, button, column, container, row, scrollable, text, text_input},
};
use std::path::PathBuf;

use crate::{
    app::{message::Message, state::AppState},
    models::file_tree::FileNode,
    theme,
    widgets::file_explorer,
    widgets::sidebar::{SidebarItem, SidebarMessage},
};

const PANEL_BG: Color = theme::SURFACE;
const PANEL_BORDER: Color = Color::from_rgb8(45, 45, 48);
const PANEL_WIDTH: f32 = 184.0;
const PANEL_HEADER_HEIGHT: f32 = 36.0;
const PANEL_HORIZONTAL_PADDING: u16 = 12;

pub fn view(app: &AppState) -> Element<'_, Message> {
    let left_body: Element<'_, Message> = match app.selected_sidebar {
        SidebarItem::Files => file_explorer::view(app),
        SidebarItem::Git => tool_panel(
            "SOURCE CONTROL",
            "Changes",
            "Edit files in this workspace to see source changes here.",
            "Open Folder",
            Message::OpenFolderClicked,
        ),
        SidebarItem::Search => search_panel(app),
        SidebarItem::Debugger => tool_panel(
            "RUN AND DEBUG",
            "Java debugger",
            "Create or open a Java class to prepare a debug session.",
            "New Java File",
            Message::NewJavaFile,
        ),
        SidebarItem::Packages => tool_panel(
            "JAVA PROJECTS",
            "Project explorer",
            "Open a Java workspace to browse its project structure.",
            "Open Folder",
            Message::OpenFolderClicked,
        ),
        SidebarItem::Settings => tool_panel(
            "SETTINGS",
            "Editor preferences",
            "Adjust the editor appearance and workspace preferences.",
            "Open Settings",
            Message::Sidebar(SidebarMessage::Pressed(SidebarItem::Settings)),
        ),
    };

    row![
        container(left_body)
            .width(Length::Fixed(PANEL_WIDTH))
            .height(Length::Fill)
            .style(|_theme| iced::widget::container::Style {
                background: Some(Background::Color(PANEL_BG)),
                text_color: None,
                border: Border::default(),
                shadow: Shadow::default(),
                snap: false,
            }),
        container("").width(1).height(Length::Fill).style(|_theme| {
            iced::widget::container::Style {
                background: Some(Background::Color(PANEL_BORDER)),
                ..Default::default()
            }
        }),
    ]
    .height(Length::Fill)
    .into()
}

fn search_panel(app: &AppState) -> Element<'_, Message> {
    let heading = section_heading("SEARCH");

    let input = text_input("Search file names", &app.search_query)
        .on_input(Message::SearchQueryChanged)
        .size(12)
        .padding([8, 10])
        .style(|_theme, _status| iced::widget::text_input::Style {
            background: Background::Color(theme::BG),
            border: Border {
                width: 1.0,
                radius: 5.0.into(),
                color: Color::from_rgb8(61, 61, 66),
            },
            icon: theme::TEXT_MUTED,
            placeholder: theme::TEXT_MUTED,
            value: theme::TEXT,
            selection: theme::ACCENT,
        });

    let body: Element<'_, Message> = if app.workspace_root.is_none() {
        column![
            text("Choose a workspace to search its files.")
                .size(12)
                .color(theme::TEXT_MUTED),
            action_button("Open Folder", Message::OpenFolderClicked),
        ]
        .spacing(10)
        .into()
    } else if app.search_query.trim().is_empty() {
        text("Search matches file names in this workspace.")
            .size(11)
            .color(theme::TEXT_MUTED)
            .into()
    } else {
        let query = app.search_query.trim().to_lowercase();
        let mut matches = Vec::new();
        collect_matches(&app.file_tree, &query, &mut matches);
        if matches.is_empty() {
            text("No matching files.")
                .size(12)
                .color(theme::TEXT_MUTED)
                .into()
        } else {
            let rows: Vec<Element<'_, Message>> = matches
                .into_iter()
                .map(|(name, path)| {
                    let display_path = app
                        .workspace_root
                        .as_deref()
                        .and_then(|root| path.strip_prefix(root).ok())
                        .unwrap_or(path)
                        .display()
                        .to_string();
                    button(
                        column![
                            text(name).size(12).color(theme::TEXT),
                            text(display_path).size(10).color(theme::TEXT_MUTED),
                        ]
                        .spacing(3),
                    )
                    .width(Length::Fill)
                    .on_press(Message::OpenFile(path.clone()))
                    .padding([6, 10])
                    .style(|_theme, status| iced::widget::button::Style {
                        background: (status == button::Status::Hovered)
                            .then_some(Background::Color(Color::from_rgb8(43, 43, 46))),
                        text_color: theme::TEXT,
                        border: Border {
                            radius: 4.0.into(),
                            ..Border::default()
                        },
                        shadow: Shadow::default(),
                        snap: false,
                    })
                    .into()
                })
                .collect();
            scrollable(column(rows).spacing(2))
                .height(Length::Fill)
                .into()
        }
    };

    column![
        heading,
        container(column![input, body].spacing(10))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([12, PANEL_HORIZONTAL_PADDING]),
    ]
    .into()
}

fn collect_matches<'a>(
    nodes: &'a [FileNode],
    query: &str,
    matches: &mut Vec<(&'a str, &'a PathBuf)>,
) {
    for node in nodes {
        match node {
            FileNode::File { name, path } if name.to_lowercase().contains(query) => {
                matches.push((name, path));
            }
            FileNode::Folder { children, .. } => collect_matches(children, query, matches),
            FileNode::File { .. } => {}
        }
    }
}

fn action_button(label: &'static str, message: Message) -> iced::widget::Button<'static, Message> {
    button(text(label).size(12).color(theme::BG))
        .on_press(message)
        .padding([7, 10])
        .style(|_theme, _status| iced::widget::button::Style {
            background: Some(Background::Color(theme::ACCENT)),
            text_color: theme::BG,
            border: Border {
                radius: 5.0.into(),
                ..Border::default()
            },
            shadow: Shadow::default(),
            snap: false,
        })
}

fn tool_panel<'a>(
    section: &'a str,
    title: &'a str,
    description: &'a str,
    action: &'a str,
    message: Message,
) -> Element<'a, Message> {
    let heading = section_heading(section);

    let action_button = button(text(action).size(12).color(theme::BG))
        .on_press(message)
        .padding([7, 10])
        .style(|_theme, _status| iced::widget::button::Style {
            background: Some(Background::Color(theme::ACCENT)),
            text_color: theme::BG,
            border: Border {
                radius: 5.0.into(),
                ..Border::default()
            },
            shadow: Shadow::default(),
            snap: false,
        });

    let content = column![
        text("STARK CODE").size(10).color(theme::ACCENT),
        text(title).size(16).color(theme::TEXT),
        text(description).size(12).color(theme::TEXT_MUTED),
        action_button,
    ]
    .spacing(10)
    .align_x(alignment::Horizontal::Left);

    column![
        heading,
        container(
            container(content)
                .width(Length::Fill)
                .padding([16, PANEL_HORIZONTAL_PADDING])
                .style(|_theme| iced::widget::container::Style {
                    background: Some(Background::Color(theme::BG)),
                    border: Border {
                        width: 1.0,
                        radius: 8.0.into(),
                        color: Color::from_rgb8(48, 48, 52),
                    },
                    ..Default::default()
                }),
        )
        .width(Length::Fill)
        .padding([0, PANEL_HORIZONTAL_PADDING]),
        Space::new().height(Length::Fill),
    ]
    .into()
}

fn section_heading<'a>(section: &'a str) -> iced::widget::Container<'a, Message> {
    container(
        row![
            text(section).size(11).color(theme::TEXT_MUTED),
            Space::new().width(Length::Fill),
        ]
        .align_y(alignment::Vertical::Center),
    )
    .height(Length::Fixed(PANEL_HEADER_HEIGHT))
    .padding([0, PANEL_HORIZONTAL_PADDING])
}

#[cfg(test)]
mod tests {
    use super::collect_matches;
    use crate::models::file_tree::FileNode;
    use std::path::PathBuf;

    #[test]
    fn file_search_matches_nested_names_without_case_sensitivity() {
        let nodes = vec![FileNode::Folder {
            name: "src".to_string(),
            expanded: false,
            children: vec![
                FileNode::File {
                    name: "Main.java".to_string(),
                    path: PathBuf::from("src/Main.java"),
                },
                FileNode::File {
                    name: "README.md".to_string(),
                    path: PathBuf::from("src/README.md"),
                },
            ],
        }];
        let mut matches = Vec::new();

        collect_matches(&nodes, "main", &mut matches);

        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].0, "Main.java");
    }
}
