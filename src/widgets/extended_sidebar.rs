use iced::widget::{column, container, row, text};
use iced::{Background, Border, Color, Element, Length, Shadow};

use crate::{
    app::message::Message, app::state::AppState, widgets::file_explorer,
    widgets::sidebar::SidebarItem,
};

const PANEL_BG: Color = Color::from_rgb8(27, 27, 29);
const PANEL_BORDER: Color = Color::from_rgb8(45, 45, 48);

pub fn view(app: &AppState) -> Element<'_, Message> {
    let left_body: Element<'_, Message> = match app.selected_sidebar {
        SidebarItem::Files => file_explorer::view(app),
        _ => {
            let title = match app.selected_sidebar {
                SidebarItem::Files => "Files",
                SidebarItem::Git => "Git",
                SidebarItem::Search => "Search",
                SidebarItem::Debugger => "Debugger",
                SidebarItem::Packages => "Packages",
                SidebarItem::Settings => "Settings",
            };

            column![text(title).size(18), text("").size(14),]
                .spacing(8)
                .into()
        }
    };

    row![
        container(left_body)
            .width(Length::Fixed(224.0))
            .height(Length::Fill)
            .style(|_theme| iced::widget::container::Style {
                background: Some(Background::Color(PANEL_BG)),
                text_color: None,
                border: Border::default(),
                shadow: Shadow::default(),
                snap: false,
            }),
        container("").width(1).height(Length::Fill).style(|_theme| {
            iced::widget::container::Style {
                background: Some(Background::Color(PANEL_BORDER)),
                ..Default::default()
            }
        }),
    ]
    .height(Length::Fill)
    .into()
}
