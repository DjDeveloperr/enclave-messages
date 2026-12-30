//! Native Messages front end. Both launchers enter here, including the systemd service.
mod media;
mod model;
mod ui;

use cupertino_kit::{CupertinoAppExt, full_size_titlebar, theme};
use messages_backend as backend;
use model::Messages;
use rune::{App, AppSpec};
use std::{path::PathBuf, process::ExitCode};

#[derive(Default)]
struct Options {
    mock: bool,
    setup: bool,
    daemon: bool,
    state: Option<PathBuf>,
    snapshot: Option<PathBuf>,
    logs: Option<usize>,
    light: bool,
}

pub fn run() -> ExitCode {
    match start() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("enclave-messages: {e}");
            ExitCode::FAILURE
        }
    }
}

fn start() -> Result<(), String> {
    let mut args = std::env::args().skip(1).peekable();
    let mut options = Options::default();
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                println!(
                    "enclave-messages [--mock] [--setup] [--light] [--state-dir PATH]
  --daemon           Run background sync without a window
  --logs [N]         Print the last N diagnostic lines (default 80)
  --snapshot DIR     Render offline dark and light previews"
                );
                return Ok(());
            }
            "--daemon" => options.daemon = true,
            "--mock" => options.mock = true,
            "--setup" => options.setup = true,
            "--light" => options.light = true,
            "--state-dir" => {
                options.state = Some(args.next().ok_or("missing state directory")?.into())
            }
            "--snapshot" => {
                options.snapshot = Some(args.next().ok_or("missing snapshot directory")?.into())
            }
            s if s == "--logs" || s.starts_with("--logs=") => {
                let n = s
                    .strip_prefix("--logs=")
                    .map(String::from)
                    .or_else(|| args.next_if(|s| !s.starts_with('-')))
                    .unwrap_or_else(|| "80".into());
                options.logs = Some(
                    n.parse()
                        .ok()
                        .filter(|&n| n > 0)
                        .ok_or("invalid log length")?,
                );
            }
            _ => return Err(format!("unknown argument {a} (see --help)")),
        }
    }
    if let Some(n) = options.logs {
        let dir = backend::resolve_state_dir(options.state);
        println!("{}", backend::tail_enclave_log(&dir, n));
        if let Ok(lines) = backend::tail_log_file(&dir.join("wire_errors.log"), n) {
            println!("{lines}");
        }
        return Ok(());
    }
    if options.daemon {
        let dir = backend::resolve_state_dir(options.state);
        backend::init_logging(Some(&dir), "daemon");
        return backend::daemon::run_sync_daemon(Some(dir)).map_err(|e| e.to_string());
    }
    // Set before starting any worker. Honeykrisp advertises Vulkan conformance 0.0.0.0.
    for (key, val) in [
        ("WGPU_ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER", "1"),
        ("DISABLE_MAKO", "1"),
        ("DISABLE_LSFGVK", "1"),
    ] {
        if std::env::var_os(key).is_none() {
            // SAFETY: entry point runs single-threaded up to this point.
            unsafe {
                std::env::set_var(key, val);
            }
        }
    }
    rune::set_app_id("enclave-messages");
    if let Some(dir) = options.snapshot {
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for light in [false, true] {
            let path = dir.join(if light { "light.png" } else { "dark.png" });
            snapshot(path, light, options.setup)?;
        }
        if !options.setup {
            for (name, prepare) in [
                (
                    "inspector",
                    (|s: &mut Messages| s.ui.group_info_open = true) as fn(&mut Messages),
                ),
                ("settings", |s| s.overlay = model::Overlay::Settings),
                ("compose", |s| {
                    s.compose();
                    s.recipient = rune::TextEdit::new("ma");
                }),
                ("setup", |s| {
                    s.overlay = model::Overlay::Setup;
                    s.ui.connection = messages_types::ConnectionState::NeedsSetup(
                        messages_types::SetupStep::AppleIdCredentials {
                            adi_ready: true,
                            sep_detected: false,
                            error: None,
                        },
                    );
                }),
            ] {
                let path = dir.join(format!("{name}.png"));
                window()
                    .args(["--snap".into(), path.to_string_lossy().into_owned()])
                    .init(move || {
                        let mut s = Messages::new(None, false, false, true);
                        prepare(&mut s);
                        s
                    })
                    .try_run()?;
            }
        }
        return Ok(());
    }
    let dir = (!options.mock).then(|| backend::resolve_state_dir(options.state));
    backend::init_logging(dir.as_deref(), if options.mock { "mock" } else { "gui" });
    window()
        .args([])
        .init(move || Messages::new(dir, options.light, options.setup, false))
        .try_run()
}

fn snapshot(path: PathBuf, light: bool, setup: bool) -> Result<(), String> {
    window()
        .args(["--snap".into(), path.to_string_lossy().into_owned()])
        .init(move || Messages::new(None, light, setup, true))
        .try_run()
}

fn window() -> App<Messages> {
    App::new(AppSpec {
        families: (theme::DEFAULT_SANS, theme::DEFAULT_MONO),
        min_size: Some((400., 460.)),
        setup: Some(Messages::boot),
        poll: Some(Messages::poll),
        on_key: Some(ui::key),
        ..AppSpec::without_init("Messages", (1120., 812.), ui::view)
    })
    .cupertino_low_power()
    .transparent(true)
    .titlebar(full_size_titlebar(52.))
    .on_focus(|s, focus, _| {
        s.focused = focus;
        s.activity_changed();
    })
    .on_visibility(|s, visible, _| {
        s.visible = visible;
        s.activity_changed();
    })
}

#[cfg(test)]
#[test]
fn render_offline_scene() {
    let path = std::env::temp_dir().join(format!("messages-{}.png", uuid::Uuid::new_v4()));
    snapshot(path.clone(), false, false).unwrap();
    let image = image::open(&path).unwrap().to_rgb8();
    std::fs::remove_file(path).unwrap();
    assert!(image.width() >= 1120 && image.height() >= 780);
    assert!(
        image
            .pixels()
            .any(|p| p[2] > 240 && p[0] < 40 && p[1] > 100)
    );
}
