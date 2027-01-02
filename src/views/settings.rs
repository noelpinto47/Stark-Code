use iced::{
    Background, Border, Color, Element, Length, Shadow, alignment,
    widget::text_input,
    widget::{Space, button, column, container, mouse_area, opaque, row, scrollable, stack, text},
};

use crate::app::{
    message::Message,
    state::{AppState, SettingsSection},
};
use crate::theme;
use crate::widgets::icons::{self, Icon};

const SCRIM_BG: Color = Color::from_rgba8(0, 0, 0, 0.55);
const MODAL_BG: Color = theme::SURFACE;
const CARD_BG: Color = theme::BG;
const BORDER: Color = Color::from_rgb8(45, 45, 48);
const MUTED: Color = theme::TEXT_MUTED;
const INPUT_BG: Color = theme::BG;
const TEXT: Color = theme::TEXT;

pub fn modal<'a>(base: impl Into<Element<'a, Message>>, app: &'a AppState) -> Element<'a, Message> {
    stack![
        base.into(),
        mouse_area(
            container(Space::new())
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_theme| iced::widget::container::Style {
                    background: Some(Background::Color(SCRIM_BG)),
                    text_color: None,
                    border: Border::default(),
                    shadow: Shadow::default(),
                    snap: false,
                })
        )
        .on_press(Message::CloseSettings),
        container(opaque(panel(app)))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
    ]
    .into()
}

fn panel<'a>(app: &'a AppState) -> Element<'a, Message> {
    let header = row![
        column![
            text("Settings").size(23).color(TEXT),
            text("Personalize your editor and workspace.")
                .size(12)
                .color(MUTED),
        ]
        .spacing(4),
        container(
            button(icons::icon(Icon::X, MUTED, 16.0))
                .on_press(Message::CloseSettings)
                .padding([3, 8])
                .style(quiet_button_style)
        )
        .width(Length::Fill)
        .align_x(alignment::Horizontal::Right)
    ]
    .align_y(alignment::Vertical::Center);

    let search = text_input("Search settings", &app.settings_search)
        .on_input(Message::SettingsSearchChanged)
        .size(13)
        .padding([10, 12])
        .style(|_theme, status| iced::widget::text_input::Style {
            background: Background::Color(INPUT_BG),
            border: Border {
                width: 1.0,
                radius: 8.0.into(),
                color: if matches!(status, text_input::Status::Focused { .. }) {
                    theme::ACCENT
                } else {
                    BORDER
                },
            },
            icon: MUTED,
            placeholder: MUTED,
            value: TEXT,
            selection: theme::ACCENT,
        });

    let left_nav = column![
        text("PREFERENCES").size(10).color(MUTED),
        nav_item(
            Icon::Type,
            "Text Editor",
            SettingsSection::TextEditor,
            app.settings_section
        ),
        nav_item(
            Icon::Palette,
            "Appearance",
            SettingsSection::Appearance,
            app.settings_section
        ),
        nav_item(
            Icon::FolderOpen,
            "Workspace",
            SettingsSection::Workspace,
            app.settings_section
        ),
    ]
    .spacing(7);

    container(
        column![
            header,
            search,
            row![
                container(left_nav)
                    .width(Length::Fixed(184.0))
                    .padding([8, 0]),
                container(Space::new())
                    .width(Length::Fixed(1.0))
                    .height(Length::Fill)
                    .style(|_theme| iced::widget::container::Style {
                        background: Some(Background::Color(BORDER)),
                        ..Default::default()
                    }),
                container(section_content(app))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .padding([4, 8]),
            ]
            .spacing(18)
            .height(Length::Fill),
        ]
        .spacing(17),
    )
    .width(Length::Fixed(960.0))
    .height(Length::Fixed(580.0))
    .padding(24)
    .style(|_theme| iced::widget::container::Style {
        background: Some(Background::Color(MODAL_BG)),
        text_color: Some(TEXT),
        border: Border {
            width: 1.0,
            radius: 16.0.into(),
            color: BORDER,
        },
        shadow: Shadow::default(),
        snap: false,
    })
    .into()
}

