use crate::model::{Messages as M, Overlay, web_url};
use cupertino_kit::{theme::*, *};
use messages_types::{BackendCommand as Cmd, *};
use rune::{
    Color, Cursor, Cx, El, Key, KeyEvent, ScrollSpec, Side, SurfaceFit, TextEdit, TextStyle, Tx,
    auto_grow, col, el, row, text_input,
};
mod composer;
mod sheets;
mod sidebar;
mod timeline;
use chrono::{Local, TimeZone};

pub fn key(s: &mut M, e: &KeyEvent, tx: &mut Tx) -> bool {
    if matches!(e.key, Key::Escape) {
        if s.overlay != Overlay::None {
            s.dismiss();
        } else if s.ui.group_info_open {
            s.ui.group_info_open = false;
        } else if s.sidebar {
            s.sidebar = false;
        } else if !s.search.text.is_empty() {
            s.search.clear();
        } else {
            return false;
        }
    } else if s.overlay != Overlay::None {
        return false;
    } else if e.is_command('n') {
        new_message(s, tx);
    } else if e.is_command('f') || e.is_command('k') {
        s.sidebar = true;
        s.ui.group_info_open = false;
        tx.focus_when_shown("search", true);
    } else if e.is_command(',') {
        s.overlay = Overlay::Settings;
    } else {
        return false;
    }
    true
}

fn new_message(s: &mut M, tx: &mut Tx) {
    s.compose();
    tx.focus_when_shown("recipient", false);
}

pub fn view(s: &M, cx: &mut Cx<M>) -> El {
    let zoom = cx.apply_system_scale();
    let (w, h) = cx.window_size();
    let mut m = ShellMetrics::compute(w, h);
    m.sidebar_w = (w * 0.26).round().clamp(240., 300.);
    m.inspector_w = (w * 0.27).round().clamp(274., 320.);
    m.inspector_overlay = w - m.sidebar_w - m.inspector_w < 420.;
    let left = !m.sidebar_overlay || s.sidebar;
    let right = s.ui.group_info_open && s.ui.active_chat().is_some() && !s.ui.composing_new_chat;
    let (l, r) = m.docked_widths(left, right);
    let policy = MotionPolicy::new(s.activity(), cx.is_reduced_motion() || s.snapshot);
    let compositor = !s.snapshot
        && policy.effective_material(
            s.glass.plugin_alive(),
            cx.system_reduced_transparency(),
            false,
        ) == MaterialPolicy::Compositor;
    let dark = match s.ui.appearance {
        AppearanceMode::Dark => true,
        AppearanceMode::Light => false,
        _ => cx.system_dark(),
    };
    let mut t = Theme::resolve_with_glass(dark, cx.env().scale, Accent::Blue, compositor);
    t.reduced_motion = !policy.allows_decorative_animation();
    if !s.glass.clear_when_inactive(s.visible, !compositor) {
        if r > 0. {
            s.glass.sync_panes_zoomed(w, h, l, r, zoom, !dark);
        } else {
            s.glass.sync_sidebar_zoomed(w, h, l, zoom, !dark);
        }
    }
    let chrome = cx.chrome_insets();
    let mut stage = col().w_full().h_full();
    if !left {
        stage = stage.child(window_controls_bar(cx, s.focused, t).fill(t.glass.bar));
    }
    if s.ui.composing_new_chat {
        stage = stage.child(composer::recipients(s, t, m.sidebar_overlay));
    } else if let Some(c) = s.ui.active_chat() {
        stage = stage.child(
            header(s, c, t, m.sidebar_overlay)
                .pr(if r == 0. { chrome.trailing } else { 0. })
                .pl(if l == 0. { chrome.leading } else { 0. }),
        );
    } else {
        stage = stage
            .child(window_titlebar_drag_area(52., back(t).ml(12.)))
            .child(empty_state(
                &icons::MESSAGE,
                "Messages",
                "Choose a conversation or start a new one.",
                Some(
                    accent_btn("new", Some(&icons::COMPOSE), "New Message", t)
                        .on_press(new_message),
                ),
                t,
            ));
    }
    if s.ui.active_chat().is_some() {
        stage = stage.child(timeline::list(s, w - l - r, t));
    } else if s.ui.composing_new_chat {
        stage = stage.child(spacer());
    }
    if s.ui.active_chat().is_some() || s.ui.composing_new_chat {
        stage = stage.child(composer::bar(s, t));
    }
    if (m.sidebar_overlay && left) || (m.inspector_overlay && right) {
        stage = stage.child(
            pin_fill(el())
                .fill(Color::BLACK.alpha(0.12))
                .on_press(|s: &mut M| {
                    s.sidebar = false;
                    s.ui.group_info_open = false;
                }),
        );
    }
    let mut root = split_shell(
        m,
        left.then(|| sidebar::pane(s, m.sidebar_w, window_controls_bar(cx, s.focused, t), t)),
        stage,
        right.then(|| sheets::inspector(s, chrome.trailing, t)),
        t,
    );
    if let Some(panel) = sheets::overlay(s, w, h, t) {
        root = root.child(panel);
    }
    if let Some(call) =
        s.ui.incoming_facetime_call
            .as_ref()
            .or(s.ui.active_facetime_call.as_ref())
    {
        root = root.child(sheets::call(s, call, t));
    }
    if let Some((msg, _)) = &s.toast {
        root = root.child(
            row()
                .pin(Some(8.), Some(62.), Some(8.), None)
                .justify_center()
                .child(
                    toast_capsule(msg, ToastKind::Info, t)
                        .max_w(w - 32.)
                        .on_press(|s: &mut M| s.toast = None),
                )
                .raise(),
        );
    }
    full_size_window(cx, root, t)
}

