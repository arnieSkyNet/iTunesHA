use std::process::{Command, Output};

fn cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_itunesha"))
        .args(args)
        .output()
        .expect("run the test executable")
}

#[test]
fn version_and_help_are_available_without_itunes() {
    let version = cli(&["--version"]);
    assert!(version.status.success());
    let expected = format!("itunesha {}", env!("CARGO_PKG_VERSION"));
    assert_eq!(String::from_utf8_lossy(&version.stdout).trim(), expected);

    let help = cli(&["--help"]);
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("Pause toggles"));
}

#[test]
fn non_commands_do_not_require_itunes() {
    for args in [&[][..], &["action=Resume"], &["song=Title", "action=Play"]] {
        let output = cli(args);
        assert!(output.status.success());
        assert!(output.stdout.is_empty() && output.stderr.is_empty());
    }
}

#[test]
fn standard_transport_commands_reach_the_dacp_profile() {
    for action in ["action=Next", "action=Previous", "action=Shuffle"] {
        let output = Command::new(env!("CARGO_BIN_EXE_itunesha"))
            .env("ITUNESHA_BACKEND", "dacp")
            .env("XDG_CONFIG_HOME", "relative-test-profile")
            .env("LOCALAPPDATA", "relative-test-profile")
            .env_remove("ITUNESHA_TIMING")
            .arg(action)
            .output()
            .expect("run the test executable");
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(
            String::from_utf8_lossy(&output.stderr).trim(),
            "itunesha: No absolute user profile directory."
        );
    }
}

#[test]
fn mixed_or_malformed_requests_fail_before_itunes() {
    for args in [
        &["speaker=example", "action=Play"][..],
        &["--check-playlist"],
        &["--check-playlist", "Example", "action=Play"],
        &["--check-com", "action=Play"],
        &["--attach-only", "action=Play"],
        &["--dacp-playlists", "action=Play"],
        &["--dacp-playlist-first-item"],
        &["--dacp-playlist-first-item", ""],
        &["--dacp-play-playlist"],
        &["--dacp-play-playlist", ""],
        &["--dacp-play-playlist", "Example", "action=Play"],
    ] {
        let output = cli(args);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty() && !output.stderr.is_empty());
    }
}
