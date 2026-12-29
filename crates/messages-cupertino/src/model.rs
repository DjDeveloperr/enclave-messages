use crate::media::Media;
use cupertino_kit::{LibGlassBridge, WindowActivity};
use messages_backend::{self as backend, DesktopNotifier, PersistedUiPrefs};
use messages_types::{BackendCommand as Cmd, BackendEvent as Event, *};
use rune::{Pixels, TextEdit, Tx, WakeKey, edit::SecretInput};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Default, PartialEq)]
pub enum Overlay {
    #[default]
    None,
    Chat(String),
    Delete(String),
    Add,
    Effects,
    Settings,
    Setup,
    Unlock,
    Photo(PathBuf),
}

#[derive(Default)]
pub struct Account {
    pub email: TextEdit,
    pub password: SecretInput,
    pub code: TextEdit,
    pub device: usize,
    pub recovery: SecretInput,
    pub use_key: bool,
    pub busy: bool,
}

#[derive(Default)]
struct FilteredChats {
    revision: u64,
    query: String,
    unread: bool,
    pins: std::rc::Rc<[usize]>,
    rows: std::rc::Rc<[usize]>,
}

pub struct Messages {
    filtered_chats: std::cell::RefCell<Option<FilteredChats>>,
    pub ui: UiState,
    pub glass: LibGlassBridge,
    pub media: Media,
    pub account: Account,
    pub overlay: Overlay,
    pub search: TextEdit,
    pub input: TextEdit,
    pub recipient: TextEdit,
    pub group_name: TextEdit,
    pub focused: bool,
    pub visible: bool,
    pub snapshot: bool,
    pub sidebar: bool,
    pub unread: bool,
    pub diagnostics: bool,
    pub shared: usize,
    pub hover_chat: Option<String>,
    pub hover_message: Option<String>,
    pub toast: Option<(String, Instant)>,
    pub remote: Option<Pixels>,
    pub local: Option<Pixels>,
    pub recording: Option<enclave_media::VoiceRecorder>,
    pub now: i64,
    backend: Option<Box<dyn BackendHandle>>,
    dir: Option<PathBuf>,
    wake: Option<UiWaker>,
    typing_until: Option<Instant>,
    dirty: Option<Instant>,
    pending_read: HashSet<String>,
    retry: HashMap<String, Cmd>,
    last_hint: Option<(bool, bool)>,
    synced: bool,
}

fn apple_id() -> Option<String> {
    if let Ok(id) = std::env::var("APPLE_ACCOUNT_EMAIL")
        && !id.trim().is_empty()
    {
        return Some(id);
    }
    let file =
        PathBuf::from(std::env::var_os("HOME")?).join(".local/state/apple-ecosystem/account.json");
    let record: serde_json::Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
    ["email", "apple_id", "appleId"]
        .iter()
        .find_map(|key| record[*key].as_str().map(String::from))
}

pub fn matches_recipients(ui: &UiState, recipients: &[String]) -> Option<String> {
    let canonical = |list: &[String]| {
        list.iter()
            .map(|p| normalize_handle(p).to_lowercase())
            .filter(|p| {
                !ui.self_handle
                    .as_ref()
                    .is_some_and(|me| p.eq_ignore_ascii_case(me))
                    || list.len() == 1
            })
            .collect::<HashSet<_>>()
    };
    let target = canonical(recipients);
    if target.is_empty() {
        return None;
    }
    ui.chats
        .iter()
        .find(|c| canonical(&c.participants) == target)
        .map(|c| c.id.clone())
}

pub fn web_url(text: &str) -> Option<&str> {
    let s = text.trim();
    ((s.starts_with("https://") || s.starts_with("http://")) && !s.contains(char::is_whitespace))
        .then_some(s)
}

