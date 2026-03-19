use iced::{
    widget::{column, container, text},
    Background, Color, Element, Length,
};

use crate::state::App;
use crate::message::Message;
use crate::ui::pane::SortKey;

fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    const GB: u64 = 1024 * MB;
    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    let active_dir = app
        .panes
        .get(app.active_pane)
        .map(|tp| tp.active().current_dir.to_string_lossy().into_owned())
        .unwrap_or_default();

    let (item_count, sort_key, sort_asc, show_hidden, selection_str) = app
        .panes
        .get(app.active_pane)
        .map(|tp| {
            let s = tp.active();
            let sel = if !s.selected_indices.is_empty() {
                let total_bytes: u64 = s.selected_indices.iter()
                    .filter_map(|&i| s.entries.get(i))
                    .map(|e| e.size)
                    .sum();
                format!("  [{}件選択 / {}]", s.selected_indices.len(), format_size(total_bytes))
            } else {
                String::new()
            };
            (s.entries.len(), s.sort_key, s.sort_asc, s.show_hidden, sel)
        })
        .unwrap_or((0, SortKey::Name, true, false, String::new()));

    let branch_str = app
        .git_info
        .as_ref()
        .map(|g| format!("  git:{}  ", g.branch))
        .unwrap_or_default();

    let sort_arrow = if sort_asc { "↑" } else { "↓" };
    let sort_str = format!("  {}{}  ", sort_arrow, sort_key.label());

    let hidden_str = if show_hidden { "  [隠:表示]" } else { "" };
    let disk_str = app.disk_info
        .map(|(free, total)| format!("  空き:{}/{}", format_size(free), format_size(total)))
        .unwrap_or_default();
    // 1行目: パス・状態情報
    let line1 = format!("{}{}{}{}{}{}  [{} items]", active_dir, branch_str, sort_str, hidden_str, selection_str, disk_str, item_count);
    // 2行目: キーヒント
    let hint = "↑↓:移動  Enter:開く  BS:親へ  Tab:切替  F2:名前変更  F5:コピー  F6:移動  F7:新規フォルダ  Del:ゴミ箱  Ctrl+J:Jump  Ctrl+S:ソート  Ctrl+H:隠しファイル  ?:ヘルプ";

    let mut rows: Vec<Element<Message>> = Vec::new();

    // コピー・移動中は黄色いバーを表示
    if let Some(label) = &app.progress_label {
        let progress_bar = container(
            text(label)
                .size(12)
                .color(Color::from_rgb(1.0, 0.85, 0.3)),
        )
        .width(Length::Fill)
        .padding([3, 8])
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.15, 0.12, 0.02))),
            border: iced::Border {
                color: Color::from_rgb(0.5, 0.4, 0.05),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        });
        rows.push(progress_bar.into());
    }

    // タイプ・アヘッドモード中は青いバーを表示
    if app.typeahead_open {
        let label = if app.typeahead_buf.is_empty() {
            "検索: ".to_string()
        } else {
            format!("検索: {}", app.typeahead_buf)
        };
        let ta_bar = container(
            text(label)
                .size(12)
                .color(Color::from_rgb(0.5, 0.8, 1.0)),
        )
        .width(Length::Fill)
        .padding([3, 8])
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.05, 0.12, 0.20))),
            border: iced::Border {
                color: Color::from_rgb(0.2, 0.4, 0.6),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        });
        rows.push(ta_bar.into());
    }

    // エラーがあれば赤いバーを最上段に表示
    if let Some(err) = &app.last_error {
        let err_bar = container(
            text(format!("エラー: {}", err))
                .size(12)
                .color(Color::from_rgb(1.0, 0.4, 0.4)),
        )
        .width(Length::Fill)
        .padding([3, 8])
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.25, 0.06, 0.06))),
            border: iced::Border {
                color: Color::from_rgb(0.6, 0.15, 0.15),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        });
        rows.push(err_bar.into());
    }

    let bar_style = |_theme: &_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.08, 0.08, 0.12))),
        ..Default::default()
    };
    rows.push(
        container(text(line1).size(12).color(Color::from_rgb(0.75, 0.75, 0.80)))
            .width(Length::Fill)
            .padding([4, 8])
            .style(bar_style)
            .into(),
    );
    rows.push(
        container(text(hint).size(11).color(Color::from_rgb(0.45, 0.45, 0.50)))
            .width(Length::Fill)
            .padding([2, 8])
            .style(bar_style)
            .into(),
    );

    column(rows).into()
}
