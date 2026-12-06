# iTunesHA

Play and pause iTunes, change tracks, shuffle, start a playlist or choose speakers from a Windows command line. Run it directly or connect it to Alexa with HA Bridge. The bridge is a separate Java application and can run on another computer or on the same Windows machine. [Official HA Bridge repository](https://github.com/bwssytems/ha-bridge)

![Voice commands pass through Amazon Alexa to play, pause or resume iTunes](docs/images/voice-to-itunes.svg)

**[How does it work?](docs/HOW-IT-WORKS.md#play-pause-and-resume)**

## Install and run

For iTunesHA **0.2.2**, use the **x86** build for 32-bit Windows or the **x64** build for 64-bit Windows. Put `itunesha.exe` in a folder you can access and open PowerShell there. iTunes must be installed. For speaker commands, open the main iTunes window in your Windows desktop session.

```powershell
.\itunesha.exe action=Play
.\itunesha.exe 'playlist=Evening Mix'
.\itunesha.exe --list-speakers
```

| Function | Example |
| --- | --- |
| [Play, pause and resume](docs/HOW-IT-WORKS.md#play-pause-and-resume) | `action=Play` starts or resumes. `action=Pause` toggles. |
| [Next and previous](docs/HOW-IT-WORKS.md#next-and-previous) | `action=Next` or `action=Previous` |
| [Shuffle](docs/HOW-IT-WORKS.md#shuffle) | `action=Shuffle` toggles the current playlist setting. |
| [Playlist selection](docs/HOW-IT-WORKS.md#playlist-selection) | `'playlist=Evening Mix'` |
| [Speaker selection](docs/HOW-IT-WORKS.md#speaker-selection) | `--set-speakers 'Study Speaker'` |

iTunesHA uses Windows COM and Windows UI Automation. [Building from source](docs/BUILDING.md#development-from-macos-or-linux) explains what developers can do from macOS or Linux.

An [experimental speaker agent](docs/SPEAKERS.md#experimental-speaker-agent) can be started manually for performance testing.

See the [speaker command reference](docs/SPEAKERS.md) for aliases, groups, multiple outputs and remote use. See [building from source](docs/BUILDING.md) for build commands and qualification status.
