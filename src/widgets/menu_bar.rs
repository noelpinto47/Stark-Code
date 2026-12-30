#[cfg(not(target_os = "macos"))]
use iced::Padding;
use iced::{
    Background, Border, Color, Element, Length, Shadow, alignment,
    widget::{Space, button, column, container, mouse_area, row, text},
};

use crate::{
    app::{message::Message, state::AppState},
    widgets::sidebar::{SidebarItem, SidebarMessage},
};

const TITLEBAR_BG: Color = Color::from_rgb8(24, 24, 26);
const TITLEBAR_BORDER: Color = Color::from_rgb8(43, 43, 45);
const MENU_TEXT: Color = Color::from_rgb8(190, 190, 196);
const DROPDOWN_BG: Color = Color::from_rgb8(32, 32, 34);
const DROPDOWN_BORDER: Color = Color::from_rgb8(54, 54, 57);
const DROPDOWN_TEXT: Color = Color::from_rgb8(218, 218, 222);
const BLUE: Color = Color::from_rgb8(48, 116, 210);

#[cfg(not(target_os = "macos"))]
const CLOSE_COLOR: Color = Color::from_rgb8(255, 95, 87);
#[cfg(not(target_os = "macos"))]
const MINIMIZE_COLOR: Color = Color::from_rgb8(255, 189, 46);
#[cfg(not(target_os = "macos"))]
const MAXIMIZE_COLOR: Color = Color::from_rgb8(40, 200, 64);

// ── Public view ───────────────────────────────────────────────────────────────

pub fn view(app: &AppState) -> Element<'_, Message> {
    let workspace = app
        .workspace_root
        .as_ref()
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Open Folder".to_string());
    let current_file = app
        .open_tabs
        .get(app.active_tab_index)
        .map(|tab| tab.label.as_str())
        .unwrap_or("Stark Code");
    let has_unsaved_changes = app
        .open_tabs
        .get(app.active_tab_index)
        .is_some_and(|tab| tab.dirty);

    let traffic_lights = window_controls();

    let brand = row![
        container(text("S").size(13).color(Color::WHITE))
            .padding([3, 7])
            .style(|_theme| iced::widget::container::Style {
                background: Some(Background::Color(BLUE)),
                border: Border {
                    radius: 5.0.into(),
                    ..Border::default()
                },
                ..Default::default()
            }),
        text("Stark Code")
            .size(13)
            .color(Color::from_rgb8(220, 220, 224)),
    ]
    .spacing(8)
    .align_y(alignment::Vertical::Center);

    let left = row![
        traffic_lights,
        brand,
        menu_button("File", app.show_file_menu),
        button(text(format!("▣  {workspace}  ▾")).size(12).color(MENU_TEXT))
            .width(Length::Fixed(142.0))
            .padding([5, 9])
            .on_press(Message::OpenFolderClicked)
            .style(toolbar_button_style(false)),
        button(text("+ Java").size(12).color(MENU_TEXT))
            .padding([5, 9])
            .on_press(Message::NewJavaFile)
            .style(toolbar_button_style(false)),
    ]
    .spacing(7)
    .align_y(alignment::Vertical::Center);

    let drag_region = mouse_area(
        container(
            text(format!("{workspace} / {current_file}"))
                .size(12)
                .color(Color::from_rgb8(145, 145, 152)),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .on_press(Message::WindowDrag);

    let right = row![
        toolbar_action("Open", Message::OpenFileClicked, false),
        toolbar_action("Save", Message::Save, has_unsaved_changes),
        toolbar_action("Terminal", Message::ToggleTerminal, false),
        button(text("⚙").size(15).color(MENU_TEXT))
            .padding([4, 8])
            .on_press(Message::Sidebar(SidebarMessage::Pressed(
                SidebarItem::Settings
            )))
            .style(toolbar_button_style(false)),
    ]
    .spacing(4)
    .align_y(alignment::Vertical::Center)
    .padding([0, 10]);

    let bar = row![left, drag_region, right].align_y(alignment::Vertical::Center);

    container(bar)
        .width(Length::Fill)
        .height(Length::Fixed(44.0))
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(TITLEBAR_BG)),
            text_color: Some(MENU_TEXT),
            border: Border {
                width: 0.0,
                radius: iced::border::Radius::default().top(15.0),
                color: TITLEBAR_BORDER,
            },
            shadow: Shadow::default(),
            snap: false,
        })
        .into()
}

pub fn file_dropdown() -> Element<'static, Message> {
    let items = column![
        dropdown_button("New File", Message::NewFile),
        dropdown_button("Open File", Message::OpenFileClicked),
        dropdown_button("Open Folder", Message::OpenFolderClicked),
        separator(),
        dropdown_button("Save", Message::Save),
        dropdown_button("Save As", Message::SaveAsClicked),
    ]
    .spacing(2)
    .padding(4);

    container(items)
        .width(Length::Fixed(200.0))
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(DROPDOWN_BG)),
            text_color: Some(DROPDOWN_TEXT),
            border: Border {
                width: 1.0,
                radius: 8.0.into(),
                color: DROPDOWN_BORDER,
            },
            shadow: Shadow::default(),
            snap: false,
        })
        .into()
}

