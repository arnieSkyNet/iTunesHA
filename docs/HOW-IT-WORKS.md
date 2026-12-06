# How iTunesHA works

[Back to the README](../README.md)

## Contents

- [Play, Pause and Resume](#play-pause-and-resume)
- [Next and Previous](#next-and-previous)
- [Shuffle](#shuffle)
- [Playlist selection](#playlist-selection)
- [Speaker selection](#speaker-selection)

You can invoke iTunesHA directly on Windows. The diagrams show an optional Alexa integration. An Alexa routine activates the virtual light bulb device for the corresponding iTunes command. Say the iTunes voice phrase and the routine handles the light bulb action. HA Bridge maps that action to a configured command and SSH carries it to Windows. The voice phrases and device actions shown are example mappings.

The existing Play, Pause, Next and Previous routines have been migrated to Rust on the 32-bit deployment. The Shuffle and Playlist paths illustrate optional configuration. The existing deployed speaker mappings still use the original speaker implementation. The speaker diagram shows the proposed Rust integration.

## Play, Pause and Resume

![A voice phrase triggers an Alexa routine and an On or Off action. HA Bridge runs SSH, iTunesHA calls COM and iTunes starts, resumes or toggles playback.](images/play-pause-resume.svg)

`action=Play` calls COM `Play`, which also resumes paused playback. `action=Pause` calls `PlayPause`, so it pauses when playing and resumes when paused. Use Play when you want an explicit resume. The literal legacy input `action=Resume` is a silent no-op.

## Next and Previous

![A navigation routine runs the configured command over SSH via HA Bridge. iTunesHA calls COM to move to the next or previous track.](images/next-previous.svg)

The commands call COM `NextTrack` or `PreviousTrack`. iTunes chooses the track and manages playback state and any resulting playback-history updates.

## Shuffle

![A shuffle routine activates a virtual light bulb and HA Bridge runs the command over SSH. iTunesHA changes the current playlist’s shuffle setting through COM.](images/shuffle.svg)

`action=Shuffle` reads and inverts the shuffle setting on the current playlist. Each successful invocation flips the setting once.

## Playlist selection

![A playlist routine activates a virtual light bulb. HA Bridge runs an SSH command and iTunesHA reveals the named playlist and plays its first track through COM.](images/playlist-selection.svg)

Quote the entire `playlist=NAME` argument when the name contains spaces. iTunesHA looks up ordinary and Smart Playlists by name through COM. If the playlist exists, the command reveals it and invokes `PlayFirstTrack`. An unsuccessful lookup returns an error before playback changes.

## Speaker selection

![A speaker routine dims a virtual light bulb to a configured preset. HA Bridge runs the command over SSH and iTunesHA reads and changes the iTunes AirPlay outputs using Windows UI Automation.](images/speaker-selection.svg)

Speaker commands read the iTunes AirPlay panel with Windows UI Automation. The request resolves names, aliases and groups, checks the current selection, enables new outputs and then disables unwanted outputs. It reads back the result. From Session 0, the same executable uses an on-demand Windows task to reach the signed-in user's desktop.

See the [speaker command reference](SPEAKERS.md) for command syntax, desktop requirements, JSON and recovery. [Back to the README](../README.md)
