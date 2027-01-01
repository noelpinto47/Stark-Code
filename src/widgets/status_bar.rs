use crate::app::{
    message::Message,
    state::AppState,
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

    let mut left = row![];
    left = left.push(save_state);

    let mut right = row![];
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

fn status_label(label: impl Into<String>) -> iced::widget::Container<'static, Message> {
    container(text(label.into()).size(10).color(STATUS_TEXT))
        .padding([4, 7])
        .height(Length::Fixed(25.0))
        .center_y(Length::Fill)
}

#[cfg(test)]
mod tests {
    use super::active_jdk_label;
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
