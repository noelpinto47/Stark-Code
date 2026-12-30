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
const PANEL_HEADER_BG: Color = Color::from_rgb8(30, 30, 30);
const PANEL_BORDER: Color = Color::from_rgb8(56, 56, 58);
const TEXT_MUTED: Color = Color::from_rgb8(148, 148, 154);
const TEXT_ACTIVE: Color = Color::from_rgb8(220, 220, 224);
const CLOSE_COLOR: Color = Color::from_rgb8(165, 165, 171);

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
    .spacing(20)
    .align_y(alignment::Vertical::Center);

    let header = container(tabs)
        .width(Length::Fill)
        .height(Length::Fixed(34.0))
        .padding([0, 14])
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(PANEL_HEADER_BG)),
            text_color: None,
            border: Border {
                width: 1.0,
                radius: 0.0.into(),
                color: PANEL_BORDER,
            },
            shadow: Shadow::default(),
            snap: false,
        });

    let body = match app.active_panel {
        PanelTab::Terminal => terminal::view(app).into(),
        PanelTab::Problems => empty_state("✓", "No problems detected"),
        PanelTab::Output => empty_state("›_", "Output will appear here"),
        PanelTab::DebugConsole => empty_state("●", "Debug console is idle"),
        PanelTab::Ports => empty_state("⇄", "No forwarded ports"),
    };

    container(iced::widget::column![header, body])
        .width(Length::Fill)
        .height(Length::Fixed(220.0))
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(PANEL_BG)),
            text_color: None,
            border: Border {
                width: 1.0,
                radius: 0.0.into(),
                color: PANEL_BORDER,
            },
            shadow: Shadow::default(),
            snap: false,
        })
}

fn tab<'a>(label: &'a str, tab: PanelTab, active: PanelTab) -> iced::widget::Button<'a, Message> {
    button(container(
        iced::widget::column![
            container(text(label.to_uppercase()).size(11).color(if tab == active {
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
                        .then_some(Background::Color(Color::from_rgb8(48, 116, 210),)),
                    ..Default::default()
                }),
        ]
        .height(Length::Fill),
    ))
    .height(Length::Fixed(34.0))
    .padding([0, 2])
    .on_press(Message::OpenPanel(tab))
    .style(move |_theme, status| iced::widget::button::Style {
        background: (status == iced::widget::button::Status::Hovered)
            .then_some(Background::Color(Color::from_rgb8(39, 39, 41))),
        text_color: if tab == active {
            TEXT_ACTIVE
        } else {
            TEXT_MUTED
        },
        border: Border {
            width: 0.0,
            radius: 0.0.into(),
            color: Color::TRANSPARENT,
        },
        shadow: Shadow::default(),
        snap: false,
    })
}

fn close_button<'a>() -> iced::widget::Button<'a, Message> {
    button(text("✕").size(14).color(CLOSE_COLOR))
        .on_press(Message::ClosePanel)
        .style(|_theme, _status| iced::widget::button::Style {
            background: None,
            text_color: CLOSE_COLOR,
            border: Border {
                width: 0.0,
                radius: 0.0.into(),
                color: Color::TRANSPARENT,
            },
            shadow: Shadow::default(),
            snap: false,
        })
}

fn empty_state<'a>(icon: &'a str, label: &'a str) -> iced::Element<'a, Message> {
    container(
        iced::widget::row![
            text(icon).size(14).color(Color::from_rgb8(104, 170, 123)),
            text(label).size(12).color(TEXT_MUTED),
        ]
        .spacing(8)
        .align_y(alignment::Vertical::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .center_y(Length::Fill)
    .padding([0, 16])
    .into()
}
