use iced::{
    Background, Border, Color, Element, Length, Shadow, alignment,
    widget::{
        Space, button, column, container, mouse_area, opaque, row, scrollable, stack, text,
        text_editor,
    },
};
use iced_highlighter::Highlighter;

use crate::{
    app::message::Message,
    app::state::AppState,
    views::{panels::main_panel, settings},
    widgets::{extended_sidebar, menu_bar, sidebar, status_bar},
};

const CHROME_BG: Color = Color::from_rgb8(24, 24, 26);
const EDITOR_BG: Color = Color::from_rgb8(30, 30, 30);
const TABBAR_BG: Color = Color::from_rgb8(25, 25, 27);
const TAB_ACTIVE_BG: Color = Color::from_rgb8(33, 33, 36);
const TAB_INACTIVE_BG: Color = Color::from_rgb8(25, 25, 27);
const TAB_BORDER_BLUE: Color = Color::from_rgb8(54, 126, 220);
const TEXT_PRIMARY: Color = Color::from_rgb8(224, 224, 229);
const TEXT_MUTED: Color = Color::from_rgb8(143, 143, 151);
const BLUE: Color = Color::from_rgb8(48, 116, 210);

pub fn view(app: &AppState) -> Element<'_, Message> {
    let main_area = if app.sidebar_open {
        row![
            sidebar::view(app.selected_sidebar).map(Message::Sidebar),
            extended_sidebar::view(app),
            main_content(app),
        ]
    } else {
        row![
            sidebar::view(app.selected_sidebar).map(Message::Sidebar),
            main_content(app),
        ]
    };

    let shell = container(column![
        menu_bar::view(app),
        container(main_area)
            .width(Length::Fill)
            .height(Length::Fill),
        status_bar::view(app),
    ])
    .height(Length::Fill)
    .width(Length::Fill)
    .style(|_theme| iced::widget::container::Style {
        background: Some(Background::Color(CHROME_BG)),
        text_color: None,
        border: Border {
            width: 1.0,
            radius: if cfg!(target_os = "macos") {
                0.0.into()
            } else {
                16.0.into()
            },
            color: Color::from_rgb8(51, 51, 55),
        },
        shadow: Shadow::default(),
        snap: false,
    })
    .clip(true);

    let base = container(shell)
        .height(Length::Fill)
        .width(Length::Fill)
        .padding(if cfg!(target_os = "macos") { 0 } else { 5 })
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(Color::TRANSPARENT)),
            text_color: None,
            border: Border::default(),
            shadow: Shadow::default(),
            snap: false,
        });

    if app.show_settings {
        settings::modal(base, app)
    } else if app.show_file_menu {
        stack![
            base,
            mouse_area(
                container(Space::new())
                    .width(Length::Fill)
                    .height(Length::Fill)
            )
            .on_press(Message::ToggleFileMenu),
            container(opaque(menu_bar::file_dropdown()))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding([44, 10])
        ]
        .into()
    } else {
        base.into()
    }
}

