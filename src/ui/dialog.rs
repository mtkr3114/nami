use std::time::UNIX_EPOCH;

use iced::{
    widget::{button, column, container, row, text, text_input},
    Background, Color, Element, Length,
};

use crate::state::{CopyMoveMode, DialogState};
use crate::message::Message;

pub fn view(state: &DialogState) -> Element<'_, Message> {
    let content: Element<Message> = match state {
        DialogState::Rename { value, .. } => {
            let input = text_input("新しい名前...", value)
                .id("dialog-input")
                .on_input(Message::FileOpRenameChanged)
                .on_submit(Message::FileOpRenameConfirm)
                .padding(8)
                .size(14);
            column![
                text("名前の変更").size(13).color(Color::from_rgb(0.85, 0.85, 1.0)),
                input,
                hint_text("Enter:確定  Esc:キャンセル"),
            ]
            .spacing(6)
            .into()
        }

        DialogState::Delete { targets } => {
            let msg = if targets.len() == 1 {
                let name = targets[0].file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| targets[0].to_string_lossy().into_owned());
                format!("\"{}\" を削除しますか？", name)
            } else {
                format!("{} 個のアイテムを削除しますか？", targets.len())
            };
            let confirm_btn = button(text("削除").size(13).color(Color::from_rgb(1.0, 0.4, 0.4)))
                .on_press(Message::FileOpDeleteConfirm)
                .padding([4, 14])
                .style(|_t, _s| iced::widget::button::Style {
                    background: Some(Background::Color(Color::from_rgb(0.35, 0.1, 0.1))),
                    border: iced::Border {
                        color: Color::from_rgb(0.7, 0.2, 0.2),
                        width: 1.0,
                        radius: 3.0.into(),
                    },
                    ..Default::default()
                });
            let cancel_btn = button(text("キャンセル").size(13).color(Color::from_rgb(0.7, 0.7, 0.7)))
                .on_press(Message::FileOpDialogClose)
                .padding([4, 14])
                .style(|_t, _s| iced::widget::button::Style {
                    background: Some(Background::Color(Color::from_rgb(0.2, 0.2, 0.25))),
                    border: iced::Border {
                        color: Color::from_rgb(0.4, 0.4, 0.5),
                        width: 1.0,
                        radius: 3.0.into(),
                    },
                    ..Default::default()
                });
            column![
                text(msg).size(13).color(Color::from_rgb(1.0, 0.75, 0.75)),
                row![confirm_btn, cancel_btn].spacing(10),
                hint_text("Enter:削除  Esc:キャンセル"),
            ]
            .spacing(8)
            .into()
        }

        DialogState::NewFolder { value } => {
            let input = text_input("フォルダ名...", value)
                .id("dialog-input")
                .on_input(Message::FileOpNewFolderChanged)
                .on_submit(Message::FileOpNewFolderConfirm)
                .padding(8)
                .size(14);
            column![
                text("新規フォルダ").size(13).color(Color::from_rgb(0.85, 0.85, 1.0)),
                input,
                hint_text("Enter:作成  Esc:キャンセル"),
            ]
            .spacing(6)
            .into()
        }

        DialogState::OverwriteConfirm { conflict_names, mode, .. } => {
            let op_label = match mode {
                CopyMoveMode::Copy | CopyMoveMode::PasteCopy => "コピー",
                CopyMoveMode::Move | CopyMoveMode::PasteCut => "移動",
            };
            let count = conflict_names.len();
            let mut names_text = String::new();
            for name in conflict_names.iter().take(5) {
                names_text.push_str(&format!("• {}\n", name));
            }
            if count > 5 {
                names_text.push_str(&format!("… 他{}件", count - 5));
            }
            let confirm_btn = button(text("上書き").size(13).color(Color::from_rgb(1.0, 0.7, 0.3)))
                .on_press(Message::FileOpOverwriteConfirm)
                .padding([4, 14])
                .style(|_t, _s| iced::widget::button::Style {
                    background: Some(Background::Color(Color::from_rgb(0.3, 0.18, 0.05))),
                    border: iced::Border {
                        color: Color::from_rgb(0.7, 0.45, 0.1),
                        width: 1.0,
                        radius: 3.0.into(),
                    },
                    ..Default::default()
                });
            let cancel_btn = button(text("キャンセル").size(13).color(Color::from_rgb(0.7, 0.7, 0.7)))
                .on_press(Message::FileOpDialogClose)
                .padding([4, 14])
                .style(|_t, _s| iced::widget::button::Style {
                    background: Some(Background::Color(Color::from_rgb(0.2, 0.2, 0.25))),
                    border: iced::Border {
                        color: Color::from_rgb(0.4, 0.4, 0.5),
                        width: 1.0,
                        radius: 3.0.into(),
                    },
                    ..Default::default()
                });
            column![
                text(format!("{}個のファイルが既に存在します", count))
                    .size(13)
                    .color(Color::from_rgb(1.0, 0.8, 0.4)),
                text(names_text.trim_end().to_owned())
                    .size(12)
                    .color(Color::from_rgb(0.75, 0.75, 0.85)),
                text(format!("上書き{}しますか？", op_label))
                    .size(13)
                    .color(Color::from_rgb(0.85, 0.85, 1.0)),
                row![confirm_btn, cancel_btn].spacing(10),
                hint_text("Enter:上書き  Esc:キャンセル"),
            ]
            .spacing(6)
            .into()
        }

        DialogState::Properties { name, path, is_dir, size, modified } => {
            let kind = if *is_dir { "フォルダ" } else { "ファイル" };
            let size_str = if *is_dir {
                format!("{} ({})", format_size(*size), kind)
            } else {
                format_size(*size)
            };
            let date_str = modified
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| format_date_secs(d.as_secs()))
                .unwrap_or_else(|| "--".to_owned());
            let dim = Color::from_rgb(0.6, 0.6, 0.7);
            let val = Color::from_rgb(0.9, 0.9, 1.0);
            column![
                text("プロパティ").size(13).color(Color::from_rgb(0.85, 0.85, 1.0)),
                prop_row("名前", name.clone(), val, dim),
                prop_row("パス", path.to_string_lossy().to_string(), val, dim),
                prop_row("種別", kind.to_owned(), val, dim),
                prop_row("サイズ", size_str, val, dim),
                prop_row("更新日時", date_str, val, dim),
                hint_text("Esc:閉じる"),
            ]
            .spacing(4)
            .into()
        }

        DialogState::NewFile { value } => {
            let input = text_input("ファイル名...", value)
                .id("dialog-input")
                .on_input(Message::FileOpNewFileChanged)
                .on_submit(Message::FileOpNewFileConfirm)
                .padding(8)
                .size(14);
            column![
                text("新規ファイル").size(13).color(Color::from_rgb(0.85, 0.85, 1.0)),
                input,
                hint_text("Enter:作成  Esc:キャンセル"),
            ]
            .spacing(6)
            .into()
        }
    };

    container(content)
        .width(Length::Fill)
        .padding([6, 12])
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.08, 0.1, 0.18))),
            border: iced::Border {
                color: Color::from_rgb(0.4, 0.5, 0.9),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

fn hint_text(s: &str) -> iced::widget::Text<'_> {
    text(s).size(11).color(Color::from_rgb(0.45, 0.45, 0.55))
}

