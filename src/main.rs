mod app;
mod highlight;
mod models;
mod packages;
mod extensions;
mod theme;
mod views;
mod widgets;

fn main() -> iced::Result {
    app::run()
}
