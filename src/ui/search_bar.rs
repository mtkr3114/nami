use iced::{
    widget::{column, container, row, text, text_input},
    Background, Color, Element, Length,
};

use crate::fs::ops::SearchResult;
use crate::message::Message;

pub fn view<'a>(query: &'a str, results: &'a [SearchResult], selected: usize) -> Element<'a, Message> {
    let count_str = if query.is_empty() {
        String::new()
    } else {
        format!("  {} 件", results.len())
    };

    let header = row![
        text("ファイル検索").size(12).color(Color::from_rgb(0.5, 0.9, 0.6)),
        text(count_str).size(11).color(Color::from_rgb(0.45, 0.55, 0.45)),
    ]
    .spacing(4);

    let input = text_input("ファイル名を入力... (Enter:移動  Esc:閉じる)", query)
        .id("search-input")
        .on_input(Message::SearchQueryChanged)
        .on_submit(Message::SearchConfirm)
        .padding(8)
        .size(14);

    let result_rows: Vec<Element<Message>> = results
        .iter()
        .enumerate()
        .map(|(i, result)| {
            let is_sel = i == selected;
            let bg = if is_sel {
                Color::from_rgb(0.18, 0.35, 0.65)
            } else {
                Color::TRANSPARENT
            };
            let icon = if result.is_dir { "▶ " } else { "  " };
            let name_color = if result.is_dir {
                Color::from_rgb(0.53, 0.81, 1.0)
            } else {
                Color::from_rgb(0.9, 0.9, 0.9)
            };
            let rel_color = Color::from_rgb(0.45, 0.45, 0.5);

            let row_content = row![
                text(format!("{}{}", icon, result.name))
                    .size(13)
                    .color(name_color)
                    .width(Length::Fill),
                text(result.relative.clone())
                    .size(11)
                    .color(rel_color),
            ]
            .width(Length::Fill);

            container(row_content)
                .width(Length::Fill)
                .padding([3, 8])
                .style(move |_theme| container::Style {
                    background: Some(Background::Color(bg)),
                    ..Default::default()
                })
                .into()
        })
        .collect();

    let results_col = column(result_rows).width(Length::Fill);

    container(column![header, input, results_col].spacing(4))
        .width(Length::Fill)
        .padding(8)
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.07, 0.12, 0.09))),
            border: iced::Border {
                color: Color::from_rgb(0.25, 0.5, 0.3),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}
