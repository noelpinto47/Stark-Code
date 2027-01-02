pub mod message;
pub mod state;
pub mod subscription;
pub mod update;
pub mod view;

use iced::{Size, Theme, window};

pub fn run() -> iced::Result {
    let icon = window::icon::from_file_data(include_bytes!("../../assets/icon.png"), None)
        .expect("failed to load application icon");
    let window_settings = window::Settings {
        icon: Some(icon),
        decorations: cfg!(target_os = "macos"),
        transparent: !cfg!(target_os = "macos"),
        size: Size::new(1200.0, 680.0),
        min_size: Some(Size::new(900.0, 560.0)),
        ..Default::default()
    };

    #[cfg(target_os = "macos")]
    let window_settings = {
        let mut settings = window_settings;
        settings.platform_specific.title_hidden = true;
        settings.platform_specific.titlebar_transparent = true;
        settings.platform_specific.fullsize_content_view = true;
        settings
    };

    iced::application(state::AppState::default, update::update, view::view)
        .title("Stark Code")
        .subscription(|state| {
            let mut subscriptions = vec![
                subscription::terminal_subscription(state.workspace_root.clone()),
                subscription::window_resize_subscription(),
            ];
            let terminal_has_keyboard = state.show_panel
                && state.active_panel == state::PanelTab::Terminal
                && state.terminal_writer.is_some();
            if terminal_has_keyboard {
                subscriptions.push(subscription::terminal_input_subscription());
            } else {
                subscriptions.push(subscription::shortcut_subscription());
            }
            if state.sidebar_open
                && state.selected_sidebar == crate::widgets::sidebar::SidebarItem::Resources
            {
                subscriptions.push(subscription::resource_usage_subscription());
            }
            if state.sidebar_resizing || state.panel_resizing {
                subscriptions.push(subscription::sidebar_resize_subscription());
            }
            iced::Subscription::batch(subscriptions)
        })
        .window(window_settings)
        .font(include_bytes!("../../assets/fonts/SourceSans3-Regular.otf").as_slice())
        .font(include_bytes!("../../assets/fonts/SourceSans3-Semibold.otf").as_slice())
        .font(include_bytes!("../../assets/fonts/SourceCodePro-Regular.otf").as_slice())
        .default_font(iced::Font::with_name("Source Sans 3"))
        .theme(app_theme)
        .exit_on_close_request(false)
        .run()
}

fn app_theme(_state: &state::AppState) -> Theme {
    let mut palette = Theme::Dark.palette();
    palette.background = crate::theme::BG;
    palette.text = crate::theme::TEXT;
    palette.primary = crate::theme::ACCENT;
    Theme::custom("Stark", palette)
}