impl Messages {
    pub fn new(dir: Option<PathBuf>, light: bool, setup: bool, snapshot: bool) -> Self {
        let mut ui = UiState::new();
        let now = if snapshot {
            use chrono::Timelike;
            chrono::Local::now()
                .with_hour(9)
                .and_then(|d| d.with_minute(42))
                .and_then(|d| d.with_second(0))
                .unwrap_or_else(chrono::Local::now)
                .timestamp()
        } else {
            chrono::Local::now().timestamp()
        };
        let mut account = Account::default();
        let mut backend = None;
        if let Some(path) = dir.as_ref() {
            backend::load_ui_prefs(path).apply_to_ui_state(&mut ui);
            account.email = TextEdit::new(apple_id().unwrap_or_default());
        } else {
            let mock = MockBackend::with_base_unix_s(now as u64);
            while let Some(ev) = mock.try_recv() {
                ui.apply_backend_event(ev);
            }
            ui.pinned_chat_ids = [MOCK_MAYA_CHAT, MOCK_JORDAN_CHAT, MOCK_ELENA_CHAT]
                .map(String::from)
                .to_vec();
            ui.toggle_mute(MOCK_SAM_CHAT);
            ui.appearance = AppearanceMode::Dark;
            // The fixture seeds a one-hour typing event. Keep the interactive demo finite.
            if snapshot {
                ui.active_typers.clear();
            } else {
                for entries in ui.active_typers.values_mut() {
                    for (_, until) in entries {
                        *until = (now as u64 + 8) * 1000;
                    }
                }
            }
            ui.doctor.sep_available = false;
            if setup {
                ui.connection = ConnectionState::NeedsSetup(SetupStep::AppleIdCredentials {
                    adi_ready: true,
                    sep_detected: false,
                    error: None,
                });
            }
            backend = Some(Box::new(mock) as Box<dyn BackendHandle>);
        }
        if light {
            ui.appearance = AppearanceMode::Light;
        }
        let mut s = Self {
            filtered_chats: Default::default(),
            ui,
            glass: LibGlassBridge::open(1),
            media: Media::new(snapshot),
            account,
            overlay: if setup { Overlay::Setup } else { Overlay::None },
            search: Default::default(),
            input: Default::default(),
            recipient: Default::default(),
            group_name: Default::default(),
            focused: true,
            visible: true,
            snapshot,
            sidebar: false,
            unread: false,
            diagnostics: false,
            shared: 0,
            hover_chat: None,
            hover_message: None,
            toast: None,
            remote: None,
            local: None,
            recording: None,
            backend,
            dir,
            wake: None,
            typing_until: None,
            dirty: None,
            pending_read: HashSet::new(),
            retry: HashMap::new(),
            now,
            last_hint: None,
            synced: false,
        };
        s.restore();
        s
    }
    pub fn boot(&mut self, handle: rune::Waker) {
        let wake = UiWaker::new(move || handle());
        self.media.start(wake.clone());
        self.wake = Some(wake.clone());
        if let Some(dir) = &self.dir {
            // The worker owns GuiLeaseGuard for its whole lifetime, including final flush.
            self.backend = Some(Box::new(backend::LiveImsgBackend::start(
                Some(dir.clone()),
                Some(wake),
            )));
        }
        self.activity_changed();
    }
    pub fn command(&self, cmd: Cmd) {
        if let Some(b) = &self.backend {
            b.send(cmd);
        }
        if self.dir.is_none() {
            self.wake();
        }
    }
    fn wake(&self) {
        if let Some(w) = &self.wake {
            w.wake();
        }
    }
    pub fn activity(&self) -> WindowActivity {
        if !self.visible {
            WindowActivity::Hidden
        } else if !self.focused {
            WindowActivity::Unfocused
        } else {
            WindowActivity::Focused
        }
    }
    pub fn active(&self) -> bool {
        self.activity() == WindowActivity::Focused
    }
    fn hint(&mut self) {
        let pair = (self.active(), self.typing_until.is_some());
        if self.last_hint != Some(pair) {
            self.command(Cmd::SetActivityHint {
                window_focused: pair.0,
                user_typing: pair.1,
            });
            self.last_hint = Some(pair);
        }
    }
    pub fn activity_changed(&mut self) {
        self.glass.clear_when_inactive(self.visible, false);
        if !self.visible {
            self.media.trim();
            self.remote = None;
            self.local = None;
        }
        if !self.active() {
            self.typing(false);
            self.hover_message = None;
            self.flush();
        } else if let Some(id) = self.ui.selected_chat_id.clone() {
            self.mark_read(&id);
        }
        self.hint();
    }
    pub fn changed(&mut self) {
        if self.dir.is_some() {
            self.dirty = Some(Instant::now() + Duration::from_millis(700));
            self.wake();
        }
    }
    fn flush(&mut self) {
        if self.dirty.take().is_some()
            && let Some(dir) = &self.dir
            && let Err(e) =
                backend::save_ui_prefs(dir, &PersistedUiPrefs::from_ui_state(&self.ui, None))
        {
            log::warn!("Saving preferences failed: {e}");
        }
    }
    pub fn notice(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now() + Duration::from_secs(4)));
        self.wake();
    }
    pub fn dismiss(&mut self) {
        if self.overlay == Overlay::Unlock {
            self.command(Cmd::CancelPcsRecoveryAuth);
        }
        self.account.password = SecretInput::empty();
        self.account.recovery = SecretInput::empty();
        self.account.code = TextEdit::default();
        self.account.busy = false;
        self.overlay = Overlay::None;
    }
    pub fn poll(&mut self, _t: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        // Keep only the newest frame per stream across a burst of decoded frames.
        let (mut remote, mut local) = (None, None);
        for n in 0..256 {
            let Some(ev) = self.backend.as_ref().and_then(|b| b.try_recv()) else {
                break;
            };
            match ev {
                Event::FaceTimeRemoteVideoFrame { .. } => remote = Some(ev),
                Event::FaceTimeLocalVideoFrame { .. } => local = Some(ev),
                _ => changed |= self.event(ev),
            }
            if n == 255 {
                self.wake();
            }
        }
        for frame in [remote, local].into_iter().flatten() {
            changed |= self.event(frame);
        }
        while let Some(result) = self.media.receive() {
            self.finish_job(result);
            changed = true;
        }
        let now = Instant::now();
        if !self.snapshot {
            self.now = chrono::Local::now().timestamp();
        }
        for (i, due) in [
            self.typing_until,
            self.dirty,
            self.toast.as_ref().map(|x| x.1),
        ]
        .into_iter()
        .enumerate()
        {
            let Some(due) = due else { continue };
            if due > now {
                tx.wake_after_key(WakeKey::new(i as u64), due - now);
                continue;
            }
            match i {
                0 => self.typing(false),
                1 => self.flush(),
                _ => {
                    self.toast = None;
                    changed = true;
                }
            }
        }
        let (pruned, expiry) = self
            .ui
            .prune_expired_typers(chrono::Local::now().timestamp_millis() as u64);
        if self.visible
            && let Some(end) = expiry
        {
            tx.wake_at_unix_key(WakeKey::new(3), end as i64);
        }
        (changed || pruned) && self.visible
    }
    fn event(&mut self, ev: Event) -> bool {
        let mut read = None;
        let mut new_selection = false;
        let mut incoming = false;
        match &ev {
            Event::InitialSnapshot { .. } => new_selection = true,
            Event::FocusChatFromNotification { chat_id } => {
                self.select(chat_id);
                return true;
            }
            Event::Toast { message, .. } => {
                self.notice(message);
                self.account.busy = false;
                return true;
            }
            Event::MessageSendConfirmed {
                client_temp_guid, ..
            } => {
                self.retry.remove(client_temp_guid);
            }
            Event::MessageSendFailed { error, .. } => self.notice(error),
            Event::MessageUpserted {
                chat_id,
                message,
                is_new_incoming: true,
            } => {
                incoming = self.ui.selected_chat_id.as_ref() == Some(chat_id);
                if incoming && self.active() {
                    read = Some(chat_id.clone());
                } else if self.dir.is_some()
                    && self.ui.notifications_enabled
                    && !self.ui.is_muted(chat_id)
                {
                    let name = self.ui.display_name_for(&message.sender);
                    let preview = preview_for_message(message);
                    let notifier = DesktopNotifier::new(true, self.ui.show_notification_previews);
                    std::thread::spawn(move || notifier.notify_message(&name, &preview));
                }
            }
            Event::ChatMessagesLoaded { chat_id, .. } => {
                if self.pending_read.remove(chat_id)
                    || (self.active() && self.ui.selected_chat_id.as_ref() == Some(chat_id))
                {
                    read = Some(chat_id.clone());
                }
            }
            Event::ConnectionChanged(_) | Event::SetupStepChanged(_) => self.account.busy = false,
            Event::FaceTimeRemoteVideoFrame { call_uuid, frame }
            | Event::FaceTimeLocalVideoFrame { call_uuid, frame } => {
                if self.visible
                    && self
                        .ui
                        .active_facetime_call
                        .as_ref()
                        .is_some_and(|c| &c.call_uuid == call_uuid)
                    && frame.is_valid()
                {
                    let slot = if matches!(ev, Event::FaceTimeRemoteVideoFrame { .. }) {
                        &mut self.remote
                    } else {
                        &mut self.local
                    };
                    let pixels = slot.get_or_insert_with(Pixels::new);
                    pixels.set(frame.width, frame.height, frame.rgba.as_ref().clone());
                    return true;
                }
                return false;
            }
            Event::IncomingFaceTimeCall(call)
                if self.dir.is_some() && !self.active() && self.ui.notifications_enabled =>
            {
                let name = call.display_name.clone();
                let video = call.is_video();
                std::thread::spawn(move || {
                    DesktopNotifier::new(true, false).notify_incoming_facetime(&name, video)
                });
            }
            Event::FaceTimeCallEnded { reason, .. } => {
                self.notice(reason);
                self.remote = None;
                self.local = None;
            }
            _ => {}
        }
        let complete = matches!(ev, Event::SetupStepChanged(SetupStep::Complete));
        let setup_event = matches!(
            ev,
            Event::SetupStepChanged(_)
                | Event::ConnectionChanged(_)
                | Event::InitialSnapshot { .. }
        );
        let previous = self.ui.selected_chat_id.clone();
        self.ui.apply_backend_event(ev);
        if self.ui.composing_new_chat && new_selection {
            self.ui.selected_chat_id = previous.clone();
        }
        if incoming && let Some(c) = self.ui.active_chat_mut() {
            c.unread_count = c.unread_count.saturating_add(1);
        }
        if new_selection && let Some(id) = self.ui.selected_chat_id.clone() {
            if previous.as_ref() != Some(&id) {
                self.restore();
            }
            if self.active() {
                read = Some(id);
            }
        }
        if let Some(id) = read {
            self.mark_read(&id);
        }
        if complete {
            self.dismiss();
        } else if setup_event && matches!(self.ui.connection, ConnectionState::NeedsSetup(_)) {
            self.overlay = Overlay::Setup;
        }
        if !self.synced
            && self.ui.auto_sync_icloud
            && self.dir.is_some()
            && matches!(self.ui.connection, ConnectionState::Connected { .. })
        {
            self.synced = true;
            self.command(Cmd::TriggerCloudKitSync);
        }
        true
    }
    pub fn mark_read(&mut self, id: &str) {
        let Some(chat) = self
            .ui
            .chats
            .iter()
            .find(|c| c.id == id && c.unread_count > 0)
        else {
            return;
        };
        let Some(messages) = self.ui.messages_by_chat.get(id) else {
            if self.pending_read.insert(id.to_owned())
                && let Some(b) = &self.backend
            {
                b.request_chat_history(id);
                self.wake();
            }
            return;
        };
        let latest_guid = messages
            .iter()
            .rev()
            .find(|m| !m.is_from_me)
            .map(|m| m.guid.clone())
            .unwrap_or_default();
        self.command(Cmd::SendReceipt {
            chat_id: id.into(),
            recipients: chat.participants.clone(),
            latest_guid,
            kind: ReceiptKind::Read,
            emit_wire_receipt: self.ui.send_read_receipts,
        });
        if let Some(c) = self.ui.chats.iter_mut().find(|c| c.id == id) {
            c.unread_count = 0;
        }
        self.ui.chats_revision += 1;
    }
    pub fn delete(&mut self, id: &str) {
        self.command(Cmd::DeleteConversationLocal { chat_id: id.into() });
        if self.ui.selected_chat_id.as_deref() == Some(id) {
            self.typing(false);
        }
        self.pending_read.remove(id);
        self.retry
            .retain(|_, cmd| !matches!(cmd,Cmd::SendMessage(req) if req.chat_id==id));
        self.ui.chats.retain(|c| c.id != id);
        self.ui.messages_by_chat.remove(id);
        self.ui.drafts.remove(id);
        self.ui.pinned_chat_ids.retain(|p| p != id);
        self.ui.muted_chat_ids.remove(id);
        self.ui.chats_revision += 1;
        if self.ui.selected_chat_id.as_deref() == Some(id) {
            self.ui.selected_chat_id = None;
            self.ui.group_info_open = false;
            self.restore();
        }
        self.changed();
        self.dismiss();
    }
    pub fn filtered(&self) -> (std::rc::Rc<[usize]>, std::rc::Rc<[usize]>) {
        let mut cache = self.filtered_chats.borrow_mut();
        if let Some(saved) = cache.as_ref()
            && saved.revision == self.ui.chats_revision
            && saved.unread == self.unread
            && saved.query == self.search.text
        {
            return (saved.pins.clone(), saved.rows.clone());
        }
        let query = self.search.text.trim().to_lowercase();
        let (mut pins, mut rows) = (vec![], vec![]);
        for (i, c) in self.ui.chats.iter().enumerate() {
            if self.unread && c.unread_count == 0 {
                continue;
            }
            if query.is_empty() && self.ui.is_pinned(&c.id) {
                pins.push(i);
            } else if query.is_empty()
                || c.display_title.to_lowercase().contains(&query)
                || c.last_preview.to_lowercase().contains(&query)
                || c.participants.iter().any(|p| {
                    p.to_lowercase().contains(&query)
                        || self.ui.display_name_for(p).to_lowercase().contains(&query)
                })
            {
                rows.push(i);
            }
        }
        pins.sort_by_key(|&i| {
            self.ui
                .pinned_chat_ids
                .iter()
                .position(|p| p == &self.ui.chats[i].id)
        });
        let result = FilteredChats {
            revision: self.ui.chats_revision,
            query: self.search.text.clone(),
            unread: self.unread,
            pins: pins.into(),
            rows: rows.into(),
        };
        let indices = (result.pins.clone(), result.rows.clone());
        *cache = Some(result);
        indices
    }
    fn restore(&mut self) {
        self.input = TextEdit::new(
            self.ui
                .active_draft()
                .map(|d| d.text.clone())
                .unwrap_or_default(),
        );
        self.group_name = TextEdit::new(
            self.ui
                .active_chat()
                .map(|c| c.display_title.clone())
                .unwrap_or_default(),
        );
        self.hover_message = None;
        self.diagnostics = false;
        self.shared = 0;
        if let Some(rec) = self.recording.take() {
            rec.cancel();
        }
    }
    pub fn select(&mut self, id: &str) {
        self.typing(false);
        self.sidebar = false;
        self.ui.group_info_open = false;
        self.ui.composing_new_chat = false;
        self.ui.selected_chat_id = Some(id.into());
        self.restore();
        if !self.ui.messages_by_chat.contains_key(id)
            && let Some(b) = &self.backend
        {
            b.request_chat_history(id);
            self.wake();
        } else {
            self.mark_read(id);
        }
    }
    pub fn compose(&mut self) {
        self.typing(false);
        self.ui.composing_new_chat = true;
        self.ui.selected_chat_id = None;
        self.match_chat();
        self.ui.group_info_open = false;
        self.sidebar = false;
        self.restore();
    }
    pub fn recipient(&mut self, raw: &str) {
        let raw = raw.trim();
        let phone = raw.strip_prefix("tel:").unwrap_or(raw);
        if !raw.contains('@')
            && !phone
                .chars()
                .all(|c| c.is_ascii_digit() || " +-().".contains(c))
        {
            self.notice("Enter a phone number or email address");
            return;
        }
        let addr = normalize_handle(raw).to_lowercase();
        if !(addr.starts_with("mailto:")
            && addr.contains('@')
            && !addr.ends_with('@')
            && !addr.contains(char::is_whitespace)
            || addr.starts_with("tel:") && addr.chars().filter(char::is_ascii_digit).count() >= 7)
        {
            self.notice("Enter a phone number or email address");
            return;
        }
        if !self.ui.new_chat_recipients.contains(&addr) {
            self.ui.new_chat_recipients.push(addr.clone());
            self.ui
                .reachability_cache
                .insert(addr.clone(), ReachabilityState::Querying);
            self.command(Cmd::QueryHandle { uri: addr });
        }
        self.recipient.clear();
        self.match_chat();
    }
    pub fn match_chat(&mut self) {
        let before = self.ui.selected_chat_id.clone();
        self.typing(false);
        self.ui.selected_chat_id = matches_recipients(&self.ui, &self.ui.new_chat_recipients);
        if before != self.ui.selected_chat_id {
            let d = self.ui.active_draft_mut();
            d.reply_to_guid = None;
            d.editing_guid = None;
        }
        if let Some(id) = self.ui.selected_chat_id.clone() {
            if !self.ui.messages_by_chat.contains_key(&id)
                && let Some(b) = &self.backend
            {
                b.request_chat_history(&id);
                self.wake();
            } else if self.active() {
                self.mark_read(&id);
            }
        }
    }
    pub fn edited(&mut self) {
        self.ui.active_draft_mut().text = self.input.text.to_string();
        self.changed();
        self.typing(self.active() && !self.input.text.is_empty());
    }
    fn typing(&mut self, on: bool) {
        let was = self.typing_until.is_some();
        self.typing_until = on.then(|| Instant::now() + Duration::from_secs(4));
        if was != on
            && let Some(c) = self.ui.active_chat()
        {
            self.command(Cmd::SetTyping {
                chat_id: c.id.clone(),
                recipients: c.participants.clone(),
                group_id: c.group_id.clone(),
                is_typing: on,
            });
        }
        self.hint();
        if on {
            self.wake();
        }
    }
}

