use super::*;

fn mock() -> Messages {
    Messages::new(None, false, false, true)
}
fn drain(s: &mut Messages) {
    while let Some(ev) = s.backend.as_ref().unwrap().try_recv() {
        s.event(ev);
    }
}

#[test]
fn optimistic_send_confirms_without_duplicates() {
    let mut s = mock();
    let before = s.ui.active_messages().len();
    s.input = TextEdit::new("Hello");
    s.edited();
    s.send();
    let outgoing = s.ui.active_messages().last().unwrap();
    assert_eq!(outgoing.delivery, DeliveryStatus::Sending);
    assert!(s.retry.contains_key(&outgoing.guid));
    assert!(s.input.text.is_empty());
    drain(&mut s);
    assert!(s.retry.is_empty());
    assert_eq!(s.ui.active_messages().len(), before + 1);
    assert!(
        s.ui.active_messages()
            .last()
            .unwrap()
            .guid
            .starts_with("MOCK-WIRE-")
    );
}

#[test]
fn failed_message_can_be_retried() {
    let mut s = mock();
    let backend = s.backend.take();
    s.input = TextEdit::new("Try this");
    s.send();
    let guid = s.ui.active_messages().last().unwrap().guid.clone();
    s.event(Event::MessageSendFailed {
        chat_id: MOCK_ALICE_CHAT.into(),
        guid: guid.clone(),
        error: "Offline".into(),
    });
    assert_eq!(
        s.ui.active_messages().last().unwrap().delivery,
        DeliveryStatus::Failed
    );
    s.backend = backend;
    s.retry(&guid);
    drain(&mut s);
    assert!(!s.retry.contains_key(&guid));
    assert_eq!(
        s.ui.active_messages()
            .iter()
            .filter(|m| m.text.as_deref() == Some("Try this"))
            .count(),
        1
    );
}

#[test]
fn unread_while_hidden_then_read_when_focused() {
    let mut s = mock();
    s.mark_read(MOCK_ALICE_CHAT);
    drain(&mut s);
    assert_eq!(s.ui.active_chat().unwrap().unread_count, 0);
    s.visible = false;
    s.activity_changed();
    let mut message = s.ui.active_messages()[0].clone();
    message.guid = "new-incoming".into();
    s.event(Event::MessageUpserted {
        chat_id: MOCK_ALICE_CHAT.into(),
        message,
        is_new_incoming: true,
    });
    assert_eq!(s.ui.active_chat().unwrap().unread_count, 1);
    s.visible = true;
    s.activity_changed();
    drain(&mut s);
    assert_eq!(s.ui.active_chat().unwrap().unread_count, 0);
}

#[test]
fn drafts_follow_chat_and_new_stage_is_isolated() {
    let mut s = mock();
    s.input = TextEdit::new("Alice draft");
    s.edited();
    s.compose();
    assert!(s.ui.active_messages().is_empty() && s.input.text.is_empty());
    s.input = TextEdit::new("Different draft");
    s.edited();
    s.select(MOCK_ALICE_CHAT);
    assert_eq!(s.input.text, "Alice draft");
    s.compose();
    assert_eq!(s.input.text, "Different draft");
}

#[test]
fn pins_search_and_unread_filters_do_not_duplicate_rows() {
    let mut s = mock();
    let (pins, rows) = s.filtered();
    assert_eq!(pins.len(), 3);
    assert!(pins.iter().all(|i| !rows.contains(i)));
    assert!(std::rc::Rc::ptr_eq(&rows, &s.filtered().1));
    s.search = TextEdit::new("jOrDaN PaRk");
    let (pins, rows) = s.filtered();
    assert!(pins.is_empty());
    assert_eq!(
        rows.iter()
            .filter(|&&i| s.ui.chats[i].id == MOCK_JORDAN_CHAT)
            .count(),
        1
    );
    s.search.clear();
    s.unread = true;
    let (pins, rows) = s.filtered();
    assert!(
        pins.iter()
            .chain(rows.iter())
            .all(|&i| s.ui.chats[i].unread_count > 0)
    );
}

#[test]
fn exact_normalized_recipients_match_even_after_ids_reply() {
    let mut s = mock();
    s.compose();
    s.recipient("ALICE@EXAMPLE.COM");
    drain(&mut s);
    assert_eq!(s.ui.selected_chat_id.as_deref(), Some(MOCK_ALICE_CHAT));
    assert!(matches!(
        s.ui.reachability_cache.get(MOCK_ALICE_CHAT),
        Some(ReachabilityState::ReachablePq3 { .. })
    ));
    s.recipient("(408) 555-0199");
    drain(&mut s);
    assert!(s.ui.active_messages().is_empty());
    s.recipient(MOCK_MAYA_CHAT);
    drain(&mut s);
    assert_eq!(s.ui.selected_chat_id.as_deref(), Some(MOCK_GROUP_CHAT));
    assert!(!s.ui.active_messages().is_empty());
    s.input = TextEdit::new("Group message");
    s.send();
    drain(&mut s);
    assert_eq!(s.ui.chats.len(), 6);
    assert!(!s.ui.composing_new_chat);
}

#[test]
fn motion_and_typing_stop_when_inactive() {
    use cupertino_kit::MotionPolicy;
    let mut s = mock();
    assert!(MotionPolicy::new(s.activity(), false).allows_decorative_animation());
    s.input = TextEdit::new("typing");
    s.edited();
    assert!(s.typing_until.is_some());
    s.focused = false;
    s.activity_changed();
    assert!(s.typing_until.is_none());
    assert!(!MotionPolicy::new(s.activity(), false).allows_decorative_animation());
    s.visible = false;
    s.activity_changed();
    assert_eq!(s.activity(), WindowActivity::Hidden);
    assert!(s.dirty.is_none() && s.typing_until.is_none() && s.toast.is_none());
}

#[test]
fn mock_call_controls_roundtrip() {
    let mut s = mock();
    s.call(FaceTimeCallKind::Video);
    drain(&mut s);
    let call_uuid =
        s.ui.active_facetime_call
            .as_ref()
            .unwrap()
            .call_uuid
            .clone();
    s.command(Cmd::ToggleFaceTimeMute {
        call_uuid: call_uuid.clone(),
    });
    drain(&mut s);
    assert!(s.ui.active_facetime_call.as_ref().unwrap().is_muted);
    s.command(Cmd::EndFaceTimeCall { call_uuid });
    drain(&mut s);
    assert!(s.ui.active_facetime_call.is_none());
}
