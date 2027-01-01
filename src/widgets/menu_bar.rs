#[cfg(not(target_os = "macos"))]
use iced::Padding;
use iced::{
    Background, Border, Color, Element, Length, Shadow, alignment,
    widget::{Space, button, column, container, mouse_area, row, text},
};

use crate::{
    app::{message::Message, state::AppState},
    theme,
    widgets::icons::{self, Icon},
    widgets::sidebar::{SidebarItem, SidebarMessage},
};

const TITLEBAR_BG: Color = theme::SURFACE;
const TITLEBAR_BORDER: Color = Color::from_rgb8(43, 43, 45);
const MENU_TEXT: Color = theme::TEXT_MUTED;
const DROPDOWN_BG: Color = theme::SURFACE;
const DROPDOWN_BORDER: Color = Color::from_rgb8(54, 54, 57);
const DROPDOWN_TEXT: Color = theme::TEXT;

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
        .map(|name| name.to_string_lossy().into_owned());
    let workspace_label = workspace.as_deref().unwrap_or("Open Folder");
    let current_file = app
        .open_tabs
        .get(app.active_tab_index)
        .map(|tab| tab.label.as_str())
        .unwrap_or("Stark Code");
    let breadcrumb = breadcrumb_text(workspace.as_deref(), current_file);
    let has_unsaved_changes = app
        .open_tabs
        .get(app.active_tab_index)
        .is_some_and(|tab| tab.dirty);

    let traffic_lights = window_controls();

    let brand = row![
        container(text("S").size(13).color(theme::BG))
            .padding([3, 7])
            .style(|_theme| iced::widget::container::Style {
                background: Some(Background::Color(theme::ACCENT)),
                border: Border {
                    radius: 5.0.into(),
                    ..Border::default()
                },
                ..Default::default()
            }),
        text("Stark Code").size(13).color(theme::TEXT),
    ]
    .spacing(8)
    .align_y(alignment::Vertical::Center);

    let folder_button = button(
        row![
            icons::icon(Icon::FolderOpen, MENU_TEXT, 14.0),
            text(workspace_label.to_owned())
                .size(12)
                .color(MENU_TEXT),
            icons::icon(Icon::ChevronDown, MENU_TEXT, 12.0),
        ]
        .spacing(6)
        .align_y(alignment::Vertical::Center),
    )
    .width(Length::Fixed(142.0))
    .padding([5, 9])
    .on_press(Message::OpenFolderClicked)
    .style(toolbar_button_style(false));

    let new_file_button = button(
        row![
            icons::icon(Icon::FilePlus, MENU_TEXT, 14.0),
            text("+ New File").size(12).color(MENU_TEXT),
            icons::icon(Icon::ChevronDown, MENU_TEXT, 11.0),
        ]
        .spacing(5)
        .align_y(alignment::Vertical::Center),
    )
    .padding([5, 9])
    .on_press(Message::ToggleNewFileMenu)
    .style(toolbar_button_style(false));

    let can_run_java = java_run_available(app);

    let mut left = row![
        traffic_lights,
        brand,
        menu_button("File", app.show_file_menu),
        folder_button,
    ]
    .spacing(7)
    .align_y(alignment::Vertical::Center);
    if let Some(label) = active_jdk_label(app) {
        left = left.push(
            button(text(label).size(11).color(MENU_TEXT))
                .padding([5, 9])
                .on_press(Message::OpenPackageSettings("java".to_string()))
                .style(toolbar_button_style(false)),
        );
    }
    left = left.push(new_file_button);

    let drag_region = mouse_area(
        container(
            text(breadcrumb)
                .size(12)
                .color(theme::TEXT_MUTED),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill),
    )
    .on_press(Message::WindowDrag);

    let right = row![
        toolbar_action(Icon::Play, "Run", Message::RunActiveJava, can_run_java,)
            .on_press_maybe(can_run_java.then_some(Message::RunActiveJava)),
        toolbar_action(Icon::File, "Open", Message::OpenFileClicked, false),
        toolbar_action(Icon::Save, "Save", Message::Save, has_unsaved_changes),
        button(icons::icon(Icon::Settings, MENU_TEXT, 16.0))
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

fn active_jdk_label(app: &AppState) -> Option<String> {
    app.packages
        .active_jdk_version("java")
        .map(|version| format!("JDK {version}"))
}

fn java_run_available(app: &AppState) -> bool {
    app.active_file_path.as_ref().is_some_and(|path| {
        path.extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("java"))
            && app.packages.compiler_executable("java").is_some()
    })
}

