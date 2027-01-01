use crate::app::{
    message::Message,
    state::{AppState, PanelTab},
};
use crate::theme;
use crate::widgets::icons::{self, Icon};
use iced::{
    Background, Border, Color, Length, Shadow, alignment,
    widget::{Space, button, container, row, text},
};

const STATUS_BG: Color = theme::SURFACE;
const STATUS_BORDER: Color = Color::from_rgb8(45, 45, 48);
const STATUS_TEXT: Color = theme::TEXT_MUTED;
const STATUS_ACCENT: Color = theme::TEXT;

pub fn view(app: &AppState) -> iced::widget::Container<'_, Message> {
    let branch = app
        .workspace_root
        .as_ref()
        .and_then(|root| root.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "No Folder".to_string());
    let is_dirty = app
        .open_tabs
        .get(app.active_tab_index)
        .is_some_and(|tab| tab.dirty);
    let save_state: iced::Element<'_, Message> = if is_dirty {
        status_button(
            Icon::CircleDot,
            "Modified",
            Some(theme::ACCENT),
            Message::Save,
        )
        .into()
    } else {
        status_label("").into()
    };

    let (error_count, warning_count) = diagnostic_counts(app);
    let mut left = row![
        status_button(
            Icon::FolderOpen,
            branch,
            Some(STATUS_ACCENT),
            Message::OpenFolderClicked,
        ),
        save_state,
    ]
    .spacing(5)
    .align_y(alignment::Vertical::Center);
    if active_java_file(app) && error_count == 0 && warning_count == 0 {
        left = left.push(status_button(
            Icon::CircleCheck,
            "",
            Some(Color::from_rgb8(105, 179, 127)),
            Message::OpenPanel(PanelTab::Problems),
        ));
    }
    let left = left
        .push(status_button(
            Icon::CircleX,
            error_count.to_string(),
            Some(Color::from_rgb8(205, 132, 132)),
            Message::OpenPanel(PanelTab::Problems),
        ))
        .push(status_button(
            Icon::Triangle,
            warning_count.to_string(),
            Some(STATUS_TEXT),
            Message::OpenPanel(PanelTab::Problems),
        ));

    let right = row![
        status_label("Spaces: 4"),
        status_label("UTF-8"),
        status_label("LF"),
    ]
    .spacing(5)
    .align_y(alignment::Vertical::Center);
    let mut right = right;
    if let Some(label) = active_jdk_label(app) {
        right = right.push(status_button(
            Icon::CodeXml,
            label,
            Some(STATUS_TEXT),
            Message::OpenPackageSettings("java".to_string()),
        ));
    }
    let right = right.push(status_button(
        Icon::Terminal,
        "Terminal",
        Some(STATUS_TEXT),
        Message::ToggleTerminal,
    ));

    let content = row![
        left,
        Space::new().width(Length::Fill),
        status_label(app.status_message.clone().unwrap_or_default()),
        Space::new().width(Length::Fill),
        right,
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .align_y(alignment::Vertical::Center);

    container(content)
        .width(Length::Fill)
        .height(Length::Fixed(27.0))
        .padding([0, 10])
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(STATUS_BG)),
            text_color: Some(STATUS_TEXT),
            border: Border {
                width: 1.0,
                radius: iced::border::Radius::default().bottom(15.0),
                color: STATUS_BORDER,
            },
            shadow: Shadow::default(),
            snap: false,
        })
}

fn active_jdk_label(app: &AppState) -> Option<String> {
    let active_tab = app.open_tabs.get(app.active_tab_index)?;
    let path = active_tab
        .path
        .as_deref()
        .unwrap_or_else(|| std::path::Path::new(&active_tab.label));
    let is_java_file = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("java"));
    if !is_java_file {
        return None;
    }

    app.packages
        .active_jdk_version("java")
        .map(|version| format!("JDK {version}"))
}

fn diagnostic_counts(app: &AppState) -> (usize, usize) {
    app.problems
        .iter()
        .fold((0, 0), |(errors, warnings), diagnostic| {
            if diagnostic.severity.eq_ignore_ascii_case("error") {
                (errors + 1, warnings)
            } else if diagnostic
                .severity
                .to_ascii_lowercase()
                .ends_with("warning")
            {
                (errors, warnings + 1)
            } else {
                (errors, warnings)
            }
        })
}