fn main_content(app: &AppState) -> iced::widget::Container<'_, Message> {
    let tabs = app
        .open_tabs
        .iter()
        .enumerate()
        .map(|(index, tab)| {
            dynamic_tab(&tab.label, tab.dirty, index, index == app.active_tab_index)
        })
        .collect::<Vec<_>>();

    let tab_strip = row![
        scrollable(row(tabs).spacing(1).height(Length::Fill))
            .direction(iced::widget::scrollable::Direction::Horizontal(
                iced::widget::scrollable::Scrollbar::hidden(),
            ))
            .width(Length::Fill)
            .height(Length::Fill),
        tab_navigation_button(
            "‹",
            app.active_tab_index.saturating_sub(1),
            !app.open_tabs.is_empty(),
        ),
        tab_navigation_button(
            "›",
            (app.active_tab_index + 1).min(app.open_tabs.len().saturating_sub(1)),
            !app.open_tabs.is_empty(),
        ),
        container(Space::new())
            .width(Length::Fixed(1.0))
            .height(Length::Fixed(18.0))
            .style(|_theme| iced::widget::container::Style {
                background: Some(Background::Color(Color::from_rgb8(57, 57, 61))),
                ..Default::default()
            }),
        small_action("+", Message::NewFile),
    ]
    .align_y(alignment::Vertical::Center)
    .spacing(6)
    .padding([0, 10]);

    let tabs = container(tab_strip)
        .width(Length::Fill)
        .height(Length::Fixed(38.0))
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(TABBAR_BG)),
            border: Border {
                width: 0.0,
                radius: 0.0.into(),
                color: Color::TRANSPARENT,
            },
            ..Default::default()
        });

    let breadcrumbs = breadcrumbs(app);
    let editor_area: Element<'_, Message> = if app.open_tabs.is_empty() {
        welcome_editor()
    } else {
        text_editor(&app.editor)
            .placeholder("Start typing...")
            .on_action(Message::EditorEdit)
            .font(iced::Font::with_name("Source Code Pro"))
            .size(app.editor_font_size as f32)
            .wrapping(if app.editor_word_wrap {
                iced::widget::text::Wrapping::Word
            } else {
                iced::widget::text::Wrapping::None
            })
            .height(Length::Fill)
            .highlight_with::<Highlighter>(app.highlight_settings.clone(), |highlight, _theme| {
                highlight.to_format()
            })
            .style(|_theme, _status| iced::widget::text_editor::Style {
                background: Background::Color(EDITOR_BG),
                border: Border::default(),
                placeholder: Color::from_rgb8(100, 100, 106),
                value: Color::from_rgb8(226, 226, 230),
                selection: Color::from_rgb8(49, 100, 165),
            })
            .into()
    };

    let editor = container(editor_area)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(if app.open_tabs.is_empty() {
            iced::Padding::ZERO
        } else {
            iced::Padding::from([8, 12])
        })
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(EDITOR_BG)),
            text_color: None,
            border: Border::default(),
            shadow: Shadow::default(),
            snap: false,
        });

    let content = if app.show_panel {
        column![tabs, breadcrumbs, editor, main_panel::view(app)]
    } else {
        column![tabs, breadcrumbs, editor]
    };

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(EDITOR_BG)),
            text_color: None,
            border: Border::default(),
            shadow: Shadow::default(),
            snap: false,
        })
}

fn breadcrumbs(app: &AppState) -> Element<'_, Message> {
    let root = app
        .workspace_root
        .as_ref()
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Stark Code".to_string());
    let active_tab = app.open_tabs.get(app.active_tab_index);
    let mut crumbs = row![
        text(root).size(12).color(TEXT_MUTED),
        text("›").size(12).color(Color::from_rgb8(93, 93, 100)),
    ]
    .spacing(7)
    .align_y(alignment::Vertical::Center);

    if let Some(path) = active_tab.and_then(|tab| tab.path.as_ref()) {
        if let Some(root) = app.workspace_root.as_ref() {
            if let Some(relative_parent) = path
                .parent()
                .and_then(|parent| parent.strip_prefix(root).ok())
            {
                for component in relative_parent.components() {
                    crumbs = crumbs
                        .push(
                            text(component.as_os_str().to_string_lossy().into_owned())
                                .size(12)
                                .color(TEXT_MUTED),
                        )
                        .push(text("›").size(12).color(Color::from_rgb8(93, 93, 100)));
                }
            }
        }
    }

    let filename = active_tab
        .map(|tab| tab.label.as_str())
        .unwrap_or("Welcome");
    let java_file = filename.ends_with(".java");
    let file_crumb = row![
        text(if java_file { "☕" } else { tab_icon(filename) })
            .size(12)
            .color(tab_icon_color(filename)),
        text(filename).size(12).color(TEXT_PRIMARY),
    ]
    .spacing(6)
    .align_y(alignment::Vertical::Center);
    crumbs = crumbs.push(file_crumb);

    let symbol = if java_file {
        "›  Java source"
    } else if active_tab.is_some() {
        "›  Document"
    } else {
        "Java  •  Source highlighting"
    };

    container(row![
        crumbs,
        Space::new().width(Length::Fill),
        text(symbol).size(11).color(Color::from_rgb8(121, 121, 128)),
        Space::new().width(Length::Fixed(10.0)),
    ])
    .width(Length::Fill)
    .height(Length::Fixed(30.0))
    .padding([0, 16])
    .style(|_theme| iced::widget::container::Style {
        background: Some(Background::Color(EDITOR_BG)),
        border: Border {
            width: 0.0,
            radius: 0.0.into(),
            color: Color::TRANSPARENT,
        },
        ..Default::default()
    })
    .into()
}