impl Drop for Messages {
    fn drop(&mut self) {
        self.typing(false);
        self.flush();
        self.glass.clear();
    }
}

impl Messages {
    pub fn send(&mut self) {
        if self.ui.composing_new_chat && !self.recipient.text.is_empty() {
            self.recipient(&self.recipient.text.clone());
            if !self.recipient.text.is_empty() {
                return;
            }
        }
        let draft = self.ui.active_draft().cloned().unwrap_or_default();
        let text = self.input.text.trim().to_owned();
        if text.is_empty() && draft.staged_files.is_empty() {
            return;
        }
        if self.ui.composing_new_chat {
            let recipients = self.ui.new_chat_recipients.clone();
            if recipients.is_empty() {
                self.notice("Choose a recipient first");
                return;
            }
            if recipients.iter().any(|p| {
                matches!(
                    self.ui.reachability_cache.get(p),
                    Some(ReachabilityState::Unregistered)
                )
            }) {
                self.notice("A recipient is unavailable on iMessage");
                return;
            }
            if self.ui.selected_chat_id.is_none() {
                let group = recipients.len() > 1;
                let id = if group {
                    format!("group:{}", recipients.join(","))
                } else {
                    recipients[0].clone()
                };
                let title = recipients
                    .iter()
                    .map(|p| self.ui.display_name_for(p))
                    .collect::<Vec<_>>()
                    .join(", ");
                self.ui.chats.insert(
                    0,
                    ChatSummary {
                        id: id.clone(),
                        display_title: title,
                        participants: recipients,
                        is_group: group,
                        group_id: group.then(|| id.clone()),
                        group_version: 0,
                        group_photo_path: None,
                        last_message_ns: None,
                        last_preview: String::new(),
                        unread_count: 0,
                        encryption: EncryptionTier::Unknown,
                        peer_devices: vec![],
                    },
                );
                self.ui.selected_chat_id = Some(id);
            }
        }
        let Some(c) = self.ui.active_chat().cloned() else {
            return;
        };
        if let Some(target_guid) = draft.editing_guid {
            if text.is_empty() {
                return;
            }
            self.command(Cmd::EditMessage {
                chat_id: c.id,
                recipients: c.participants,
                target_guid,
                part_index: 0,
                new_text: text,
            });
        } else {
            let guid = format!("TEMP-{}", uuid::Uuid::new_v4());
            let files: Vec<_> = draft
                .staged_files
                .into_iter()
                .map(|path| {
                    let filename = path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    let size_bytes = path.metadata().map(|m| m.len()).unwrap_or(0);
                    let mime_type = match path
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or_default()
                        .to_lowercase()
                        .as_str()
                    {
                        "jpg" | "jpeg" => Some("image/jpeg"),
                        "png" => Some("image/png"),
                        "gif" => Some("image/gif"),
                        "webp" => Some("image/webp"),
                        "mp4" => Some("video/mp4"),
                        "mov" => Some("video/quicktime"),
                        "caf" => Some("audio/x-caf"),
                        "m4a" => Some("audio/mp4"),
                        "pdf" => Some("application/pdf"),
                        _ => None,
                    }
                    .map(String::from);
                    OutgoingAttachment {
                        path,
                        filename,
                        size_bytes,
                        mime_type,
                    }
                })
                .collect();
            let attachments = files
                .iter()
                .enumerate()
                .map(|(i, a)| StoredAttachment {
                    guid: format!("{guid}-{i}"),
                    filename: Some(a.filename.clone()),
                    mime_type: a.mime_type.clone(),
                    size: Some(a.size_bytes),
                    local_path: Some(a.path.to_string_lossy().into_owned()),
                    ..Default::default()
                })
                .collect();
            let effect = draft.pending_effect.as_deref().map(MessageEffect::from_id);
            let msg = MessageItem {
                guid: guid.clone(),
                chat_id: c.id.clone(),
                sender: self.ui.self_handle.clone().unwrap_or_default(),
                is_from_me: true,
                text: Some(text.clone()),
                subject: None,
                rich_runs: vec![],
                // Never insert a pending send above the visible tail when the peer's
                // clock (or the deterministic mock clock) is ahead of this machine.
                timestamp_ns: Some(
                    (chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default() as u64)
                        .max(c.last_message_ns.unwrap_or_default()),
                ),
                verified_pq3: false,
                reply_to_guid: draft.reply_to_guid.clone(),
                effect: effect.clone(),
                is_audio_message: false,
                audio_peaks: None,
                attachments,
                balloon: None,
                link_preview_image_path: None,
                active_reactions: vec![],
                edits: vec![],
                unsent: false,
                delivery: DeliveryStatus::Sending,
                read_by: vec![],
            };
            self.ui.apply_backend_event(Event::MessageUpserted {
                chat_id: c.id.clone(),
                message: msg,
                is_new_incoming: false,
            });
            let cmd = Cmd::SendMessage(SendMessageReq {
                client_temp_guid: guid.clone(),
                chat_id: c.id,
                recipients: c.participants,
                group_id: c.group_id,
                group_name: c.is_group.then_some(c.display_title),
                url_preview: web_url(&text).map(String::from),
                text,
                subject: None,
                reply_to_part: draft.reply_to_guid.as_ref().map(|_| 0),
                reply_to_guid: draft.reply_to_guid,
                effect,
                rich_runs: vec![],
                attachments: files,
            });
            self.retry.insert(guid, cmd.clone());
            self.command(cmd);
        }
        self.typing(false);
        self.ui.active_draft_mut().clear_after_send();
        if self.ui.composing_new_chat {
            self.ui.new_chat_recipients.clear();
        }
        self.ui.composing_new_chat = false;
        self.restore();
        self.changed();
    }
    pub fn retry(&mut self, guid: &str) {
        if let Some(cmd) = self.retry.get(guid) {
            if let Some(id) = &self.ui.selected_chat_id
                && let Some(ms) = self.ui.messages_by_chat.get_mut(id)
                && let Some(m) = ms.iter_mut().find(|m| m.guid == guid)
            {
                m.delivery = DeliveryStatus::Sending;
            }
            self.command(cmd.clone());
        } else {
            self.notice("This message is no longer available to retry");
        }
    }
    pub fn call(&self, kind: FaceTimeCallKind) {
        if let Some(c) = self.ui.active_chat() {
            self.command(Cmd::StartFaceTimeCall {
                chat_id: Some(c.id.clone()),
                recipients: c.participants.clone(),
                kind,
            });
        }
    }
}

#[cfg(test)]
mod tests;
