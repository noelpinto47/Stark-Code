mod app;
mod config;
mod extensions;
mod highlight;
mod models;
mod packages;
mod theme;
mod views;
mod widgets;

fn main() -> iced::Result {
    app::run()
}
