use iced::{
    Background, Border, Color, Element, Length, Shadow,
    widget::{Space, button, column, container, mouse_area, opaque, row, stack, text, text_editor},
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
const TABBAR_BG: Color = Color::from_rgb8(24, 24, 26);
const TAB_ACTIVE_BG: Color = Color::from_rgb8(32, 32, 34);
const TAB_INACTIVE_BG: Color = Color::from_rgb8(24, 24, 26);
const TAB_BORDER_BLUE: Color = Color::from_rgb8(48, 116, 210);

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

    let base = container(column![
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
        border: Border::default(),
        shadow: Shadow::default(),
        snap: false,
    });

    if app.show_settings {
        settings::modal(base)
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
    let tabs = container(
        row(app
            .open_tabs
            .iter()
            .enumerate()
            .map(|(i, tab)| {
                let is_active = i == app.active_tab_index;
                dynamic_tab(&tab.label, tab.dirty, i, is_active)
            })
            .collect::<Vec<_>>())
        .spacing(2)
        .padding([4, 8]),
    )
    .width(Length::Fill)
    .height(Length::Fixed(38.0))
    .style(|_theme| iced::widget::container::Style {
        background: Some(Background::Color(TABBAR_BG)),
        text_color: None,
        border: Border::default(),
        shadow: Shadow::default(),
        snap: false,
    });

    let editor = container(
        text_editor(&app.editor)
            .placeholder("Start typing...")
            .on_action(Message::EditorEdit)
            .height(Length::Fill)
            // ── Syntax highlighting ──────────────────────────────────────────
            .highlight_with::<Highlighter>(app.highlight_settings.clone(), |highlight, _theme| {
                highlight.to_format()
            })
            // ────────────────────────────────────────────────────────────────
            .style(|_theme, _status| iced::widget::text_editor::Style {
                background: Background::Color(EDITOR_BG),
                border: Border {
                    width: 0.0,
                    radius: 0.0.into(),
                    color: Color::TRANSPARENT,
                },
                placeholder: Color::from_rgb8(100, 100, 100),
                value: Color::from_rgb8(255, 255, 255),
                selection: Color::from_rgb8(0, 120, 215),
            }),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(|_theme| iced::widget::container::Style {
        background: Some(Background::Color(EDITOR_BG)),
        text_color: None,
        border: Border::default(),
        shadow: Shadow::default(),
        snap: false,
    });

    let content = if app.show_panel {
        iced::widget::column![tabs, editor, main_panel::view(app),]
    } else {
        iced::widget::column![tabs, editor,]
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

fn dynamic_tab<'a>(
    title: &'a str,
    dirty: bool,
    index: usize,
    active: bool,
) -> Element<'a, Message> {
    container(
        row![
            button(
                row![
                    text(tab_icon(title)).size(13).color(tab_icon_color(title)),
                    text(format!("{title}{}", if dirty { "  ●" } else { "" }))
                        .size(13)
                        .color(if active {
                            Color::from_rgb8(226, 226, 230)
                        } else {
                            Color::from_rgb8(160, 160, 166)
                        }),
                ]
                .spacing(8)
                .align_y(iced::alignment::Vertical::Center),
            )
            .padding([0, 7])
            .on_press(Message::SwitchTab(index))
            .style(|_theme, status| iced::widget::button::Style {
                background: (status == iced::widget::button::Status::Hovered)
                    .then_some(Background::Color(Color::from_rgb8(40, 40, 42))),
                text_color: Color::WHITE,
                border: Border::default(),
                shadow: Shadow::default(),
                snap: false,
            }),
            button(text("×").size(15).color(Color::from_rgb8(130, 130, 136)))
                .padding([0, 5])
                .on_press(Message::CloseTab(index))
                .style(|_theme, status| iced::widget::button::Style {
                    background: (status == iced::widget::button::Status::Hovered)
                        .then_some(Background::Color(Color::from_rgb8(55, 55, 58))),
                    text_color: Color::from_rgb8(150, 150, 156),
                    border: Border {
                        radius: 4.0.into(),
                        ..Border::default()
                    },
                    shadow: Shadow::default(),
                    snap: false,
                }),
        ]
        .spacing(3)
        .align_y(iced::alignment::Vertical::Center),
    )
    .padding([0, 5])
    .height(Length::Fixed(30.0))
    .style(move |_theme| iced::widget::container::Style {
        background: Some(Background::Color(if active {
            TAB_ACTIVE_BG
        } else {
            TAB_INACTIVE_BG
        })),
        border: Border {
            width: if active { 1.0 } else { 0.0 },
            radius: 4.0.into(),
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
        "html" | "htm" => "◇",
        "css" => "▧",
        "js" => "◆",
        "json" => "{}",
        _ => "○",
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
        "java" => Color::from_rgb8(235, 143, 85),
        "rs" => Color::from_rgb8(218, 112, 78),
        "html" | "htm" => Color::from_rgb8(224, 105, 76),
        "css" => Color::from_rgb8(84, 150, 222),
        "js" => Color::from_rgb8(221, 193, 91),
        "json" => Color::from_rgb8(208, 178, 89),
        _ => Color::from_rgb8(152, 152, 160),
    }
}