fn welcome_editor() -> Element<'static, Message> {
    let actions = row![
        welcome_action("New Java File", Message::NewJavaFile, true),
        welcome_action("Open File", Message::OpenFileClicked, false),
        welcome_action("Open Folder", Message::OpenFolderClicked, false),
    ]
    .spacing(10)
    .align_y(alignment::Vertical::Center);

    let quick_start = container(
        column![
            text("QUICK START")
                .size(10)
                .color(Color::from_rgb8(130, 130, 138)),
            row![
                quick_start_item("☕", "Java", "Create a class and get coding"),
                quick_start_item("⌘", "Open a workspace", "Browse and edit project files"),
            ]
            .spacing(26),
        ]
        .spacing(14),
    )
    .padding([16, 18])
    .style(|_theme| iced::widget::container::Style {
        background: Some(Background::Color(Color::from_rgb8(34, 34, 37))),
        border: Border {
            width: 1.0,
            radius: 9.0.into(),
            color: Color::from_rgb8(49, 49, 53),
        },
        ..Default::default()
    });

    let content = column![
        container(text("S").size(22).color(Color::WHITE))
            .padding([8, 15])
            .style(|_theme| iced::widget::container::Style {
                background: Some(Background::Color(BLUE)),
                border: Border {
                    radius: 12.0.into(),
                    ..Border::default()
                },
                ..Default::default()
            }),
        text("Welcome to Stark Code")
            .size(24)
            .color(Color::from_rgb8(231, 231, 235)),
        text("A focused workspace for building your next idea.")
            .size(13)
            .color(TEXT_MUTED),
        actions,
        quick_start,
    ]
    .spacing(16)
    .align_x(alignment::Horizontal::Center);

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
}

fn quick_start_item<'a>(
    icon: &'a str,
    title: &'a str,
    description: &'a str,
) -> Element<'a, Message> {
    row![
        text(icon).size(16).color(Color::from_rgb8(225, 160, 101)),
        column![
            text(title).size(12).color(TEXT_PRIMARY),
            text(description).size(11).color(TEXT_MUTED),
        ]
        .spacing(4),
    ]
    .spacing(10)
    .align_y(alignment::Vertical::Center)
    .into()
}

fn welcome_action(
    label: &'static str,
    message: Message,
    emphasized: bool,
) -> iced::widget::Button<'static, Message> {
    button(text(label).size(12).color(if emphasized {
        Color::WHITE
    } else {
        TEXT_PRIMARY
    }))
    .on_press(message)
    .padding([8, 12])
    .style(move |_theme, status| iced::widget::button::Style {
        background: if emphasized {
            Some(Background::Color(if status == button::Status::Hovered {
                Color::from_rgb8(63, 132, 224)
            } else {
                BLUE
            }))
        } else {
            (status == button::Status::Hovered)
                .then_some(Background::Color(Color::from_rgb8(47, 47, 51)))
        },
        text_color: TEXT_PRIMARY,
        border: Border {
            width: 1.0,
            radius: 5.0.into(),
            color: if emphasized {
                BLUE
            } else {
                Color::from_rgb8(62, 62, 66)
            },
        },
        shadow: Shadow::default(),
        snap: false,
    })
}

