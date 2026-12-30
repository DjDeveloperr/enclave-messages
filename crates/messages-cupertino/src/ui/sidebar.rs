use super::*;

pub fn pane(s: &M, w: f32, controls: El, t: Theme) -> El {
    let header = row()
        .w_full()
        .center_y()
        .px(14.)
        .gap(2.)
        .child(label("Messages", PAGE_TITLE, t.text))
        .child(spacer())
        .child(
            icon_btn("settings", &icons::SETTINGS, 18., t.text2, "Settings", t)
                .on_press(|s: &mut M| s.overlay = Overlay::Settings),
        )
        .child(
            icon_btn("compose", &icons::COMPOSE, 19., t.accent, "New message", t)
                .on_press(new_message),
        );
    let mut pane = col()
        .w_full()
        .h_full()
        .child(controls)
        .child(window_titlebar_drag_area(38., header))
        .child(
            col()
                .w_full()
                .px(13.)
                .gap(10.)
                .child(search_field(
                    "find",
                    "search",
                    "clear-search",
                    "Search",
                    &s.search,
                    |s: &mut M| &mut s.search,
                    |s| s.search.clear(),
                    t,
                ))
                .child(row().w_full().justify_center().child(segmented_pill(
                    "filter",
                    &["All", "Unread"],
                    s.unread as usize,
                    |s: &mut M, i| s.unread = i == 1,
                    t,
                ))),
        );
    let (pins, rows) = s.filtered();
    let mut scroll = flex_col()
        .w_full()
        .min_h(0.)
        .mt(8.)
        .scroll(ScrollSpec::default())
        .key("chats");
    if !pins.is_empty() {
        let mut strip = col().w_full().py(6.).gap(4.);
        for group in pins.chunks(3) {
            let mut line = row().w_full().justify_center();
            for &idx in group {
                let c = &s.ui.chats[idx];
                let selected = s.ui.selected_chat_id.as_ref() == Some(&c.id);
                let short = c
                    .display_title
                    .split_whitespace()
                    .next()
                    .unwrap_or_default();
                let mut pic = avatar(s, c, 52., t);
                if selected {
                    pic = pic.outline(2., 2., t.accent);
                }
                if c.unread_count > 0 {
                    pic = pic.child(
                        el().size(12., 12.)
                            .radius(6.)
                            .fill(t.accent)
                            .border(2., t.glass.opaque)
                            .absolute(0., 0.),
                    );
                }
                let tile = col()
                    .w((w - 22.) / 3.)
                    .center()
                    .py(7.)
                    .gap(6.)
                    .radius(12.)
                    .hover(t.hover)
                    .child(pic)
                    .child(
                        label(
                            short.to_owned(),
                            SMALL_STRONG,
                            if selected { t.accent_text } else { t.text },
                        )
                        .max_w((w - 26.) / 3.)
                        .truncate(),
                    );
                line = line.child(actions(tile, c));
            }
            strip = strip.child(line);
        }
        scroll = scroll.child(strip).child(divider_subtle(t));
    }
    if rows.is_empty() && pins.is_empty() {
        scroll = scroll.child(row().w_full().pt(36.).justify_center().child(label(
            if s.unread {
                "No unread messages"
            } else {
                "No conversations"
            },
            BODY,
            t.text2,
        )));
    }
    let keys = rows.clone();
    let list = col()
        .w_full()
        .pt(6.)
        .px(7.)
        .growth(rune::GrowthSpec::default())
        .key("chat-list")
        .virtual_rows(
            rows.len(),
            76.,
            move |s: &M, i| s.ui.chats[keys[i]].id.as_str().into(),
            move |s: &M, i| chat_row(s, &s.ui.chats[rows[i]], t),
        )
        .virtual_rows_version((s.ui.chats_revision, s.unread, &s.search.text))
        .virtual_row_heights(|_: &M, _| 76.);
    pane = pane.child(scroll.child(list));
    pane
}
fn actions(tile: El, c: &ChatSummary) -> El {
    let id = c.id.clone();
    let menu = id.clone();
    let hover = id.clone();
    tile.key(format!("chat-{}", c.id))
        .cursor(Cursor::Pointer)
        .focusable(true)
        .role("button")
        .label(&c.display_title)
        .on_press(move |s: &mut M, tx: &mut Tx| {
            s.select(&id);
            tx.focus_when_shown("message", false);
        })
        .on_secondary_press(move |s: &mut M, _, _| s.overlay = Overlay::Chat(menu.clone()))
        .on_hover_change(move |s: &mut M, inside, _| {
            if inside {
                s.hover_chat = Some(hover.clone());
            } else if s.hover_chat.as_ref() == Some(&hover) {
                s.hover_chat = None;
            }
        })
}
fn chat_row(s: &M, c: &ChatSummary, t: Theme) -> El {
    let selected = s.ui.selected_chat_id.as_ref() == Some(&c.id);
    let ink = if selected { Color::WHITE } else { t.text };
    let muted = if selected {
        Color::WHITE.alpha(0.86)
    } else {
        t.text2
    };
    let mut title = row()
        .w_full()
        .center_y()
        .gap(4.)
        .child(flex_col().child(label_trunc(c.display_title.clone(), CARD_TITLE, ink)));
    if s.ui.is_muted(&c.id) {
        title = title.child(ic(&icons::BELL_OFF, 12., muted));
    }
    if s.hover_chat.as_ref() == Some(&c.id) {
        let id = c.id.clone();
        title = title.child(
            button_box("actions", 26., 19., 9., "Conversation actions")
                .hover(t.hover)
                .child(ic(&icons::MORE_HORIZONTAL, 16., ink))
                .on_press(move |s: &mut M| s.overlay = Overlay::Chat(id.clone())),
        );
    } else {
        title = title.child(label(when(c.last_message_ns, s.now, false), CAPTION, muted));
    }
    let preview = if s.ui.active_typers.contains_key(&c.id) {
        row()
            .w_full()
            .center_y()
            .gap(6.)
            .child(label("Typing", SUBHEAD, muted))
            .child(typing(t))
    } else {
        let draft = s.ui.drafts.get(&c.id).filter(|d| !d.text.is_empty());
        let message = draft
            .map(|d| format!("Draft · {}", d.text))
            .unwrap_or_else(|| c.last_preview.clone());
        label_wrap(message, SUBHEAD, muted).max_lines(2)
    };
    let line = row()
        .w_full()
        .h(74.)
        .center_y()
        .pr(10.)
        .radius(12.)
        .child(
            el().size(16., 42.)
                .center()
                .child_opt((c.unread_count > 0).then(|| {
                    el().size(7., 7.).radius(4.).fill(if selected {
                        Color::WHITE
                    } else {
                        t.accent
                    })
                })),
        )
        .child(avatar(s, c, 42., t))
        .child(flex_col().ml(10.).gap(2.).child(title).child(preview));
    let line = if selected {
        line.fill(t.accent)
    } else {
        line.hover(t.hover)
    };
    col()
        .w_full()
        .h(76.)
        .child(actions(line, c))
        .child_opt((!selected).then(|| inset_divider(68., t)))
}

