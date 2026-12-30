use iced::{
    Background, Border, Color, Length, Shadow, alignment,
    widget::{Space, button, container, row, text},
};

use crate::{
    app::{
        message::Message,
        state::{AppState, PanelTab},
    },
    theme,
    widgets::icons::{self, Icon},
    views::panels::terminal,
};

const PANEL_BG: Color = theme::SURFACE;
const PANEL_HEADER_BG: Color = theme::SURFACE;
const PANEL_BORDER: Color = Color::from_rgb8(50, 50, 53);
const TEXT_MUTED: Color = theme::TEXT_MUTED;
const TEXT_ACTIVE: Color = theme::TEXT;

pub fn view(app: &AppState) -> iced::widget::Container<'_, Message> {
    let tabs = row![
        tab("Problems", PanelTab::Problems, app.active_panel),
        tab("Output", PanelTab::Output, app.active_panel),
        tab("Debug Console", PanelTab::DebugConsole, app.active_panel),
        tab("Terminal", PanelTab::Terminal, app.active_panel),
        tab("Ports", PanelTab::Ports, app.active_panel),
        Space::new().width(Length::Fill),
        close_button(),
    ]
    .spacing(8)
    .align_y(alignment::Vertical::Center);

    let header = container(tabs)
        .width(Length::Fill)
        .height(Length::Fixed(36.0))
        .padding([0, 16])
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(PANEL_HEADER_BG)),
            border: Border {
                width: 0.0,
                radius: 0.0.into(),
                color: Color::TRANSPARENT,
            },
            ..Default::default()
        });

    let body: iced::Element<'_, Message> = match app.active_panel {
        PanelTab::Terminal => terminal::view(app).into(),
        PanelTab::Problems => empty_state(
            Icon::CircleCheck,
            "No problems detected",
            "Diagnostics for the active file will appear here.",
            Color::from_rgb8(105, 179, 127),
        ),
        PanelTab::Output => empty_state(
            Icon::FileText,
            "Output is ready",
            "Build and task output will appear here.",
            theme::ACCENT,
        ),
        PanelTab::DebugConsole => empty_state(
            Icon::Bug,
            "Debug console is idle",
            "Start a debug session to inspect program output.",
            theme::ACCENT,
        ),
        PanelTab::Ports => empty_state(
            Icon::ArrowLeftRight,
            "No forwarded ports",
            "Forwarded workspace ports will be listed here.",
            theme::ACCENT,
        ),
    };

    container(iced::widget::column![header, body])
        .width(Length::Fill)
        .height(Length::Fixed(166.0))
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(PANEL_BG)),
            border: Border {
                width: 1.0,
                radius: iced::border::Radius::default().top(9.0),
                color: PANEL_BORDER,
            },
            ..Default::default()
        })
}

fn tab<'a>(label: &'a str, tab: PanelTab, active: PanelTab) -> iced::widget::Button<'a, Message> {
    let tab_width = match tab {
        PanelTab::Problems => 104.0,
        PanelTab::Output => 88.0,
        PanelTab::DebugConsole => 124.0,
        PanelTab::Terminal => 95.0,
        PanelTab::Ports => 82.0,
    };
    let icon_name = match tab {
        PanelTab::Problems => Icon::CircleCheck,
        PanelTab::Output => Icon::FileText,
        PanelTab::DebugConsole => Icon::Bug,
        PanelTab::Terminal => Icon::Terminal,
        PanelTab::Ports => Icon::ArrowLeftRight,
    };

    button(
        iced::widget::column![
            container(
                row![
                    icons::icon(
                        icon_name,
                        if tab == active {
                            theme::ACCENT
                        } else {
                            TEXT_MUTED
                        },
                        13.0
                    ),
                    text(label).size(11).color(if tab == active {
                        TEXT_ACTIVE
                    } else {
                        TEXT_MUTED
                    }),
                ]
                .spacing(6)
                .align_y(alignment::Vertical::Center),
            )
            .height(Length::Fill)
            .center_y(Length::Fill),
            container(Space::new().width(Length::Fill))
                .height(Length::Fixed(2.0))
                .style(move |_theme| iced::widget::container::Style {
                    background: (tab == active).then_some(Background::Color(theme::ACCENT)),
                    ..Default::default()
                }),
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fixed(tab_width))
    .height(Length::Fixed(36.0))
    .padding([0, 8])
    .on_press(Message::OpenPanel(tab))
    .style(move |_theme, status| iced::widget::button::Style {
        background: (status == iced::widget::button::Status::Hovered)
            .then_some(Background::Color(Color::from_rgb8(39, 39, 42))),
        text_color: if tab == active {
            TEXT_ACTIVE
        } else {
            TEXT_MUTED
        },
        border: Border::default(),
        shadow: Shadow::default(),
        snap: false,
    })
}

fn close_button<'a>() -> iced::widget::Button<'a, Message> {
    button(icons::icon(Icon::X, TEXT_MUTED, 14.0))
        .on_press(Message::ClosePanel)
        .padding([2, 6])
        .style(|_theme, status| iced::widget::button::Style {
            background: (status == iced::widget::button::Status::Hovered)
                .then_some(Background::Color(Color::from_rgb8(47, 47, 50))),
            text_color: TEXT_ACTIVE,
            border: Border {
                radius: 4.0.into(),
                ..Border::default()
            },
            shadow: Shadow::default(),
            snap: false,
        })
}

fn empty_state<'a>(
    icon_name: Icon,
    title: &'a str,
    detail: &'a str,
    icon_color: Color,
) -> iced::Element<'a, Message> {
    container(
        row![
            icons::icon(icon_name, icon_color, 18.0),
            iced::widget::column![
                text(title).size(12).color(TEXT_ACTIVE),
                text(detail).size(11).color(TEXT_MUTED),
            ]
            .spacing(3),
        ]
        .spacing(10)
        .align_y(alignment::Vertical::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([0, 16])
    .style(|_theme| iced::widget::container::Style {
        background: Some(Background::Color(PANEL_BG)),
        ..Default::default()
    })
    .into()
}
