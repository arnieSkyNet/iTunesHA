# iTunes Home Automation (iTunesHA)

iTunesHA is a lightweight, cross-platform command-line application for controlling iTunes remotely. It is designed to integrate with home automation systems and is not limited to Amazon Alexa or HA Bridge. Its command-line interface can be used as the foundation for integrations with Home Assistant, Google Home, Apple Siri and Shortcuts, openHAB, Node-RED, custom scripts and other automation platforms. Neither Alexa nor HA Bridge is required.

**Demonstrated integration.** The diagrams below show the existing Amazon Alexa and HA Bridge setup. The [test record](TESTING.md#native-armv7-production-migration) documents live verification of the HA Bridge command mappings.

**Potential integrations.** Home Assistant, Google Home, Apple Siri and Shortcuts, openHAB, Node-RED and other custom automation integrations are possibilities for the CLI. The project has no recorded integration tests for those platforms.

Play and pause iTunes, change tracks, shuffle, start a playlist or choose speakers from the command line. With a paired DACP profile, iTunesHA v0.3.0 connects directly to iTunes for playback and speaker selection. Run it directly or connect it to Alexa with HA Bridge. The bridge is a separate Java application and can run on another computer or on the same Windows machine. [Official HA Bridge repository](https://github.com/bwssytems/ha-bridge)

![Voice commands pass through Amazon Alexa to play, pause or resume iTunes](docs/images/voice-to-itunes.svg)

**[How does it work?](docs/HOW-IT-WORKS.md#play-pause-and-resume)**

## Downloads and installation instructions

**Release v0.3.0**

Sign in to GitHub with access to this private repository. Choose the archive that matches your operating system and architecture. Verify it using the matching SHA-256 file before extracting the executable.

**Windows — 32-bit Intel/AMD (x86)**

[![Windows x86 ZIP](https://img.shields.io/badge/Windows%20x86%20ZIP-v0.3.0-blue?logo=windows11&logoColor=white)](https://github.com/arnieSkyNet/iTunesHA/releases/download/v0.3.0/itunesha-v0.3.0-windows-x86.zip)<br>

**Windows — 64-bit Intel/AMD (x64)**

[![Windows x64 ZIP](https://img.shields.io/badge/Windows%20x64%20ZIP-v0.3.0-blue?logo=windows11&logoColor=white)](https://github.com/arnieSkyNet/iTunesHA/releases/download/v0.3.0/itunesha-v0.3.0-windows-x64.zip)<br>

**Linux — 64-bit Intel/AMD (x86-64)**

[![Linux x86-64 archive](https://img.shields.io/badge/Linux%20x86--64%20archive-v0.3.0-green?logo=linux&logoColor=white)](https://github.com/arnieSkyNet/iTunesHA/releases/download/v0.3.0/itunesha-v0.3.0-linux-x86_64.tar.gz)<br>

**Raspberry Pi / Linux — 32-bit ARMv7 hard-float (armhf)**

[![Raspberry Pi ARMv7 archive](https://img.shields.io/badge/Raspberry%20Pi%20ARMv7%20archive-v0.3.0-green?logo=raspberrypi&logoColor=white)](https://github.com/arnieSkyNet/iTunesHA/releases/download/v0.3.0/itunesha-v0.3.0-linux-armv7-hardfloat.tar.gz)<br>

**Linux / compatible Raspberry Pi — 64-bit ARM (ARM64 / aarch64)**

[![Linux ARM64 archive](https://img.shields.io/badge/Linux%20ARM64%20archive-v0.3.0-green?logo=linux&logoColor=white)](https://github.com/arnieSkyNet/iTunesHA/releases/download/v0.3.0/itunesha-v0.3.0-linux-arm64.tar.gz)<br>

**macOS — Intel (x86-64)**

[![macOS Intel archive](https://img.shields.io/badge/macOS%20Intel%20archive-v0.3.0-blue?logo=apple&logoColor=white)](https://github.com/arnieSkyNet/iTunesHA/releases/download/v0.3.0/itunesha-v0.3.0-macos-intel.tar.gz)<br>

**macOS — Apple Silicon (ARM64)**

[![macOS Apple Silicon archive](https://img.shields.io/badge/macOS%20Apple%20Silicon%20archive-v0.3.0-blue?logo=apple&logoColor=white)](https://github.com/arnieSkyNet/iTunesHA/releases/download/v0.3.0/itunesha-v0.3.0-macos-apple-silicon.tar.gz)<br>

[Installation instructions](#install-and-run) · [v0.3.0 release notes and SHA-256 files](https://github.com/arnieSkyNet/iTunesHA/releases/tag/v0.3.0) · [Build and qualification matrix](docs/BUILDING.md)

GitHub Actions compiled all seven targets. Development builds received live iTunes qualification on Linux x86-64 and Raspberry Pi ARMv7, with limited live checks on Windows x86 and x64. The GitHub release archives have no recorded live iTunes acceptance. See the [test record](TESTING.md) for the checks performed.

## Install and run

Use the matching Windows, Linux or macOS archive above, or build the DACP client from source. The iTunes host still needs a desktop iTunes installation with compatible Remote support. The classic Windows x86 host is the protocol baseline. See the [build and qualification matrix](docs/BUILDING.md).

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
