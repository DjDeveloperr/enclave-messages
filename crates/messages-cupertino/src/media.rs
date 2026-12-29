//! Visible rows request thumbnails lazily. A single bounded queue limits decoded images in flight.
use crate::model::{Messages, Overlay};
use crossbeam_channel::{Receiver, Sender, bounded, unbounded};
use cupertino_kit::{ThumbnailCache, thumbnail_bucket};
use messages_types::{BackendCommand as Cmd, UiWaker};
use rune::Pixels;
use std::{
    cell::RefCell,
    collections::HashSet,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

type Key = (PathBuf, u32);
pub enum Job {
    Thumbnail(Key, Option<Pixels>),
    Attach(String, Vec<PathBuf>),
    Contacts(PathBuf),
    Played(String, String),
    Voice(String, enclave_media::VoiceRecording),
    Error(String),
}

pub struct Media {
    cache: RefCell<ThumbnailCache<PathBuf>>,
    pending: RefCell<HashSet<Key>>,
    work: Option<Sender<Key>>,
    tx: Sender<Job>,
    rx: Receiver<Job>,
    wake: Option<UiWaker>,
    sync: bool,
}

fn decode(path: &Path, size: u32) -> Option<Pixels> {
    // Extract one local frame on demand, never start a persistent playback loop.
    if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_lowercase().as_str(), "mov" | "mp4" | "m4v" | "webm"))
    {
        let output = Command::new("ffmpeg")
            .args([
                "-nostdin",
                "-loglevel",
                "error",
                "-protocol_whitelist",
                "file,pipe",
                "-threads",
                "1",
                "-i",
            ])
            .arg(path)
            .args([
                "-an",
                "-frames:v",
                "1",
                "-vf",
                &format!("scale={size}:{size}:force_original_aspect_ratio=decrease"),
                "-threads",
                "1",
                "-f",
                "image2pipe",
                "-vcodec",
                "png",
                "-",
            ])
            .output()
            .ok()?;
        let im = image::load_from_memory(&output.stdout).ok()?.into_rgba8();
        return Some(Pixels::from_rgba(im.width(), im.height(), im.into_raw()));
    }
    let mut reader = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(96 * 1024 * 1024);
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    reader.limits(limits);
    let image = reader.decode().ok()?.thumbnail(size, size).into_rgba8();
    Some(Pixels::from_rgba(
        image.width(),
        image.height(),
        image.into_raw(),
    ))
}

impl Media {
    pub fn new(sync: bool) -> Self {
        let (tx, rx) = unbounded();
        Self {
            tx,
            rx,
            work: None,
            wake: None,
            sync,
            pending: Default::default(),
            cache: RefCell::new(ThumbnailCache::new(12 * 1024 * 1024)),
        }
    }
    pub fn start(&mut self, wake: UiWaker) {
        if self.sync {
            return;
        }
        let (work, requests) = bounded::<Key>(16);
        self.work = Some(work);
        self.wake = Some(wake.clone());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            while let Ok(key) = requests.recv() {
                let pixels = decode(&key.0, key.1);
                if tx.send(Job::Thumbnail(key, pixels)).is_err() {
                    break;
                }
                wake.wake();
            }
        });
    }
    pub fn receive(&self) -> Option<Job> {
        self.rx.try_recv().ok()
    }
    pub fn trim(&mut self) {
        self.cache.get_mut().trim_for_rest();
    }
    pub fn pixels(&self, path: &Path, size: f32) -> Option<Pixels> {
        let key = (path.to_owned(), thumbnail_bucket((size * 2.) as u32));
        let mut cache = self.cache.borrow_mut();
        if let Some(px) = cache.get(key.0.clone(), key.1) {
            return Some(px.clone());
        }
        if cache.is_missing(key.0.clone(), key.1) {
            return None;
        }
        if self.sync {
            let px = decode(path, key.1)?;
            cache.insert(key.0, key.1, px.clone());
            return Some(px);
        }
        let mut pending = self.pending.borrow_mut();
        if !pending.contains(&key) && self.work.as_ref()?.try_send(key.clone()).is_ok() {
            pending.insert(key);
        }
        None
    }
    fn spawn(&self, task: impl FnOnce() -> Option<Job> + Send + 'static) {
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            if let Some(job) = task() {
                let _ = tx.send(job);
                wake.wake();
            }
        });
    }
    pub fn open(&self, value: String) {
        self.spawn(move || {
            let status = Command::new("xdg-open").arg(value).status();
            (!status.is_ok_and(|s| s.success()))
                .then(|| Job::Error("Unable to open this item".into()))
        });
    }
}

