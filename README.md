# iTunesHA

Play and pause iTunes, change tracks, shuffle, start a playlist or choose speakers from the command line. With a paired DACP profile, iTunesHA v0.3.0 connects directly to iTunes for playback and speaker selection. Run it directly or connect it to Alexa with HA Bridge. The bridge is a separate Java application and can run on another computer or on the same Windows machine. [Official HA Bridge repository](https://github.com/bwssytems/ha-bridge)

![Voice commands pass through Amazon Alexa to play, pause or resume iTunes](docs/images/voice-to-itunes.svg)

**[How does it work?](docs/HOW-IT-WORKS.md#play-pause-and-resume)**

## Install and run

Use an x86 or x64 Windows build to run locally, or build the DACP client for your Linux or macOS system. The iTunes host still needs a desktop iTunes installation with compatible Remote support. The classic Windows x86 host is the protocol baseline. See the [build and qualification matrix](docs/BUILDING.md).

Run these commands on the client computer. Replace `music-pc.local` with the iTunes hostname and `Study Speaker` with the exact name returned by discovery.

    itunesha --discover-dacp
    itunesha --pair-dacp music-pc.local
    itunesha --list-speakers
    itunesha action=Play
    itunesha --set-speakers "Study Speaker"

On Windows, use `.\itunesha.exe` from PowerShell. In iTunes, select the iTunesHA Remote and enter the PIN displayed by the client. Pairing saves the hostname and pairing credential to the current user's local profile. See the [DACP setup guide](docs/DACP.md) for manual hostname configuration, private profiles and manual acceptance.

| Function | Example |
| --- | --- |
| [Play, pause and resume](docs/HOW-IT-WORKS.md#play-pause-and-resume) | `action=Play` starts or resumes. `action=Pause` toggles. |
| [Next and previous](docs/HOW-IT-WORKS.md#next-and-previous) | `action=Next` or `action=Previous` |
| [Shuffle](docs/HOW-IT-WORKS.md#shuffle) | `action=Shuffle` toggles the current playlist setting. |
| [Playlist selection](docs/HOW-IT-WORKS.md#playlist-selection) | `'playlist=Evening Mix'` |
| [Speaker selection](docs/HOW-IT-WORKS.md#speaker-selection) | `--set-speakers 'Study Speaker'` |

Paired DACP profiles support Play, Pause toggle, Next, Previous, Shuffle, named playlist playback and speaker commands. The native DACP client can browse ordinary and Smart Playlists and look up names with `--check-playlist`. The Windows compatibility backend retains per-playlist Shuffle behaviour. Set `ITUNESHA_BACKEND=legacy` to select it explicitly on Windows.

v0.2.1 is the established Windows COM and UI Automation version. v0.2.2 adds an [experimental resident speaker agent](docs/SPEAKERS.md#experimental-speaker-agent). Both remain independently buildable. See [legacy versions](docs/DACP.md#legacy-versions).

See the [native acceptance sequence](docs/ACCEPTANCE.md) for playback and timed speaker checks. See the [speaker command reference](docs/SPEAKERS.md) for aliases, groups, multiple outputs and remote use. See [building from source](docs/BUILDING.md) for build commands and qualification status.
