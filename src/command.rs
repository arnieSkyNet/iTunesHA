use std::ffi::OsString;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Help,
    Version,
    NoOp,
    Transport(Transport),
    PlayPlaylist(String),
    CheckPlaylist(String),
    CheckCom { attach_only: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    Play,
    TogglePlayback,
    Next,
    Previous,
    ToggleShuffle,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    InvalidUnicode,
    InvalidProbe,
    UnsupportedSpeaker,
}

pub fn parse(args: &[OsString]) -> Result<Command, ParseError> {
    let args: Vec<_> = args
        .iter()
        .map(|arg| arg.to_str().ok_or(ParseError::InvalidUnicode))
        .collect::<Result<_, _>>()?;

    match args.as_slice() {
        ["--help"] => return Ok(Command::Help),
        ["--version"] => return Ok(Command::Version),
        ["--check-com"] => return Ok(Command::CheckCom { attach_only: false }),
        ["--check-com", "--attach-only"] => return Ok(Command::CheckCom { attach_only: true }),
        _ if args.contains(&"--check-com") || args.contains(&"--attach-only") => {
            return Err(ParseError::InvalidProbe);
        }
        ["--check-playlist", name] if !name.is_empty() => {
            return Ok(Command::CheckPlaylist((*name).into()));
        }
        _ if args.contains(&"--check-playlist") => return Err(ParseError::InvalidProbe),
        _ => {}
    }

    let mut playlist = String::new();
    let mut song = String::new();
    let mut action = String::new();
    for arg in args {
        let key = arg.split_once('=').map_or(arg, |(key, _)| key);
        if key.trim().eq_ignore_ascii_case("speaker") {
            return Err(ParseError::UnsupportedSpeaker);
        }

        // Keep legacy case, last-wins behaviour and repeated key removal.
        for (prefix, value) in [
            ("playlist=", &mut playlist),
            ("song=", &mut song),
            ("action=", &mut action),
        ] {
            if arg.starts_with(prefix) {
                *value = arg.replace(prefix, "");
                break;
            }
        }
    }

    if !playlist.is_empty() {
        return Ok(Command::PlayPlaylist(playlist));
    }
    if !song.is_empty() {
        return Ok(Command::NoOp);
    }
    let transport = match action.as_str() {
        "Play" => Transport::Play,
        "Pause" => Transport::TogglePlayback,
        "Next" => Transport::Next,
        "Previous" => Transport::Previous,
        "Shuffle" => Transport::ToggleShuffle,
        _ => return Ok(Command::NoOp),
    };
    Ok(Command::Transport(transport))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strings(args: &[&str]) -> Result<Command, ParseError> {
        parse(&args.iter().copied().map(OsString::from).collect::<Vec<_>>())
    }

    #[test]
    fn transport_preserves_exact_names_and_toggle() {
        for (arg, action) in [
            ("action=Play", Transport::Play),
            ("action=Pause", Transport::TogglePlayback),
            ("action=Next", Transport::Next),
            ("action=Previous", Transport::Previous),
            ("action=Shuffle", Transport::ToggleShuffle),
        ] {
            assert_eq!(parse_strings(&[arg]), Ok(Command::Transport(action)));
        }
        for args in [
            &[][..],
            &["action=Resume"],
            &["action=play"],
            &["Action=Play"],
            &["unknown=Play"],
            &["action=Play", "action="],
        ] {
            assert_eq!(parse_strings(args), Ok(Command::NoOp));
        }
    }

    #[test]
    fn playlist_takes_precedence_and_last_value_wins() {
        assert_eq!(
            parse_strings(&[
                "playlist=Old",
                "song=Title",
                "action=Next",
                "playlist=Evening = Mix"
            ]),
            Ok(Command::PlayPlaylist("Evening = Mix".into()))
        );
        assert_eq!(
            parse_strings(&["playlist=Old", "playlist=", "action=Next"]),
            Ok(Command::Transport(Transport::Next))
        );
        assert_eq!(
            parse_strings(&["playlist=Aplaylist=B"]),
            Ok(Command::PlayPlaylist("AB".into()))
        );
        assert_eq!(
            parse_strings(&["song=Title", "action=Play"]),
            Ok(Command::NoOp)
        );
    }

    #[test]
    fn probe_and_speaker_requests_cannot_fall_through_to_playback() {
        assert_eq!(
            parse_strings(&["--check-com"]),
            Ok(Command::CheckCom { attach_only: false })
        );
        assert_eq!(
            parse_strings(&["--check-com", "--attach-only"]),
            Ok(Command::CheckCom { attach_only: true })
        );
        assert_eq!(
            parse_strings(&["--check-playlist", "Evening Mix"]),
            Ok(Command::CheckPlaylist("Evening Mix".into()))
        );
        for args in [
            &["--check-playlist"][..],
            &["--check-playlist", ""],
            &["--check-playlist", "Name", "action=Play"],
            &["--check-com", "action=Play"],
            &["--attach-only", "action=Play"],
            &["--check-com", "--attach-only", "playlist=Name"],
        ] {
            assert_eq!(parse_strings(args), Err(ParseError::InvalidProbe));
        }
        for args in [
            &[" SpEaKeR =a"][..],
            &["action=Play", "speaker"],
            &["speaker=a,b"],
        ] {
            assert_eq!(parse_strings(args), Err(ParseError::UnsupportedSpeaker));
        }
    }
}