fn back(t: Theme) -> El {
    icon_btn(
        "sidebar",
        &icons::SIDEBAR,
        18.,
        t.accent,
        "Show conversations",
        t,
    )
    .on_press(|s: &mut M| {
        s.sidebar = true;
        s.ui.group_info_open = false;
    })
}
fn header(s: &M, c: &ChatSummary, t: Theme, narrow: bool) -> El {
    let sub = if c.is_group {
        format!("{} people", c.participants.len())
    } else {
        pretty_handle(&c.id)
    };
    let warning = match s.ui.connection {
        ConnectionState::NeedsSetup(_) => Some("Set up"),
        ConnectionState::Error(_) | ConnectionState::Reconnecting { .. } => Some("Offline"),
        _ => None,
    };
    let head = row()
        .w_full()
        .center_y()
        .px(if narrow { 9. } else { 20. })
        .gap(6.)
        .child_opt(narrow.then(|| back(t)))
        .child(avatar(s, c, 34., t).mr(4.))
        .child(
            flex_col()
                .child(label_trunc(c.display_title.clone(), HEADLINE, t.text))
                .child(label_trunc(sub, CAPTION, t.text2)),
        )
        .child_opt(warning.map(|msg| {
            pill_badge(msg, t.orange, 0.13).on_press(|s: &mut M| s.overlay = Overlay::Settings)
        }))
        .child(
            icon_btn("audio", &icons::PHONE, 18., t.accent, "FaceTime Audio", t)
                .on_press(|s: &mut M| s.call(FaceTimeCallKind::Audio)),
        )
        .child(
            icon_btn("video", &icons::VIDEO, 20., t.accent, "FaceTime Video", t)
                .on_press(|s: &mut M| s.call(FaceTimeCallKind::Video)),
        )
        .child(
            icon_btn(
                "info",
                &icons::INFO,
                19.,
                t.accent,
                "Conversation details",
                t,
            )
            .on_press(|s: &mut M| {
                s.ui.group_info_open = !s.ui.group_info_open;
                s.sidebar = false;
            }),
        );
    window_titlebar_drag_area(52., head)
        .fill(t.glass.bar)
        .child(divider_subtle(t).pin(Some(0.), None, Some(0.), Some(0.)))
}
fn avatar(s: &M, c: &ChatSummary, size: f32, t: Theme) -> El {
    let contact = s.ui.find_contact(&c.id);
    let path = c
        .group_photo_path
        .as_ref()
        .or_else(|| contact.and_then(|c| c.avatar_path.as_ref()));
    if let Some(px) = path.and_then(|p| s.media.pixels(p, size)) {
        return el()
            .size(size, size)
            .clip_rounded(size / 2.)
            .pixels_fit(&px, SurfaceFit::Fill);
    }
    let seed = contact
        .map(|c| c.color_seed as usize)
        .unwrap_or_else(|| c.id.bytes().map(|b| b as usize).sum());
    let colors = [
        (0x7597b1, 0x365678),
        (0x7eadff, 0x4262cf),
        (0xf8a09e, 0xc44a74),
        (0x60c5b6, 0x238575),
        (0xab95f6, 0x6851c4),
        (0xf7b369, 0xd46b3d),
    ];
    let (a, b) = colors[seed % colors.len()];
    let initials: String = c
        .display_title
        .split_whitespace()
        .filter_map(|p| p.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    el().size(size, size)
        .radius(size / 2.)
        .center()
        .gradient(Color::srgb(a), Color::srgb(b))
        .border(t.hair, Color::WHITE.alpha(0.16))
        .child(if c.is_group {
            ic(&icons::USERS, size * 0.60, Color::WHITE)
        } else {
            label(initials, TextStyle::new(size * 0.38, 560.), Color::WHITE)
        })
}

fn when(ns: Option<u64>, now: i64, section: bool) -> String {
    let Some(stamp) = ns.and_then(|n| Local.timestamp_opt((n / 1_000_000_000) as i64, 0).single())
    else {
        return String::new();
    };
    let today = Local
        .timestamp_opt(now, 0)
        .single()
        .unwrap_or(stamp)
        .date_naive();
    let days = (today - stamp.date_naive()).num_days();
    let time = stamp.format("%-I:%M %p").to_string();
    let date = match days {
        0 if !section => return time,
        0 => "Today".into(),
        1 => "Yesterday".into(),
        2..=6 => stamp.format("%a").to_string(),
        _ => stamp.format("%b %-d").to_string(),
    };
    if section {
        format!("{date}  {time}")
    } else {
        date
    }
}
fn typing(t: Theme) -> El {
    let mut dots = row().center_y().gap(3.).h(15.);
    for i in 0..3 {
        let mut dot = el().size(6., 6.).radius(3.).fill(t.text2);
        if !t.reduced_motion {
            dot = dot.cycle(rune::Cycle {
                period: 1.14,
                phase: i as f32 * 0.15,
                stops: &[(0., 0.32), (0.24, 1.), (0.52, 0.32), (1., 0.32)],
                still: 0.7,
                fps: 10.,
            });
        }
        dots = dots.child(dot);
    }
    dots
}
