use iced::{
    Background, Border, Color, Length, Shadow, alignment,
    widget::{Space, button, container, row, text},
};
use std::path::Path;

use crate::app::{
    message::Message,
    state::{AppState, PanelTab},
};
use crate::highlight::language_from_path;
use crate::theme;
use crate::widgets::icons::{self, Icon};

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
    let active_tab = app.open_tabs.get(app.active_tab_index);
    let language = active_tab
        .and_then(|tab| {
            let path = tab
                .path
                .as_deref()
                .unwrap_or_else(|| Path::new(&tab.label));
            language_from_path(path)
        })
        .unwrap_or("Plain Text");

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

    let left = row![
        status_button(
            Icon::FolderOpen,
            branch,
            Some(STATUS_ACCENT),
            Message::OpenFolderClicked,
        ),
        save_state,
        status_button(
            Icon::CircleX,
            "0",
            Some(Color::from_rgb8(205, 132, 132)),
            Message::OpenPanel(PanelTab::Problems),
        ),
        status_button(
            Icon::Triangle,
            "0",
            Some(STATUS_TEXT),
            Message::OpenPanel(PanelTab::Problems),
        ),
    ]
    .spacing(5)
    .align_y(alignment::Vertical::Center);

    let language_color = if language == "Java" {
        Color::from_rgb8(235, 159, 102)
    } else {
        STATUS_TEXT
    };
    let right = row![
        status_label_with_icon(Icon::FileCode, language, language_color),
        status_label("Spaces: 4"),
        status_label("UTF-8"),
        status_label("LF"),
        status_button(
            Icon::Terminal,
            "Terminal",
            Some(STATUS_TEXT),
            Message::ToggleTerminal,
        ),
    ]
    .spacing(5)
    .align_y(alignment::Vertical::Center);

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

fn status_label(label: impl Into<String>) -> iced::widget::Container<'static, Message> {
    container(text(label.into()).size(10).color(STATUS_TEXT))
        .padding([4, 7])
        .height(Length::Fixed(25.0))
        .center_y(Length::Fill)
}

fn status_label_with_icon(
    icon_name: Icon,
    label: impl Into<String>,
    color: Color,
) -> iced::widget::Container<'static, Message> {
    container(
        row![
            icons::icon(icon_name, color, 12.0),
            text(label.into()).size(10).color(color),
        ]
        .spacing(4)
        .align_y(alignment::Vertical::Center),
    )
        .padding([4, 7])
        .height(Length::Fixed(25.0))
        .center_y(Length::Fill)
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
