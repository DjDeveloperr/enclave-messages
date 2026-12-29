use super::*;

pub fn recipients(s: &M, t: Theme, narrow: bool) -> El {
    let header = row()
        .w_full()
        .center_y()
        .gap(8.)
        .px(18.)
        .child_opt(narrow.then(|| back(t)))
        .child(label("New Message", TITLE2, t.text));
    let mut to = row()
        .key("address")
        .w_full()
        .center_y()
        .flex_wrap()
        .px(18.)
        .py(9.)
        .gap(6.)
        .child(label("To:", BODY_STRONG, t.text2));
    for p in &s.ui.new_chat_recipients {
        let (status, ink) = match s.ui.reachability_cache.get(p) {
            Some(
                ReachabilityState::ReachablePq3 { .. }
                | ReachabilityState::ReachableClassical { .. },
            ) => ("iMessage", t.accent_text),
            Some(ReachabilityState::Unregistered) => ("Unavailable", t.text2),
            Some(ReachabilityState::Error(_)) => ("Unknown", t.text2),
            _ => ("Checking…", t.text2),
        };
        let id = p.clone();
        to = to.child(
            row()
                .center_y()
                .h(28.)
                .px(10.)
                .gap(6.)
                .radius(14.)
                .fill(ink.alpha(0.13))
                .child(
                    label(s.ui.display_name_for(p), BODY_STRONG, ink)
                        .max_w(155.)
                        .truncate(),
                )
                .child(label(status, CAPTION, ink))
                .child(ic(&icons::CLOSE, 11., ink))
                .on_press(move |s: &mut M| {
                    s.ui.new_chat_recipients.retain(|p| p != &id);
                    s.match_chat();
                }),
        );
    }
    to = to.child(
        text_input(&s.recipient, BODY)
            .min_w(145.)
            .grow(1.)
            .single_line()
            .key("recipient")
            .placeholder("Name, email or phone number", t.text3)
            .color(t.text)
            .caret_color(t.accent)
            .caret_blink(false)
            .on_edit(|s: &mut M| &mut s.recipient)
            .on_submit(|s: &mut M, tx: &mut Tx| {
                s.recipient(&s.recipient.text.clone());
                if s.recipient.text.is_empty() {
                    tx.focus("message", false);
                }
            }),
    );
    let mut panel = col()
        .w_full()
        .child(window_titlebar_drag_area(52., header))
        .child(to)
        .child(divider(t));
    let q = s.recipient.text.trim().to_lowercase();
    if !q.is_empty() {
        let mut choices = col().w_full().py(6.);
        let mut contacts =
            s.ui.contacts
                .values()
                .filter(|c| {
                    c.display_name.to_lowercase().contains(&q) || c.uri.to_lowercase().contains(&q)
                })
                .collect::<Vec<_>>();
        contacts.sort_by_key(|c| &c.display_name);
        for c in contacts.iter().take(6) {
            let uri = c.uri.clone();
            choices = choices.child(
                row()
                    .key(uri.clone())
                    .w_full()
                    .px(18.)
                    .gap(10.)
                    .h(46.)
                    .center_y()
                    .hover(t.hover)
                    .child(monogram_avatar(&c.display_name, 32., 16., t))
                    .child(
                        flex_col()
                            .child(label_trunc(c.display_name.clone(), BODY_STRONG, t.text))
                            .child(label_trunc(pretty_handle(&uri), SMALL, t.text2)),
                    )
                    .on_press(move |s: &mut M, tx: &mut Tx| {
                        s.recipient(&uri);
                        tx.focus("message", false);
                    }),
            );
        }
        if !contacts.is_empty() {
            panel = panel.child(choices.fill(t.surface));
        }
    }
    panel
}
fn submit(s: &mut M, tx: &mut Tx) {
    s.send();
    if let Some(id) = &s.ui.selected_chat_id {
        tx.scroll_to_bottom(format!("history-{id}"));
    }
}
pub fn bar(s: &M, t: Theme) -> El {
    let mut area = col().w_full().px(18.).pt(5.).pb(17.).gap(7.);
    let mut has_files = false;
    if let Some(d) = s.ui.active_draft() {
        let context = d
            .editing_guid
            .as_ref()
            .or(d.reply_to_guid.as_ref())
            .and_then(|id| {
                s.ui.selected_chat_id
                    .as_ref()
                    .and_then(|chat| s.ui.message_by_guid(chat, id))
            })
            .map(|m| {
                format!(
                    "{}  ·  {}",
                    if d.editing_guid.is_some() {
                        "Editing"
                    } else {
                        "Replying"
                    },
                    preview_for_message(m)
                )
            })
            .or_else(|| {
                d.pending_effect
                    .as_ref()
                    .map(|e| format!("Send with {:?}", MessageEffect::from_id(e)))
            });
        if let Some(title) = context {
            let banner = row()
                .w_full()
                .center_y()
                .px(10.)
                .gap(8.)
                .child(ic(&icons::MESSAGE, 15., t.accent))
                .child(flex_col().child(label_trunc(title, SUBHEAD, t.text2)))
                .child(
                    icon_btn("dismiss-context", &icons::CLOSE, 13., t.text2, "Cancel", t).on_press(
                        |s: &mut M| {
                            let d = s.ui.active_draft_mut();
                            d.pending_effect = None;
                            d.reply_to_guid = None;
                            if d.editing_guid.take().is_some() {
                                d.text.clear();
                                s.input.clear();
                            }
                            s.changed();
                        },
                    ),
                );
            area = area.child(if t.reduced_motion {
                banner
            } else {
                banner
                    .transition(rune::Transition::opacity())
                    .transition_motion(POPOVER_IN, POPOVER_OUT)
            });
        }
        has_files = !d.staged_files.is_empty();
        if has_files {
            let mut chips = row().w_full().flex_wrap().gap(5.);
            for (i, path) in d.staged_files.iter().enumerate() {
                let name = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                chips = chips.child(
                    row()
                        .key(format!("file-{i}"))
                        .gap(5.)
                        .px(10.)
                        .center_y()
                        .h(28.)
                        .radius(14.)
                        .fill(t.surface_alt)
                        .child(ic(&icons::PAPERCLIP, 14., t.text2))
                        .child(label(name, SMALL, t.text).max_w(140.).truncate())
                        .child(ic(&icons::CLOSE, 11., t.text2))
                        .on_press(move |s: &mut M| {
                            s.ui.active_draft_mut().staged_files.remove(i);
                            s.changed();
                        }),
                );
            }
            area = area.child(chips);
        }
    }
    let field = text_input(&s.input, TextStyle::new(15., 420.).lh(21.))
        .w_full()
        .key("message")
        .label("iMessage")
        .placeholder("iMessage", t.text3)
        .color(t.text)
        .caret_color(t.accent)
        .caret_blink(false)
        .on_edit(|s: &mut M| &mut s.input)
        .on_input_change(|s: &mut M, _| s.edited())
        .on_submit(submit);
    let mut content = row().w_full().items_end().gap(7.);
    if s.recording.is_some() {
        content = content
            .child(
                icon_btn(
                    "cancel-audio",
                    &icons::TRASH,
                    17.,
                    t.red,
                    "Cancel recording",
                    t,
                )
                .on_press(|s: &mut M| {
                    if let Some(rec) = s.recording.take() {
                        rec.cancel()
                    }
                }),
            )
            .child(flex_col().h(32.).justify_center().child(label(
                "Recording audio…",
                BODY_STRONG,
                t.red,
            )))
            .child(accent_btn("voice-send", Some(&icons::SEND), "Send", t).on_press(M::voice));
    } else {
        content = content
            .child(
                icon_btn(
                    "plus",
                    &icons::PLUS,
                    19.,
                    t.text2,
                    "Attachments and effects",
                    t,
                )
                .on_press(|s: &mut M| s.overlay = Overlay::Add),
            )
            .child(flex_col().py(6.).child(auto_grow(field, 1, 6)))
            .child(
                icon_btn("smile", &icons::SMILE, 19., t.text2, "Emoji and effects", t)
                    .on_press(|s: &mut M| s.overlay = Overlay::Effects),
            );
        if s.input.text.trim().is_empty() && !has_files {
            content = content.child(
                icon_btn("mic", &icons::MICROPHONE, 19., t.text2, "Record audio", t)
                    .on_press(M::voice),
            );
        } else {
            static ARROW: rune::Icon = rune::Icon {
                name: "send-up",
                view: 24.,
                body: r#"<path d="M12 20V4M5 11L12 4L19 11" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
            };
            content = content.child(
                button_box("send", 29., 29., 15., "Send")
                    .mb(2.)
                    .fill(t.accent)
                    .child(ic(&ARROW, 19., Color::WHITE))
                    .on_press(submit),
            );
        }
    }
    if s.input.text.is_empty() && s.recording.is_none() {
        return area.child(
            floating_glass_bar(content, MaterialPolicy::Tinted, t)
                .h(46.)
                .px(8.)
                .radius(23.),
        );
    }
    // Let wrapped lines determine the expanded bar height.
    area.child(material_surface(
        content.px(8.).py(6.).min_h(46.),
        23.,
        Tint::Bar,
        MaterialPolicy::Tinted,
        t,
    ))
}
pub fn effects(t: Theme) -> El {
    let mut emojis = row().w_full().flex_wrap();
    for e in [
        "❤️", "😂", "👍", "👏", "🥰", "🔥", "😊", "🎉", "🙌", "😁", "✨", "👋",
    ] {
        emojis = emojis.child(
            button_box(e, 37., 36., 10., e)
                .hover(t.hover)
                .child(label(e, TITLE2, t.text))
                .on_press(move |s: &mut M, tx: &mut Tx| {
                    s.input.paste(e);
                    s.edited();
                    s.dismiss();
                    tx.focus("message", false);
                }),
        );
    }
    let mut choices = col().w_full().gap(2.).child(emojis).child(divider(t));
    for (name, fx) in [
        ("Balloons", MessageEffect::Balloons),
        ("Confetti", MessageEffect::Confetti),
        ("Slam", MessageEffect::Slam),
        ("Gentle", MessageEffect::Gentle),
    ] {
        choices = choices.child(
            menu_row(name, Some(&icons::SPARKLES), name, None, false, t).on_press(
                move |s: &mut M| {
                    s.ui.active_draft_mut().pending_effect = Some(fx.as_id().to_owned());
                    s.changed();
                    s.dismiss();
                },
            ),
        );
    }
    anchored_popover("smile", Side::Top, 240., choices, M::dismiss, t)
}