fn section_content(app: &AppState) -> Element<'static, Message> {
    let (title, subtitle, cards) = match app.settings_section {
        SettingsSection::TextEditor => {
            let mut cards = Vec::new();
            if matches_query(&app.settings_search, "font size", "editor text size") {
                cards.push(preference_card(
                    "Font size",
                    "Adjust the size of text in the editor.",
                    font_size_control(app.editor_font_size),
                ));
            }
            if matches_query(&app.settings_search, "word wrap", "wrap long lines") {
                cards.push(preference_card(
                    "Word wrap",
                    "Wrap long lines to fit within the editor.",
                    toggle_control(app.editor_word_wrap, Message::ToggleEditorWordWrap),
                ));
            }
            (
                "Text Editor",
                "Configure how code is displayed and edited.",
                cards,
            )
        }
        SettingsSection::Appearance => {
            let cards = if matches_query(&app.settings_search, "color theme", "dark interface") {
                {
                    vec![preference_card(
                        "Color theme",
                        "Stark Code currently uses its dark theme.",
                        theme_preview(),
                    )]
                }
            } else {
                Default::default()
            };
            (
                "Appearance",
                "Choose the look and feel of your workspace.",
                cards,
            )
        }
        SettingsSection::Workspace => {
            let cards = if matches_query(&app.settings_search, "workspace folder", "open folder") {
                {
                    let description = app
                        .workspace_root
                        .as_ref()
                        .map(|path| format!("Current folder: {}", path.display()))
                        .unwrap_or_else(|| "No folder is open yet.".to_string());
                    vec![preference_card(
                        "Workspace folder",
                        description,
                        action_control("Open Folder", Message::OpenFolderClicked),
                    )]
                }
            } else {
                Default::default()
            };
            (
                "Workspace",
                "Manage the folder you are currently working in.",
                cards,
            )
        }
    };

    let content: Element<'static, Message> = if cards.is_empty() {
        container(
            column![
                text("No settings match your search.").size(14).color(TEXT),
                text("Try another term or clear the search field.")
                    .size(12)
                    .color(MUTED),
            ]
            .spacing(6)
            .align_x(alignment::Horizontal::Center),
        )
        .width(Length::Fill)
        .height(Length::Fixed(160.0))
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
    } else {
        column(cards).spacing(12).into()
    };

    scrollable(
        column![
            column![
                text(title).size(20).color(TEXT),
                text(subtitle).size(12).color(MUTED),
            ]
            .spacing(6),
            container(content).width(Length::Fill),
        ]
        .spacing(18),
    )
    .height(Length::Fill)
    .into()
}

fn matches_query(query: &str, title: &str, description: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || title.to_lowercase().contains(&query)
        || description.to_lowercase().contains(&query)
}

fn nav_item(
    icon_name: Icon,
    label: &'static str,
    section: SettingsSection,
    selected: SettingsSection,
) -> iced::widget::Button<'static, Message> {
    let active = section == selected;
    button(
        row![
            icons::icon(icon_name, if active { theme::ACCENT } else { MUTED }, 16.0),
            text(label)
                .size(13)
                .color(if active { TEXT } else { MUTED }),
        ]
        .spacing(10)
        .align_y(alignment::Vertical::Center),
    )
    .width(Length::Fill)
    .padding([9, 10])
    .on_press(Message::SelectSettingsSection(section))
    .style(move |_theme, status| iced::widget::button::Style {
        background: (active || status == button::Status::Hovered).then_some(Background::Color(
            if active { theme::BG } else { theme::SURFACE },
        )),
        text_color: TEXT,
        border: Border {
            radius: 7.0.into(),
            ..Border::default()
        },
        shadow: Shadow::default(),
        snap: false,
    })
}

fn preference_card(
    title: &'static str,
    description: impl Into<String>,
    control: Element<'static, Message>,
) -> Element<'static, Message> {
    container(
        row![
            column![
                text(title).size(14).color(TEXT),
                text(description.into())
                    .size(12)
                    .color(MUTED)
                    .wrapping(iced::widget::text::Wrapping::Word),
            ]
            .spacing(5)
            .width(Length::Fill),
            control,
        ]
        .spacing(16)
        .align_y(alignment::Vertical::Center),
    )
    .width(Length::Fill)
    .padding([14, 14])
    .style(|_theme| iced::widget::container::Style {
        background: Some(Background::Color(CARD_BG)),
        text_color: Some(TEXT),
        border: Border {
            width: 1.0,
            radius: 10.0.into(),
            color: BORDER,
        },
        shadow: Shadow::default(),
        snap: false,
    })
    .into()
}

