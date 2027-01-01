use iced::{
    Background, Color, Element, Length, alignment,
    widget::{Space, button, column, container, row},
};

use crate::{
    theme,
    widgets::icons::{self, Icon},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarItem {
    Files,
    Git,
    Search,
    Debugger,
    Packages,
    Extensions,
    Resources,
    Settings,
}

#[derive(Debug, Clone)]
pub enum SidebarMessage {
    Pressed(SidebarItem),
}

pub fn view(selected: SidebarItem) -> Element<'static, SidebarMessage> {
    let top_icons = column![
        icon_button(Icon::Files, SidebarItem::Files, selected),
        icon_button(Icon::GitBranch, SidebarItem::Git, selected),
        icon_button(Icon::Search, SidebarItem::Search, selected),
        icon_button(Icon::Bug, SidebarItem::Debugger, selected),
        icon_button(Icon::Package, SidebarItem::Packages, selected),
        icon_button(Icon::CodeXml, SidebarItem::Extensions, selected),
        icon_button(Icon::FileTerminal, SidebarItem::Resources, selected),
    ]
    .spacing(4.0)
    .align_x(alignment::Horizontal::Center);

    let bottom_icon = icon_button(Icon::Settings, SidebarItem::Settings, selected);

    row![
        container(
            column![
                Space::new().height(Length::Fixed(10.0)),
                top_icons,
                Space::new().height(Length::Fill),
                bottom_icon,
                Space::new().height(Length::Fixed(10.0)),
            ]
            .width(Length::Fill)
            .align_x(alignment::Horizontal::Center),
        )
        .width(Length::Fixed(48.0))
        .height(Length::Fill)
        .style(sidebar_style),
        container("").width(1).height(Length::Fill).style(|_theme| {
            iced::widget::container::Style {
                background: Some(Background::Color(Color::from_rgb8(45, 45, 48))),
                ..Default::default()
            }
        }),
    ]
    .height(Length::Fill)
    .into()
}

fn icon_button(
    icon_name: Icon,
    item: SidebarItem,
    selected: SidebarItem,
) -> Element<'static, SidebarMessage> {
    let is_selected = item == selected;

    let icon_color = if is_selected {
        theme::ACCENT
    } else {
        theme::TEXT_MUTED
    };
    let button = button(icons::icon(icon_name, icon_color, 18.0))
        .width(Length::Fixed(38.0))
        .height(Length::Fixed(38.0))
        .padding(10.0)
        .style(move |_theme, status| {
            use iced::widget::button;
            use iced::{Background, Border, Color, Shadow};

            let bg = match status {
                button::Status::Hovered => Some(Background::Color(Color::from_rgb8(43, 43, 47))),
                button::Status::Pressed => Some(Background::Color(Color::from_rgb8(54, 54, 59))),
                _ if is_selected => Some(Background::Color(theme::BG)),
                _ => None,
            };

            button::Style {
                background: bg,
                text_color: if is_selected {
                    theme::TEXT
                } else {
                    theme::TEXT_MUTED
                },
                border: Border {
                    radius: 9.0.into(),
                    width: if is_selected { 1.0 } else { 0.0 },
                    color: if is_selected {
                        Color::from_rgb8(61, 61, 66)
                    } else {
                        Color::TRANSPARENT
                    },
                },
                shadow: Shadow::default(),
                snap: false,
            }
        })
        .on_press(SidebarMessage::Pressed(item));

    row![
        container(Space::new())
            .width(Length::Fixed(2.0))
            .height(Length::Fixed(24.0))
            .style(move |_theme| iced::widget::container::Style {
                background: is_selected.then_some(Background::Color(theme::ACCENT)),
                ..Default::default()
            }),
        button,
    ]
    .spacing(3.0)
    .align_y(alignment::Vertical::Center)
    .into()
}

fn sidebar_style(_theme: &iced::Theme) -> iced::widget::container::Style {
    use iced::{Background, Border, Color, Shadow};

    iced::widget::container::Style {
        background: Some(Background::Color(theme::SURFACE)),
        text_color: None,
        border: Border {
            radius: 0.0.into(),
            width: 0.0,
            color: Color::TRANSPARENT,
        },
        shadow: Shadow::default(),
        snap: false,
    }
}
