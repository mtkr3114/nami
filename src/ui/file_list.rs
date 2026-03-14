use std::time::{SystemTime, UNIX_EPOCH};

use iced::{
    widget::{button, column, row, scrollable, text},
    Background, Color, Element, Length,
};
use iced::widget::pane_grid;

use crate::git::status::GitInfo;
use crate::message::Message;
use crate::ui::pane::PaneState;

pub fn view<'a>(
    state: &'a PaneState,
    is_active: bool,
    pane: pane_grid::Pane,
    git_info: Option<&'a GitInfo>,
    filter: Option<&'a str>,
    cut_paths: &'a [std::path::PathBuf],
) -> Element<'a, Message> {
    let filter_lower = filter.map(|f| f.to_lowercase());

    let entries: Vec<Element<Message>> = state
        .entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            filter_lower.as_deref().map_or(true, |f| entry.name.to_lowercase().contains(f))
        })
        .map(|(i, entry)| {
            let is_cursor = is_active && i == state.selected;
            let is_multi = is_active && state.selected_indices.contains(&i);
            let is_cut = cut_paths.contains(&entry.path);
            let prefix = if entry.is_dir { "▶ " } else { "  " };

            let base_text_color = if entry.is_dir {
                Color::from_rgb(0.53, 0.81, 1.0)
            } else {
                Color::from_rgb(0.9, 0.9, 0.9)
            };
            // カット中は薄く表示
            let text_color = if is_cut {
                Color::from_rgba(base_text_color.r, base_text_color.g, base_text_color.b, 0.4)
            } else {
                base_text_color
            };
            let bg_color = if is_multi {
                Color::from_rgb(0.22, 0.42, 0.38) // 複数選択: 緑がかった色
            } else if is_cursor {
                Color::from_rgb(0.18, 0.35, 0.65) // カーソル: 青
            } else {
                Color::TRANSPARENT
            };

            let git_label = git_info
                .and_then(|g| {
                    g.file_statuses.iter().find_map(|(path, status)| {
                        if path.ends_with(entry.name.as_str()) {
                            Some(status.label())
                        } else {
                            None
                        }
                    })
                })
                .unwrap_or("  ");

            let git_color = match git_label {
                "M" => Color::from_rgb(1.0, 0.8, 0.3),
                "A" => Color::from_rgb(0.4, 1.0, 0.4),
                "D" => Color::from_rgb(1.0, 0.4, 0.4),
                "?" => Color::from_rgb(0.6, 0.6, 0.6),
                "!" => Color::from_rgb(1.0, 0.3, 0.3),
                "R" => Color::from_rgb(0.8, 0.5, 1.0),
                _ => Color::TRANSPARENT,
            };

            let dim = Color::from_rgb(0.45, 0.45, 0.5);
            let size_str = if entry.is_dir {
                "--".to_owned()
            } else {
                format_size(entry.size)
            };
            let date_str = entry.modified.map(format_date).unwrap_or_default();

            let name_text = text(format!("{}{}", prefix, entry.name))
                .size(14)
                .color(text_color);
            let git_text = text(git_label).size(12).color(git_color);
            let size_text = text(size_str).size(12).color(dim).width(70);
            let date_text = text(date_str).size(12).color(dim).width(90);

            button(
                row![
                    row![name_text, git_text].width(Length::Fill),
                    size_text,
                    date_text,
                ]
                .width(Length::Fill),
            )
            .on_press(Message::FileSelected(pane, i))
            .width(Length::Fill)
            .padding([2, 8])
            .style(move |_theme, _status| iced::widget::button::Style {
                background: Some(Background::Color(bg_color)),
                border: iced::Border::default(),
                ..Default::default()
            })
            .into()
        })
        .collect();

    scrollable(column(entries).width(Length::Fill).spacing(0))
        .id(scrollable::Id::new(state.scroll_key.clone()))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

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

fn format_date(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    // 簡易 UNIX timestamp → YYYY-MM-DD 変換
    let days = secs / 86400;
    // ユリウス通算日ベースのグレゴリオ暦変換
    let z = days + 719468;
    let era = z / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02}", y, m, d)
}
