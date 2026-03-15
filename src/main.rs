mod app;
mod bookmark;
mod fs;
mod git;
mod jump;
mod message;
mod session;
mod state;
mod ui;
mod update;

use state::App;

fn main() -> iced::Result {
    // daemon モード: メインウィンドウは App::new() 内で window::open により開く
    iced::daemon("nami", App::update, App::view)
        .subscription(App::subscription)
        .theme(|_state, _window| iced::Theme::Dark)
        .default_font(iced::Font::with_name("Yu Gothic UI"))
        .run_with(App::new)
}
