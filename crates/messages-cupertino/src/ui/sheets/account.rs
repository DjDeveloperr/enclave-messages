use super::*;
use rune::edit::SecretInput;

fn status(s: &M, t: Theme) -> El {
    let detected = s.ui.doctor.sep_available
        || matches!(
            s.ui.connection,
            ConnectionState::NeedsSetup(SetupStep::AppleIdCredentials {
                sep_detected: true,
                ..
            })
        );
    let (title, detail) = if detected {
        (
            "Secure Enclave available",
            "aurora-baa-signer is available for registration.",
        )
    } else if cfg!(target_arch = "x86_64") {
        (
            "No local Secure Enclave",
            "This x86_64 device needs access to a configured aurora-baa-signer for hardware attestation.",
        )
    } else {
        (
            "Secure Enclave unavailable",
            "On Aurora Silicon, start aurora-baa-signer and check access to its socket.",
        )
    };
    apple_card(
        row()
            .w_full()
            .padding(13.)
            .gap(10.)
            .center_y()
            .child(ic(
                &icons::SHIELD,
                21.,
                if detected { t.green } else { t.orange },
            ))
            .child(
                flex_col()
                    .gap(3.)
                    .child(label_wrap(title, BODY_STRONG, t.text))
                    .child(label_wrap(detail, SMALL, t.text2)),
            ),
        t,
    )
}
fn password(s: &M, submit: fn(&mut M, &mut Tx), t: Theme) -> El {
    labeled_secret_field(
        "password-row",
        "apple-password",
        "Password",
        "Apple ID password",
        &s.account.password,
        |s: &mut M| &mut s.account.password,
        Some(submit),
        t,
    )
}
fn verification(s: &M, submit: fn(&mut M, &mut Tx), t: Theme) -> El {
    col()
        .w_full()
        .center()
        .gap(8.)
        .child(label("Verification Code", HEADLINE, t.text))
        .child(verification_code_field(
            "verification",
            &s.account.code,
            |s: &mut M| &mut s.account.code,
            submit,
            t,
        ))
}
fn take(secret: &mut SecretInput) -> String {
    secret.take_secret().expose_secret(str::to_owned)
}
fn sign_in(s: &mut M, _: &mut Tx) {
    if s.account.busy {
        return;
    }
    let command = match &s.ui.connection {
        ConnectionState::NeedsSetup(SetupStep::TwoFactorCode { .. }) => {
            if s.account.code.text.len() != 6 {
                return;
            }
            Cmd::SetupSubmit2fa {
                code: std::mem::take(&mut s.account.code).text.clone(),
            }
        }
        ConnectionState::NeedsSetup(SetupStep::AppleIdCredentials {
            adi_ready: true, ..
        }) => {
            let email = s.account.email.text.trim().to_owned();
            if email.is_empty() || s.account.password.expose_secret(str::is_empty) {
                s.notice("Enter your Apple ID and password");
                return;
            }
            Cmd::SetupSignIn {
                email,
                password: take(&mut s.account.password),
            }
        }
        _ => Cmd::SetupProvisionAdi,
    };
    s.account.busy = true;
    s.command(command);
}
pub fn setup(s: &M, t: Theme) -> El {
    let mut page = col().w_full().gap(14.).child(
        row().w_full().justify_center().child(
            el().size(62., 62.)
                .center()
                .radius(18.)
                .gradient(Color::srgb(0x66e783), Color::srgb(0x1cb853))
                .child(ic(&icons::MESSAGE, 38., Color::WHITE)),
        ),
    );
    let (action, error) = match &s.ui.connection {
        ConnectionState::NeedsSetup(SetupStep::TwoFactorCode { email, error }) => {
            page = page
                .child(label_wrap(
                    format!("Enter the code sent to a trusted device for {email}."),
                    BODY,
                    t.text2,
                ))
                .child(verification(s, sign_in, t));
            (Some("Verify"), error.as_ref())
        }
        ConnectionState::NeedsSetup(SetupStep::SelectHandleAndRegister {
            candidate_handles,
            error,
        }) => {
            page = page.child(label_wrap("Choose your iMessage address", HEADLINE, t.text));
            for handle in candidate_handles {
                let handle = handle.clone();
                page = page.child(
                    menu_row(
                        &handle,
                        Some(&icons::USER_CIRCLE),
                        &pretty_handle(&handle),
                        Some(ic(&icons::CHEVRON_RIGHT, 13., t.text2)),
                        false,
                        t,
                    )
                    .disabled(s.account.busy)
                    .on_press(move |s: &mut M| {
                        s.account.busy = true;
                        s.command(Cmd::SetupCompleteRegistration {
                            handle: handle.clone(),
                            baa_url: None,
                            baa_cmd: None,
                        });
                    }),
                );
            }
            (
                candidate_handles.is_empty().then_some("Start Again"),
                error.as_ref(),
            )
        }
        ConnectionState::NeedsSetup(SetupStep::AppleIdCredentials {
            adi_ready, error, ..
        }) => {
            if *adi_ready {
                page = page
                    .child(labeled_text_field(
                        "email-field",
                        "email",
                        "Apple ID",
                        "name@example.com",
                        &s.account.email,
                        |s: &mut M| &mut s.account.email,
                        Some(|_: &mut M, tx: &mut Tx| tx.focus("apple-password", false)),
                        t,
                    ))
                    .child(password(s, sign_in, t));
            }
            (
                Some(if *adi_ready { "Sign In" } else { "Retry Setup" }),
                error.as_ref(),
            )
        }
        ConnectionState::Connected { handle, .. } => {
            page = page
                .child(label_wrap(
                    format!("Signed in as {}", pretty_handle(handle)),
                    HEADLINE,
                    t.text,
                ))
                .child(
                    secondary_btn("register", None, "Register All Handles", t)
                        .on_press(|s: &mut M| s.command(Cmd::RegisterAllHandles)),
                );
            (None, None)
        }
        _ => {
            page = page.child(label_wrap(
                "Set up this device to send and receive iMessages with your Apple Account.",
                BODY,
                t.text2,
            ));
            (Some("Continue"), None)
        }
    };
    if let Some(error) = error {
        page = page.child(label_wrap(error.clone(), SMALL, t.red));
    }
    if let Some(action) = action {
        page = page.child(
            accent_btn(
                "continue",
                None,
                if s.account.busy {
                    "Please wait…"
                } else {
                    action
                },
                t,
            )
            .w_full()
            .disabled(s.account.busy)
            .on_press(sign_in),
        );
    }
    page.child(status(s, t))
}

