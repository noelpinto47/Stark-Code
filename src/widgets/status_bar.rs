use iced::{
    Background, Border, Color, Length, Shadow, alignment,
    widget::{Space, button, container, row, text},
};

use crate::{app::message::Message, app::state::AppState};

const STATUS_BG: Color = Color::from_rgb8(24, 24, 26);
const STATUS_BORDER: Color = Color::from_rgb8(45, 45, 48);
const STATUS_TEXT: Color = Color::from_rgb8(164, 164, 170);
const STATUS_ACCENT: Color = Color::from_rgb8(220, 220, 224);

pub fn view(app: &AppState) -> iced::widget::Container<'_, Message> {
    let branch = app
        .workspace_root
        .as_ref()
        .and_then(|root| root.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "No Folder".to_string());

    let java_status = app
        .active_file_path
        .as_ref()
        .and_then(|path| path.extension())
        .and_then(|extension| extension.to_str())
        .filter(|extension| *extension == "java")
        .map(|_| "Java")
        .unwrap_or("Plain Text");

    let dirty_status = app
        .open_tabs
        .get(app.active_tab_index)
        .filter(|tab| tab.dirty)
        .map(|_| "●")
        .unwrap_or("");

    let left = row![
        item("◈".to_string(), Some(Color::from_rgb8(176, 176, 182))),
        item(format!("⌥  {branch}"), Some(STATUS_ACCENT)),
        item(
            dirty_status.to_string(),
            Some(Color::from_rgb8(220, 180, 80))
        ),
        item("✕ 0".to_string(), Some(Color::from_rgb8(170, 170, 180))),
        item("⚠ 0".to_string(), Some(Color::from_rgb8(170, 170, 180))),
    ]
    .spacing(14)
    .align_y(alignment::Vertical::Center);

    let language_color = if java_status == "Java" {
        Color::from_rgb8(234, 162, 107)
    } else {
        STATUS_TEXT
    };
    let language_label = if java_status == "Java" {
        "☕  Java".to_string()
    } else {
        java_status.to_string()
    };

    let right = row![
        item(language_label, Some(language_color)),
        item(
            app.status_message.clone().unwrap_or_default(),
            Some(STATUS_ACCENT)
        ),
        button(
            text("terminal")
                .size(11)
                .color(Color::from_rgb8(184, 184, 190))
        )
        .on_press(Message::ToggleTerminal)
        .padding([3, 6])
        .style(|_theme, status| iced::widget::button::Style {
            background: (status == iced::widget::button::Status::Hovered)
                .then_some(Background::Color(Color::from_rgb8(42, 42, 45))),
            text_color: Color::from_rgb8(184, 184, 190),
            border: Border {
                width: 0.0,
                radius: 4.0.into(),
                color: Color::TRANSPARENT,
            },
            shadow: Shadow::default(),
            snap: false,
        }),
    ]
    .spacing(12)
    .align_y(alignment::Vertical::Center);

    let content = row![
        left,
        Space::new().width(Length::Fill),
        right,
        Space::new().width(Length::Fixed(4.0)),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .align_y(alignment::Vertical::Center);

    container(content)
        .width(Length::Fill)
        .height(Length::Fixed(26.0))
        .padding([0, 10])
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(STATUS_BG)),
            text_color: Some(STATUS_TEXT),
            border: Border {
                width: 1.0,
                radius: 0.0.into(),
                color: STATUS_BORDER,
            },
            shadow: Shadow::default(),
            snap: false,
        })
}

fn item(label: String, color: Option<Color>) -> iced::widget::Container<'static, Message> {
    container(text(label).size(14).color(color.unwrap_or(STATUS_TEXT)))
        .height(Length::Fixed(26.0))
        .center_y(Length::Fill)
}
