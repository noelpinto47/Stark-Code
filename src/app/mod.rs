pub mod message;
pub mod state;
pub mod subscription;
pub mod update;
pub mod view;

use iced::{Size, Theme, window};

pub fn run() -> iced::Result {
    let icon = window::icon::from_file_data(include_bytes!("../../assets/icon.png"), None)
        .expect("failed to load application icon");
    let mut window_settings = window::Settings {
        icon: Some(icon),
        decorations: !cfg!(target_os = "macos"),
        transparent: !cfg!(target_os = "macos"),
        size: Size::new(1200.0, 680.0),
        min_size: Some(Size::new(900.0, 560.0)),
        ..Default::default()
    };

    #[cfg(target_os = "macos")]
    {
        window_settings.platform_specific.title_hidden = true;
        window_settings.platform_specific.titlebar_transparent = true;
        window_settings.platform_specific.fullsize_content_view = true;
    }

    iced::application(state::AppState::default, update::update, view::view)
        .title("Stark Code")
        .subscription(|_state| subscription::terminal_subscription())
        .window(window_settings)
        .theme(app_theme)
        .run()
}

fn app_theme(_state: &state::AppState) -> Theme {
    Theme::Dark
}
