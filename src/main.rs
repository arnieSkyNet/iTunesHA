mod command;
#[cfg(windows)]
mod itunes;

use std::process::ExitCode;

use command::{Command, ParseError};

const HELP: &str = "Usage: itunesha action=Play|Pause|Next|Previous|Shuffle
       itunesha \"playlist=NAME\"
       itunesha --check-playlist NAME
       itunesha --check-com [--attach-only]
       itunesha --help | --version

Pause toggles playback. --check-playlist looks up a name without activation.
--check-com reads Version and PlayerState. COM activation can start iTunes.
Use --check-com --attach-only to query the running-object table without activation.";

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let command = match command::parse(&args) {
        Ok(command) => command,
        Err(error) => {
            let message = match error {
                ParseError::UnsupportedSpeaker => {
                    "Speaker selection is unavailable in this version."
                }
                ParseError::InvalidProbe => {
                    "Use --check-playlist NAME or --check-com [--attach-only] as a standalone command."
                }
                ParseError::InvalidUnicode => "Arguments must be valid Unicode.",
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
