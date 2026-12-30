use iced::{
    Background, Border, Color, Length, Shadow, alignment,
    widget::{Space, button, container, row, text},
};

use crate::{
    app::{
        message::Message,
        state::{AppState, PanelTab},
    },
    views::panels::terminal,
};

const PANEL_BG: Color = Color::from_rgb8(30, 30, 30);
const PANEL_HEADER_BG: Color = Color::from_rgb8(29, 29, 31);
const PANEL_BORDER: Color = Color::from_rgb8(50, 50, 53);
const TEXT_MUTED: Color = Color::from_rgb8(148, 148, 154);
const TEXT_ACTIVE: Color = Color::from_rgb8(224, 224, 229);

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
            "✓",
            "No problems detected",
            "Diagnostics for the active file will appear here.",
            Color::from_rgb8(105, 179, 127),
        ),
        PanelTab::Output => empty_state(
            "›_",
            "Output is ready",
            "Build and task output will appear here.",
            Color::from_rgb8(114, 161, 218),
        ),
        PanelTab::DebugConsole => empty_state(
            "●",
            "Debug console is idle",
            "Start a debug session to inspect program output.",
            Color::from_rgb8(180, 151, 213),
        ),
        PanelTab::Ports => empty_state(
            "⇄",
            "No forwarded ports",
            "Forwarded workspace ports will be listed here.",
            Color::from_rgb8(114, 161, 218),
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
        PanelTab::Problems => 82.0,
        PanelTab::Output => 68.0,
        PanelTab::DebugConsole => 102.0,
        PanelTab::Terminal => 76.0,
        PanelTab::Ports => 60.0,
    };

    button(
        iced::widget::column![
            container(text(label).size(11).color(if tab == active {
                TEXT_ACTIVE
            } else {
                TEXT_MUTED
            }))
            .height(Length::Fill)
            .center_y(Length::Fill),
            container(Space::new().width(Length::Fill))
                .height(Length::Fixed(2.0))
                .style(move |_theme| iced::widget::container::Style {
                    background: (tab == active)
                        .then_some(Background::Color(Color::from_rgb8(65, 135, 223))),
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
    button(text("×").size(17).color(TEXT_MUTED))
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
    icon: &'a str,
    title: &'a str,
    detail: &'a str,
    icon_color: Color,
) -> iced::Element<'a, Message> {
    container(
        row![
            text(icon).size(14).color(icon_color),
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
