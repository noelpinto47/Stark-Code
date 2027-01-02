use iced::{
    Background, Border, Color, Length, Shadow, alignment,
    widget::{Space, button, container, mouse_area, row, scrollable, text},
};

use crate::{
    app::{
        message::Message,
        state::{AppState, PanelTab},
    },
    packages::Diagnostic,
    theme,
    views::panels::{logic_graph, terminal},
    widgets::icons::{self, Icon},
};

const PANEL_BG: Color = theme::SURFACE;
const PANEL_HEADER_BG: Color = theme::SURFACE;
const PANEL_BORDER: Color = Color::from_rgb8(50, 50, 53);
const TEXT_MUTED: Color = theme::TEXT_MUTED;
const TEXT_ACTIVE: Color = theme::TEXT;

pub fn view(app: &AppState) -> iced::widget::Container<'_, Message> {
    let mut tabs = row![
        tab("Problems", PanelTab::Problems, app.active_panel),
        tab("Output", PanelTab::Output, app.active_panel),
        tab("Debug Console", PanelTab::DebugConsole, app.active_panel),
        tab("Terminal", PanelTab::Terminal, app.active_panel),
        tab("Logic Graph", PanelTab::LogicGraph, app.active_panel),
        Space::new().width(Length::Fill),
    ]
    .spacing(8)
    .align_y(alignment::Vertical::Center);
    if app.active_panel == PanelTab::Terminal {
        tabs = tabs.push(open_terminal_folder_button());
    }
    let tabs = tabs.push(close_button());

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
        PanelTab::LogicGraph => logic_graph::view(app),
        PanelTab::Problems => problems_view(&app.problems),
        PanelTab::Output => output_view(&app.output),
        PanelTab::DebugConsole => empty_state(
            Icon::Bug,
            "Debug console is idle",
            "Start a debug session to inspect program output.",
            theme::ACCENT,
        ),
    };

    let resize_handle = mouse_area(
        container(
            container(Space::new())
                .width(Length::Fixed(36.0))
                .height(Length::Fixed(2.0))
                .style(|_theme| iced::widget::container::Style {
                    background: Some(Background::Color(PANEL_BORDER)),
                    ..Default::default()
                }),
        )
        .width(Length::Fill)
        .height(Length::Fixed(8.0))
        .align_x(alignment::Horizontal::Center)
        .align_y(alignment::Vertical::Center)
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(PANEL_BG)),
            ..Default::default()
        }),
    )
    .on_press(Message::PanelResizeStarted)
    .on_release(Message::LayoutResizeFinished)
    .interaction(iced::mouse::Interaction::ResizingVertically);

    container(iced::widget::column![resize_handle, header, body])
        .width(Length::Fill)
        .height(Length::Fixed(app.panel_height))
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

fn output_view(output: &[u8]) -> iced::Element<'_, Message> {
    if output.is_empty() {
        return empty_state(
            Icon::FileText,
            "Output is ready",
            "Run a program to see its output here.",
            theme::ACCENT,
        );
    }

    container(
        scrollable(
            text(String::from_utf8_lossy(output).into_owned())
                .size(12)
                .font(iced::Font::with_name("Source Code Pro"))
                .wrapping(iced::widget::text::Wrapping::None)
                .color(TEXT_ACTIVE),
        )
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([8, 16])
    .into()
}

fn problems_view(problems: &[Diagnostic]) -> iced::Element<'_, Message> {
    if problems.is_empty() {
        return empty_state(
            Icon::CircleCheck,
            "No problems detected",
            "Diagnostics for the active file will appear here.",
            Color::from_rgb8(105, 179, 127),
        );
    }

    let rows = problems.iter().fold(
        iced::widget::Column::new().spacing(5).padding([8, 16]),
        |rows, diagnostic| {
            rows.push(
                text(format!(
                    "{}:{}:{}  {}  {}",
                    diagnostic.file,
                    diagnostic.line,
                    diagnostic.column,
                    diagnostic.severity,
                    diagnostic.message
                ))
                .size(11)
                .color(if diagnostic.severity == "ERROR" {
                    Color::from_rgb8(230, 105, 105)
                } else {
                    TEXT_MUTED
                }),
            )
        },
    );

    container(scrollable(rows))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn tab<'a>(label: &'a str, tab: PanelTab, active: PanelTab) -> iced::widget::Button<'a, Message> {
    let tab_width = match tab {
        PanelTab::Problems => 104.0,
        PanelTab::Output => 88.0,
        PanelTab::DebugConsole => 124.0,
        PanelTab::Terminal => 95.0,
        PanelTab::LogicGraph => 118.0,
    };
    let icon_name = match tab {
        PanelTab::Problems => Icon::CircleCheck,
        PanelTab::Output => Icon::FileText,
        PanelTab::DebugConsole => Icon::Bug,
        PanelTab::Terminal => Icon::Terminal,
        PanelTab::LogicGraph => Icon::GitBranch,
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

fn open_terminal_folder_button<'a>() -> iced::widget::Button<'a, Message> {
    button(
        row![
            icons::icon(Icon::FolderOpen, TEXT_MUTED, 13.0),
            text("Open in IDE").size(10).color(TEXT_MUTED),
        ]
        .spacing(5)
        .align_y(alignment::Vertical::Center),
    )
    .on_press(Message::OpenTerminalFolder)
    .padding([3, 8])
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
