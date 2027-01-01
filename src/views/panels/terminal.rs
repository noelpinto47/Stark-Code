use iced::{
    Background, Border, Color, Length, Shadow, alignment,
    widget::{Space, button, column, container, row, scrollable, text, text_input},
};
use std::path::Path;

use crate::{
    app::message::Message,
    app::state::AppState,
    theme,
    widgets::icons::{self, Icon},
};

const PANEL_BG: Color = theme::SURFACE;
const TOOLBAR_BG: Color = theme::SURFACE;
const TEXT_COLOR: Color = theme::TEXT;
const TEXT_MUTED: Color = theme::TEXT_MUTED;
const GREEN: Color = Color::from_rgb8(116, 190, 133);

pub fn view(app: &AppState) -> iced::widget::Container<'_, Message> {
    let workspace_name = app
        .workspace_root
        .as_ref()
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned());
    let shell_name = std::env::var("SHELL")
        .ok()
        .and_then(|shell| Path::new(&shell).file_name()?.to_str().map(str::to_owned))
        .unwrap_or_else(|| "bash".to_string());
    let (status_label, status_color) = if app.terminal_pty.is_some() {
        ("Running", GREEN)
    } else {
        ("Starting", TEXT_MUTED)
    };

    let mut toolbar_row = row![
        container(
            row![
                icons::icon(Icon::Terminal, TEXT_MUTED, 13.0),
                text(shell_name).size(11).color(TEXT_COLOR),
            ]
            .spacing(6)
            .align_y(alignment::Vertical::Center),
        )
            .padding([3, 8])
            .style(|_theme| iced::widget::container::Style {
                background: Some(Background::Color(Color::from_rgb8(43, 43, 46))),
                border: Border {
                    radius: 4.0.into(),
                    ..Border::default()
                },
                ..Default::default()
            }),
        row![
            icons::icon(Icon::CircleDot, status_color, 12.0),
            text(status_label).size(10).color(status_color),
        ]
        .spacing(4)
        .align_y(alignment::Vertical::Center),
        Space::new().width(Length::Fill),
    ]
    .spacing(10)
    .align_y(alignment::Vertical::Center);

    if let Some(workspace_name) = workspace_name {
        toolbar_row = toolbar_row.push(
            row![
                icons::icon(Icon::FolderOpen, TEXT_MUTED, 13.0),
                text(workspace_name).size(10).color(TEXT_MUTED),
            ]
            .spacing(5)
            .align_y(alignment::Vertical::Center),
        );
    }

    let toolbar = container(toolbar_row.push(clear_button()))
        .width(Length::Fill)
        .height(Length::Fixed(32.0))
        .padding([0, 14])
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(TOOLBAR_BG)),
            border: Border {
                width: 0.0,
                radius: 0.0.into(),
                color: Color::TRANSPARENT,
            },
            ..Default::default()
        });

    let terminal_contents = app.terminal_parser.screen().contents();
    let output: iced::Element<'_, Message> = if terminal_contents.trim().is_empty() {
        container(text("Terminal session ready").size(12).color(TEXT_MUTED))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_y(Length::Fill)
            .into()
    } else {
        scrollable(
            text(terminal_contents)
                .size(12)
                .font(iced::Font::with_name("Source Code Pro"))
                .wrapping(iced::widget::text::Wrapping::None)
                .color(TEXT_COLOR),
        )
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
    };

    let prompt = row![
        icons::icon(Icon::ChevronRight, GREEN, 14.0),
        text_input("Enter a command", &app.terminal_input)
            .on_input(Message::TerminalInputChanged)
            .on_submit(Message::TerminalInputSubmit)
            .size(12)
            .font(iced::Font::with_name("Source Code Pro"))
            .padding([6, 0])
            .style(|_theme, _status| iced::widget::text_input::Style {
                background: Background::Color(Color::TRANSPARENT),
                border: Border::default(),
                icon: Color::TRANSPARENT,
                placeholder: TEXT_MUTED,
                value: TEXT_COLOR,
                selection: theme::ACCENT,
            }),
    ]
    .spacing(9)
    .align_y(alignment::Vertical::Center);

    container(column![
        toolbar,
        container(column![output, prompt].spacing(3))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([7, 14])
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .style(|_theme| iced::widget::container::Style {
        background: Some(Background::Color(PANEL_BG)),
        border: Border::default(),
        shadow: Shadow::default(),
        ..Default::default()
    })
}

fn clear_button() -> iced::widget::Button<'static, Message> {
    button(text("Clear").size(10).color(TEXT_MUTED))
        .on_press(Message::ClearTerminal)
        .padding([5, 8])
        .style(|_theme, status| iced::widget::button::Style {
            background: (status == iced::widget::button::Status::Hovered)
                .then_some(Background::Color(Color::from_rgb8(47, 47, 50))),
            text_color: TEXT_COLOR,
            border: Border {
                radius: 4.0.into(),
                ..Border::default()
            },
            shadow: Shadow::default(),
            snap: false,
        })
}
