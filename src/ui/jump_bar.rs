use iced::{
    widget::{column, container, row, text, text_input},
    Background, Color, Element, Length,
};

use crate::jump::db::JumpEntry;
use crate::message::Message;

pub fn view<'a>(query: &'a str, results: &'a [JumpEntry], selected: usize) -> Element<'a, Message> {
    let input = text_input("パスの一部を入力... (Enter:移動  Esc:閉じる)", query)
        .id("jump-input")
        .on_input(Message::JumpQueryChanged)
        .on_submit(Message::JumpConfirm)
        .padding(8)
        .size(14);

    let result_rows: Vec<Element<Message>> = results
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            let is_sel = i == selected;
            let bg = if is_sel {
                Color::from_rgb(0.18, 0.35, 0.65)
            } else {
                Color::TRANSPARENT
            };

            let path_str = entry.path.to_string_lossy().into_owned();
            let score_str = format!("{:.1}", entry.score_display());

            let row_content = row![
                text(format!("  {}", path_str)).size(13).color(Color::from_rgb(0.9, 0.9, 0.9)),
                text(format!(" [{}]", score_str)).size(11).color(Color::from_rgb(0.5, 0.5, 0.5)),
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

    container(column![input, results_col].spacing(4))
        .width(Length::Fill)
        .padding(8)
        .style(|_theme| container::Style {
            background: Some(Background::Color(Color::from_rgb(0.1, 0.1, 0.16))),
            border: iced::Border {
                color: Color::from_rgb(0.3, 0.3, 0.5),
                width: 1.0,
                radius: 4.0.into(),
            },
            ..Default::default()
        })
        .into()
}
