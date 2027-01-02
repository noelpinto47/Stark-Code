use iced::{
    Background, Border, Color, Element, Length, Shadow, alignment,
    widget::{
        Space, button, column, container, mouse_area, opaque, row, scrollable, stack, text,
        text_input,
    },
};
use std::path::PathBuf;

use crate::{
    app::state::ExplorerDialogKind,
    app::{message::Message, state::AppState},
    models::file_tree::FileNode,
    theme,
    widgets::file_explorer,
    widgets::sidebar::{SidebarItem, SidebarMessage},
};

const PANEL_BG: Color = theme::SURFACE;
const PANEL_BORDER: Color = Color::from_rgb8(45, 45, 48);
const RESIZE_HANDLE_WIDTH: f32 = 8.0;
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
            "Debugger",
            "No debugger is configured for this workspace.",
            "Open Folder",
            Message::OpenFolderClicked,
        ),
        SidebarItem::Packages => packages_panel(app),
        SidebarItem::Extensions => extensions_panel(app),
        SidebarItem::Resources => resources_panel(app),
        SidebarItem::Settings => tool_panel(
            "SETTINGS",
            "Editor preferences",
            "Adjust the editor appearance and workspace preferences.",
            "Open Settings",
            Message::Sidebar(SidebarMessage::Pressed(SidebarItem::Settings)),
        ),
    };

    let left_body = mouse_area(
        container(left_body)
            .width(Length::Fixed(app.sidebar_width))
            .height(Length::Fill)
            .style(|_theme| iced::widget::container::Style {
                background: Some(Background::Color(PANEL_BG)),
                text_color: None,
                border: Border::default(),
                shadow: Shadow::default(),
                snap: false,
            }),
    )
    .on_move(|position| Message::ExplorerPointerMoved {
        x: position.x,
        y: position.y,
    });

    let base: Element<'_, Message> = row![
        left_body,
        mouse_area(
            container(
                container(Space::new())
                    .width(Length::Fixed(1.0))
                    .height(Length::Fill)
                    .style(|_theme| iced::widget::container::Style {
                        background: Some(Background::Color(PANEL_BORDER)),
                        ..Default::default()
                    }),
            )
            .width(Length::Fixed(RESIZE_HANDLE_WIDTH))
            .height(Length::Fill)
            .align_x(alignment::Horizontal::Center)
            .style(|_theme| iced::widget::container::Style {
                background: Some(Background::Color(PANEL_BG)),
                ..Default::default()
            }),
        )
        .on_press(Message::SidebarResizeStarted)
        .on_release(Message::LayoutResizeFinished)
        .interaction(iced::mouse::Interaction::ResizingHorizontally),
    ]
    .height(Length::Fill)
    .into();

    if let Some(menu) = &app.explorer_context_menu {
        let menu_width = 164.0;
        let x = menu.x.clamp(0.0, (app.sidebar_width - menu_width).max(0.0)) as u16;
        let y = menu.y.clamp(0.0, (app.window_height - 150.0).max(0.0)) as u16;
        stack![
            base,
            mouse_area(
                container(Space::new())
                    .width(Length::Fill)
                    .height(Length::Fill)
            )
            .on_press(Message::CloseExplorerContextMenu),
            container(opaque(context_menu(menu)))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding([y, x])
        ]
        .into()
    } else {
        base
    }
}

fn context_menu(menu: &crate::app::state::ExplorerContextMenu) -> Element<'_, Message> {
    let actions = if menu.is_folder {
        column![context_action(
            "New File...",
            Message::CreateFileInFolder(menu.path.clone()),
        )]
    } else {
        column![
            context_action("Open", Message::OpenFile(menu.path.clone())),
            context_action("Rename...", Message::RenameExplorerFile(menu.path.clone())),
            context_action("Delete", Message::DeleteExplorerFile(menu.path.clone())),
        ]
    };

    container(actions.spacing(2))
        .width(Length::Fixed(164.0))
        .padding(4)
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(theme::SURFACE)),
            border: Border {
                width: 1.0,
                radius: 5.0.into(),
                color: PANEL_BORDER,
            },
            shadow: Shadow {
                color: Color::from_rgba8(0, 0, 0, 0.35),
                offset: iced::Vector::new(0.0, 3.0),
                blur_radius: 10.0,
            },
            snap: false,
            text_color: Some(theme::TEXT),
        })
        .into()
}