fn font_size_control(size: u16) -> Element<'static, Message> {
    row![
        icon_control_button(Icon::Minus, Message::DecreaseEditorFontSize),
        container(text(format!("{size} px")).size(12).color(TEXT))
            .width(Length::Fixed(60.0))
            .padding([8, 10])
            .center_x(Length::Fill)
            .style(input_style),
        icon_control_button(Icon::Plus, Message::IncreaseEditorFontSize),
    ]
    .spacing(6)
    .align_y(alignment::Vertical::Center)
    .into()
}

fn toggle_control(enabled: bool, message: Message) -> Element<'static, Message> {
    control_button(if enabled { "On" } else { "Off" }, message, enabled).into()
}

fn action_control(label: &'static str, message: Message) -> Element<'static, Message> {
    control_button(label, message, true).into()
}

fn theme_preview() -> Element<'static, Message> {
    row![
        container(Space::new())
            .width(Length::Fixed(14.0))
            .height(Length::Fixed(14.0))
            .style(|_theme| iced::widget::container::Style {
                background: Some(Background::Color(theme::SURFACE)),
                border: Border {
                    width: 1.0,
                    radius: 4.0.into(),
                    color: Color::from_rgb8(61, 61, 66),
                },
                ..Default::default()
            }),
        text("Dark").size(12).color(TEXT),
        container(text("Current").size(10).color(theme::ACCENT))
            .padding([4, 7])
            .style(|_theme| iced::widget::container::Style {
                background: Some(Background::Color(theme::BG)),
                border: Border {
                    radius: 5.0.into(),
                    ..Border::default()
                },
                ..Default::default()
            }),
    ]
    .spacing(8)
    .align_y(alignment::Vertical::Center)
    .into()
}

fn control_button(
    label: &'static str,
    message: Message,
    accent: bool,
) -> iced::widget::Button<'static, Message> {
    button(
        text(label)
            .size(12)
            .color(if accent { theme::BG } else { TEXT }),
    )
    .on_press(message)
    .padding([7, 11])
    .style(move |_theme, status| iced::widget::button::Style {
        background: Some(
            if accent {
                if status == button::Status::Hovered {
                    theme::ACCENT_HOVER
                } else {
                    theme::ACCENT
                }
            } else if status == button::Status::Hovered {
                theme::SURFACE
            } else {
                INPUT_BG
            }
            .into(),
        ),
        text_color: TEXT,
        border: Border {
            width: 1.0,
            radius: 6.0.into(),
            color: if accent { theme::ACCENT } else { BORDER },
        },
        shadow: Shadow::default(),
        snap: false,
    })
}

fn icon_control_button(
    icon_name: Icon,
    message: Message,
) -> iced::widget::Button<'static, Message> {
    button(icons::icon(icon_name, TEXT, 14.0))
        .on_press(message)
        .padding([7, 10])
        .style(|_theme, status| iced::widget::button::Style {
            background: Some(Background::Color(if status == button::Status::Hovered {
                theme::SURFACE
            } else {
                INPUT_BG
            })),
            text_color: TEXT,
            border: Border {
                width: 1.0,
                radius: 6.0.into(),
                color: BORDER,
            },
            shadow: Shadow::default(),
            snap: false,
        })
}

fn input_style(_theme: &iced::Theme) -> iced::widget::container::Style {
    iced::widget::container::Style {
        background: Some(Background::Color(INPUT_BG)),
        text_color: Some(TEXT),
        border: Border {
            width: 1.0,
            radius: 6.0.into(),
            color: BORDER,
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

fn quiet_button_style(_theme: &iced::Theme, status: button::Status) -> iced::widget::button::Style {
    iced::widget::button::Style {
        background: (status == button::Status::Hovered).then_some(Background::Color(theme::BG)),
        text_color: MUTED,
        border: Border {
            width: 0.0,
            radius: 8.0.into(),
            color: Color::TRANSPARENT,
        },
        shadow: Shadow::default(),
        snap: false,
    }
}
