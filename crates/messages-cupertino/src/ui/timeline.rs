use super::*;
use std::path::Path;
use unicode_segmentation::UnicodeSegmentation;

const FONT: TextStyle = TextStyle::new(15., 420.).lh(20.);
const REACTIONS: [Reaction; 6] = [
    Reaction::Heart,
    Reaction::Like,
    Reaction::Dislike,
    Reaction::Laugh,
    Reaction::Emphasize,
    Reaction::Question,
];
fn glyph(r: &Reaction) -> &str {
    match r {
        Reaction::Heart => "❤️",
        Reaction::Like => "👍",
        Reaction::Dislike => "👎",
        Reaction::Laugh => "😂",
        Reaction::Emphasize => "‼️",
        Reaction::Question => "❓",
        Reaction::Emoji(e) => e,
        Reaction::Sticker => "✦",
    }
}
pub fn jumbo(text: &str) -> bool {
    let mut count = 0;
    for g in text.graphemes(true).filter(|g| !g.trim().is_empty()) {
        count += 1;
        if count > 3
            || !(g.contains('\u{20e3}')
                || g.chars().next().is_some_and(
                    |c| matches!(c as u32,0x1f000..=0x1faff|0x2600..=0x27bf|0x2b50|0x203c),
                ))
        {
            return false;
        }
    }
    count > 0
}
fn gap(a: &MessageItem, b: &MessageItem) -> u64 {
    b.timestamp_ns
        .unwrap_or_default()
        .saturating_sub(a.timestamp_ns.unwrap_or_default())
        / 1_000_000_000
}
fn joined(a: &MessageItem, b: &MessageItem) -> bool {
    !a.unsent
        && !b.unsent
        && a.sender == b.sender
        && a.is_from_me == b.is_from_me
        && gap(a, b) < 180
        && b.reply_to_guid.is_none()
}
fn incoming(t: Theme) -> Color {
    Color::srgb(if t.dark { 0x26262a } else { 0xe9e9eb })
}
pub fn list(s: &M, width: f32, t: Theme) -> El {
    let Some(c) = s.ui.active_chat() else {
        return spacer();
    };
    let messages = s.ui.active_messages();
    let last = messages.iter().rposition(|m| m.is_from_me && !m.unsent);
    let max = ((width - 48.) * 0.74).min(490.);
    let typing_now = s.ui.active_typers.contains_key(&c.id);
    let stack = col()
        .pb(14.)
        .key("timeline-rows")
        .w_full()
        .growth(rune::GrowthSpec::default())
        .virtual_rows(
            messages.len() + typing_now as usize,
            53.,
            |s: &M, i| {
                s.ui.active_messages()
                    .get(i)
                    .map_or("typing", |m| m.guid.as_str())
                    .into()
            },
            move |s: &M, i| {
                if i == s.ui.active_messages().len() {
                    row().w_full().pl(23.).pt(10.).child(
                        row()
                            .px(14.)
                            .h(34.)
                            .radius(17.)
                            .center_y()
                            .fill(incoming(t))
                            .child(typing(t)),
                    )
                } else {
                    message(s, i, last == Some(i), max, t)
                }
            },
        )
        .virtual_rows_version((
            s.ui.global_snapshot_revision,
            s.ui.chat_revision(&c.id),
            &c.id,
            typing_now,
        ));
    flex_col()
        .w_full()
        .min_h(0.)
        .key(format!("history-{}", c.id))
        .scroll(ScrollSpec { stick_bottom: true })
        .child(stack)
}
fn message(s: &M, i: usize, last: bool, max: f32, t: Theme) -> El {
    let msgs = s.ui.active_messages();
    let m = &msgs[i];
    let me = m.is_from_me;
    let prev = i.checked_sub(1).map(|i| &msgs[i]);
    let first = !prev.is_some_and(|p| joined(p, m));
    let end = !msgs.get(i + 1).is_some_and(|n| joined(m, n));
    let mut line = col().w_full().px(24.).pt(if first { 11. } else { 2. });
    if prev.is_none_or(|p| gap(p, m) >= 300) {
        line = line.child(row().w_full().py(8.).justify_center().child(label(
            when(m.timestamp_ns, s.now, true),
            SMALL_STRONG,
            t.text2,
        )));
    }
    if m.unsent {
        return line.child(row().w_full().justify_center().child(label(
            if me {
                "You unsent a message".into()
            } else {
                format!("{} unsent a message", s.ui.display_name_for(&m.sender))
            },
            SMALL,
            t.text3,
        )));
    }
    let mut body = col().max_w(max).gap(3.);
    body = if me {
        body.items_end()
    } else {
        body.items_start()
    };
    if !me && first && s.ui.active_chat().is_some_and(|c| c.is_group) {
        body = body.child(label(s.ui.display_name_for(&m.sender), SMALL_STRONG, t.text2).ml(8.));
    }
    if let Some(parent) = m
        .reply_to_guid
        .as_ref()
        .and_then(|id| s.ui.message_by_guid(&m.chat_id, id))
    {
        let id = parent.guid.clone();
        body = body.child(
            row()
                .max_w(max)
                .gap(7.)
                .center_y()
                .px(10.)
                .py(5.)
                .radius(11.)
                .fill(t.surface)
                .child(el().size(3., 15.).radius(2.).fill(t.accent))
                .child(
                    label(preview_for_message(parent), SMALL, t.text2)
                        .truncate()
                        .shrink()
                        .min_w(0.),
                )
                .on_press(move |_: &mut M, tx: &mut Tx| tx.scroll_center(id.clone())),
        );
    }
    let value = m
        .text
        .as_deref()
        .unwrap_or_default()
        .replace('\u{fffc}', "");
    let link = link(m);
    let display = value.trim();
    if !m.is_audio_message && !display.is_empty() && link.is_none_or(|(url, _)| url != display) {
        body = body.child(if jumbo(display) {
            label(
                display.to_string(),
                TextStyle::new(46., 420.).lh(57.),
                t.text,
            )
        } else {
            let bg = if me { t.accent } else { incoming(t) };
            let (top, bottom) = (if first { 18. } else { 6. }, if end { 18. } else { 6. });
            let corners = if me {
                [18., top, bottom, 18.]
            } else {
                [top, 18., 18., bottom]
            };
            let bubble = col()
                .max_w(max)
                .px(14.)
                .py(7.)
                .corners(corners)
                .fill(bg)
                .child(
                    label(
                        display.to_owned(),
                        FONT,
                        if me { Color::WHITE } else { t.text },
                    )
                    .wrap()
                    .wrap_anywhere()
                    .max_w(max - 28.),
                );
            if end {
                bubble.child(tail(me, bg))
            } else {
                bubble
            }
        });
    }
    for a in &m.attachments {
        body = body.child(attachment(s, m, a, max, t));
    }
    if let Some((url, title)) = link {
        let dest = url.to_owned();
        let host = url.split('/').nth(2).unwrap_or(url);
        let width = max.min(284.);
        let mut card = col()
            .w(width)
            .radius(15.)
            .clip_rounded(15.)
            .fill(incoming(t))
            .cursor(Cursor::Pointer);
        if let Some(px) = m
            .link_preview_image_path
            .as_ref()
            .and_then(|p| s.media.pixels(p, width))
        {
            card = card.child(el().size(width, 120.).pixels_fit(&px, SurfaceFit::Fill));
        }
        body = body.child(
            card.child(
                col()
                    .w_full()
                    .px(13.)
                    .py(10.)
                    .gap(4.)
                    .child(label_wrap(title.to_owned(), BODY_STRONG, t.text).max_lines(3))
                    .child(label_trunc(host.to_owned(), SMALL, t.text2)),
            )
            .on_press(move |_: &mut M, tx: &mut Tx| {
                let _ = tx.open_url(&dest);
            }),
        );
    }
    if !m.active_reactions.is_empty() {
        let mut reactions = row()
            .h(25.)
            .px(6.)
            .center_y()
            .radius(13.)
            .border(2., t.bg)
            .fill(t.surface_elevated);
        for r in m.active_reactions.iter().take(3) {
            reactions = reactions.child(label(glyph(&r.reaction).to_string(), BODY, t.text));
        }
        if m.active_reactions.len() > 3 {
            reactions = reactions.child(label(
                format!("+{}", m.active_reactions.len() - 3),
                CAPTION,
                t.text2,
            ));
        }
        body = body.mt(12.).child(reactions.pin(
            me.then_some(-6.),
            Some(-16.),
            (!me).then_some(-6.),
            None,
        ));
    }
    let id = m.guid.clone();
    let hover = s.active() && s.hover_message.as_ref() == Some(&m.guid);
    body = body.on_hover_change(move |s: &mut M, inside, _| {
        if inside {
            s.hover_message = Some(id.clone())
        } else if s.hover_message.as_ref() == Some(&id) {
            s.hover_message = None
        }
    });
    if hover && !matches!(m.delivery, DeliveryStatus::Sending | DeliveryStatus::Failed) {
        body = body.child(
            actions(m, t)
                .pin((!me).then_some(0.), Some(-34.), me.then_some(0.), None)
                .raise(),
        );
    }
    let mut position = row().w_full();
    if me {
        position = position.justify_end();
    }
    line = line.child(position.child(body));
    let mut footer = row().w_full().px(4.).pt(3.).gap(6.);
    if me {
        footer = footer.justify_end();
    }
    let edited = !m.edits.is_empty();
    if edited {
        footer = footer.child(label("Edited", CAPTION, t.accent_text));
    }
    if m.delivery == DeliveryStatus::Failed {
        let id = m.guid.clone();
        footer = footer.child(
            label("Not Delivered · Retry", SMALL_STRONG, t.red)
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut M| s.retry(&id)),
        );
    } else if last {
        let status = match m.delivery {
            DeliveryStatus::Read { timestamp_ns } => {
                format!("Read {}", when(timestamp_ns, s.now, false))
            }
            DeliveryStatus::Played { timestamp_ns } => {
                format!("Played {}", when(timestamp_ns, s.now, false))
            }
            DeliveryStatus::Sent => "Sent".into(),
            DeliveryStatus::Sending => "Sending…".into(),
            _ => "Delivered".into(),
        };
        footer = footer.child(label(status, SMALL_STRONG, t.text2));
    } else if !edited {
        return line;
    }
    line.child(footer)
}
fn tail(me: bool, bg: Color) -> El {
    static LEFT: rune::Icon = rune::Icon {
        name: "bubble-left",
        view: 16.,
        body: r#"<path fill="currentColor" d="M4 0H13L16 11Q10 16 0 16Q5 13 4 0Z"/>"#,
    };
    static RIGHT: rune::Icon = rune::Icon {
        name: "bubble-right",
        view: 16.,
        body: r#"<path fill="currentColor" d="M12 0H3L0 11Q6 16 16 16Q11 13 12 0Z"/>"#,
    };
    ic(if me { &RIGHT } else { &LEFT }, 15., bg).pin(
        (!me).then_some(-4.),
        None,
        me.then_some(-4.),
        Some(0.),
    )
}
pub fn link(m: &MessageItem) -> Option<(&str, &str)> {
    if let Some(ParsedBalloon::UrlPreview(p)) = &m.balloon {
        Some((web_url(&p.url)?, p.title.as_deref().unwrap_or(&p.url)))
    } else {
        web_url(m.text.as_deref()?).map(|url| (url, url))
    }
}
pub fn attachment(s: &M, m: &MessageItem, a: &StoredAttachment, max: f32, t: Theme) -> El {
    let kind = a.mime_type.as_deref().unwrap_or_default();
    let photo = kind.starts_with("image/");
    let audio = m.is_audio_message || kind.starts_with("audio/");
    let video = kind.starts_with("video/");
    let local = a.local_path.clone();
    let mut card = col()
        .key(format!("attachment-{}", a.guid))
        .max_w(max)
        .radius(16.)
        .clip_rounded(16.)
        .fill(incoming(t))
        .cursor(Cursor::Pointer);
    if video
        && let Some(px) = local
            .as_deref()
            .and_then(|path| s.media.pixels(Path::new(path), max.min(256.)))
    {
        let w = max.min(256.);
        card = card.child(
            el().size(w, w * 0.5625)
                .center()
                .pixels_fit(&px, SurfaceFit::Fill)
                .child(
                    el().size(42., 42.)
                        .center()
                        .radius(21.)
                        .fill(Color::BLACK.alpha(0.55))
                        .child(ic(&icons::PLAY, 21., Color::WHITE)),
                ),
        );
    } else if photo
        && let Some(px) = local
            .as_deref()
            .and_then(|p| s.media.pixels(Path::new(p), max.min(236.)))
    {
        let (w, h) = px.size();
        let width = max.min(236.).min(200. * w as f32 / h.max(1) as f32);
        card = card.child(
            el().size(width, width * h as f32 / w.max(1) as f32)
                .pixels_fit(&px, SurfaceFit::Fit),
        );
    } else if audio {
        let mut wave = row().px(13.).h(45.).gap(2.).center_y().child(
            ic(
                if local.is_some() {
                    &icons::PLAY
                } else {
                    &icons::DOWNLOAD
                },
                17.,
                t.accent,
            )
            .mr(5.),
        );
        for value in m
            .audio_peaks
            .as_deref()
            .unwrap_or(&[0.26; 36])
            .iter()
            .take(36)
        {
            wave = wave.child(
                el().size(2., 3. + value.clamp(0., 1.) * 22.)
                    .radius(1.)
                    .fill(t.accent),
            );
        }
        card = card
            .child(wave.child(label(m.text.clone().unwrap_or_default(), CAPTION, t.text2).ml(4.)));
    } else {
        let icon = if local.is_none() {
            &icons::DOWNLOAD
        } else if video {
            &icons::PLAY
        } else {
            &icons::PAPERCLIP
        };
        let name = a.filename.clone().unwrap_or_else(|| "Attachment".into());
        let status = if let Some(p) = s.ui.downloading_attachments.get(&a.guid) {
            format!("Downloading · {:.0}%", p * 100.)
        } else {
            format!(
                "{} · {} KB",
                if video {
                    "Video"
                } else if photo {
                    "Photo"
                } else {
                    "File"
                },
                a.size.unwrap_or(0).div_ceil(1024)
            )
        };
        card = card.child(
            row()
                .w(max.min(240.))
                .h(if video { 92. } else { 62. })
                .px(14.)
                .gap(10.)
                .center_y()
                .child(ic(icon, 21., t.accent))
                .child(
                    flex_col()
                        .child(label_trunc(name, BODY_STRONG, t.text))
                        .child(label_trunc(status, SMALL, t.text2)),
                ),
        );
    }
    let (chat, msg, attachment) = (m.chat_id.clone(), m.guid.clone(), a.guid.clone());
    card.on_press(move |s: &mut M| {
        if let Some(path) = &local {
            if photo {
                s.overlay = Overlay::Photo(path.into());
            } else if Path::new(path).is_absolute() {
                if audio {
                    s.play_audio(path.clone(), chat.clone(), msg.clone());
                } else {
                    s.media.open(path.clone());
                }
            }
        } else {
            s.command(Cmd::DownloadAttachment {
                chat_id: chat.clone(),
                msg_guid: msg.clone(),
                attachment_guid: attachment.clone(),
            });
        }
    })
}
fn actions(m: &MessageItem, t: Theme) -> El {
    let mut bar = row()
        .h(36.)
        .px(5.)
        .center_y()
        .radius(18.)
        .fill(t.glass.opaque)
        .border(t.hair, t.sep);
    for reaction in REACTIONS {
        let symbol = glyph(&reaction);
        let id = m.guid.clone();
        bar = bar.child(
            button_box(symbol, 26., 27., 13., symbol)
                .hover(t.hover)
                .child(label(symbol.to_owned(), HEADLINE, t.text))
                .on_press(move |s: &mut M| {
                    let Some(c) = s.ui.active_chat() else { return };
                    let Some(m) = s.ui.message_by_guid(&c.id, &id) else {
                        return;
                    };
                    let enable = !m
                        .active_reactions
                        .iter()
                        .any(|r| r.is_from_me && r.reaction == reaction);
                    s.command(Cmd::SendReaction {
                        chat_id: c.id.clone(),
                        recipients: c.participants.clone(),
                        group_id: c.group_id.clone(),
                        target_guid: id.clone(),
                        target_part: 0,
                        target_text: m.text.clone().unwrap_or_default(),
                        reaction: reaction.clone(),
                        enable,
                    });
                    s.hover_message = None;
                }),
        );
    }
    for (i, (icon, name)) in [
        (&icons::MESSAGE, "Reply"),
        (&icons::COPY, "Copy"),
        (&icons::PENCIL, "Edit"),
        (&icons::TRASH, "Unsend"),
    ]
    .into_iter()
    .enumerate()
    {
        if !m.is_from_me && i > 1 || i == 2 && m.text.is_none() {
            continue;
        }
        let id = m.guid.clone();
        bar = bar.child(
            icon_btn(
                name,
                icon,
                14.,
                if i == 3 { t.red } else { t.text },
                name,
                t,
            )
            .on_press(move |s: &mut M, tx: &mut Tx| {
                let Some(c) = s.ui.active_chat() else { return };
                let Some(m) = s.ui.message_by_guid(&c.id, &id) else {
                    return;
                };
                let text = m.text.clone().unwrap_or_default();
                match i {
                    1 => tx.copy(text),
                    3 => s.command(Cmd::UnsendMessage {
                        chat_id: c.id.clone(),
                        recipients: c.participants.clone(),
                        target_guid: id.clone(),
                    }),
                    _ => {
                        let d = s.ui.active_draft_mut();
                        d.reply_to_guid = (i == 0).then(|| id.clone());
                        d.editing_guid = (i == 2).then(|| id.clone());
                        if i == 2 {
                            d.text = text.clone();
                            s.input = TextEdit::new(text);
                        }
                        tx.focus("message", false);
                        s.changed();
                    }
                }
                s.hover_message = None;
            }),
        );
    }
    bar
}

#[cfg(test)]
#[test]
fn emoji_clusters_are_grapheme_aware() {
    assert!(jumbo("👩🏾‍💻❤️🇨🇦"));
    assert!(!jumbo("123") && !jumbo("hello 🔥") && !jumbo("🔥🔥🔥🔥") && !jumbo(""));
}
