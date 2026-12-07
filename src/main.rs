mod command;
mod dacp;
mod dacp_pairing;
#[cfg(windows)]
mod itunes;
mod speaker;
#[cfg(windows)]
mod speaker_agent;
#[cfg(windows)]
mod speaker_session;
mod speaker_timing;
#[cfg(windows)]
mod speaker_ui;

use std::process::ExitCode;

use command::{Command, ParseError};

const HELP: &str = "Usage: itunesha action=Play|Pause|Next|Previous|Shuffle
       itunesha \"playlist=NAME\"
       itunesha --check-playlist NAME
       itunesha --check-com [--attach-only]
       itunesha [--json] --list-speakers | --active-speakers
       itunesha speaker=NAME[,NAME] | --set-speakers SELECTOR...
       itunesha --add-speaker SELECTOR... | --remove-speaker SELECTOR...
       itunesha --set-alias KEY NAME | --remove-alias KEY | --list-aliases
       itunesha --set-group KEY SELECTOR... | --remove-group KEY | --list-groups
       itunesha --discover-dacp | --pair-dacp HOST [PORT] | --import-dacp FILE
       itunesha --dacp-status | --dacp-volumes | --dacp-transport Next|Previous|Shuffle
       itunesha --dacp-pause-if-playing
       itunesha --dacp-playlists | --dacp-playlist-first-item NAME
       itunesha --dacp-play-playlist NAME
       itunesha --show-config | --help | --version
       itunesha --start-speaker-agent | --speaker-agent-status | --stop-speaker-agent

Pause toggles playback. --check-playlist looks up a name without activation.
--check-com reads Version and PlayerState. COM activation can start iTunes.
Use --check-com --attach-only to query the running-object table without activation.";

