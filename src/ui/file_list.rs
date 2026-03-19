use std::time::{SystemTime, UNIX_EPOCH};

use iced::{
    widget::{button, column, container, mouse_area, row, scrollable, text, text_input},
    Background, Color, Element, Length,
};
use iced::widget::pane_grid;

use crate::git::status::GitInfo;
use crate::message::Message;
use crate::ui::pane::{PaneState, SortKey};

pub fn view<'a>(
    state: &'a PaneState,
    is_active: bool,
    pane: pane_grid::Pane,
    git_info: Option<&'a GitInfo>,
    filter: Option<&'a str>,
    cut_paths: &'a [std::path::PathBuf],
    inline_rename: Option<(usize, &'a str)>,
) -> Element<'a, Message> {
    let filter_lower = filter.map(|f| f.to_lowercase());

    // ── ヘッダ行 ──
    let header = {
        let arrow = |key: SortKey| -> &'static str {
            if state.sort_key == key {
                if state.sort_asc { " ↑" } else { " ↓" }
            } else {
                ""
            }
        };
        let hdr_color = |key: SortKey| -> Color {
            if state.sort_key == key {
                Color::from_rgb(0.5, 0.9, 0.5)
            } else {
                Color::from_rgb(0.45, 0.55, 0.45)
            }
        };
        let hdr_btn = |label: &str, key: SortKey, width: Length| -> Element<'a, Message> {
            let label = format!("{}{}", label, arrow(key));
            let color = hdr_color(key);
            button(text(label).size(11).color(color))
                .on_press(Message::SortByColumn(pane, key))
                .width(width)
                .padding([2, 8])
                .style(|_t, _s| iced::widget::button::Style {
                    background: Some(Background::Color(Color::from_rgb(0.07, 0.11, 0.07))),
                    border: iced::Border::default(),
                    ..Default::default()
                })
                .into()
        };
        container(
            row![
                hdr_btn("名前", SortKey::Name, Length::Fill),
                hdr_btn("サイズ", SortKey::Size, Length::Fixed(70.0)),
                hdr_btn("日時", SortKey::Date, Length::Fixed(90.0)),
            ]
            .width(Length::Fill),
        )
        .width(Length::Fill)
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.07, 0.11, 0.07))),
            border: iced::Border {
                color: Color::from_rgb(0.2, 0.35, 0.2),
                width: 0.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
    };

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
            let is_symlink = entry.symlink_target.is_some();
            let prefix = if entry.is_dir { if is_symlink { "▷ " } else { "▶ " } } else { file_icon(&entry.name) };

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

            let is_renaming = inline_rename.map(|(idx, _)| idx) == Some(i);
            let git_text = text(git_label).size(12).color(git_color);
            let size_text = text(size_str).size(12).color(dim).width(70);
            let date_text = text(date_str).size(12).color(dim).width(90);

            let name_col: Element<Message> = if is_renaming {
                let rename_val = inline_rename.map(|(_, v)| v).unwrap_or("");
                row![
                    text(prefix).size(14).color(text_color),
                    text_input("", rename_val)
                        .id("inline-rename")
                        .on_input(Message::FileOpRenameChanged)
                        .on_submit(Message::FileOpRenameConfirm)
                        .size(14)
                        .style(|_t, _s| text_input::Style {
                            background: iced::Background::Color(Color::from_rgb(0.12, 0.22, 0.38)),
                            border: iced::Border {
                                color: Color::from_rgb(0.4, 0.6, 1.0),
                                width: 1.0,
                                radius: 2.0.into(),
                            },
                            icon: Color::WHITE,
                            placeholder: Color::from_rgb(0.5, 0.5, 0.6),
                            value: Color::WHITE,
                            selection: Color::from_rgb(0.2, 0.45, 0.8),
                        })
                        .width(Length::Fill),
                ]
                .width(Length::Fill)
                .into()
            } else {
                let sym_suffix: Element<Message> = if let Some(target) = &entry.symlink_target {
                    let target_str = format!(" → {}", target.display());
                    text(target_str).size(11).color(Color::from_rgb(0.5, 0.5, 0.55)).into()
                } else {
                    text("").into()
                };
                row![
                    text(format!("{}{}", prefix, entry.name)).size(14).color(text_color),
                    sym_suffix,
                    git_text,
                ]
                .width(Length::Fill)
                .into()
            };

            mouse_area(
                container(
                    row![
                        name_col,
                        size_text,
                        date_text,
                    ]
                    .width(Length::Fill),
                )
                .width(Length::Fill)
                .padding([2, 8])
                .style(move |_theme| container::Style {
                    background: Some(Background::Color(bg_color)),
                    ..Default::default()
                }),
            )
            .on_press(Message::FileSelected(pane, i))
            .on_right_press(Message::ContextMenuOpen(pane, Some(i)))
            .into()
        })
        .collect();

    column![
        header,
        scrollable(column(entries).width(Length::Fill).spacing(0))
            .id(scrollable::Id::new(state.scroll_key.clone()))
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn file_icon(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "rs" | "c" | "cpp" | "h" | "hpp" | "py" | "js" | "ts" | "jsx" | "tsx"
        | "go" | "java" | "cs" | "rb" | "php" | "swift" | "kt" | "scala"
        | "toml" | "yaml" | "yml" | "json" | "xml" | "html" | "css" | "scss" => "◈ ",
        "txt" | "md" | "log" | "csv" | "ini" | "conf" | "cfg" => "≡ ",
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "svg" | "ico" | "webp" | "tiff" => "□ ",
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "wma" => "♪ ",
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" => "▷ ",
        "zip" | "7z" | "tar" | "gz" | "bz2" | "xz" | "rar" | "cab" => "◉ ",
        "exe" | "msi" | "bat" | "cmd" | "ps1" | "sh" => "◆ ",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" => "≡ ",
        _ => "· ",
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn format_size_bytes() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(500), "500 B");
        assert_eq!(format_size(1023), "1023 B");
    }

    #[test]
    fn format_size_kb() {
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(1536), "1.5 KB");
    }

    #[test]
    fn format_size_mb() {
        assert_eq!(format_size(1024 * 1024), "1.0 MB");
    }

    #[test]
    fn format_size_gb() {
        assert_eq!(format_size(1024 * 1024 * 1024), "1.0 GB");
    }

    #[test]
    fn format_date_epoch() {
        let t = UNIX_EPOCH;
        assert_eq!(format_date(t), "1970-01-01");
    }

    #[test]
    fn format_date_known() {
        // 2024-03-14 00:00:00 UTC = 1710374400
        let t = UNIX_EPOCH + Duration::from_secs(1710374400);
        assert_eq!(format_date(t), "2024-03-14");
    }

    #[test]
    fn format_date_leap_day() {
        // 2024-02-29 00:00:00 UTC = 1709164800
        let t = UNIX_EPOCH + Duration::from_secs(1709164800);
        assert_eq!(format_date(t), "2024-02-29");
    }
}
