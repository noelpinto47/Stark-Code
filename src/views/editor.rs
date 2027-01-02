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
    packages::CompletionKind,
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
const TAB_TITLE_MAX_CHARS: usize = 28;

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

    if app.confirm_dialog.is_some() {
        stack![
            base,
            mouse_area(
                container(Space::new())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(|_theme| iced::widget::container::Style {
                        background: Some(Background::Color(Color::from_rgba8(0, 0, 0, 0.55))),
                        ..Default::default()
                    })
            )
            .on_press(Message::ConfirmCancel),
            container(opaque(extended_sidebar::confirm_dialog(app)))
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
        ]
        .into()
    } else if app.show_settings {
        settings::modal(base, app)
    } else if app.explorer_dialog.is_some() {
        stack![
            base,
            mouse_area(
                container(Space::new())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(|_theme| iced::widget::container::Style {
                        background: Some(Background::Color(Color::from_rgba8(0, 0, 0, 0.55))),
                        ..Default::default()
                    })
            )
            .on_press(Message::ExplorerDialogCancel),
            container(opaque(extended_sidebar::explorer_dialog(app)))
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
        ]
        .into()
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
    ]
    .align_y(alignment::Vertical::Center)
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
    let editor_area: Element<'_, Message> =
        if app.open_tabs.is_empty() && app.workspace_root.is_some() {
            Space::new().width(Length::Fill).height(Length::Fill).into()
        } else if app.open_tabs.is_empty() {
            welcome_editor(false)
        } else {
            stack![
                row![
                    line_number_gutter(app),
                    text_editor(&app.editor)
                        .id("source-editor")
                        .placeholder("Start typing...")
                        .key_binding(move |key_press| {
                            editor_key_binding(
                                key_press,
                                app.active_tab_index,
                                !app.completion_suggestions.is_empty(),
                            )
                        })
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
                .height(Length::Fill),
                completion_suggestions(app),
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

    let content = if !app.open_tabs.is_empty() {
        if app.show_panel {
            column![tabs, breadcrumbs, editor, main_panel::view(app)]
        } else {
            column![tabs, breadcrumbs, editor]
        }
    } else if app.show_panel {
        column![editor, main_panel::view(app)]
    } else {
        column![editor]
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
        .enumerate()
        .map(|(index, line)| {
            let line_number = index + 1;
            let severity = app
                .problems
                .iter()
                .filter(|diagnostic| diagnostic.line == line_number as i64)
                .map(|diagnostic| diagnostic.severity.as_str())
                .next();
            let color = match severity {
                Some("ERROR") => Color::from_rgb8(230, 105, 105),
                Some("WARNING") => Color::from_rgb8(226, 190, 105),
                _ => TEXT_MUTED,
            };
            container(
                text(line)
                    .font(iced::Font::with_name("Source Code Pro"))
                    .size(font_size)
                    .color(color),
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

fn completion_suggestions(app: &AppState) -> Element<'_, Message> {
    if app.completion_suggestions.is_empty() {
        return Space::new().into();
    }

    let items = app
        .completion_suggestions
        .iter()
        .take(8)
        .enumerate()
        .map(|(index, suggestion)| {
            let kind = match suggestion.kind {
                CompletionKind::Keyword => "keyword",
                CompletionKind::Method => "method",
                CompletionKind::Type => "type",
            };
            button(
                column![
                    text(&suggestion.label).size(12).color(TEXT_PRIMARY),
                    text(kind).size(9).color(TEXT_MUTED),
                ]
                .spacing(1),
            )
            .on_press(Message::AcceptCompletion(index))
            .width(Length::Fill)
            .padding([5, 9])
            .style(|_theme, status| iced::widget::button::Style {
                background: (status == button::Status::Hovered)
                    .then_some(Background::Color(Color::from_rgb8(48, 48, 52))),
                text_color: TEXT_PRIMARY,
                border: Border {
                    width: 1.0,
                    radius: 4.0.into(),
                    color: Color::from_rgb8(48, 48, 52),
                },
                shadow: Shadow::default(),
                snap: false,
            })
            .into()
        })
        .collect::<Vec<Element<'_, Message>>>();

    let visible_count = app.completion_suggestions.len().min(8);
    let popup_height = visible_count as f32 * 42.0 + 8.0;
    let editor_height = (app.window_height
        - 44.0
        - 38.0
        - 30.0
        - 27.0
        - if app.show_panel {
            app.panel_height
        } else {
            0.0
        }
        - 32.0)
        .max(popup_height);
    let position = app.editor.cursor().position;
    let font_size = app.editor_font_size as f32;
    let line_height = font_size * 1.3;
    let sidebar_width = if app.sidebar_open {
        app.sidebar_width + 8.0
    } else {
        0.0
    };
    let x = (48.0 + position.column as f32 * font_size * 0.6)
        .min((app.window_width - sidebar_width - 49.0 - 340.0).max(0.0));
    let y = (8.0 + (position.line as f32 + 1.0) * line_height)
        .min((editor_height - popup_height).max(0.0));

    container(
        container(
            scrollable(column(items).spacing(1)).height(Length::Fixed(popup_height.min(344.0))),
        )
        .width(Length::Fixed(320.0))
        .padding(3)
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(Color::from_rgb8(30, 30, 33))),
            border: Border {
                width: 1.0,
                radius: 5.0.into(),
                color: Color::from_rgb8(68, 68, 72),
            },
            shadow: Shadow {
                color: Color::from_rgba8(0, 0, 0, 0.4),
                offset: iced::Vector::new(0.0, 3.0),
                blur_radius: 10.0,
            },
            ..Default::default()
        }),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding([y as u16, x as u16])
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

    if let Some(path) = active_tab.and_then(|tab| tab.path.as_ref())
        && let Some(root) = app.workspace_root.as_ref()
        && let Some(relative_parent) = path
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

fn editor_key_binding(
    key_press: iced::widget::text_editor::KeyPress,
    active_tab_index: usize,
    completions_available: bool,
) -> Option<iced::widget::text_editor::Binding<Message>> {
    if matches!(
        key_press.status,
        iced::widget::text_editor::Status::Focused { .. }
    ) {
        if matches!(
            key_press.modified_key,
            iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter)
        ) {
            return Some(iced::widget::text_editor::Binding::Custom(
                Message::EditorNewline,
            ));
        }

        if matches!(
            key_press.modified_key,
            iced::keyboard::Key::Named(iced::keyboard::key::Named::Tab)
        ) {
            return Some(iced::widget::text_editor::Binding::Custom(
                if completions_available {
                    Message::AcceptCompletion(0)
                } else {
                    Message::EditorIndent
                },
            ));
        }

        if key_press.modifiers.command() {
            let key = key_press
                .key
                .to_latin(key_press.physical_key)
                .map(|key| key.to_ascii_lowercase());
            if let Some(binding) =
                editor_command_binding(key_press.modifiers, key, active_tab_index)
            {
                return Some(binding);
            }
        }
    }

    iced::widget::text_editor::Binding::from_key_press(key_press)
}

fn editor_command_binding(
    modifiers: iced::keyboard::Modifiers,
    key: Option<char>,
    active_tab_index: usize,
) -> Option<iced::widget::text_editor::Binding<Message>> {
    use iced::widget::text_editor::Binding;

    if !modifiers.command() {
        return None;
    }

    let message = match key? {
        's' if modifiers.shift() => Message::SaveAsClicked,
        's' => Message::Save,
        'c' => return Some(Binding::Copy),
        'x' => return Some(Binding::Cut),
        'v' => return Some(Binding::Paste),
        'a' => return Some(Binding::SelectAll),
        'z' if modifiers.shift() => Message::EditorRedo,
        'z' => Message::EditorUndo,
        'y' if !cfg!(target_os = "macos") => Message::EditorRedo,
        'o' => Message::OpenFileClicked,
        'n' => Message::NewFile,
        'r' => Message::RunActiveJava,
        'w' => Message::CloseTab(active_tab_index),
        _ => return None,
    };

    Some(Binding::Custom(message))
}

fn welcome_editor(show_actions: bool) -> Element<'static, Message> {
    let actions = row![
        welcome_action("Open File", Message::OpenFileClicked, true),
        welcome_action("Open Folder", Message::OpenFolderClicked, false),
    ]
    .spacing(0);
    let mut content = column![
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
    ]
    .spacing(16)
    .align_x(alignment::Horizontal::Center);
    if show_actions {
        content = content.push(actions);
    }

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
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
                theme::ACCENT_HOVER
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

fn dynamic_tab<'a>(
    title: &'a str,
    file_icon: Icon,
    dirty: bool,
    index: usize,
    active: bool,
) -> Element<'a, Message> {
    let display_title = truncated_tab_title(title);
    let mut tab_contents = row![
        icons::icon(file_icon, tab_icon_color(title), 14.0),
        text(display_title)
            .size(12)
            .color(if active { TEXT_PRIMARY } else { TEXT_MUTED }),
    ]
    .spacing(8)
    .align_y(alignment::Vertical::Center);
    if dirty {
        tab_contents = tab_contents.push(icons::icon(Icon::CircleDot, theme::ACCENT, 8.0));
    }

    let select = button(
        container(tab_contents)
            .width(Length::Shrink)
            .height(Length::Fill)
            .align_x(alignment::Horizontal::Left)
            .center_y(Length::Fill),
    )
    .width(Length::Shrink)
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
            .spacing(8)
            .align_y(alignment::Vertical::Center),
    )
    .width(Length::Shrink)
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

fn truncated_tab_title(title: &str) -> String {
    if title.chars().count() <= TAB_TITLE_MAX_CHARS {
        return title.to_owned();
    }

    let (stem, extension) = title
        .rsplit_once('.')
        .filter(|(stem, _)| !stem.is_empty())
        .unwrap_or((title, ""));
    let suffix = if extension.is_empty() {
        String::new()
    } else {
        format!(".{extension}")
    };
    let suffix_length = suffix.chars().count();
    if suffix_length + 2 >= TAB_TITLE_MAX_CHARS {
        return title
            .chars()
            .take(TAB_TITLE_MAX_CHARS - 1)
            .chain(std::iter::once('…'))
            .collect();
    }

    let stem_length = TAB_TITLE_MAX_CHARS - suffix_length - 1;
    stem.chars()
        .take(stem_length)
        .chain(std::iter::once('…'))
        .chain(suffix.chars())
        .collect()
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

#[cfg(test)]
mod editor_tests {
    use super::{
        TAB_TITLE_MAX_CHARS, editor_command_binding, line_number_labels, truncated_tab_title,
    };
    use crate::app::message::Message;
    use iced::{
        keyboard::Modifiers,
        widget::text_editor::{Action, Binding, Content, Edit},
    };

    #[test]
    fn command_shortcuts_map_to_editor_and_file_actions() {
        let command = if cfg!(target_os = "macos") {
            Modifiers::LOGO
        } else {
            Modifiers::CTRL
        };
        assert!(matches!(
            editor_command_binding(command, Some('s'), 0),
            Some(Binding::Custom(Message::Save))
        ));
        assert!(matches!(
            editor_command_binding(command, Some('c'), 0),
            Some(Binding::Copy)
        ));
        assert!(matches!(
            editor_command_binding(command, Some('x'), 0),
            Some(Binding::Cut)
        ));
        assert!(matches!(
            editor_command_binding(command, Some('v'), 0),
            Some(Binding::Paste)
        ));
        assert!(matches!(
            editor_command_binding(command, Some('a'), 0),
            Some(Binding::SelectAll)
        ));
        assert!(matches!(
            editor_command_binding(command | Modifiers::SHIFT, Some('s'), 0),
            Some(Binding::Custom(Message::SaveAsClicked))
        ));
        assert!(matches!(
            editor_command_binding(command, Some('z'), 0),
            Some(Binding::Custom(Message::EditorUndo))
        ));
        assert!(matches!(
            editor_command_binding(command | Modifiers::SHIFT, Some('z'), 0),
            Some(Binding::Custom(Message::EditorRedo))
        ));
        assert!(editor_command_binding(Modifiers::empty(), Some('s'), 0).is_none());
    }

    #[test]
    fn line_numbers_follow_inserted_and_removed_lines() {
        let mut content = Content::with_text("first\nsecond");
        assert_eq!(line_number_labels(&content), ["1", "2"]);

        content.perform(Action::Edit(Edit::Enter));
        assert_eq!(line_number_labels(&content), ["1", "2", "3"]);

        content.perform(Action::Edit(Edit::Backspace));
        assert_eq!(line_number_labels(&content), ["1", "2"]);
    }

    #[test]
    fn tab_titles_fit_content_and_long_titles_keep_the_extension() {
        let short_title = "Main.java";
        assert_eq!(truncated_tab_title(short_title), short_title);

        let long_title = truncated_tab_title("PairWithAnExtremelyLongTargetSumImplementation.java");
        assert!(long_title.ends_with(".java"));
        assert!(long_title.contains('…'));
        assert_eq!(long_title.chars().count(), TAB_TITLE_MAX_CHARS);
    }
}