fn main() -> ExitCode {
    let entered = std::time::Instant::now();
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    #[cfg(windows)]
    if let [flag, id] = args.as_slice()
        && flag == "--speaker-worker"
    {
        return match id
            .to_str()
            .ok_or("Invalid worker ID.".into())
            .and_then(|id| speaker_session::worker(id, entered))
        {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("itunesha: {error}");
                ExitCode::FAILURE
            }
        };
    }
    #[cfg(windows)]
    if args.len() != 1
        && args.iter().any(|arg| {
            matches!(
                arg.to_str(),
                Some(
                    "--speaker-agent"
                        | "--start-speaker-agent"
                        | "--speaker-agent-status"
                        | "--stop-speaker-agent"
                )
            )
        })
    {
        eprintln!("itunesha: Use speaker agent controls as standalone commands.");
        return ExitCode::from(2);
    }
    #[cfg(windows)]
    if let Some(result) = speaker_session::agent_command(&args) {
        return match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("itunesha: {error}");
                ExitCode::FAILURE
            }
        };
    }
    if args
        .iter()
        .any(|arg| arg == "--discover-dacp" || arg == "--pair-dacp")
    {
        match args.as_slice() {
            [flag] if flag == "--discover-dacp" => return finish(dacp_pairing::discover()),
            [flag, host] | [flag, host, _] if flag == "--pair-dacp" => {
                let port = args
                    .get(2)
                    .map_or(Some(3689), |port| port.to_str()?.parse().ok());
                if let (Some(host), Some(port)) = (host.to_str(), port) {
                    return finish(dacp_pairing::pair(host, port));
                }
            }
            _ => {}
        }
        eprintln!("itunesha: Use --discover-dacp or --pair-dacp HOST [PORT] standalone.");
        return ExitCode::from(2);
    }
    if args.iter().any(|arg| arg == "--import-dacp") {
        if let [flag, path] = args.as_slice()
            && flag == "--import-dacp"
        {
            return finish(dacp::Credential::import(std::path::Path::new(path)));
        }
        eprintln!("itunesha: Use --import-dacp FILE as a standalone command.");
        return ExitCode::from(2);
    }
    if args.iter().any(|arg| {
        arg == "--dacp-status"
            || arg == "--dacp-pause-if-playing"
            || arg == "--dacp-volumes"
            || arg == "--dacp-transport"
            || arg == "--dacp-playlists"
            || arg == "--dacp-playlist-first-item"
            || arg == "--dacp-play-playlist"
    }) {
        match args.as_slice() {
            [flag] if flag == "--dacp-status" => return finish(dacp::run_playback_snapshot()),
            [flag] if flag == "--dacp-pause-if-playing" => {
                return finish(dacp::run_pause_if_playing());
            }
            [flag] if flag == "--dacp-playlists" => {
                return finish(dacp::run_playlist_listing(None));
            }
            [flag, name] if flag == "--dacp-playlist-first-item" => {
                if let Some(name) = name.to_str().filter(|name| !name.is_empty()) {
                    return finish(dacp::run_playlist_listing(Some(name)));
                }
            }
            [flag, name] if flag == "--dacp-play-playlist" => {
                if let Some(name) = name.to_str().filter(|name| !name.is_empty()) {
                    return finish(dacp::run_playlist(name));
                }
            }
            [flag] if flag == "--dacp-volumes" => return finish(dacp::run_volume_snapshot()),
            [flag, action] if flag == "--dacp-transport" => {
                let action = match action.to_str() {
                    Some("Next") => Some(command::Transport::Next),
                    Some("Previous") => Some(command::Transport::Previous),
                    Some("Shuffle") => Some(command::Transport::ToggleShuffle),
                    _ => None,
                };
                if let Some(action) = action {
                    speaker_timing::start(speaker_timing::requested(), entered);
                    let result = dacp::run_transport(action);
                    if let Some(trace) = speaker_timing::finish() {
                        eprintln!("{}", serde_json::json!({ "itunesha_timing": trace }));
                    }
                    return finish(result);
                }
            }
            _ => {}
        }
        eprintln!("itunesha: Use DACP qualification commands standalone. See --help.");
        return ExitCode::from(2);
    }
    let command = match command::parse(&args) {
        Ok(command) => command,
        Err(error) => {
            let message = match error {
                ParseError::SpeakerSyntax => "Invalid speaker command. See --help.",
                ParseError::Probe => {
                    "Use --check-playlist NAME or --check-com [--attach-only] as a standalone command."
                }
                ParseError::Unicode => "Arguments must be valid Unicode.",
            };
            eprintln!("itunesha: {message}");
            return ExitCode::from(2);
        }
    };

    let result = match command {
        Command::Help => {
            println!("{HELP}");
            Ok(())
        }
        Command::Version => {
            println!("itunesha {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Command::NoOp => Ok(()),
        Command::Speaker(request) => {
            let json = request.json;
            speaker_timing::start(speaker_timing::requested(), entered);
            let result = if use_dacp() {
                dacp::run_speaker(request)
            } else {
                speaker::run(request)
            };
            if let Some(trace) = speaker_timing::finish() {
                eprintln!("{}", serde_json::json!({ "itunesha_timing": trace }));
            }
            return match result {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    if json {
                        eprintln!("{}", serde_json::json!({ "error": error }));
                    } else {
                        eprintln!("itunesha: {error}");
                    }
                    ExitCode::FAILURE
                }
            };
        }
        Command::Transport(action) if use_dacp() => {
            speaker_timing::start(speaker_timing::requested(), entered);
            let result = dacp::run_transport(action);
            if let Some(trace) = speaker_timing::finish() {
                eprintln!("{}", serde_json::json!({ "itunesha_timing": trace }));
            }
            result
        }
        Command::PlayPlaylist(name) if use_dacp() => dacp::run_playlist(&name),
        Command::CheckPlaylist(name) if use_dacp() => dacp::check_playlist(&name),
        request => run(request),
    };
    finish(result)
}

fn finish(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("itunesha: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(windows)]
fn run(request: Command) -> Result<(), String> {
    itunes::run(request)
}

#[cfg(not(windows))]
fn run(_request: Command) -> Result<(), String> {
    Err("iTunes COM control requires Windows.".into())
}

fn use_dacp() -> bool {
    !cfg!(windows)
        || (std::env::var_os("ITUNESHA_BACKEND").as_deref() != Some(std::ffi::OsStr::new("legacy"))
            && (dacp::configured()
                || std::env::var_os("ITUNESHA_BACKEND").as_deref()
                    == Some(std::ffi::OsStr::new("dacp"))))
}