fn tab_navigation_button(
    label: &'static str,
    index: usize,
    enabled: bool,
) -> iced::widget::Button<'static, Message> {
    button(text(label).size(17).color(if enabled {
        Color::from_rgb8(179, 179, 185)
    } else {
        Color::from_rgb8(90, 90, 96)
    }))
    .on_press(Message::SwitchTab(index))
    .padding([3, 7])
    .style(|_theme, status| iced::widget::button::Style {
        background: (status == button::Status::Hovered)
            .then_some(Background::Color(Color::from_rgb8(43, 43, 46))),
        text_color: TEXT_PRIMARY,
        border: Border {
            radius: 4.0.into(),
            ..Border::default()
        },
        shadow: Shadow::default(),
        snap: false,
    })
}

fn small_action(label: &'static str, message: Message) -> iced::widget::Button<'static, Message> {
    button(text(label).size(17).color(Color::from_rgb8(185, 185, 192)))
        .on_press(message)
        .padding([3, 7])
        .style(|_theme, status| iced::widget::button::Style {
            background: (status == button::Status::Hovered)
                .then_some(Background::Color(Color::from_rgb8(43, 43, 46))),
            text_color: TEXT_PRIMARY,
            border: Border {
                radius: 4.0.into(),
                ..Border::default()
            },
            shadow: Shadow::default(),
            snap: false,
        })
}

fn dynamic_tab<'a>(
    title: &'a str,
    dirty: bool,
    index: usize,
    active: bool,
) -> Element<'a, Message> {
    let select = button(
        row![
            text(tab_icon(title)).size(12).color(tab_icon_color(title)),
            text(format!("{title}{}", if dirty { " •" } else { "" }))
                .size(12)
                .color(if active { TEXT_PRIMARY } else { TEXT_MUTED }),
        ]
        .spacing(8)
        .align_y(alignment::Vertical::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .on_press(Message::SwitchTab(index))
    .padding([0, 8])
    .style(|_theme, status| iced::widget::button::Style {
        background: (status == button::Status::Hovered)
            .then_some(Background::Color(Color::from_rgb8(43, 43, 46))),
        text_color: TEXT_PRIMARY,
        border: Border::default(),
        shadow: Shadow::default(),
        snap: false,
    });

    let close = button(text("×").size(15).color(Color::from_rgb8(142, 142, 149)))
        .on_press(Message::CloseTab(index))
        .padding([2, 6])
        .style(|_theme, status| iced::widget::button::Style {
            background: (status == button::Status::Hovered)
                .then_some(Background::Color(Color::from_rgb8(63, 63, 67))),
            text_color: TEXT_PRIMARY,
            border: Border {
                radius: 4.0.into(),
                ..Border::default()
            },
            shadow: Shadow::default(),
            snap: false,
        });

    container(
        row![select, close]
            .spacing(2)
            .align_y(alignment::Vertical::Center),
    )
    .width(Length::Fixed(176.0))
    .height(Length::Fixed(31.0))
    .padding([0, 4])
    .style(move |_theme| iced::widget::container::Style {
        background: Some(Background::Color(if active {
            TAB_ACTIVE_BG
        } else {
            TAB_INACTIVE_BG
        })),
        border: Border {
            width: if active { 1.0 } else { 0.0 },
            radius: 5.0.into(),
            color: if active {
                TAB_BORDER_BLUE
            } else {
                Color::TRANSPARENT
            },
        },
        ..Default::default()
    })
    .into()
}

fn tab_icon(title: &str) -> &'static str {
    match title
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "java" => "☕",
        "rs" => "◆",
        "html" | "htm" => "<>",
        "css" => "#",
        "js" => "JS",
        "json" => "{}",
        _ => "·",
    }
}

fn tab_icon_color(title: &str) -> Color {
    match title
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "java" => Color::from_rgb8(235, 153, 94),
        "rs" => Color::from_rgb8(218, 112, 78),
        "html" | "htm" => Color::from_rgb8(224, 105, 76),
        "css" => Color::from_rgb8(84, 150, 222),
        "js" => Color::from_rgb8(221, 193, 91),
        "json" => Color::from_rgb8(208, 178, 89),
        _ => Color::from_rgb8(152, 152, 160),
    }
}
