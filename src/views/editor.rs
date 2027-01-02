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
    packages::{CompletionKind, Diagnostic},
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
                scrollable(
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
                                .height(Length::Shrink)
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
                        .height(Length::Shrink),
                        diagnostic_underlines(app),
                    ]
                    .width(Length::Fill)
                    .height(Length::Shrink),
                )
                .id(iced::widget::Id::new("source-editor-scroll"))
                .direction(iced::widget::scrollable::Direction::Vertical(
                    iced::widget::scrollable::Scrollbar::hidden(),
                ))
                .on_scroll(|viewport| Message::EditorViewportScrolled {
                    offset_y: viewport.absolute_offset().y,
                    viewport_height: viewport.bounds().height,
                })
                .width(Length::Fill)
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
            let severity = diagnostics_for_line(app, line_number)
                .into_iter()
                .map(|diagnostic| diagnostic.severity.as_str())
                .min_by_key(|severity| match *severity {
                    "ERROR" => 0,
                    "WARNING" => 1,
                    _ => 2,
                });
            let marker_color = match severity {
                Some("ERROR") => Some(Color::from_rgb8(230, 105, 105)),
                Some("WARNING") => Some(Color::from_rgb8(226, 190, 105)),
                _ => None,
            };
            let marker: Element<'_, Message> = marker_color.map_or_else(
                || Space::new().width(Length::Fixed(10.0)).into(),
                |color| icons::icon(Icon::CircleDot, color, 10.0).into(),
            );
            container(
                row![
                    marker,
                    text(line)
                        .font(iced::Font::with_name("Source Code Pro"))
                        .size(font_size)
                        .color(TEXT_MUTED),
                ]
                .spacing(4)
                .align_y(alignment::Vertical::Center),
            )
            .width(Length::Fill)
            .height(Length::Fixed(line_height))
            .padding([0, 8])
            .align_y(alignment::Vertical::Center)
            .align_x(alignment::Horizontal::Right)
            .into()
        })
        .collect::<Vec<Element<'_, Message>>>();

    container(column(rows).spacing(0))
        .width(Length::Fixed(48.0))
        .height(Length::Shrink)
        .padding(iced::Padding {
            top: 5.0,
            right: 0.0,
            bottom: 5.0,
            left: 0.0,
        })
        .style(|_theme| iced::widget::container::Style {
            background: Some(Background::Color(EDITOR_BG)),
            ..Default::default()
        })
        .into()
}

fn diagnostic_underlines(app: &AppState) -> Element<'_, Message> {
    let font_size = app.editor_font_size as f32;
    let line_height = font_size * 1.3;
    let character_width = font_size * 0.6;
    let rows = (1..=app.editor.line_count())
        .map(|line_number| {
            let mut diagnostics = diagnostics_for_line(app, line_number)
                .into_iter()
                .filter(|diagnostic| {
                    diagnostic.end_line == line_number as i64
                        && diagnostic.end_column > diagnostic.column
                })
                .collect::<Vec<_>>();
            diagnostics.sort_by_key(|diagnostic| diagnostic.column);

            let mut pieces = row![];
            let mut next_column = 1_i64;
            for diagnostic in diagnostics {
                let start_column = diagnostic.column.max(next_column);
                let end_column = diagnostic.end_column;
                if start_column > next_column {
                    pieces = pieces.push(Space::new().width(Length::Fixed(
                        (start_column - next_column) as f32 * character_width,
                    )));
                }
                if end_column > start_column {
                    pieces = pieces.push(
                        container(column![
                            Space::new().height(Length::Fill),
                            container(Space::new())
                                .width(Length::Fill)
                                .height(Length::Fixed(2.0))
                                .style(move |_theme| iced::widget::container::Style {
                                    background: Some(Background::Color(diagnostic_color(
                                        &diagnostic.severity,
                                    ))),
                                    ..Default::default()
                                }),
                        ])
                        .width(Length::Fixed(
                            (end_column - start_column) as f32 * character_width,
                        ))
                        .height(Length::Fixed(line_height)),
                    );
                    next_column = end_column;
                }
            }

            container(pieces).height(Length::Fixed(line_height)).into()
        })
        .collect::<Vec<Element<'_, Message>>>();

    container(column(rows).spacing(0))
        .width(Length::Fill)
        .height(Length::Shrink)
        .padding(iced::Padding {
            top: 5.0,
            right: 0.0,
            bottom: 5.0,
            left: 53.0,
        })
        .into()
}

