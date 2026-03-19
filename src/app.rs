use std::path::PathBuf;

use iced::{
    event,
    keyboard::{Event as KeyEvent},
    mouse::Event as MouseEvent,
    widget::{button, column, container, pane_grid, row, text, text_input},
    Background, Border, Color, Element, Event, Length, Subscription,
    window,
};

use crate::fs::watch_sub;
use crate::message::Message;
use crate::state::{App, ClipboardOp};
use crate::ui::pane::TabPane;
use crate::ui::{context_menu, dialog, drive_menu, file_list, filter_bar, help, jump_bar, path_input, preview, recent, search_bar, sidebar, status_bar, title_bar};

fn event_listener(
    ev: Event,
    _status: event::Status,
    win: window::Id,
) -> Option<Message> {
    match ev {
        Event::Keyboard(KeyEvent::KeyPressed { key, modifiers, .. }) => {
            Some(Message::RawKeyPress(key, modifiers))
        }
        Event::Window(iced::window::Event::Resized(size)) => {
            Some(Message::WindowResized(win, size.width, size.height))
        }
        Event::Mouse(MouseEvent::CursorMoved { position }) => {
            Some(Message::CursorMoved(win, position.x, position.y))
        }
        Event::Mouse(MouseEvent::ButtonPressed(_)) => {
            Some(Message::MousePressed(win))
        }
        Event::Window(iced::window::Event::CloseRequested) => {
            Some(Message::AppQuit)
        }
        _ => None,
    }
}

