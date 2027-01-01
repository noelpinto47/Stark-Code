use iced::{
    Background, Border, Color, Element, Length, Shadow, alignment,
    widget::{
        Space, button, column, container, mouse_area, opaque, row, scrollable, stack, text,
        text_editor,
    },
};
use iced_highlighter::Highlighter;

use crate::{
    app::message::Message,
    app::state::AppState,
    theme,
    views::{panels::main_panel, settings},
    widgets::icons::{self, Icon},
    widgets::{extended_sidebar, menu_bar, sidebar, status_bar},
};

const CHROME_BG: Color = theme::SURFACE;
const EDITOR_BG: Color = theme::BG;
const TABBAR_BG: Color = theme::SURFACE;
const TAB_ACTIVE_BG: Color = theme::SURFACE;
const TAB_INACTIVE_BG: Color = theme::BG;
const TAB_BORDER_ACCENT: Color = theme::ACCENT;
const TEXT_PRIMARY: Color = theme::TEXT;
const TEXT_MUTED: Color = theme::TEXT_MUTED;

pub fn view(app: &AppState) -> Element<'_, Message> {
    let main_area = if app.sidebar_open {
        row![
            sidebar::view(app.selected_sidebar).map(Message::Sidebar),
            extended_sidebar::view(app),
            main_content(app),
        ]
    } else {
        row![
            sidebar::view(app.selected_sidebar).map(Message::Sidebar),
            main_content(app),
        ]
    };

    let shell = container(column![
        menu_bar::view(app),
        container(main_area)
            .width(Length::Fill)
            .height(Length::Fill),
        status_bar::view(app),
    ])
    .height(Length::Fill)
    .width(Length::Fill)
    .style(|_theme| iced::widget::container::Style {
        background: Some(Background::Color(CHROME_BG)),
        text_color: None,
        border: Border {
            width: 1.0,
            radius: if cfg!(target_os = "macos") {
                0.0.into()
            } else {
                16.0.into()
            },
            color: Color::from_rgb8(51, 51, 55),
        },
        shadow: Shadow::default(),
        snap: false,
    })
    .clip(true);

    let base = container(shell)
        .height(Length::Fill)
        .width(Length::Fill)
        .padding(if cfg!(target_os = "macos") { 0 } else { 5 })
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(Color::TRANSPARENT)),
            text_color: None,
            border: Border::default(),
            shadow: Shadow::default(),
            snap: false,
        });

    if app.show_settings {
        settings::modal(base, app)
    } else if app.show_file_menu {
        stack![
            base,
            mouse_area(
                container(Space::new())
                    .width(Length::Fill)
                    .height(Length::Fill)
            )
            .on_press(Message::ToggleFileMenu),
            container(opaque(menu_bar::file_dropdown()))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding([44, 10])
        ]
        .into()
    } else if app.show_new_file_menu {
        stack![
            base,
            mouse_area(
                container(Space::new())
                    .width(Length::Fill)
                    .height(Length::Fill)
            )
            .on_press(Message::ToggleNewFileMenu),
            container(opaque(menu_bar::new_file_dropdown(app)))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding([44, 175])
        ]
        .into()
    } else {
        base.into()
    }
}

