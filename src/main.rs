mod command;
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
            let result = speaker::run(request);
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
        request => run(request),
    };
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