fn recover(s: &mut M, _: &mut Tx) {
    if s.ui.pcs_recovery_running {
        return;
    }
    let code = s.ui.pcs_recovery_needs_twofa;
    if code && s.account.code.text.len() != 6 {
        return;
    }
    if !code && s.account.recovery.expose_secret(str::is_empty) {
        s.notice("Enter your passcode or recovery key");
        return;
    }
    if !code
        && s.ui.pcs_recovery_needs_apple_password
        && s.account.password.expose_secret(str::is_empty)
    {
        s.notice("Enter your Apple ID password");
        return;
    }
    let record_id =
        s.ui.escrow_devices
            .get(s.account.device)
            .map(|d| d.record_id.clone());
    if !code && !s.account.use_key && record_id.is_none() {
        s.notice("Choose a trusted device");
        return;
    }
    let command = Cmd::RecoverPcsAndSync {
        record_id: if s.account.use_key { None } else { record_id },
        secret: take(&mut s.account.recovery),
        is_recovery_key: s.account.use_key,
        apple_id_password: (!code && s.ui.pcs_recovery_needs_apple_password)
            .then(|| take(&mut s.account.password)),
        twofa_code: code.then(|| std::mem::take(&mut s.account.code).text.clone()),
    };
    s.ui.pcs_recovery_running = true;
    s.command(command);
}
pub fn unlock(s: &M, t: Theme) -> El {
    let mut page = col().w_full().gap(13.);
    if let Some((ok, msg)) = &s.ui.pcs_recovery_result {
        page = page.child(label_wrap(
            msg.clone(),
            BODY,
            if *ok { t.green } else { t.red },
        ));
        if *ok {
            return page;
        }
    }
    if s.ui.pcs_recovery_needs_twofa {
        page = page.child(verification(s, recover, t));
    } else {
        page = page.child(segmented_pill(
            "method",
            &["Device Passcode", "Recovery Key"],
            s.account.use_key as usize,
            |s: &mut M, i| {
                s.account.use_key = i == 1;
                s.account.recovery = SecretInput::empty();
            },
            t,
        ));
        if !s.account.use_key {
            if s.ui.escrow_loading {
                return page.child(label("Looking up trusted devices…", BODY, t.text2));
            }
            if let Some(error) = &s.ui.escrow_error {
                page = page.child(label_wrap(error.clone(), SMALL, t.red));
            }
            for (i, d) in s.ui.escrow_devices.iter().enumerate() {
                let detail = d
                    .remaining_attempts
                    .map(|n| format!("{n} attempts remaining"))
                    .unwrap_or_else(|| "Trusted device".into());
                page = page.child(
                    device_row(
                        &format!("device-{i}"),
                        ic(&icons::LOCK, 18., t.text2),
                        d.device_name.as_deref().unwrap_or(&d.label),
                        &detail,
                        (i == s.account.device).then(|| ic(&icons::CHECK, 17., t.accent)),
                        t,
                    )
                    .on_press(move |s: &mut M| s.account.device = i),
                );
            }
        }
        let title = if s.account.use_key {
            "Recovery Key"
        } else {
            "Device Passcode"
        };
        page = page.child(labeled_secret_field(
            "credential-row",
            "credential",
            title,
            title,
            &s.account.recovery,
            |s: &mut M| &mut s.account.recovery,
            Some(recover),
            t,
        ));
        if s.ui.pcs_recovery_needs_apple_password {
            page = page.child(password(s, recover, t));
        }
    }
    page.child(
        accent_btn(
            "recover",
            None,
            if s.ui.pcs_recovery_running {
                "Unlocking…"
            } else {
                "Unlock and Sync"
            },
            t,
        )
        .disabled(s.ui.pcs_recovery_running)
        .on_press(recover),
    )
}