fn main_content(app: &AppState) -> iced::widget::Container<'_, Message> {
    let tabs = app
        .open_tabs
        .iter()
        .enumerate()
        .map(|(index, tab)| {
            dynamic_tab(
                &tab.label,
                app.packages.file_icon(&tab.label),
                tab.dirty,
                index,
                index == app.active_tab_index,
            )
        })
        .collect::<Vec<_>>();

    let tab_strip = row![
        scrollable(row(tabs).spacing(1).height(Length::Fill))
            .direction(iced::widget::scrollable::Direction::Horizontal(
                iced::widget::scrollable::Scrollbar::hidden(),
            ))
            .width(Length::Fill)
            .height(Length::Fill),
        tab_navigation_button(
            Icon::ChevronLeft,
            app.active_tab_index.saturating_sub(1),
            !app.open_tabs.is_empty(),
        ),
        tab_navigation_button(
            Icon::ChevronRight,
            (app.active_tab_index + 1).min(app.open_tabs.len().saturating_sub(1)),
            !app.open_tabs.is_empty(),
        ),
        container(Space::new())
            .width(Length::Fixed(1.0))
            .height(Length::Fixed(18.0))
            .style(|_theme| iced::widget::container::Style {
                background: Some(Background::Color(Color::from_rgb8(57, 57, 61))),
                ..Default::default()
            }),
        small_action(Icon::FilePlus, Message::NewFile),
    ]
    .align_y(alignment::Vertical::Center)
    .spacing(6)
    .padding([0, 10]);

    let tabs = container(tab_strip)
        .width(Length::Fill)
        .height(Length::Fixed(38.0))
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(TABBAR_BG)),
            border: Border {
                width: 0.0,
                radius: 0.0.into(),
                color: Color::TRANSPARENT,
            },
            ..Default::default()
        });

    let breadcrumbs = breadcrumbs(app);
    let editor_area: Element<'_, Message> = if app.open_tabs.is_empty() {
        welcome_editor(app)
    } else {
            row![
                line_number_gutter(app),
                text_editor(&app.editor)
                    .placeholder("Start typing...")
                    .on_action(Message::EditorEdit)
                    .font(iced::Font::with_name("Source Code Pro"))
                    .size(app.editor_font_size as f32)
                    .line_height(1.3)
                    .wrapping(if app.editor_word_wrap {
                        iced::widget::text::Wrapping::Word
                    } else {
                        iced::widget::text::Wrapping::None
                    })
                    .height(Length::Fill)
                    .highlight_with::<Highlighter>(
                        app.highlight_settings.clone(),
                        |highlight, _theme| highlight.to_format(),
                    )
                    .style(|_theme, _status| iced::widget::text_editor::Style {
                        background: Background::Color(EDITOR_BG),
                        border: Border::default(),
                        placeholder: TEXT_MUTED,
                        value: TEXT_PRIMARY,
                        selection: theme::ACCENT,
                    }),
            ]
            .height(Length::Fill)
            .into()
    };

    let editor = container(editor_area)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(if app.open_tabs.is_empty() {
            iced::Padding::ZERO
        } else {
            iced::Padding::from([8, 12])
        })
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(EDITOR_BG)),
            text_color: None,
            border: Border::default(),
            shadow: Shadow::default(),
            snap: false,
        });

    let content = if app.show_panel {
        column![tabs, breadcrumbs, editor, main_panel::view(app)]
    } else {
        column![tabs, breadcrumbs, editor]
    };

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(EDITOR_BG)),
            text_color: None,
            border: Border::default(),
            shadow: Shadow::default(),
            snap: false,
        })
}

fn line_number_gutter(app: &AppState) -> Element<'_, Message> {
    let font_size = app.editor_font_size as f32;
    let line_height = font_size * 1.3;
    let rows = line_number_labels(&app.editor)
        .into_iter()
        .map(|line| {
            container(
                text(line)
                    .font(iced::Font::with_name("Source Code Pro"))
                    .size(font_size)
                    .color(TEXT_MUTED),
            )
            .width(Length::Fill)
            .height(Length::Fixed(line_height))
            .padding([0, 8])
            .align_y(alignment::Vertical::Center)
            .align_x(alignment::Horizontal::Right)
            .into()
        })
        .collect::<Vec<Element<'_, Message>>>();

    container(
        scrollable(column(rows).spacing(0))
            .direction(iced::widget::scrollable::Direction::Vertical(
                iced::widget::scrollable::Scrollbar::hidden(),
            ))
            .height(Length::Fill),
    )
    .width(Length::Fixed(48.0))
    .height(Length::Fill)
    .padding([8, 0])
    .style(|_theme| iced::widget::container::Style {
        background: Some(Background::Color(EDITOR_BG)),
        ..Default::default()
    })
    .into()
}

