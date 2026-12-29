# Enclave (`enclave-messages`)

[![Rust](https://img.shields.io/badge/Rust-2024%20%7C%201.90%2B-orange?logo=rust)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![Renderer](https://img.shields.io/badge/UI-Rune%20%2B%20libglass-2ea043)](https://github.com/DjDeveloperr/cupertino-kit)
[![Protocol](https://img.shields.io/badge/Backend-enclave--imsg%20SEP%20BAA%20%2B%20PQ3-007aff)](https://github.com/AxxzyWasTaken/enclave-imsg)

**Native macOS 26 Tahoe-style Liquid Glass iMessage desktop app for Linux**, built with [`cupertino-kit`](https://github.com/DjDeveloperr/cupertino-kit), [Rune](https://github.com/anomalyco/rune) and [`AxxzyWasTaken/enclave-imsg`](https://github.com/AxxzyWasTaken/enclave-imsg).

Works natively on Apple Silicon Linux (**M1–M6**) with hardware **Secure Enclave BAA** attestation and **PQ3** post-quantum end-to-end encryption — **zero macOS VM, zero relay server, direct APNs + IDS**.

*Independent community project for Apple Silicon Linux. Not affiliated with Apple Inc. or Aurora Silicon.*

---

## Cupertino interface

![Dark Messages conversation](docs/screenshots/cupertino-dark.png)

![Light Messages conversation](docs/screenshots/cupertino-light.png)

Run `enclave-messages --snapshot ./qa-renders` to render both appearances, New Message, the inspector, Settings and setup with the offline backend. These renders use the solid fallback for compositor glass.

<details>
<summary>Legacy renderer screenshots</summary>

*All screenshots captured at native 2× Retina (`2360×1560`, `1180×780 pt`) with live refractive Liquid Glass.*

### 1-on-1 Conversation — Dark & Light Liquid Glass

![Enclave Dark Mode](docs/screenshots/02_1on1_dark.png)

![Enclave Light Mode](docs/screenshots/01_1on1_light.png)

### Liquid Glass Popovers, Group Media, Composer, PQ3 & Setup Doctor

| Tapback Glass Popover | Group Chat, Media Cards & Typing Indicator |
| :---: | :---: |
| ![Tapback Popover](docs/screenshots/05_tapback_popover_glass.png) | ![Group Media & Typing](docs/screenshots/04_group_media_typing.png) |
| **Rich Text Composer & Inline Reply** | **New Message with Live IDS / PQ3 Reachability** |
| ![Composer Rich Reply](docs/screenshots/07_composer_rich_reply.png) | ![New Chat PQ3](docs/screenshots/09_new_chat_to_pq3.png) |
| **Group Info & PQ3 Encryption Sheet** | **Setup Wizard & Live IDS / SEP Doctor Modal** |
| ![Group Info PQ3 Sheet](docs/screenshots/10_group_info_pq3_sheet.png) | ![Setup Doctor Modal](docs/screenshots/12_setup_doctor_modal.png) |

</details>

---

## Features

- **Cupertino interface**
  - A docked sidebar collapses below 740 points. Pin, mute, mark read or unread, or delete locally from a conversation’s context menu.
  - Choose Auto, Light or Dark in Settings. Where available, the compositor supplies glass for the sidebar and inspector.
  - Keep typing, reactions, replies and receipts alongside the messages. Open Info for shared media, links and device diagnostics.
- **Native Linux iMessage Backend (`enclave-imsg`):**
  - Direct APNs push connection, IDS handle reachability lookup, and **PQ3** post-quantum encryption.
  - Hardware **Secure Enclave BAA** attestation on Apple Silicon M1–M6 Linux — no macOS VM and no remote relay server.
  - Built-in first-run **Setup Wizard** (ADI provisioning, Apple ID sign-in, 2FA, handle registration), **CloudKit sync**, and live **Doctor** diagnostics.
- **Messaging**
  - Search conversations, filter unread chats and start a new conversation with phone or email recipients.
  - Reply, edit, unsend, add reactions, choose send effects and retry failed messages.
  - Stage attachments, preview images, record audio and use FaceTime controls during a call.
  - Import vCards and request iCloud contact sync. Manage notifications and read receipts in Settings.
  - Live setup can prefill the email from `APPLE_ACCOUNT_EMAIL` or `~/.local/state/apple-ecosystem/account.json`. Mock mode never loads the live account.

---

## Security & Privacy

- **Direct to Apple — Zero Relay Servers & Zero Telemetry:** Enclave connects directly from your machine to Apple's APNs, IDS, CloudKit, and FaceTime QuickRelay endpoints. There is no third-party relay server, no cloud proxy, no BlueBubbles bridge, no crash reporting, and no analytics.
- **End-to-End Encryption & Hardware Attestation:**
  - Messages use Apple's **NGM / PQ3** post-quantum end-to-end encryption protocol (`enclave-imsg`).
  - Device identity uses real **Secure Enclave (SEP) BAA** hardware attestation on Apple Silicon Linux — private hardware attestation keys never leave the Secure Enclave.
  - FaceTime Audio/Video streams use **SRTP** with per-session peer key wrapping (`enclave-facetime`) verified against each peer's P-256 NGM identity key, and camera/microphone devices are opened strictly on demand during active calls/recording (never at startup or idle).
- **Local-Only State Storage:**
  - Identity keys, IDS certificates, contacts, and message history stay strictly on your machine under `~/.local/share/imsg` (or your `--state-dir`), created with owner-only permissions (`0700` directories, `0600` files).
  - Enclave does not currently add a second application-level database encryption layer on top of Linux filesystem permissions; standard Linux full-disk encryption (LUKS / FileVault-equivalent) is recommended for at-rest protection, just like on desktop Linux messaging clients.
- **Open Source & Independent Status:**
  - Dual-licensed **MIT / Apache-2.0** in pure Rust so anyone can audit the code and build from source.
  - Enclave is an **independent, community-built project** that has not undergone a formal third-party cryptographic audit. Do not rely on it for high-stakes threat models without reviewing the source yourself.

---

## Performance

The GUI uses Rune’s low-power adapter preference, vsync, one frame of latency, virtual rows and a bounded thumbnail cache. The live backend wakes the window when events arrive. Typing motion stops on focus loss. Hiding the window clears the glass regions and trims decoded thumbnails. The daemon runs without creating a window.

At startup, Enclave automatically enables non-compliant Vulkan adapters for Borealis/Honeykrisp (`WGPU_ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER=1`) and opts out of game frame-generation implicit layers (`DISABLE_MAKO=1`, `DISABLE_LSFGVK=1`) unless you override them in your environment.

---

## Quick Start

### Prerequisites

- **Rust `1.90+`** (`cargo`, `rustc`) — install via [rustup.rs](https://rustup.rs)
- **Protocol Buffers compiler (`protoc`)** — e.g. `pacman -S protobuf`, `apt install protobuf-compiler`, or `dnf install protobuf-compiler`
- **Vulkan 1.2+ GPU driver** (Mesa Honeykrisp/Borealis on Apple Silicon Linux, or any standard Linux Vulkan driver)

### Build & Install

```bash
# Keep cupertino-kit v2 and enclave-messages in sibling directories.
git clone https://github.com/DjDeveloperr/cupertino-kit.git
git clone https://github.com/AxxzyWasTaken/enclave-messages.git
cd enclave-messages

# Build both launchers and run the offline tests.
cargo build --locked --release -p messages-cupertino
cargo test --locked -p messages-cupertino

# Installs the primary binary, desktop entry, icon and user service.
./install.sh --skip-build

# Or install system-wide:
sudo PREFIX=/usr/local ./install.sh
```

The two release binaries `enclave-messages` and `enclave-messages-cupertino` share the same entry point. Keep the workspace lockfile to select Rune’s patched `wgpu-hal` and `naga` revisions. Local video thumbnails and voice playback use `ffmpeg` and `ffplay` when available. Files open through `xdg-open`.

### Set Up the Local Apple Silicon SEP Signer (`aurora-baa-signer`)

Enclave signs iMessage BAA attestation locally using your Mac's Secure Enclave (`/dev/sep-key`) via the `aurora-baa-signer` system daemon. If the Setup Wizard shows **"No Local SEP Socket"**, install and start `aurora-baa-signer` from [`enclave-imsg`](https://github.com/AxxzyWasTaken/enclave-imsg):

```bash
# 1. Confirm your Aurora Linux kernel exposes the Secure Enclave device
ls -l /dev/sep-key

# 2. Build and install aurora-baa-signer + its systemd service
git clone https://github.com/AxxzyWasTaken/enclave-imsg.git
cd enclave-imsg
cargo build --release --features full --bin aurora-baa-signer
sudo install -m 0755 target/release/aurora-baa-signer /usr/local/bin/aurora-baa-signer
sudo install -m 0644 systemd/aurora-baa-signer.service /etc/systemd/system/aurora-baa-signer.service
sudo systemctl daemon-reload
sudo systemctl enable --now aurora-baa-signer.service

# 3. Ensure your user is in the wheel group (grants access to /run/aurora-baa-signer/sock)
groups | grep -qw wheel || sudo usermod -aG wheel "$USER"  # log out & back in if newly added

# 4. Verify the socket is live
ls -l /run/aurora-baa-signer/sock
```

Once `/run/aurora-baa-signer/sock` is present and readable by your user, relaunch Enclave and Step 1 will automatically detect local SEP hardware.

### Run

```bash
# Launch live iMessage client (opens Setup Wizard on first run)
enclave-messages

# Try the full Liquid Glass UI offline with sample conversations
enclave-messages --mock

# Override imsg state directory (default: ~/.local/share/imsg)
enclave-messages --state-dir ~/.local/share/imsg-alt

# Render offline mock views
enclave-messages --snapshot ./qa-renders

# Start background sync without a window
enclave-messages --daemon

# The original QA and showcase harness remains in the legacy package
cargo run -p enclave-messages-legacy -- --qa-capture ./legacy-renders
cargo run -p enclave-messages-legacy -- --showcase-frames ./showcase-frames
```

---

## Architecture

| Crate | Responsibility |
| :--- | :--- |
| `crates/messages-cupertino` | Primary Rune UI, libglass integration, launchers and offline snapshots. |
| `crates/messages-types` | Shared domain models, `UiState`, `BackendCommand` / `BackendEvent` protocol, `BackendHandle` trait, and offline `MockBackend`. |
| `crates/enclave-media` | Voice recording, audio and video capture, codecs, and playback. |
| `crates/enclave-facetime` | FaceTime sessions, QuickRelay transport, and audio and video packets. |
| `crates/messages-theme` | Tahoe Light/Dark design tokens, Liquid Glass presets, Bezier bubble/tail painter, iconography, rich-text layout, async LRU texture cache, and send-effects engine. |
| `crates/messages-backend` | `LiveImsgBackend` integrating `enclave-imsg`, local message & preferences persistence, `.vcf` contacts store, and Linux desktop notifications. |
| `crates/messages-sidebar-modals` | Floating glass sidebar & pinned grid, conversation header & recipient token bar, Group Info / PQ3 sheet, zoomable lightbox, Settings & Doctor modal, and Setup Wizard. |
| `crates/messages-timeline-composer` | Virtualized clustered message timeline, message rows, media cards, Tapback glass popover, multiline rich-text composer, and effect picker. |
| `crates/enclave-messages` | Legacy entry point (`enclave-messages-legacy`), `EnclaveApp` (`rust_glass::App`), global shortcuts, Vulkan environment setup, and headless `--qa-capture` / `--showcase-frames` harness. |

### Connecting another UI

Depend directly on `messages-types`, `messages-backend`, `enclave-media`, and `enclave-facetime` with their default features. Only the legacy UI crates enable `messages-types/rust-glass-compat` for widget marks, tapback geometry, colors, and materials. When building outside this workspace, carry over the vendored Quinn patches from the root Cargo manifest.

Use `Box<dyn BackendHandle>` for either `MockBackend::new()` or `LiveImsgBackend::start(state_dir, Some(UiWaker::new(move || handle.wake())))`, where `handle` wakes the UI event loop from a worker thread. Drain `try_recv()` at startup, on each wake, and after mock commands. Handle toasts and FaceTime video frames in the UI and pass state updates to `UiState::apply_backend_event`. Use `request_chat_history(&chat_id)` to load a conversation and `send(BackendCommand::...)` for user actions.

---

## Keyboard Shortcuts

Use Ctrl+N to start a conversation, Ctrl+F or Ctrl+K for sidebar search and Ctrl+, for Settings. Press Enter to send or Shift+Enter to insert a line break. Escape dismisses an overlay.

### Legacy shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl` / `Cmd` + `N` | Start a new message |
| `Ctrl` / `Cmd` + `K` | Focus sidebar conversation search |
| `Ctrl` / `Cmd` + `F` | Toggle in-chat message search |
| `Ctrl` / `Cmd` + `,` | Toggle Settings & Doctor modal |
| `Ctrl` / `Cmd` + `1`–`9` | Jump to conversation 1–9 (pinned chats first) |
| `Esc` | Dismiss topmost layer (lightbox → tapback → popover → modal → search → reply/edit → new chat) |
| `Enter` / `Shift` + `Enter` | Send message / insert newline |
| `Ctrl` / `Cmd` + `Enter` | Open bubble & screen send-effect picker |
| `Up` *(empty composer)* | Edit last outgoing message |
| `Ctrl` / `Cmd` + `B` / `I` / `U` | Toggle Bold / Italic / Underline in composer |
| `Ctrl` / `Cmd` + `Z` / `Shift` + `Z` (`Y`) | Undo / Redo in composer |
| `+` / `-` / `0` *(in Lightbox)* | Zoom in / zoom out / reset zoom |

---

## Credits

- [**cupertino-kit**](https://github.com/DjDeveloperr/cupertino-kit) — Shared controls, materials, power policy and libglass bridge.
- [**Rune**](https://github.com/anomalyco/rune) — Windowing, virtual lists and rendering.
- [**MasterKPG/rust-glass**](https://github.com/MasterKPG/rust-glass) — Pure-Rust Vulkan Liquid Glass UI framework.
- [**ehmo/imsg**](https://github.com/ehmo/imsg) — Upstream Rust iMessage protocol implementation.
- [**AxxzyWasTaken/enclave-imsg**](https://github.com/AxxzyWasTaken/enclave-imsg) — Apple Silicon Linux SEP BAA + PQ3 fork powering the live backend.

## License

Dual-licensed under either of:

- MIT License ([LICENSE-MIT](LICENSE-MIT))
- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))

at your option.
