use iced::widget::{button, container, image, mouse_area, row, text};
use iced::{Background, Color, Element, Length};

use crate::message::Message;

static ICON_BYTES: &[u8] = include_bytes!("../../nami.ico");

pub fn view<'a>() -> Element<'a, Message> {
    let icon_handle = image::Handle::from_bytes(ICON_BYTES);
    let icon_widget = container(
        image(icon_handle).width(18).height(18),
    )
    .padding([0, 8]);

    let drag_region = mouse_area(
        container(row![icon_widget].align_y(iced::alignment::Vertical::Center))
            .center_y(Length::Fill)
            .width(Length::Fill),
    )
    .on_press(Message::TitleBarDrag);

    let btn_min = button(text("─").size(11).color(Color::WHITE))
        .on_press(Message::WindowMinimize)
        .padding([0, 14])
        .height(crate::config::TITLE_BAR_HEIGHT)
        .style(|_, status| {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Some(Background::Color(Color::from_rgb(0.25, 0.25, 0.25)))
                }
                _ => None,
            };
            button::Style { background: bg, ..Default::default() }
        });

    let btn_max = button(text("□").size(11).color(Color::WHITE))
        .on_press(Message::WindowToggleMaximize)
        .padding([0, 14])
        .height(crate::config::TITLE_BAR_HEIGHT)
        .style(|_, status| {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Some(Background::Color(Color::from_rgb(0.25, 0.25, 0.25)))
                }
                _ => None,
            };
            button::Style { background: bg, ..Default::default() }
        });

    let btn_close = button(text("×").size(13).color(Color::WHITE))
        .on_press(Message::AppQuit)
        .padding([0, 16])
        .height(crate::config::TITLE_BAR_HEIGHT)
        .style(|_, status| {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Some(Background::Color(Color::from_rgb(0.80, 0.15, 0.15)))
                }
                _ => None,
            };
            button::Style { background: bg, ..Default::default() }
        });

    container(
        row![drag_region, btn_min, btn_max, btn_close].align_y(iced::alignment::Vertical::Center),
    )
    .width(Length::Fill)
    .height(crate::config::TITLE_BAR_HEIGHT)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.10, 0.10, 0.10))),
        ..Default::default()
    })
    .into()
}