impl App {
    /// daemon モード: window::Id を受け取り、ポップアップかメインかで描画を分岐
    pub fn view(&self, window: window::Id) -> Element<'_, Message> {
        if Some(window) == self.context_menu_window {
            return context_menu::view_popup(self);
        }
        self.view_main()
    }

    fn tab_bar<'a>(&self, tab_pane: &'a TabPane, pane: iced::widget::pane_grid::Pane) -> Element<'a, Message> {
        let is_active_pane = pane == self.active_pane;
        let mut tabs: Vec<Element<Message>> = tab_pane.tabs.iter().enumerate().map(|(i, ps)| {
            let label = ps.current_dir.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| ps.current_dir.to_string_lossy().into_owned());
            let is_active_tab = i == tab_pane.active_tab && is_active_pane;
            let bg = if is_active_tab {
                Color::from_rgb(0.20, 0.20, 0.28)
            } else {
                Color::from_rgb(0.12, 0.12, 0.16)
            };
            let fg = if is_active_tab { Color::WHITE } else { Color::from_rgb(0.6, 0.6, 0.65) };
            button(text(label).size(12).color(fg))
                .on_press(Message::SwitchTab(pane, i))
                .padding([3, 10])
                .style(move |_t, _s| button::Style {
                    background: Some(Background::Color(bg)),
                    border: Border { color: Color::from_rgb(0.3, 0.3, 0.4), width: 1.0, radius: 0.0.into() },
                    ..Default::default()
                })
                .into()
        }).collect();
        // 新規タブボタン
        tabs.push(
            button(text("+").size(12).color(Color::from_rgb(0.5, 0.8, 0.5)))
                .on_press(Message::NewTab(pane))
                .padding([3, 8])
                .style(|_t, _s| button::Style {
                    background: Some(Background::Color(Color::from_rgb(0.10, 0.14, 0.10))),
                    border: Border { color: Color::from_rgb(0.2, 0.4, 0.2), width: 1.0, radius: 0.0.into() },
                    ..Default::default()
                })
                .into()
        );
        // タブが2枚以上なら閉じるボタン
        if tab_pane.tabs.len() > 1 {
            tabs.push(
                button(text("×").size(12).color(Color::from_rgb(0.8, 0.4, 0.4)))
                    .on_press(Message::CloseTab(pane))
                    .padding([3, 8])
                    .style(|_t, _s| button::Style {
                        background: Some(Background::Color(Color::from_rgb(0.16, 0.10, 0.10))),
                        border: Border { color: Color::from_rgb(0.4, 0.2, 0.2), width: 1.0, radius: 0.0.into() },
                        ..Default::default()
                    })
                    .into()
            );
        }
        row(tabs).into()
    }

    fn address_bar<'a>(&self, tab_pane: &'a TabPane, pane: iced::widget::pane_grid::Pane) -> Element<'a, Message> {
        if self.address_editing == Some(pane) {
            text_input("パスを入力...", &self.address_value)
                .id("address-bar-input")
                .on_input(Message::AddressBarChanged)
                .on_submit(Message::AddressBarConfirm)
                .padding([4, 8])
                .size(12)
                .style(|_t, _s| text_input::Style {
                    background: Background::Color(Color::from_rgb(0.08, 0.12, 0.18)),
                    border: Border { color: Color::from_rgb(0.3, 0.5, 0.8), width: 1.0, radius: 0.0.into() },
                    icon: Color::WHITE,
                    placeholder: Color::from_rgb(0.4, 0.4, 0.5),
                    value: Color::WHITE,
                    selection: Color::from_rgb(0.2, 0.4, 0.7),
                })
                .into()
        } else {
            let dir_str = tab_pane.active().current_dir.to_string_lossy().into_owned();
            button(text(dir_str).size(12).color(Color::from_rgb(0.7, 0.85, 1.0)))
                .on_press(Message::AddressBarClick(pane))
                .padding([4, 8])
                .width(Length::Fill)
                .style(|_t, _s| button::Style {
                    background: Some(Background::Color(Color::from_rgb(0.08, 0.10, 0.14))),
                    border: Border { color: Color::from_rgb(0.2, 0.25, 0.35), width: 1.0, radius: 0.0.into() },
                    ..Default::default()
                })
                .into()
        }
    }

    fn address_completion_view(&self) -> Element<'_, Message> {
        let rows: Vec<Element<Message>> = self.address_completions
            .iter()
            .enumerate()
            .map(|(i, path)| {
                let is_sel = i == self.address_completion_selected;
                let bg = if is_sel {
                    Color::from_rgb(0.18, 0.35, 0.65)
                } else {
                    Color::TRANSPARENT
                };
                let display = path.trim_end_matches('\\');
                let label = PathBuf::from(display)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| display.to_string());
                button(
                    row![
                        text(format!("  {}", label)).size(13).color(Color::from_rgb(0.88, 0.88, 0.92)),
                        text(format!("  {}", display)).size(11).color(Color::from_rgb(0.45, 0.55, 0.7)),
                    ]
                )
                .on_press(Message::AddressBarCompletionSelect(i))
                .width(Length::Fill)
                .padding([4, 8])
                .style(move |_t, _s| iced::widget::button::Style {
                    background: Some(Background::Color(bg)),
                    border: iced::Border::default(),
                    ..Default::default()
                })
                .into()
            })
            .collect();

        container(column(rows))
            .width(Length::Fill)
            .padding([2, 0])
            .style(|_theme| container::Style {
                background: Some(Background::Color(Color::from_rgb(0.10, 0.10, 0.16))),
                border: iced::Border {
                    color: Color::from_rgb(0.3, 0.4, 0.6),
                    width: 1.0,
                    radius: 0.0.into(),
                },
                ..Default::default()
            })
            .into()
    }

    fn view_main(&self) -> Element<'_, Message> {
        let active_dir_path = self.panes.get(self.active_pane).map(|tp| tp.active().current_dir.as_path());
        let side = sidebar::view(active_dir_path, &self.bookmarks.entries);

        let main_row = if self.single_pane {
            // シングルペイン: アクティブペインのみ表示
            let pane = self.active_pane;
            if let Some(tab_pane) = self.panes.get(pane) {
                let state = tab_pane.active();
                let filter = if self.filter_open { Some(self.filter_value.as_str()) } else { None };
                let cut_paths: &[PathBuf] = match &self.clipboard {
                    Some(ClipboardOp::Cut(paths)) => paths.as_slice(),
                    _ => &[],
                };
                let inline_rename = self.inline_rename.as_ref()
                    .filter(|(p, _, _, _)| *p == pane)
                    .map(|(_, idx, _, val)| (*idx, val.as_str()));
                let mut pane_items: Vec<Element<Message>> = vec![
                    self.tab_bar(tab_pane, pane).into(),
                    self.address_bar(tab_pane, pane).into(),
                ];
                if self.address_editing == Some(pane) && !self.address_completions.is_empty() {
                    pane_items.push(self.address_completion_view());
                }
                pane_items.push(file_list::view(state, true, pane, self.git_info.as_ref(), filter, cut_paths, inline_rename).into());
                let content = column(pane_items).height(Length::Fill);
                row![side, content].height(Length::Fill)
            } else {
                row![side].height(Length::Fill)
            }
        } else {
            // デュアルペイン
            let grid = pane_grid(&self.panes, |pane, tab_pane, _maximized| {
                let is_active = pane == self.active_pane;
                let state = tab_pane.active();
                let git = if is_active { self.git_info.as_ref() } else { self.other_git_info.as_ref() };
                let filter = if is_active && self.filter_open { Some(self.filter_value.as_str()) } else { None };
                let cut_paths: &[PathBuf] = match &self.clipboard {
                    Some(ClipboardOp::Cut(paths)) => paths.as_slice(),
                    _ => &[],
                };
                let inline_rename = self.inline_rename.as_ref()
                    .filter(|(p, _, _, _)| *p == pane)
                    .map(|(_, idx, _, val)| (*idx, val.as_str()));
                let tab_bar = self.tab_bar(tab_pane, pane);
                let addr_bar = self.address_bar(tab_pane, pane);
                let mut content_items: Vec<Element<Message>> = vec![addr_bar.into()];
                if self.address_editing == Some(pane) && !self.address_completions.is_empty() {
                    content_items.push(self.address_completion_view());
                }
                content_items.push(file_list::view(state, is_active, pane, git, filter, cut_paths, inline_rename).into());
                let content = column(content_items).height(Length::Fill);
                let title_bar = pane_grid::TitleBar::new(tab_bar).padding(0);
                pane_grid::Content::new(content).title_bar(title_bar)
            })
            .on_click(Message::PaneClicked)
            .on_resize(10, Message::PaneResized);
            row![side, grid].height(Length::Fill)
        };

        let status = status_bar::view(self);

        let mut col: Vec<Element<Message>> = vec![title_bar::view(), main_row.into()];
        if self.path_input_open {
            col.push(path_input::view(&self.path_input_value));
        }
        if self.drive_open {
            col.push(drive_menu::view(&self.available_drives));
        }
        if self.jump_open {
            col.push(jump_bar::view(&self.jump_query, &self.jump_results, self.jump_selected));
        }
        if self.filter_open {
            let (hit, total) = self.panes.get(self.active_pane)
                .map(|tp| {
                    let s = tp.active();
                    let total = s.entries.len();
                    let hit = if self.filter_value.is_empty() {
                        total
                    } else {
                        let f = self.filter_value.to_lowercase();
                        s.entries.iter().filter(|e| e.name.to_lowercase().contains(&f)).count()
                    };
                    (hit, total)
                })
                .unwrap_or((0, 0));
            col.push(filter_bar::view(&self.filter_value, hit, total));
        }
        if self.search_open {
            col.push(search_bar::view(&self.search_query, &self.search_results, self.search_selected));
        }
        if self.help_open {
            col.push(help::view());
        }
        if let Some(dlg) = &self.dialog {
            col.push(dialog::view(dlg));
        }
        if self.recent_open {
            col.push(recent::view(self.recent_entries.clone(), self.recent_selected));
        }
        if let Some((filename, content)) = &self.preview {
            col.push(preview::view(filename, content));
        }
        col.push(status);

        column(col).into()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let dirs: Vec<PathBuf> = self.panes.iter()
            .map(|(_, tp)| tp.active().current_dir.clone())
            .collect();
        Subscription::batch([
            event::listen_with(event_listener),
            watch_sub::watch(dirs),
        ])
    }
}