// ── Traffic light ─────────────────────────────────────────────────────────────

#[cfg(not(target_os = "macos"))]
fn window_controls() -> Element<'static, Message> {
    row![
        traffic_light(CLOSE_COLOR, Message::WindowClose),
        traffic_light(MINIMIZE_COLOR, Message::WindowMinimize),
        traffic_light(MAXIMIZE_COLOR, Message::WindowMaximize),
    ]
    .spacing(8)
    .align_y(alignment::Vertical::Center)
    .padding(Padding::from([0u16, 16]))
    .into()
}

#[cfg(target_os = "macos")]
fn window_controls() -> Element<'static, Message> {
    Space::new()
        .width(Length::Fixed(76.0))
        .height(Length::Fixed(44.0))
        .into()
}

#[cfg(not(target_os = "macos"))]
fn traffic_light(color: Color, msg: Message) -> Element<'static, Message> {
    button(Space::new())
        .width(Length::Fixed(12.0))
        .height(Length::Fixed(12.0))
        .on_press(msg)
        .style(move |_theme, status| {
            let fill = match status {
                button::Status::Hovered => tint(color, 0.18),
                button::Status::Pressed => tint(color, -0.12),
                _ => color,
            };
            iced::widget::button::Style {
                background: Some(Background::Color(fill)),
                border: Border {
                    radius: 6.0.into(),
                    width: 0.0,
                    color: Color::TRANSPARENT,
                },
                text_color: Color::TRANSPARENT,
                shadow: Shadow::default(),
                snap: false,
            }
        })
        .into()
}

#[cfg(not(target_os = "macos"))]
fn tint(color: Color, amount: f32) -> Color {
    let mix = |channel: f32| {
        if amount >= 0.0 {
            channel + (1.0 - channel) * amount
        } else {
            channel * (1.0 + amount)
        }
    };
    Color::from_rgb(mix(color.r), mix(color.g), mix(color.b))
}

// ── Menu buttons ──────────────────────────────────────────────────────────────

fn menu_button(label: &str, active: bool) -> iced::widget::Button<'_, Message> {
    button(text(label).size(13).color(MENU_TEXT))
        .on_press(Message::ToggleFileMenu)
        .padding([4u16, 10])
        .style(move |_theme, status| iced::widget::button::Style {
            background: if active || status == button::Status::Hovered {
                Some(Background::Color(Color::from_rgb8(43, 43, 46)))
            } else {
                None
            },
            text_color: MENU_TEXT,
            border: Border {
                width: 0.0,
                radius: 6.0.into(),
                color: Color::TRANSPARENT,
            },
            shadow: Shadow::default(),
            snap: false,
        })
}

fn toolbar_action(
    label: &'static str,
    message: Message,
    emphasized: bool,
) -> iced::widget::Button<'static, Message> {
    button(
        text(label)
            .size(12)
            .color(if emphasized { Color::WHITE } else { MENU_TEXT }),
    )
    .padding([5, 8])
    .on_press(message)
    .style(toolbar_button_style(emphasized))
}

fn toolbar_button_style(
    emphasized: bool,
) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let background = if emphasized {
            Some(Background::Color(BLUE))
        } else if status == button::Status::Hovered {
            Some(Background::Color(Color::from_rgb8(43, 43, 46)))
        } else if status == button::Status::Pressed {
            Some(Background::Color(Color::from_rgb8(53, 53, 56)))
        } else {
            None
        };
        button::Style {
            background,
            text_color: MENU_TEXT,
            border: Border {
                width: 0.0,
                radius: 5.0.into(),
                color: Color::TRANSPARENT,
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

// ── Dropdown helpers ──────────────────────────────────────────────────────────

fn dropdown_button(label: &str, msg: Message) -> iced::widget::Button<'_, Message> {
    button(text(label).size(13).color(DROPDOWN_TEXT))
        .width(Length::Fill)
        .on_press(msg)
        .padding([6u16, 12])
        .style(|_theme, status| iced::widget::button::Style {
            background: (status == button::Status::Hovered)
                .then_some(Background::Color(Color::from_rgb8(48, 48, 52))),
            text_color: DROPDOWN_TEXT,
            border: Border {
                width: 0.0,
                radius: 4.0.into(),
                color: Color::TRANSPARENT,
            },
            shadow: Shadow::default(),
            snap: false,
        })
}

fn separator() -> iced::widget::Container<'static, Message> {
    container(Space::new())
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(DROPDOWN_BORDER)),
            text_color: None,
            border: Border::default(),
            shadow: Shadow::default(),
            snap: false,
        })
}