pub fn menu(s: &M, id: &str, t: Theme) -> El {
    let pin = s.ui.is_pinned(id);
    let mute = s.ui.is_muted(id);
    let read = s.ui.chats.iter().any(|c| c.id == id && c.unread_count > 0);
    let items = [
        (&icons::PIN, if pin { "Unpin" } else { "Pin" }),
        (&icons::BELL_OFF, if mute { "Unmute" } else { "Mute" }),
        (
            &icons::MESSAGE,
            if read { "Mark Read" } else { "Mark Unread" },
        ),
        (&icons::TRASH, "Delete…"),
    ];
    menu_popover(
        &format!("chat-{id}"),
        182.,
        items.into_iter().enumerate().map(|(i, (icon, name))| {
            let id = id.to_owned();
            menu_row(name, Some(icon), name, None, i == 3, t).on_press(move |s: &mut M| {
                s.dismiss();
                match i {
                    0 => s.ui.toggle_pin(&id),
                    1 => s.ui.toggle_mute(&id),
                    2 if read => s.mark_read(&id),
                    2 => {
                        if let Some(c) = s.ui.chats.iter_mut().find(|c| c.id == id) {
                            c.unread_count = 1;
                            s.ui.chats_revision += 1;
                        }
                    }
                    _ => s.overlay = Overlay::Delete(id.clone()),
                }
                s.changed();
            })
        }),
        M::dismiss,
        t,
    )
}
