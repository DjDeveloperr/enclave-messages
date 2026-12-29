use super::*;
mod account;

pub fn overlay(s: &M, w: f32, h: f32, t: Theme) -> Option<El> {
    let (title, content) = match &s.overlay {
        Overlay::None => return None,
        Overlay::Chat(id) => return Some(sidebar::menu(s, id, t)),
        Overlay::Delete(id) => {
            let id = id.clone();
            return Some(confirm_sheet(
                "delete",
                "Delete Conversation?",
                "This removes the conversation from this device.",
                "Delete",
                true,
                move |s: &mut M| s.delete(&id),
                M::dismiss,
                t,
            ));
        }
        Overlay::Add => {
            return Some(anchored_popover(
                "plus",
                Side::Top,
                198.,
                col()
                    .w_full()
                    .child(
                        menu_row(
                            "attach",
                            Some(&icons::PAPERCLIP),
                            "Attach Files…",
                            None,
                            false,
                            t,
                        )
                        .on_press(|s: &mut M| s.pick(false)),
                    )
                    .child(
                        menu_row(
                            "effects",
                            Some(&icons::SPARKLES),
                            "Message Effects",
                            None,
                            false,
                            t,
                        )
                        .on_press(|s: &mut M| s.overlay = Overlay::Effects),
                    ),
                M::dismiss,
                t,
            ));
        }
        Overlay::Effects => return Some(composer::effects(t)),
        Overlay::Photo(path) => {
            let image = if let Some(px) = s.media.pixels(path, w.max(h)) {
                el().size(w - 54., h - 74.).pixels_fit(&px, SurfaceFit::Fit)
            } else {
                label("Preview unavailable", BODY, Color::WHITE)
            };
            return Some(
                pin_fill(col())
                    .center()
                    .fill(Color::BLACK.alpha(0.92))
                    .child(image)
                    .child(
                        icon_btn(
                            "close-image",
                            &icons::CLOSE,
                            20.,
                            Color::WHITE,
                            "Close photo",
                            t,
                        )
                        .pin(None, Some(8.), Some(10.), None)
                        .on_press(M::dismiss),
                    )
                    .on_press(M::dismiss)
                    .raise(),
            );
        }
        Overlay::Settings => ("Settings", settings(s, t)),
        Overlay::Setup => ("Set Up Messages", account::setup(s, t)),
        Overlay::Unlock => ("Unlock iCloud History", account::unlock(s, t)),
    };
    let card = col()
        .w_full()
        .gap(16.)
        .child(
            row()
                .w_full()
                .center_y()
                .child(label(title, PAGE_TITLE, t.text))
                .child(spacer())
                .child(
                    icon_btn("close-sheet", &icons::CLOSE, 15., t.text2, "Close", t)
                        .on_press(M::dismiss),
                ),
        )
        .child(
            col()
                .key(title)
                .w_full()
                .max_h(h - 150.)
                .scroll(ScrollSpec::default())
                .child(content),
        );
    Some(modal_sheet_dismiss(
        "sheet",
        460f32.min(w - 24.),
        card,
        t,
        M::dismiss,
    ))
}
fn toggle(name: &'static str, on: bool, action: impl Fn(&mut M) + 'static, t: Theme) -> El {
    kv_row(
        name,
        switch_control(name, on, name, t).on_press(move |s: &mut M| {
            action(s);
            s.changed();
        }),
        t,
    )
}
fn settings(s: &M, t: Theme) -> El {
    let ui = &s.ui;
    let current = match ui.appearance {
        AppearanceMode::Auto => 0,
        AppearanceMode::Light => 1,
        AppearanceMode::Dark => 2,
    };
    let appearance = segmented_pill(
        "scheme",
        &["Auto", "Light", "Dark"],
        current,
        |s: &mut M, i| {
            s.ui.appearance = [
                AppearanceMode::Auto,
                AppearanceMode::Light,
                AppearanceMode::Dark,
            ][i];
            s.changed();
        },
        t,
    );
    let account = ui
        .self_handle
        .as_deref()
        .map(pretty_handle)
        .unwrap_or_else(|| "Sign in with your Apple ID".into());
    let button = secondary_btn(
        "setup",
        None,
        if ui.self_handle.is_some() {
            "Manage"
        } else {
            "Sign In"
        },
        t,
    )
    .on_press(|s: &mut M| s.overlay = Overlay::Setup);
    let mut body = col()
        .w_full()
        .gap(14.)
        .child(account_header(
            "Apple Account",
            &account,
            None,
            "ID",
            Some(button),
            t,
        ))
        .child(apple_card(
            col()
                .w_full()
                .py(3.)
                .child(kv_row("Appearance", appearance, t))
                .child(inset_divider(14., t))
                .child(toggle(
                    "Read Receipts",
                    ui.send_read_receipts,
                    |s| s.ui.send_read_receipts ^= true,
                    t,
                ))
                .child(toggle(
                    "Notifications",
                    ui.notifications_enabled,
                    |s| s.ui.notifications_enabled ^= true,
                    t,
                ))
                .child(toggle(
                    "Show Previews",
                    ui.show_notification_previews,
                    |s| s.ui.show_notification_previews ^= true,
                    t,
                )),
            t,
        ))
        .child(apple_card(
            col()
                .w_full()
                .py(5.)
                .child(kv_row(
                    "Contacts",
                    secondary_btn("vcard", None, "Import vCard…", t)
                        .on_press(|s: &mut M| s.pick(true)),
                    t,
                ))
                .child(kv_row(
                    "iCloud CardDAV",
                    secondary_btn("carddav", Some(&icons::SYNC), "Sync", t)
                        .on_press(|s: &mut M| s.command(Cmd::SyncICloudContacts)),
                    t,
                )),
            t,
        ))
        .child(apple_card(
            col()
                .w_full()
                .py(6.)
                .child(toggle(
                    "Sync iCloud History",
                    ui.auto_sync_icloud,
                    |s| {
                        s.ui.auto_sync_icloud ^= true;
                        if s.ui.auto_sync_icloud {
                            s.command(Cmd::TriggerCloudKitSync);
                        }
                    },
                    t,
                ))
                .child_opt((!ui.cloudkit_sync_status.2.is_empty()).then(|| {
                    label_wrap(ui.cloudkit_sync_status.2.clone(), SMALL, t.text2)
                        .px(14.)
                        .pb(5.)
                }))
                .child(
                    row()
                        .w_full()
                        .px(12.)
                        .py(4.)
                        .gap(8.)
                        .child(
                            secondary_btn("unlock", Some(&icons::LOCK), "Unlock History", t)
                                .on_press(|s: &mut M| {
                                    s.overlay = Overlay::Unlock;
                                    s.ui.escrow_loading = true;
                                    s.ui.pcs_recovery_result = None;
                                    s.ui.pcs_recovery_needs_twofa = false;
                                    s.account.device = 0;
                                    s.command(Cmd::ListEscrowDevices);
                                }),
                        )
                        .child(
                            secondary_btn("sync", Some(&icons::CLOUD), "Sync Now", t)
                                .on_press(|s: &mut M| s.command(Cmd::TriggerCloudKitSync)),
                        ),
                ),
            t,
        ));
    let status = match &ui.connection {
        ConnectionState::Connected { .. } => "Connected",
        ConnectionState::Connecting => "Connecting",
        ConnectionState::NeedsSetup(_) => "Sign-in required",
        ConnectionState::Reconnecting { last_error, .. } => last_error,
        ConnectionState::Error(e) => e,
    };
    let report = match ui.doctor.live_ids_verified {
        Some(true) => "Verified",
        Some(false) => "Check failed",
        None => "Not checked",
    };
    body = body.child(apple_card(
        col()
            .w_full()
            .py(6.)
            .child(
                label_wrap(status.to_string(), BODY_STRONG, t.text)
                    .px(14.)
                    .py(5.),
            )
            .child(kv_row("iMessage", label(report, SMALL, t.text2), t))
            .child(kv_row(
                "Diagnostics",
                secondary_btn("doctor", Some(&icons::ACTIVITY), "Run Doctor", t).on_press(
                    |s: &mut M| {
                        s.command(Cmd::RunDoctorCheck {
                            verify_live_ids: true,
                        })
                    },
                ),
                t,
            )),
        t,
    ));
    body
}