fn breadcrumb_text(workspace: Option<&str>, current_file: &str) -> String {
    match workspace {
        Some(workspace) => format!("{workspace} / {current_file}"),
        None => current_file.to_owned(),
    }
}

pub fn file_dropdown() -> Element<'static, Message> {
    let items = column![
        dropdown_button(Icon::FilePlus, "New File", Message::NewFile),
        dropdown_button(Icon::File, "Open File", Message::OpenFileClicked),
        dropdown_button(Icon::FolderOpen, "Open Folder", Message::OpenFolderClicked),
        separator(),
        dropdown_button(Icon::Save, "Save", Message::Save),
        dropdown_button(Icon::Save, "Save As", Message::SaveAsClicked),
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

pub fn new_file_dropdown(app: &AppState) -> Element<'_, Message> {
    let mut items = column![];
    for entry in app.packages.enabled_entries() {
        items = items.push(dropdown_button(
            entry.package.file_icon(),
            &format!("New {} File", entry.name),
            Message::NewPackageFile(entry.package.id().to_string()),
        ));
    }
    items = items
        .push(separator())
        .push(dropdown_button(
            Icon::FileText,
            "Plain Text File",
            Message::NewFile,
        ));

    container(items.spacing(2).padding(4))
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

#[cfg(test)]
mod tests {
    use super::{active_jdk_label, breadcrumb_text, java_run_available};
    use crate::app::state::AppState;
    use std::path::PathBuf;

    #[test]
    fn breadcrumb_without_workspace_shows_only_the_active_file() {
        let breadcrumb = breadcrumb_text(None, "Untitled-1.java");

        assert_eq!(breadcrumb, "Untitled-1.java");
        assert!(
            !breadcrumb
                .split(" / ")
                .any(|segment| segment == "Open Folder")
        );
    }

    #[test]
    fn breadcrumb_with_workspace_keeps_the_folder_prefix() {
        assert_eq!(
            breadcrumb_text(Some("Lab1"), "Main.java"),
            "Lab1 / Main.java"
        );
    }

    #[test]
    fn active_jdk_toolbar_label_tracks_java_package_availability() {
        let mut app = AppState::default();
        let label = active_jdk_label(&app);
        assert_eq!(
            label.as_deref().is_some_and(|label| label.starts_with("JDK ")),
            app.packages.active_jdk_version("java").is_some()
        );

        app.packages.set_enabled("java", false);
        assert_eq!(active_jdk_label(&app), None);

        app.packages.set_enabled("java", true);
        assert_eq!(active_jdk_label(&app), label);
    }

    #[test]
    fn run_button_requires_an_active_java_file_and_enabled_package() {
        let mut app = AppState::default();
        assert!(!java_run_available(&app));

        app.active_file_path = Some(PathBuf::from("Main.java"));
        assert_eq!(
            java_run_available(&app),
            app.packages.compiler_executable("java").is_some()
        );

        app.packages.set_enabled("java", false);
        assert!(!java_run_available(&app));
    }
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
    icon_name: Icon,
    label: &'static str,
    message: Message,
    emphasized: bool,
) -> iced::widget::Button<'static, Message> {
    button(
        row![
            icons::icon(
                icon_name,
                if emphasized { theme::BG } else { MENU_TEXT },
                13.0
            ),
            text(label)
                .size(12)
                .color(if emphasized { theme::BG } else { MENU_TEXT }),
        ]
        .spacing(5)
        .align_y(alignment::Vertical::Center),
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
            Some(Background::Color(theme::ACCENT))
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

fn dropdown_button(
    icon_name: Icon,
    label: impl Into<String>,
    msg: Message,
) -> iced::widget::Button<'static, Message> {
    button(
        row![
            icons::icon(icon_name, DROPDOWN_TEXT, 14.0),
            text(label.into()).size(13).color(DROPDOWN_TEXT),
        ]
        .spacing(8)
        .align_y(alignment::Vertical::Center),
    )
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