impl Messages {
    pub fn play_audio(&self, path: String, chat: String, guid: String) {
        self.media.spawn(move || {
            match Command::new("ffplay")
                .args([
                    "-nodisp",
                    "-autoexit",
                    "-loglevel",
                    "error",
                    "-protocol_whitelist",
                    "file,pipe",
                    "-i",
                ])
                .arg(&path)
                .status()
            {
                Ok(status) if status.success() => Some(Job::Played(chat, guid)),
                Err(_)
                    if Command::new("xdg-open")
                        .arg(path)
                        .status()
                        .is_ok_and(|s| s.success()) =>
                {
                    None
                }
                _ => Some(Job::Error("Could not play audio".into())),
            }
        });
    }
    pub fn pick(&mut self, contacts: bool) {
        if !contacts {
            self.overlay = Overlay::None;
        }
        let key = self.ui.active_draft_key();
        self.media.spawn(move || {
            let picker = rfd::FileDialog::new();
            if contacts {
                picker
                    .add_filter("vCard", &["vcf"])
                    .pick_file()
                    .map(Job::Contacts)
            } else {
                picker.pick_files().map(|paths| Job::Attach(key, paths))
            }
        });
    }
    pub fn voice(&mut self) {
        if let Some(rec) = self.recording.take() {
            let key = self.ui.active_draft_key();
            self.media.spawn(move || {
                Some(match rec.stop_and_encode() {
                    Ok(recording) => Job::Voice(key, recording),
                    Err(e) => Job::Error(e.to_string()),
                })
            });
        } else if self.ui.active_chat().is_some() && !self.ui.composing_new_chat {
            match enclave_media::VoiceRecorder::start(Default::default()) {
                Ok(rec) => self.recording = Some(rec),
                Err(e) => self.notice(e.to_string()),
            }
        } else {
            self.notice("Open a conversation to record audio");
        }
    }
    pub fn finish_job(&mut self, result: Job) {
        match result {
            Job::Thumbnail(key, px) => {
                self.media.pending.get_mut().remove(&key);
                let cache = self.media.cache.get_mut();
                if let Some(px) = px {
                    cache.insert(key.0, key.1, px);
                } else {
                    cache.mark_missing(key.0, key.1, Duration::from_secs(60));
                }
            }
            Job::Attach(key, paths) => {
                self.ui
                    .drafts
                    .entry(key)
                    .or_default()
                    .staged_files
                    .extend(paths);
                self.changed();
            }
            Job::Played(chat_id, guid) => {
                if let Some(c) = self.ui.chats.iter().find(|c| c.id == chat_id)
                    && self
                        .ui
                        .message_by_guid(&chat_id, &guid)
                        .is_some_and(|m| !m.is_from_me && m.is_audio_message)
                {
                    self.command(Cmd::SendPlayedReceipt {
                        chat_id,
                        recipients: c.participants.clone(),
                        guid,
                    });
                }
            }
            Job::Contacts(path) => self.command(Cmd::ImportVCard { path }),
            Job::Error(message) => self.notice(message),
            Job::Voice(key, recording) => {
                if !matches!(recording.format, enclave_media::VoiceFormat::CafOpus) {
                    self.ui
                        .drafts
                        .entry(key)
                        .or_default()
                        .staged_files
                        .push(recording.path);
                    self.changed();
                    return;
                }
                let bytes = std::fs::read(&recording.path);
                let _ = std::fs::remove_file(&recording.path);
                let Some(chat) = self.ui.chats.iter().find(|c| c.id == key) else {
                    return;
                };
                match bytes {
                    Ok(caf_bytes) => self.command(Cmd::SendVoiceMessage {
                        client_temp_guid: format!("TEMP-{}", uuid::Uuid::new_v4()),
                        chat_id: key.clone(),
                        recipients: chat.participants.clone(),
                        group_id: chat.group_id.clone(),
                        group_name: chat.is_group.then(|| chat.display_title.clone()),
                        caf_bytes,
                        duration_secs: recording.duration.as_secs_f32(),
                        waveform_peaks: recording.peaks,
                        reply_to_guid: self
                            .ui
                            .drafts
                            .get(&key)
                            .and_then(|d| d.reply_to_guid.clone()),
                    }),
                    Err(e) => self.notice(e.to_string()),
                }
            }
        }
    }
}
