use iced::{
    widget::{column, container, text},
    Background, Color, Element, Length,
};

use crate::message::Message;

pub fn view(paths: Vec<String>, selected: usize) -> Element<'static, Message> {
    let title = text("最近使ったディレクトリ  (↑↓:選択  Enter:移動  Esc:閉じる)")
        .size(12)
        .color(Color::from_rgb(0.5, 0.5, 0.6));

    let rows: Vec<Element<Message>> = paths
        .into_iter()
        .enumerate()
        .map(|(i, path_str)| {
            let is_sel = i == selected;
            let bg = if is_sel {
                Color::from_rgb(0.18, 0.35, 0.65)
            } else {
                Color::TRANSPARENT
            };
            container(
                text(format!("  {}", path_str))
                    .size(13)
                    .color(Color::from_rgb(0.9, 0.9, 0.9)),
            )
            .width(Length::Fill)
            .padding([3, 8])
            .style(move |_theme| container::Style {
                background: Some(Background::Color(bg)),
                ..Default::default()
            })
            .into()
        })
        .collect();

    let list = column(rows).width(Length::Fill);

    container(column![title, list].spacing(4))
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