fn line_number_labels(content: &text_editor::Content) -> Vec<String> {
    (1..=content.line_count())
        .map(|line| line.to_string())
        .collect()
}

fn breadcrumbs(app: &AppState) -> Element<'_, Message> {
    let root = app
        .workspace_root
        .as_ref()
        .and_then(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Stark Code".to_string());
    let active_tab = app.open_tabs.get(app.active_tab_index);
    let mut crumbs = row![
        text(root).size(12).color(TEXT_MUTED),
        icons::icon(Icon::ChevronRight, TEXT_MUTED, 13.0),
    ]
    .spacing(7)
    .align_y(alignment::Vertical::Center);

    if let Some(path) = active_tab.and_then(|tab| tab.path.as_ref()) {
        if let Some(root) = app.workspace_root.as_ref() {
            if let Some(relative_parent) = path
                .parent()
                .and_then(|parent| parent.strip_prefix(root).ok())
            {
                for component in relative_parent.components() {
                    crumbs = crumbs
                        .push(
                            text(component.as_os_str().to_string_lossy().into_owned())
                                .size(12)
                                .color(TEXT_MUTED),
                        )
                        .push(icons::icon(Icon::ChevronRight, TEXT_MUTED, 13.0));
                }
            }
        }
    }

    let filename = active_tab
        .map(|tab| tab.label.as_str())
        .unwrap_or("Welcome");
    let file_crumb = row![
        icons::icon(
            app.packages.file_icon(filename),
            tab_icon_color(filename),
            14.0
        ),
        text(filename).size(12).color(TEXT_PRIMARY),
    ]
    .spacing(6)
    .align_y(alignment::Vertical::Center);
    crumbs = crumbs.push(file_crumb);

    container(crumbs)
    .width(Length::Fill)
    .height(Length::Fixed(30.0))
    .padding([0, 16])
    .style(|_theme| iced::widget::container::Style {
        background: Some(Background::Color(EDITOR_BG)),
        border: Border {
            width: 0.0,
            radius: 0.0.into(),
            color: Color::TRANSPARENT,
        },
        ..Default::default()
    })
    .into()
}

#[cfg(test)]
mod line_number_tests {
    use super::line_number_labels;
    use iced::widget::text_editor::{Action, Content, Edit};

    #[test]
    fn line_numbers_follow_inserted_and_removed_lines() {
        let mut content = Content::with_text("first\nsecond");
        assert_eq!(line_number_labels(&content), ["1", "2"]);

        content.perform(Action::Edit(Edit::Enter));
        assert_eq!(line_number_labels(&content), ["1", "2", "3"]);

        content.perform(Action::Edit(Edit::Backspace));
        assert_eq!(line_number_labels(&content), ["1", "2"]);
    }
}

