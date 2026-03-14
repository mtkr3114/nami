mod app;
mod fs;
mod git;
mod jump;
mod message;
mod session;
mod ui;

use app::App;

fn main() -> iced::Result {
    let size = App::initial_window_size();
    iced::application("nami", App::update, App::view)
        .subscription(App::subscription)
        .theme(|_| iced::Theme::Dark)
        .default_font(iced::Font::with_name("Yu Gothic UI"))
        .window(iced::window::Settings {
            size,
            ..Default::default()
        })
        .run_with(App::new)
}