fn context_action(
    label: impl Into<String>,
    message: Message,
) -> iced::widget::Button<'static, Message> {
    button(text(label.into()).size(12).color(theme::TEXT))
        .width(Length::Fill)
        .on_press(message)
        .padding([6, 9])
        .style(|_theme, status| iced::widget::button::Style {
            background: (status == button::Status::Hovered)
                .then_some(Background::Color(Color::from_rgb8(48, 48, 52))),
            text_color: theme::TEXT,
            border: Border {
                radius: 3.0.into(),
                ..Border::default()
            },
            shadow: Shadow::default(),
            snap: false,
        })
}

pub fn confirm_dialog(app: &AppState) -> Element<'_, Message> {
    let Some(dialog) = app.confirm_dialog.as_ref() else {
        return Space::new().into();
    };

    let content = column![
        text(&dialog.title).size(17).color(theme::TEXT),
        text(&dialog.message).size(12).color(theme::TEXT_MUTED),
        row![
            Space::new().width(Length::Fill),
            context_action("Cancel", Message::ConfirmCancel),
            context_action(dialog.confirm_label.clone(), Message::ConfirmAccept),
        ]
        .spacing(6),
    ]
    .spacing(12);

    container(content)
        .width(Length::Fixed(360.0))
        .padding(18)
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(theme::SURFACE)),
            border: Border {
                width: 1.0,
                radius: 8.0.into(),
                color: PANEL_BORDER,
            },
            shadow: Shadow {
                color: Color::from_rgba8(0, 0, 0, 0.35),
                offset: iced::Vector::new(0.0, 4.0),
                blur_radius: 16.0,
            },
            snap: false,
            text_color: Some(theme::TEXT),
        })
        .into()
}

pub fn explorer_dialog(app: &AppState) -> Element<'_, Message> {
    let Some(dialog) = app.explorer_dialog.as_ref() else {
        return Space::new().into();
    };

    let (title, description, submit_label) = match &dialog.kind {
        ExplorerDialogKind::CreateFile { .. } => (
            "Create File",
            "Enter a file name to create in this folder.".to_string(),
            "Create",
        ),
        ExplorerDialogKind::RenameFile { .. } => (
            "Rename File",
            "Enter a new name for this file.".to_string(),
            "Rename",
        ),
        ExplorerDialogKind::DeleteFile { path } => (
            "Delete File",
            if app
                .open_tabs
                .iter()
                .any(|tab| tab.path.as_ref() == Some(path) && tab.dirty)
            {
                format!(
                    "{} has unsaved changes. Delete anyway?",
                    path.file_name().unwrap_or_default().to_string_lossy()
                )
            } else {
                format!(
                    "Delete {}? This cannot be undone.",
                    path.file_name().unwrap_or_default().to_string_lossy()
                )
            },
            "Delete",
        ),
    };

    let mut content = column![
        text(title).size(17).color(theme::TEXT),
        text(description).size(12).color(theme::TEXT_MUTED),
    ]
    .spacing(8);

    if !matches!(&dialog.kind, ExplorerDialogKind::DeleteFile { .. }) {
        content = content.push(
            text_input("File name", &dialog.input)
                .on_input(Message::ExplorerDialogInput)
                .on_submit(Message::ExplorerDialogSubmit)
                .size(13)
                .padding([8, 10])
                .style(|_theme, _status| iced::widget::text_input::Style {
                    background: Background::Color(theme::BG),
                    border: Border {
                        width: 1.0,
                        radius: 5.0.into(),
                        color: PANEL_BORDER,
                    },
                    icon: theme::TEXT_MUTED,
                    placeholder: theme::TEXT_MUTED,
                    value: theme::TEXT,
                    selection: theme::ACCENT,
                }),
        );
    }

    if let Some(error) = &dialog.error {
        content = content.push(text(error).size(11).color(Color::from_rgb8(230, 110, 110)));
    }

    content = content.push(
        row![
            Space::new().width(Length::Fill),
            context_action("Cancel", Message::ExplorerDialogCancel),
            context_action(submit_label, Message::ExplorerDialogSubmit),
        ]
        .spacing(6),
    );

    container(content)
        .width(Length::Fixed(360.0))
        .padding(18)
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(theme::SURFACE)),
            border: Border {
                width: 1.0,
                radius: 8.0.into(),
                color: PANEL_BORDER,
            },
            shadow: Shadow {
                color: Color::from_rgba8(0, 0, 0, 0.35),
                offset: iced::Vector::new(0.0, 4.0),
                blur_radius: 16.0,
            },
            snap: false,
            text_color: Some(theme::TEXT),
        })
        .into()
}