fn prop_row(label: &str, value: String, val_color: Color, label_color: Color) -> Element<'static, crate::message::Message> {
    row![
        text(format!("{}: ", label)).size(12).color(label_color).width(70),
        text(value).size(12).color(val_color),
    ]
    .into()
}

fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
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

fn format_date_secs(secs: u64) -> String {
    let days = secs / 86400;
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
    let h = (secs % 86400) / 3600;
    let min = (secs % 3600) / 60;
    format!("{:04}-{:02}-{:02} {:02}:{:02}", y, m, d, h, min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_size_bytes() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1023), "1023 B");
    }

    #[test]
    fn format_size_kb() {
        assert_eq!(format_size(1024), "1.0 KB");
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
    fn format_date_secs_epoch() {
        assert_eq!(format_date_secs(0), "1970-01-01 00:00");
    }

    #[test]
    fn format_date_secs_known() {
        // 2024-03-14 00:00:00 UTC = 1710374400
        assert_eq!(format_date_secs(1710374400), "2024-03-14 00:00");
    }

    #[test]
    fn format_date_secs_with_time() {
        // 2024-03-14 13:45 UTC = 1710374400 + 13*3600 + 45*60 = 1710374400 + 49500 = 1710423900
        assert_eq!(format_date_secs(1710374400 + 13 * 3600 + 45 * 60), "2024-03-14 13:45");
    }

    #[test]
    fn format_date_secs_leap_day() {
        // 2024-02-29 00:00:00 UTC = 1709164800
        assert_eq!(format_date_secs(1709164800), "2024-02-29 00:00");
    }
}