pub fn inspector(s: &M, trailing: f32, t: Theme) -> El {
    let Some(c) = s.ui.active_chat() else {
        return col();
    };
    let pin = s.ui.is_pinned(&c.id);
    let mute = s.ui.is_muted(&c.id);
    let id = c.id.clone();
    let muted = id.clone();
    let pinned = id.clone();
    let sub = if c.is_group {
        format!("{} participants", c.participants.len())
    } else {
        pretty_handle(&c.id)
    };
    let mut buttons = row().w_full().gap(6.).justify_center();
    for (i, (symbol, name)) in [
        (&icons::PHONE, "Audio"),
        (&icons::VIDEO, "Video"),
        (&icons::BELL_OFF, if mute { "Unmute" } else { "Mute" }),
    ]
    .into_iter()
    .enumerate()
    {
        let id = id.clone();
        buttons = buttons.child(
            col()
                .key(name)
                .w(72.)
                .h(54.)
                .gap(3.)
                .center()
                .radius(13.)
                .fill(t.control)
                .hover(t.hover)
                .cursor(Cursor::Pointer)
                .child(ic(symbol, 18., t.accent))
                .child(label(name, SMALL, t.accent_text))
                .on_press(move |s: &mut M| match i {
                    0 => s.call(FaceTimeCallKind::Audio),
                    1 => s.call(FaceTimeCallKind::Video),
                    _ => {
                        s.ui.toggle_mute(&id);
                        s.changed();
                    }
                }),
        );
    }
    let mut body = col()
        .w_full()
        .px(14.)
        .pb(16.)
        .gap(14.)
        .child(
            col()
                .w_full()
                .center()
                .gap(5.)
                .child(avatar(s, c, 78., t))
                .child(
                    label(c.display_title.clone(), TITLE2, t.text)
                        .max_w(230.)
                        .truncate(),
                )
                .child(label(sub, SUBHEAD, t.text2).max_w(228.).truncate()),
        )
        .child(buttons)
        .child(apple_card(
            col()
                .w_full()
                .child(toggle(
                    "Hide Alerts",
                    mute,
                    move |s| s.ui.toggle_mute(&muted),
                    t,
                ))
                .child(inset_divider(14., t))
                .child(toggle(
                    "Pin Conversation",
                    pin,
                    move |s| s.ui.toggle_pin(&pinned),
                    t,
                )),
            t,
        ));
    if c.is_group {
        let mut group = col()
            .w_full()
            .gap(6.)
            .padding(12.)
            .child(labeled_text_field(
                "group",
                "group-name",
                "Group Name",
                "Name",
                &s.group_name,
                |s: &mut M| &mut s.group_name,
                Some(|s: &mut M, _: &mut Tx| {
                    if let Some(c) = s.ui.active_chat()
                        && let Some(group_id) = &c.group_id
                        && !s.group_name.text.trim().is_empty()
                    {
                        s.command(Cmd::RenameGroup {
                            chat_id: c.id.clone(),
                            recipients: c.participants.clone(),
                            group_id: group_id.clone(),
                            new_name: s.group_name.text.trim().to_owned(),
                        });
                    }
                }),
                t,
            ));
        for p in &c.participants {
            group = group.child(label_trunc(s.ui.display_name_for(p), BODY, t.text));
        }
        body = body.child(apple_card(group, t));
    }
    let disclosure = row()
        .w_full()
        .h(39.)
        .px(12.)
        .gap(6.)
        .center_y()
        .hover(t.hover)
        .child(ic(&icons::SHIELD, 15., t.text2))
        .child(flex_col().child(label_trunc("Security & Diagnostics", SUBHEAD, t.text)))
        .child(ic(
            if s.diagnostics {
                &icons::CHEVRON_DOWN
            } else {
                &icons::CHEVRON_RIGHT
            },
            13.,
            t.text2,
        ))
        .on_press(|s: &mut M| s.diagnostics ^= true);
    let mut security = col().w_full().child(disclosure);
    if s.diagnostics {
        let encryption = match c.encryption {
            EncryptionTier::Pq3Tetra => "PQ3",
            EncryptionTier::NgmEc => "NGM",
            EncryptionTier::LegacyPair => "Pair",
            EncryptionTier::Unknown => "Unknown",
        };
        security = security
            .child(kv_row("Encryption", label(encryption, SMALL, t.text), t))
            .child(kv_row(
                "Local SEP",
                label(
                    if s.ui.doctor.sep_available {
                        "Available"
                    } else {
                        "Unavailable"
                    },
                    SMALL,
                    t.text,
                ),
                t,
            ));
        for (i, d) in c.peer_devices.iter().enumerate() {
            security = security.child(kv_row(
                &format!("Device {}", i + 1),
                label(
                    if d.supports_tetra {
                        "PQ3"
                    } else if d.supports_ngm {
                        "NGM"
                    } else {
                        "Pair"
                    },
                    SMALL,
                    t.text,
                ),
                t,
            ));
        }
    }
    body = body
        .child(apple_card(security, t))
        .child(row().w_full().justify_center().child(segmented_pill(
            "shared",
            &["Media", "Links"],
            s.shared,
            |s: &mut M, i| s.shared = i,
            t,
        )));
    let mut count = 0;
    for m in s.ui.active_messages().iter().rev().filter(|m| !m.unsent) {
        if s.shared == 0 {
            for a in &m.attachments {
                body = body.child(timeline::attachment(s, m, a, 235., t));
                count += 1;
            }
        } else if let Some((url, title)) = timeline::link(m) {
            let url = url.to_owned();
            body = body.child(
                label_wrap(title.to_string(), BODY, t.accent_text)
                    .max_lines(2)
                    .on_press(move |_: &mut M, tx: &mut Tx| {
                        let _ = tx.open_url(&url);
                    }),
            );
            count += 1;
        }
        if count >= 20 {
            break;
        }
    }
    if count == 0 {
        body = body.child(label("Nothing shared yet", SMALL, t.text2));
    }
    col()
        .w_full()
        .h_full()
        .child(
            row()
                .w_full()
                .h(50.)
                .pl(12.)
                .pr(12. + trailing)
                .center_y()
                .child(spacer())
                .child(
                    icon_btn(
                        "close-info",
                        &icons::CLOSE,
                        15.,
                        t.text2,
                        "Close details",
                        t,
                    )
                    .on_press(|s: &mut M| s.ui.group_info_open = false),
                ),
        )
        .child(
            flex_col()
                .w_full()
                .min_h(0.)
                .scroll(ScrollSpec::default())
                .child(body),
        )
}