fn packages_panel(app: &AppState) -> Element<'_, Message> {
    let mut package_rows = column![];
    for entry in app.packages.entries() {
        let selected = app.selected_package.as_deref() == Some(entry.package.id());
        let package_id = entry.package.id().to_string();
        let package_enabled = entry.enabled;
        package_rows = package_rows.push(row![
            button(
                column![
                    text(entry.name).size(13).color(theme::TEXT),
                    text(entry.description).size(11).color(theme::TEXT_MUTED),
                ]
                .spacing(3),
            )
            .width(Length::Fill)
            .on_press(Message::SelectPackage(package_id.clone()))
            .padding([8, 9])
            .style(move |_theme, status| iced::widget::button::Style {
                background: Some(Background::Color(if selected {
                    Color::from_rgb8(48, 48, 52)
                } else if status == button::Status::Hovered {
                    Color::from_rgb8(43, 43, 46)
                } else {
                    theme::BG
                })),
                text_color: theme::TEXT,
                border: Border {
                    width: 1.0,
                    radius: 6.0.into(),
                    color: if selected {
                        theme::ACCENT
                    } else {
                        Color::from_rgb8(48, 48, 52)
                    },
                },
                shadow: Shadow::default(),
                snap: false,
            }),
            action_button(
                if package_enabled { "Disable" } else { "Enable" },
                Message::TogglePackage(package_id),
            ),
        ]);
    }

    let details: Element<'_, Message> = app
        .selected_package
        .as_deref()
        .and_then(|selected_id| {
            app.packages
                .entries()
                .iter()
                .find(|entry| entry.package.id() == selected_id)
        })
        .map(|entry| {
            let settings = entry.package.settings();
            let setting_rows = settings.into_iter().fold(column![], |column, setting| {
                column.push(
                    column![
                        text(setting.label).size(10).color(theme::TEXT_MUTED),
                        text(setting.value).size(11).color(theme::TEXT),
                    ]
                    .spacing(3),
                )
            });
            let toolchain_controls: Element<'_, Message> = if entry.package.id() == "java" {
                let active = app.packages.active_toolchain("java");
                let choices = app.packages.detected_toolchains("java").into_iter().fold(
                    column![],
                    |choices, path| {
                        let selected = active.as_deref() == Some(path.as_str());
                        let label = if selected {
                            format!("{path} (active)")
                        } else {
                            path.clone()
                        };
                        choices.push(
                            button(text(label).size(11).color(theme::TEXT))
                                .width(Length::Fill)
                                .padding([6, 8])
                                .on_press(Message::SelectJavaToolchain(path))
                                .style(move |_theme, status| iced::widget::button::Style {
                                    background: Some(Background::Color(if selected {
                                        Color::from_rgb8(48, 48, 52)
                                    } else if status == button::Status::Hovered {
                                        Color::from_rgb8(43, 43, 46)
                                    } else {
                                        theme::BG
                                    })),
                                    text_color: theme::TEXT,
                                    border: Border {
                                        width: 1.0,
                                        radius: 5.0.into(),
                                        color: if selected {
                                            theme::ACCENT
                                        } else {
                                            Color::from_rgb8(48, 48, 52)
                                        },
                                    },
                                    shadow: Shadow::default(),
                                    snap: false,
                                }),
                        )
                    },
                );
                column![
                    text("Select JDK").size(10).color(theme::TEXT_MUTED),
                    choices.spacing(4),
                    action_button("Browse for JDK...", Message::BrowseJavaHome),
                ]
                .spacing(6)
                .into()
            } else {
                column![].into()
            };
            column![
                text("PACKAGE SETTINGS").size(10).color(theme::TEXT_MUTED),
                setting_rows,
                toolchain_controls,
            ]
            .spacing(10)
            .into()
        })
        .unwrap_or_else(|| {
            text("Select a package to view its settings.")
                .size(11)
                .color(theme::TEXT_MUTED)
                .into()
        });

    column![
        section_heading("PACKAGES"),
        container(
            column![
                package_rows.spacing(6),
                container(details)
                    .width(Length::Fill)
                    .padding([10, 9])
                    .style(|_theme| iced::widget::container::Style {
                        background: Some(Background::Color(theme::BG)),
                        border: Border {
                            width: 1.0,
                            radius: 6.0.into(),
                            color: Color::from_rgb8(48, 48, 52),
                        },
                        ..Default::default()
                    }),
            ]
            .spacing(14),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([12, PANEL_HORIZONTAL_PADDING]),
    ]
    .into()
}