fn diagnostics_for_line(app: &AppState, line_number: usize) -> Vec<&Diagnostic> {
    let Some(tab) = app.open_tabs.get(app.active_tab_index) else {
        return Vec::new();
    };
    let file = tab
        .path
        .as_deref()
        .unwrap_or_else(|| std::path::Path::new(&tab.label))
        .display()
        .to_string();
    app.problems
        .iter()
        .filter(|diagnostic| diagnostic.file == file && diagnostic.line == line_number as i64)
        .collect()
}

fn diagnostic_color(severity: &str) -> Color {
    match severity {
        "ERROR" => Color::from_rgb8(230, 105, 105),
        "WARNING" => Color::from_rgb8(226, 190, 105),
        _ => Color::from_rgb8(150, 150, 150),
    }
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

#[cfg(test)]
mod editor_tests {
    use super::{
        TAB_TITLE_MAX_CHARS, diagnostics_for_line, editor_command_binding, line_number_labels,
        truncated_tab_title,
    };
    use crate::app::message::Message;
    use crate::{
        app::state::AppState,
        app::update::update,
        models::open_tab::OpenTab,
        packages::{Diagnostic, DiagnosticPhase},
    };
    use iced::{
        keyboard::Modifiers,
        widget::text_editor::{Action, Binding, Content, Edit, Motion},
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
    fn editor_shortcuts_fire_while_the_editor_has_focus() {
        use super::editor_key_binding;
        use iced::keyboard::{
            Key,
            key::{Code, Physical},
        };
        use iced::widget::text_editor::{Binding, KeyPress, Status};

        let command = if cfg!(target_os = "macos") {
            Modifiers::LOGO
        } else {
            Modifiers::CTRL
        };
        let press = |character: char, code: Code, modifiers: Modifiers, status: Status| KeyPress {
            key: Key::Character(character.to_string().into()),
            modified_key: Key::Character(character.to_string().into()),
            physical_key: Physical::Code(code),
            modifiers,
            // Plain keys carry the typed character; command combinations do not.
            text: (modifiers == Modifiers::empty()).then(|| character.to_string().into()),
            status,
        };
        let focused = Status::Focused { is_hovered: false };

        // Typing in the editor: the editor itself routes Cmd/Ctrl+S and
        // friends to the app messages, so Save keeps working while focused.
        assert!(matches!(
            editor_key_binding(press('s', Code::KeyS, command, focused), 0, false),
            Some(Binding::Custom(Message::Save))
        ));
        assert!(matches!(
            editor_key_binding(
                press('s', Code::KeyS, command | Modifiers::SHIFT, focused),
                0,
                false
            ),
            Some(Binding::Custom(Message::SaveAsClicked))
        ));
        assert!(matches!(
            editor_key_binding(press('r', Code::KeyR, command, focused), 0, false),
            Some(Binding::Custom(Message::RunActiveJava))
        ));
        assert!(matches!(
            editor_key_binding(press('w', Code::KeyW, command, focused), 0, false),
            Some(Binding::Custom(Message::CloseTab(0)))
        ));
        // Plain typing stays ordinary text editing.
        assert!(matches!(
            editor_key_binding(
                press('s', Code::KeyS, Modifiers::empty(), focused),
                0,
                false
            ),
            Some(Binding::Insert('s'))
        ));
        // With no focus the editor does not claim Cmd/Ctrl+S, so the global
        // shortcut subscription handles it instead.
        assert!(!matches!(
            editor_key_binding(press('s', Code::KeyS, command, Status::Active), 0, false),
            Some(Binding::Custom(Message::Save))
        ));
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
    fn editor_decorations_use_only_the_diagnostic_span_on_the_active_file_line() {
        let path = std::path::PathBuf::from("Main.java");
        let mut app = AppState::default();
        app.open_tabs.push(OpenTab::new(path.clone()));
        app.active_file_path = Some(path);
        app.problems = vec![
            Diagnostic {
                file: "Main.java".to_string(),
                line: 2,
                column: 8,
                end_line: 2,
                end_column: 14,
                severity: "ERROR".to_string(),
                phase: DiagnosticPhase::Compile,
                message: "Invalid expression".to_string(),
            },
            Diagnostic {
                file: "Other.java".to_string(),
                line: 2,
                column: 1,
                end_line: 2,
                end_column: 8,
                severity: "ERROR".to_string(),
                phase: DiagnosticPhase::Compile,
                message: "Other file error".to_string(),
            },
        ];

        let spans = diagnostics_for_line(&app, 2);

        assert_eq!(spans.len(), 1);
        assert_eq!((spans[0].column, spans[0].end_column), (8, 14));
        assert!(diagnostics_for_line(&app, 1).is_empty());
    }

    #[test]
    fn editor_scroll_keeps_buffer_line_decorations_in_the_visible_range() {
        let path = std::path::PathBuf::from("Main.java");
        let mut app = AppState::default();
        app.window_height = 250.0;
        app.open_tabs.push(OpenTab::new(path.clone()));
        app.active_file_path = Some(path);
        app.editor = Content::with_text(
            &(0..50)
                .map(|line| format!("line {line}"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        let _ = update(&mut app, Message::EditorEdit(Action::Scroll { lines: 100 }));
        let _ = update(
            &mut app,
            Message::EditorViewportScrolled {
                offset_y: 800.0,
                viewport_height: 120.0,
            },
        );
        app.problems.push(Diagnostic {
            file: "Main.java".to_string(),
            line: 49,
            column: 6,
            end_line: 49,
            end_column: 10,
            severity: "ERROR".to_string(),
            phase: DiagnosticPhase::Compile,
            message: "Invalid expression".to_string(),
        });

        assert_eq!(app.editor_scroll_offset, 800.0);
        assert_eq!(diagnostics_for_line(&app, 49).len(), 1);
        assert_eq!(line_number_labels(&app.editor).last().unwrap(), "50");
    }

    #[test]
    fn editor_wheel_scroll_moves_the_shared_viewport() {
        let mut app = AppState::default();
        app.editor_scroll_offset = 100.0;

        let _ = update(&mut app, Message::EditorEdit(Action::Scroll { lines: -2 }));

        assert_eq!(
            app.editor_scroll_offset,
            100.0 + 2.0 * app.editor_font_size as f32 * 1.3
        );
    }

    #[test]
    fn cursor_driven_editor_scrolling_keeps_diagnostic_lines_visible() {
        let path = std::path::PathBuf::from("Main.java");
        let mut app = AppState::default();
        app.window_height = 250.0;
        app.editor_viewport_height = 90.0;
        app.open_tabs.push(OpenTab::new(path.clone()));
        app.active_file_path = Some(path);
        app.editor = Content::with_text(
            &(0..50)
                .map(|line| format!("line {line}"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        for _ in 0..49 {
            let _ = update(&mut app, Message::EditorEdit(Action::Move(Motion::Down)));
        }
        app.problems.push(Diagnostic {
            file: "Main.java".to_string(),
            line: 50,
            column: 1,
            end_line: 50,
            end_column: 5,
            severity: "ERROR".to_string(),
            phase: DiagnosticPhase::Compile,
            message: "Invalid expression".to_string(),
        });

        assert_eq!(app.editor.cursor().position.line, 49);
        assert!(app.editor_scroll_offset > 0.0);
        assert_eq!(line_number_labels(&app.editor).last().unwrap(), "50");
        assert_eq!(diagnostics_for_line(&app, 50).len(), 1);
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
