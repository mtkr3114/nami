use iced::{
    widget::{container, text},
    Background, Color, Element, Length,
};

use crate::app::App;
use crate::message::Message;
use crate::ui::pane::SortKey;

pub fn view(app: &App) -> Element<'_, Message> {
    let active_dir = app
        .panes
        .get(app.active_pane)
        .map(|s| s.current_dir.to_string_lossy().into_owned())
        .unwrap_or_default();

    let (item_count, sort_key, sort_asc, show_hidden) = app
        .panes
        .get(app.active_pane)
        .map(|s| (s.entries.len(), s.sort_key, s.sort_asc, s.show_hidden))
        .unwrap_or((0, SortKey::Name, true, false));

    let branch_str = app
        .git_info
        .as_ref()
        .map(|g| format!("  git:{}  ", g.branch))
        .unwrap_or_default();

    let sort_arrow = if sort_asc { "↑" } else { "↓" };
    let sort_str = format!("  {}{}  ", sort_arrow, sort_key.label());

    let hidden_str = if show_hidden { "  [隠:表示]" } else { "" };
    let hint = "↑↓:移動  Enter:開く  BS:親へ  Tab:切替  F2:名前変更  F5:コピー  F6:移動  F7:新規フォルダ  F8:削除  Ctrl+J:Jump  Ctrl+S:ソート  Ctrl+H:隠しファイル";
    let label = format!("{}{}{}{}  [{} items]  {}", active_dir, branch_str, sort_str, hidden_str, item_count, hint);

    container(text(label).size(12).color(Color::from_rgb(0.65, 0.65, 0.65)))
        .width(Length::Fill)
        .padding([4, 8])
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.08, 0.08, 0.12))),
            ..Default::default()
        })
        .into()
}
