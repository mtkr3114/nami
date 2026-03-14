use iced::{
    widget::{column, container, row, scrollable, text},
    Background, Color, Element, Length,
};

use crate::message::Message;

pub fn view() -> Element<'static, Message> {
    let sections: &[(&str, &[(&str, &str)])] = &[
        ("ナビゲーション", &[
            ("↑ / ↓",          "カーソル移動"),
            ("Enter",           "開く / 決定"),
            ("Backspace",       "親フォルダへ"),
            ("Tab",             "ペイン切り替え"),
            ("Alt+← / Alt+→",  "戻る / 進む"),
        ]),
        ("ファイル操作", &[
            ("F2",              "名前変更"),
            ("F5",              "コピー（反対ペインへ）"),
            ("F6",              "移動（反対ペインへ）"),
            ("F7",              "新規フォルダ作成"),
            ("Shift+F7",        "新規ファイル作成"),
            ("F8",              "完全削除（確認あり）"),
            ("Delete",          "ゴミ箱へ送る"),
            ("Alt+Enter",       "プロパティ表示"),
        ]),
        ("複数選択", &[
            ("Space",           "選択トグル"),
            ("Shift+↑ / ↓",    "範囲選択"),
            ("Ctrl+A",          "全選択"),
        ]),
        ("クリップボード", &[
            ("Ctrl+C",          "コピー"),
            ("Ctrl+X",          "カット"),
            ("Ctrl+V",          "貼り付け"),
            ("Ctrl+Shift+C",    "パスをテキストコピー"),
        ]),
        ("表示 / ソート", &[
            ("Ctrl+S",          "ソートキー切り替え（名前→サイズ→日付）"),
            ("Ctrl+Shift+S",    "ソート方向切り替え（昇順↔降順）"),
            ("Ctrl+H",          "隠しファイルの表示/非表示"),
            ("/",               "ファイルフィルタ"),
        ]),
        ("ジャンプ / 移動", &[
            ("Ctrl+J",          "頻度学習ジャンプ"),
            ("Ctrl+F",          "再帰ファイル検索"),
            ("Ctrl+L",          "パス直接入力"),
            ("Ctrl+D",          "ドライブ選択"),
        ]),
        ("その他", &[
            ("Ctrl+T",          "ターミナルをここで開く"),
            ("Ctrl+R",          "手動更新"),
            ("?",               "このヘルプを表示"),
            ("Esc",             "オーバーレイを閉じる"),
        ]),
    ];

    let key_color   = Color::from_rgb(0.5, 0.9, 0.6);
    let desc_color  = Color::from_rgb(0.85, 0.85, 0.9);
    let head_color  = Color::from_rgb(0.7, 0.8, 1.0);
    let dim_color   = Color::from_rgb(0.4, 0.4, 0.5);

    let mut rows: Vec<Element<Message>> = vec![
        text("ショートカット一覧")
            .size(14)
            .color(Color::from_rgb(0.85, 0.85, 1.0))
            .into(),
    ];

    for (section, items) in sections {
        rows.push(
            text(*section).size(12).color(head_color).into(),
        );
        rows.push(
            container(
                column(
                    items.iter().map(|(key, desc)| {
                        row![
                            text(key.to_owned()).size(12).color(key_color).width(160),
                            text(desc.to_owned()).size(12).color(desc_color),
                        ]
                        .spacing(8)
                        .into()
                    })
                    .collect::<Vec<_>>(),
                )
                .spacing(2),
            )
            .padding([2, 12])
            .into(),
        );
    }

    rows.push(
        text("Esc:閉じる")
            .size(11)
            .color(dim_color)
            .into(),
    );

    container(
        scrollable(
            column(rows).spacing(6).width(Length::Fill),
        )
        .height(Length::Fixed(420.0)),
    )
    .width(Length::Fill)
    .padding([8, 14])
    .style(|_theme| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.06, 0.08, 0.14))),
        border: iced::Border {
            color: Color::from_rgb(0.4, 0.5, 0.9),
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    })
    .into()
}