fn extensions_panel(app: &AppState) -> Element<'_, Message> {
    let body: Element<'_, Message> = if app.extensions.is_empty() {
        text("No extensions installed")
            .size(12)
            .color(theme::TEXT_MUTED)
            .into()
    } else {
        let entries = app
            .extensions
            .iter()
            .map(|extension| {
                let unavailable = extension.unavailable_reason(&app.packages);
                let color = if unavailable.is_some() {
                    theme::TEXT_MUTED
                } else {
                    theme::TEXT
                };
                let mut content = column![
                    text(&extension.name).size(13).color(color),
                    text(&extension.description)
                        .size(11)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(3);
                if let Some(reason) = unavailable {
                    content = content.push(text(reason).size(10).color(theme::TEXT_MUTED));
                }
                container(content)
                    .width(Length::Fill)
                    .padding([8, 9])
                    .style(|_theme| iced::widget::container::Style {
                        background: Some(Background::Color(theme::BG)),
                        border: Border {
                            width: 1.0,
                            radius: 6.0.into(),
                            color: Color::from_rgb8(48, 48, 52),
                        },
                        ..Default::default()
                    })
                    .into()
            })
            .collect::<Vec<Element<'_, Message>>>();
        column(entries).spacing(6).into()
    };

    column![
        section_heading("EXTENSIONS"),
        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([12, PANEL_HORIZONTAL_PADDING]),
    ]
    .into()
}

fn resources_panel(app: &AppState) -> Element<'_, Message> {
    let total_cpu = app
        .resource_processes
        .iter()
        .map(|process| process.cpu_percent)
        .sum::<f32>();
    let total_memory = app
        .resource_processes
        .iter()
        .map(|process| process.memory_bytes)
        .sum::<u64>();
    let metrics = row![
        resource_metric("CPU", format!("{total_cpu:.1}%")),
        resource_metric("MEMORY", format_memory(total_memory)),
    ]
    .spacing(8);

    let body: Element<'_, Message> = if app.resource_processes.is_empty() {
        column![
            text("Collecting process data...")
                .size(12)
                .color(theme::TEXT_MUTED),
            text("Only Stark Code and its child processes are shown.")
                .size(10)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(6)
        .into()
    } else {
        let rows = app.resource_processes.iter().map(|process| {
            row![
                column![
                    text(&process.name).size(11).color(theme::TEXT),
                    text(format!("PID {}", process.pid))
                        .size(9)
                        .color(theme::TEXT_MUTED),
                ]
                .width(Length::Fill)
                .spacing(2),
                text(format!("{:.1}%", process.cpu_percent))
                    .size(10)
                    .color(theme::TEXT)
                    .width(Length::Fixed(42.0)),
                text(format_memory(process.memory_bytes))
                    .size(10)
                    .color(theme::TEXT)
                    .width(Length::Fixed(54.0)),
            ]
            .spacing(4)
            .align_y(alignment::Vertical::Center)
            .into()
        });
        column![
            row![
                text("PROCESS")
                    .size(9)
                    .color(theme::TEXT_MUTED)
                    .width(Length::Fill),
                text("CPU")
                    .size(9)
                    .color(theme::TEXT_MUTED)
                    .width(Length::Fixed(42.0)),
                text("MEM")
                    .size(9)
                    .color(theme::TEXT_MUTED)
                    .width(Length::Fixed(54.0)),
            ]
            .spacing(4),
            scrollable(column(rows).spacing(8)).height(Length::Fill),
        ]
        .spacing(10)
        .into()
    };

    column![
        section_heading("RESOURCES"),
        container(
            column![
                text("Stark Code process tree").size(12).color(theme::TEXT),
                text("Live CPU and memory usage for the app and its child processes.")
                    .size(10)
                    .color(theme::TEXT_MUTED),
                metrics,
                body,
            ]
            .spacing(12),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding([12, PANEL_HORIZONTAL_PADDING]),
    ]
    .into()
}

fn resource_metric(
    label: &'static str,
    value: String,
) -> iced::widget::Container<'static, Message> {
    container(
        column![
            text(label).size(9).color(theme::TEXT_MUTED),
            text(value).size(14).color(theme::TEXT),
        ]
        .spacing(3),
    )
    .width(Length::Fill)
    .padding([8, 9])
    .style(|_theme| iced::widget::container::Style {
        background: Some(Background::Color(theme::BG)),
        border: Border {
            width: 1.0,
            radius: 5.0.into(),
            color: Color::from_rgb8(48, 48, 52),
        },
        ..Default::default()
    })
}

fn format_memory(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let bytes = bytes as f64;
    if bytes >= GIB {
        format!("{:.1} GiB", bytes / GIB)
    } else if bytes >= MIB {
        format!("{:.0} MiB", bytes / MIB)
    } else {
        format!("{:.0} KiB", bytes / KIB)
    }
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
            path: PathBuf::from("src"),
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