fn active_java_file(app: &AppState) -> bool {
    app.packages.is_enabled("java")
        && app.open_tabs.get(app.active_tab_index).is_some_and(|tab| {
            tab.path
                .as_deref()
                .unwrap_or_else(|| std::path::Path::new(&tab.label))
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("java"))
        })
}

fn status_label(label: impl Into<String>) -> iced::widget::Container<'static, Message> {
    container(text(label.into()).size(10).color(STATUS_TEXT))
        .padding([4, 7])
        .height(Length::Fixed(25.0))
        .center_y(Length::Fill)
}

#[cfg(test)]
mod tests {
    use super::{active_java_file, active_jdk_label, diagnostic_counts};
    use crate::packages::Diagnostic;
    use crate::{app::state::AppState, models::open_tab::OpenTab};
    use std::path::PathBuf;

    #[test]
    fn jdk_status_label_only_appears_for_an_active_java_tab() {
        let mut app = AppState::default();
        assert_eq!(active_jdk_label(&app), None);

        app.active_file_path = Some(PathBuf::from("Main.java"));
        let mut tab = OpenTab::new(PathBuf::from("Main.java"));
        tab.set_content(String::new());
        app.open_tabs.push(tab);
        let expected = app
            .packages
            .active_jdk_version("java")
            .map(|version| format!("JDK {version}"));
        assert_eq!(active_jdk_label(&app), expected);

        app.packages.set_enabled("java", false);
        assert_eq!(active_jdk_label(&app), None);

        app.packages.set_enabled("java", true);
        app.open_tabs[0].path = Some(PathBuf::from("notes.txt"));
        app.open_tabs[0].label = "notes.txt".to_string();
        assert_eq!(active_jdk_label(&app), None);
    }

    #[test]
    fn jdk_status_label_supports_an_unsaved_java_tab() {
        let mut app = AppState::default();
        let mut tab = OpenTab::untitled(1);
        tab.label = "Main.java".to_string();
        app.open_tabs.push(tab);

        assert_eq!(
            active_jdk_label(&app),
            app.packages
                .active_jdk_version("java")
                .map(|version| format!("JDK {version}"))
        );
    }

    #[test]
    fn status_counts_live_errors_and_warnings_for_java() {
        let mut app = AppState::default();
        app.open_tabs.push(OpenTab::untitled(1));
        app.open_tabs[0].label = "Main.java".to_string();

        assert!(active_java_file(&app));
        assert_eq!(diagnostic_counts(&app), (0, 0));

        app.problems = vec![
            Diagnostic {
                file: "Main.java".to_string(),
                line: 1,
                column: 1,
                severity: "ERROR".to_string(),
                message: "undeclared".to_string(),
            },
            Diagnostic {
                file: "Main.java".to_string(),
                line: 2,
                column: 1,
                severity: "MANDATORY_WARNING".to_string(),
                message: "unused".to_string(),
            },
        ];
        assert_eq!(diagnostic_counts(&app), (1, 1));
    }
}

fn status_button(
    icon_name: Icon,
    label: impl Into<String>,
    color: Option<Color>,
    message: Message,
) -> iced::widget::Button<'static, Message> {
    button(
        row![
            icons::icon(icon_name, color.unwrap_or(STATUS_TEXT), 12.0),
            text(label.into())
                .size(10)
                .color(color.unwrap_or(STATUS_TEXT)),
        ]
        .spacing(4)
        .align_y(alignment::Vertical::Center),
    )
    .on_press(message)
    .padding([4, 7])
    .style(|_theme, status| iced::widget::button::Style {
        background: (status == iced::widget::button::Status::Hovered)
            .then_some(Background::Color(Color::from_rgb8(44, 44, 47))),
        text_color: STATUS_ACCENT,
        border: Border {
            radius: 3.0.into(),
            ..Border::default()
        },
        shadow: Shadow::default(),
        snap: false,
    })
}
