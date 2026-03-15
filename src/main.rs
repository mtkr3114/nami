mod app;
mod config;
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

fn setup_panic_logger() {
    let log_path = dirs::data_local_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("nami")
        .join("nami.log");

    std::panic::set_hook(Box::new(move |info| {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let msg = format!("[{}] PANIC: {}\n", timestamp, info);
        // ログディレクトリが存在しない場合は作成
        if let Some(parent) = log_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&log_path) {
            let _ = f.write_all(msg.as_bytes());
        }
        // デフォルトのパニック表示も維持
        eprintln!("{}", msg);
    }));
}

fn main() -> iced::Result {
    setup_panic_logger();

    // daemon モード: メインウィンドウは App::new() 内で window::open により開く
    iced::daemon("nami", App::update, App::view)
        .subscription(App::subscription)
        .theme(|_state, _window| iced::Theme::Dark)
        .default_font(iced::Font::with_name("Yu Gothic UI"))
        .run_with(App::new)
}