fn welcome_editor(app: &AppState) -> Element<'_, Message> {
    let mut actions = row![];
    let mut emphasized = true;
    for entry in app.packages.enabled_entries() {
        actions = actions.push(welcome_action(
            format!("New {} File", entry.name),
            Message::NewPackageFile(entry.package.id().to_string()),
            emphasized,
        ));
        emphasized = false;
    }
    actions = actions
        .push(welcome_action(
            "Plain Text File",
            Message::NewFile,
            emphasized,
        ))
        .push(welcome_action(
            "Open File",
            Message::OpenFileClicked,
            false,
        ))
        .push(welcome_action(
            "Open Folder",
            Message::OpenFolderClicked,
            false,
        ));

    let mut quick_start_items = column![quick_start_item(
        Icon::FolderOpen,
        "Open a workspace".to_string(),
        "Browse and edit project files".to_string(),
        Message::OpenFolderClicked,
    ),];
    quick_start_items = quick_start_items.push(quick_start_item(
        Icon::File,
        "Create a plain text file".to_string(),
        "Start with an empty file".to_string(),
        Message::NewFile,
    ));
    for entry in app.packages.enabled_entries() {
        quick_start_items = quick_start_items.push(quick_start_item(
            entry.package.file_icon(),
            format!("Create a {} file", entry.name),
            entry.description.to_string(),
            Message::NewPackageFile(entry.package.id().to_string()),
        ));
    }
    let quick_start = container(
        column![
            text("QUICK START").size(10).color(TEXT_MUTED),
            quick_start_items.spacing(12),
        ]
        .spacing(14),
    )
    .padding([16, 18])
    .style(|_theme| iced::widget::container::Style {
        background: Some(Background::Color(theme::SURFACE)),
        border: Border {
            width: 1.0,
            radius: 9.0.into(),
            color: Color::from_rgb8(49, 49, 53),
        },
        ..Default::default()
    });

    let content = column![
        container(text("S").size(22).color(theme::BG))
            .padding([8, 15])
            .style(|_theme| iced::widget::container::Style {
                background: Some(Background::Color(theme::ACCENT)),
                border: Border {
                    radius: 12.0.into(),
                    ..Border::default()
                },
                ..Default::default()
            }),
        text("Welcome to Stark Code").size(24).color(TEXT_PRIMARY),
        text("A focused workspace for writing and exploring code.")
            .size(13)
            .color(TEXT_MUTED),
        actions,
        quick_start,
    ]
    .spacing(16)
    .align_x(alignment::Horizontal::Center);

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
}

fn quick_start_item<'a>(
    icon_name: Icon,
    title: String,
    description: String,
    message: Message,
) -> Element<'a, Message> {
    button(
        row![
            icons::icon(icon_name, theme::ACCENT, 16.0),
            column![
                text(title).size(12).color(TEXT_PRIMARY),
                text(description).size(11).color(TEXT_MUTED),
            ]
            .spacing(4),
        ]
        .spacing(10)
        .align_y(alignment::Vertical::Center),
    )
    .width(Length::Fill)
    .on_press(message)
    .padding([5, 6])
    .style(|_theme, status| iced::widget::button::Style {
        background: (status == button::Status::Hovered)
            .then_some(Background::Color(Color::from_rgb8(48, 48, 52))),
        text_color: TEXT_PRIMARY,
        border: Border {
            radius: 5.0.into(),
            ..Border::default()
        },
        shadow: Shadow::default(),
        snap: false,
    })
    .into()
}

fn welcome_action(
    label: impl Into<String>,
    message: Message,
    emphasized: bool,
) -> iced::widget::Button<'static, Message> {
    button(
        text(label.into())
            .size(12)
            .color(if emphasized { theme::BG } else { TEXT_PRIMARY }),
    )
    .on_press(message)
    .padding([8, 12])
    .style(move |_theme, status| iced::widget::button::Style {
        background: if emphasized {
            Some(Background::Color(if status == button::Status::Hovered {
                theme::ACCENT
            } else {
                theme::ACCENT
            }))
        } else {
            (status == button::Status::Hovered)
                .then_some(Background::Color(Color::from_rgb8(47, 47, 51)))
        },
        text_color: if emphasized { theme::BG } else { TEXT_PRIMARY },
        border: Border {
            width: 1.0,
            radius: 5.0.into(),
            color: if emphasized {
                theme::ACCENT
            } else {
                Color::from_rgb8(62, 62, 66)
            },
        },
        shadow: Shadow::default(),
        snap: false,
    })
}