pub fn call(s: &M, c: &FaceTimeCallInfo, t: Theme) -> El {
    let incoming = s.ui.incoming_facetime_call.is_some();
    let video = c.is_video();
    let id = c.call_uuid.clone();
    let accept = id.clone();
    let mute = id.clone();
    let camera = id.clone();
    let title = if incoming {
        "Incoming FaceTime".to_owned()
    } else {
        format!("FaceTime · {:?}", c.phase)
    };
    let mut controls = row().w_full().center_y().gap(5.).child(
        flex_col()
            .child(label_trunc(c.display_name.clone(), HEADLINE, t.text))
            .child(label_trunc(title, SMALL, t.text2)),
    );
    if incoming {
        controls = controls.child(
            button_box("accept", 34., 34., 17., "Accept")
                .fill(t.green)
                .child(ic(&icons::PHONE, 17., Color::WHITE))
                .on_press(move |s: &mut M| {
                    s.command(Cmd::AcceptFaceTimeCall {
                        call_uuid: accept.clone(),
                        with_video: video,
                    })
                }),
        );
    } else {
        controls = controls
            .child(
                icon_btn(
                    "mute",
                    &icons::MICROPHONE,
                    18.,
                    if c.is_muted { t.red } else { t.text },
                    "Toggle microphone",
                    t,
                )
                .on_press(move |s: &mut M| {
                    s.command(Cmd::ToggleFaceTimeMute {
                        call_uuid: mute.clone(),
                    })
                }),
            )
            .child(
                icon_btn(
                    "camera",
                    &icons::VIDEO,
                    18.,
                    if c.is_camera_on { t.accent } else { t.text },
                    "Toggle video",
                    t,
                )
                .on_press(move |s: &mut M| {
                    s.command(if video {
                        Cmd::ToggleFaceTimeCamera {
                            call_uuid: camera.clone(),
                        }
                    } else {
                        Cmd::UpgradeFaceTimeToVideo {
                            call_uuid: camera.clone(),
                        }
                    })
                }),
            );
    }
    controls = controls.child(
        button_box("hangup", 34., 34., 17., "End call")
            .fill(t.red)
            .child(ic(&icons::PHONE, 17., Color::WHITE))
            .on_press(move |s: &mut M| {
                s.command(if incoming {
                    Cmd::DeclineFaceTimeCall {
                        call_uuid: id.clone(),
                    }
                } else {
                    Cmd::EndFaceTimeCall {
                        call_uuid: id.clone(),
                    }
                })
            }),
    );
    let mut panel = col().w(354.).padding(13.).gap(10.).child(controls);
    if video && !incoming {
        if let Some(px) = &s.remote {
            panel = panel.child(
                el().size(328., 184.)
                    .clip_rounded(12.)
                    .pixels_fit(px, SurfaceFit::Fit),
            );
        }
        if let Some(px) = &s.local
            && c.is_camera_on
        {
            panel = panel.child(
                el().size(94., 63.)
                    .clip_rounded(9.)
                    .pixels_fit(px, SurfaceFit::Fill),
            );
        }
    }
    row()
        .pin(Some(0.), Some(16.), Some(0.), None)
        .justify_center()
        .child(glass_over_compositor(panel, 22., Tint::Bar, t))
        .raise()
}
