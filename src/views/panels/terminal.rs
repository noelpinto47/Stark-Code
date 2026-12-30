use iced::{
    Background, Border, Color, Length, Shadow, alignment,
    widget::{Space, button, column, container, row, scrollable, text, text_input},
};
use std::path::Path;

use crate::{app::message::Message, app::state::AppState};

const PANEL_BG: Color = Color::from_rgb8(30, 30, 30);
const TOOLBAR_BG: Color = Color::from_rgb8(32, 32, 34);
const TEXT_COLOR: Color = Color::from_rgb8(207, 207, 212);
const TEXT_MUTED: Color = Color::from_rgb8(137, 137, 144);
const GREEN: Color = Color::from_rgb8(116, 190, 133);

pub fn view(app: &AppState) -> iced::widget::Container<'_, Message> {
    let working_directory = std::env::current_dir()
        .ok()
        .and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "~".to_string());
    let shell_name = std::env::var("SHELL")
        .ok()
        .and_then(|shell| Path::new(&shell).file_name()?.to_str().map(str::to_owned))
        .unwrap_or_else(|| "bash".to_string());
    let status = if app.terminal_pty.is_some() {
        "●  Running"
    } else {
        "○  Starting"
    };

    let toolbar = container(
        row![
            container(text(shell_name).size(11).color(TEXT_COLOR))
                .padding([3, 8])
                .style(|_theme| iced::widget::container::Style {
                    background: Some(Background::Color(Color::from_rgb8(43, 43, 46))),
                    border: Border {
                        radius: 4.0.into(),
                        ..Border::default()
                    },
                    ..Default::default()
                }),
            text(status).size(10).color(if app.terminal_pty.is_some() {
                GREEN
            } else {
                TEXT_MUTED
            }),
            Space::new().width(Length::Fill),
            text(working_directory).size(10).color(TEXT_MUTED),
            clear_button(),
        ]
        .spacing(10)
        .align_y(alignment::Vertical::Center),
    )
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

    let output: iced::Element<'_, Message> = if app.terminal_output.is_empty() {
        container(
            text("Terminal session ready")
                .size(12)
                .color(Color::from_rgb8(114, 114, 121)),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_y(Length::Fill)
        .into()
    } else {
        scrollable(
            text(&app.terminal_output)
                .size(12)
                .font(iced::Font::with_name("Source Code Pro"))
                .color(TEXT_COLOR),
        )
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
    };

    let prompt = row![
        text("❯")
            .size(13)
            .font(iced::Font::with_name("Source Code Pro"))
            .color(GREEN),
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
                placeholder: Color::from_rgb8(98, 98, 104),
                value: TEXT_COLOR,
                selection: Color::from_rgb8(54, 116, 210),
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