fn tab_navigation_button(
    icon_name: Icon,
    index: usize,
    enabled: bool,
) -> iced::widget::Button<'static, Message> {
    button(icons::icon(
        icon_name,
        if enabled {
            TEXT_PRIMARY
        } else {
            TEXT_MUTED
        },
        15.0,
    ))
    .on_press(Message::SwitchTab(index))
    .padding([3, 7])
    .style(|_theme, status| iced::widget::button::Style {
        background: (status == button::Status::Hovered)
            .then_some(Background::Color(Color::from_rgb8(43, 43, 46))),
        text_color: TEXT_PRIMARY,
        border: Border {
            radius: 4.0.into(),
            ..Border::default()
        },
        shadow: Shadow::default(),
        snap: false,
    })
}

fn small_action(icon_name: Icon, message: Message) -> iced::widget::Button<'static, Message> {
    button(icons::icon(icon_name, TEXT_MUTED, 15.0))
        .on_press(message)
        .padding([3, 7])
        .style(|_theme, status| iced::widget::button::Style {
            background: (status == button::Status::Hovered)
                .then_some(Background::Color(Color::from_rgb8(43, 43, 46))),
            text_color: TEXT_PRIMARY,
            border: Border {
                radius: 4.0.into(),
                ..Border::default()
            },
            shadow: Shadow::default(),
            snap: false,
        })
}

fn dynamic_tab<'a>(
    title: &'a str,
    file_icon: Icon,
    dirty: bool,
    index: usize,
    active: bool,
) -> Element<'a, Message> {
    let mut tab_contents = row![
        icons::icon(file_icon, tab_icon_color(title), 14.0),
        text(title)
            .size(12)
            .color(if active { TEXT_PRIMARY } else { TEXT_MUTED }),
    ]
    .spacing(8)
    .align_y(alignment::Vertical::Center);
    if dirty {
        tab_contents = tab_contents.push(icons::icon(Icon::CircleDot, theme::ACCENT, 8.0));
    }

    let select = button(tab_contents)
    .width(Length::Fill)
    .height(Length::Fill)
    .on_press(Message::SwitchTab(index))
    .padding([0, 8])
    .style(|_theme, status| iced::widget::button::Style {
        background: (status == button::Status::Hovered)
            .then_some(Background::Color(Color::from_rgb8(43, 43, 46))),
        text_color: TEXT_PRIMARY,
        border: Border::default(),
        shadow: Shadow::default(),
        snap: false,
    });

    let close = button(icons::icon(Icon::X, TEXT_MUTED, 13.0))
        .on_press(Message::CloseTab(index))
        .padding([2, 6])
        .style(|_theme, status| iced::widget::button::Style {
            background: (status == button::Status::Hovered)
                .then_some(Background::Color(Color::from_rgb8(63, 63, 67))),
            text_color: TEXT_PRIMARY,
            border: Border {
                radius: 4.0.into(),
                ..Border::default()
            },
            shadow: Shadow::default(),
            snap: false,
        });

    container(
        row![select, close]
            .spacing(2)
            .align_y(alignment::Vertical::Center),
    )
    .width(Length::Fixed(176.0))
    .height(Length::Fixed(31.0))
    .padding([0, 4])
    .style(move |_theme| iced::widget::container::Style {
        background: Some(Background::Color(if active {
            TAB_ACTIVE_BG
        } else {
            TAB_INACTIVE_BG
        })),
        border: Border {
            width: if active { 1.0 } else { 0.0 },
            radius: 5.0.into(),
            color: if active {
                TAB_BORDER_ACCENT
            } else {
                Color::TRANSPARENT
            },
        },
        ..Default::default()
    })
    .into()
}

fn tab_icon_color(title: &str) -> Color {
    match title
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "rs" => Color::from_rgb8(218, 112, 78),
        "html" | "htm" => Color::from_rgb8(224, 105, 76),
        "css" => Color::from_rgb8(84, 150, 222),
        "js" => Color::from_rgb8(221, 193, 91),
        "json" => Color::from_rgb8(208, 178, 89),
        _ => Color::from_rgb8(152, 152, 160),
    }
}
