use iced::{
    Background, Border, Color, Length, Shadow, alignment,
    widget::{Space, button, container, mouse_area, row, scrollable, text, tooltip},
};

use crate::{
    app::{
        message::Message,
        state::{AppState, PanelTab},
    },
    packages::{Diagnostic, DiagnosticPhase},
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
        PanelTab::Problems => problems_view(app),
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

fn problems_view(app: &AppState) -> iced::Element<'_, Message> {
    let problems = &app.problems;
    let errors = problems
        .iter()
        .filter(|diagnostic| diagnostic.severity == "ERROR")
        .count();
    let warnings = problems
        .iter()
        .filter(|diagnostic| diagnostic.severity == "WARNING")
        .count();
    let summary = row![
        text(format!("Errors: {errors}"))
            .size(11)
            .color(Color::from_rgb8(230, 105, 105)),
        text(format!("Warnings: {warnings}"))
            .size(11)
            .color(Color::from_rgb8(220, 178, 95)),
    ]
    .spacing(16);
    if problems.is_empty() {
        return iced::widget::column![
            container(summary).padding([8, 16]),
            empty_state(
                Icon::CircleCheck,
                "No problems detected",
                "Diagnostics for the active file will appear here.",
                Color::from_rgb8(105, 179, 127),
            ),
        ]
        .height(Length::Fill)
        .into();
    }

    let rows = ordered_problems(problems).into_iter().fold(
        iced::widget::Column::new()
            .spacing(7)
            .padding([8, 16])
            .width(Length::Fill)
            .push(summary),
        |rows, diagnostic| {
            let (phase_color, phase_background) = phase_style(diagnostic.phase);
            let path = std::path::PathBuf::from(&diagnostic.file);
            let relative_path = diagnostic_path_label(&path, app.workspace_root.as_deref());
            let full_path = diagnostic.file.clone();
            let location = format!(
                "{}:{}:{}",
                relative_path, diagnostic.line, diagnostic.column
            );
            rows.push(
                row![
                    container(
                        text(phase_label(diagnostic.phase))
                            .size(9)
                            .color(phase_color)
                    )
                    .padding([2, 5])
                    .style(move |_theme| iced::widget::container::Style {
                        background: Some(Background::Color(phase_background)),
                        border: Border {
                            radius: 3.0.into(),
                            ..Border::default()
                        },
                        ..Default::default()
                    }),
                    tooltip(
                        button(text(location).size(11).color(theme::ACCENT))
                            .on_press(Message::JumpToLocation {
                                path,
                                line: diagnostic.line.max(1) as usize,
                                column: diagnostic.column.max(1) as usize,
                            })
                            .padding(0)
                            .style(|_theme, status| iced::widget::button::Style {
                                background: (status == iced::widget::button::Status::Hovered)
                                    .then_some(Background::Color(Color::from_rgb8(48, 48, 54))),
                                text_color: theme::ACCENT,
                                border: Border::default(),
                                shadow: Shadow::default(),
                                snap: false,
                            }),
                        container(text(full_path).size(10).color(TEXT_ACTIVE))
                            .padding(6)
                            .style(|_theme| iced::widget::container::Style {
                                background: Some(Background::Color(PANEL_BG)),
                                border: Border {
                                    width: 1.0,
                                    radius: 3.0.into(),
                                    color: PANEL_BORDER,
                                },
                                ..Default::default()
                            }),
                        tooltip::Position::Top,
                    ),
                    text(format!("{}  {}", diagnostic.severity, diagnostic.message))
                        .size(11)
                        .color(if diagnostic.severity == "ERROR" {
                            Color::from_rgb8(230, 105, 105)
                        } else {
                            TEXT_MUTED
                        }),
                ]
                .spacing(8)
                .align_y(alignment::Vertical::Center)
                .width(Length::Fill),
            )
        },
    );

    container(scrollable(rows))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn ordered_problems(problems: &[Diagnostic]) -> Vec<&Diagnostic> {
    let mut ordered = problems.iter().collect::<Vec<_>>();
    ordered.sort_by_key(|diagnostic| match diagnostic.severity.as_str() {
        "ERROR" => 0,
        "WARNING" => 1,
        _ => 2,
    });
    ordered
}

fn phase_label(phase: DiagnosticPhase) -> &'static str {
    match phase {
        DiagnosticPhase::Syntax => "Syntax",
        DiagnosticPhase::Compile => "Compile",
        DiagnosticPhase::Runtime => "Runtime",
    }
}

fn phase_style(phase: DiagnosticPhase) -> (Color, Color) {
    match phase {
        DiagnosticPhase::Syntax => (Color::from_rgb8(235, 174, 94), Color::from_rgb8(62, 48, 34)),
        DiagnosticPhase::Compile => (
            Color::from_rgb8(132, 181, 232),
            Color::from_rgb8(35, 48, 64),
        ),
        DiagnosticPhase::Runtime => (
            Color::from_rgb8(190, 155, 224),
            Color::from_rgb8(51, 40, 62),
        ),
    }
}

fn diagnostic_path_label(
    path: &std::path::Path,
    workspace_root: Option<&std::path::Path>,
) -> String {
    workspace_root
        .and_then(|root| path.strip_prefix(root).ok())
        .unwrap_or(path)
        .display()
        .to_string()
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

#[cfg(test)]
mod tests {
    use super::{diagnostic_path_label, ordered_problems, phase_label};
    use crate::packages::{Diagnostic, DiagnosticPhase};
    use std::path::Path;

    #[test]
    fn problems_order_errors_before_warnings_and_expose_their_phase_labels() {
        let warning = Diagnostic {
            file: "Main.java".to_string(),
            line: 3,
            column: 5,
            end_line: 3,
            end_column: 10,
            severity: "WARNING".to_string(),
            phase: DiagnosticPhase::Compile,
            message: "Unused variable".to_string(),
        };
        let error = Diagnostic {
            file: "Main.java".to_string(),
            line: 1,
            column: 12,
            end_line: 1,
            end_column: 20,
            severity: "ERROR".to_string(),
            phase: DiagnosticPhase::Syntax,
            message: "Invalid syntax".to_string(),
        };

        let problems = [warning, error];
        let ordered = ordered_problems(&problems);

        assert_eq!(ordered[0].severity, "ERROR");
        assert_eq!(phase_label(ordered[0].phase), "Syntax");
        assert_eq!(ordered[1].severity, "WARNING");
        assert_eq!(phase_label(ordered[1].phase), "Compile");
    }

    #[test]
    fn problem_paths_are_workspace_relative_when_they_are_under_the_root() {
        let root = Path::new("/Users/example/DSA");
        assert_eq!(
            diagnostic_path_label(
                Path::new("/Users/example/DSA/CommonProblems/PaschalTriangle.java"),
                Some(root)
            ),
            "CommonProblems/PaschalTriangle.java"
        );
        assert_eq!(
            diagnostic_path_label(Path::new("/outside/Other.java"), Some(root)),
            "/outside/Other.java"
        );
    }
}
