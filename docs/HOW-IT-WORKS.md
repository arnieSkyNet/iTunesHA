# How iTunesHA works

[Back to the README](../README.md)

## Contents

- [Where the applications run](#where-the-applications-run)
- [Play, Pause and Resume](#play-pause-and-resume)
- [Next and Previous](#next-and-previous)
- [Shuffle](#shuffle)
- [Playlist selection](#playlist-selection)
- [Speaker selection](#speaker-selection)

Run iTunesHA directly from a shell or use optional voice automation. In the diagrams, an Alexa routine activates a virtual light bulb and HA Bridge runs the mapped command. The voice phrases and device actions are example mappings.

## Where the applications run

- **DACP client.** iTunesHA v0.3.0 uses direct HTTP to a paired iTunes hostname. The client code targets Windows, Linux and macOS. Supported build environments and verified installations are listed in the [build matrix](BUILDING.md).
- **iTunes host.** Keep an iTunes installation with compatible Remote support running on the playback computer. Classic Windows x86 iTunes is the protocol baseline. The Microsoft Store x64 installation has historical COM qualification. See the [test record](../TESTING.md) for DACP results.
- **Optional HA Bridge host.** HA Bridge is a platform-independent Java application. It can invoke a native iTunesHA client locally under the same user that paired it. A bridge host with a working DACP client can send supported commands without an iTunesHA installation on the playback computer. [Official HA Bridge repository](https://github.com/bwssytems/ha-bridge)
- **Windows compatibility route.** Historical deployments can continue to run iTunesHA beside iTunes, directly or through SSH from a separate bridge host. This route uses Windows COM or the signed-in Windows desktop.

## Play, Pause and Resume

![A voice phrase triggers an Alexa routine and an On or Off action. HA Bridge starts iTunesHA, which sends a paired DACP request to iTunes.](images/play-pause-resume.svg)

`action=Play` sends an explicit Play request, which can resume paused playback. `action=Pause` reads the DACP playback state and sends Pause or Play once. The Windows compatibility path uses COM `Play` or `PlayPause`. Use Play when you want an explicit resume. The literal legacy input `action=Resume` is a silent no-op.

## Next and Previous

![A navigation routine runs the configured command over SSH via HA Bridge. iTunesHA calls COM to move to the next or previous track.](images/next-previous.svg)

With a paired DACP profile, `action=Next` and `action=Previous` move through the queue. Navigation from pause can change the reported state from 3 to 2 while playback stays paused. Play and the Pause toggle can both start the newly selected track. The Windows compatibility commands call COM `NextTrack` or `PreviousTrack`. iTunes chooses the track and manages playback state and any resulting playback-history updates.

## Shuffle

![A shuffle routine activates a virtual light bulb and HA Bridge runs the command over SSH. iTunesHA changes the current playlist’s shuffle setting through COM.](images/shuffle.svg)

With a paired DACP profile, `action=Shuffle` flips and verifies the reported shuffle property. On the tested iTunes host, switching between ordinary and Smart Playlists carried the new shuffle setting across both contexts. On the Windows compatibility backend, `action=Shuffle` reads and inverts the shuffle setting on the current playlist. Each successful invocation flips the setting once.

## Playlist selection

![A playlist routine activates a virtual light bulb. HA Bridge runs an SSH command and iTunesHA reveals the named playlist and plays its first track through COM.](images/playlist-selection.svg)

Quote the entire `playlist=NAME` argument when the name contains spaces. On the Windows compatibility backend, iTunesHA looks up ordinary and Smart Playlists by name through COM. If the playlist exists, the command reveals it and invokes `PlayFirstTrack`. An unsuccessful lookup returns an error before playback changes. With a paired DACP profile, the same `playlist=NAME` command uses an exact name and asks iTunes to start from the first music item. See the [DACP qualification notes](DACP.md#playlist-browsing-and-playback-research).

## Speaker selection

![A speaker routine dims a virtual light bulb to a configured preset. HA Bridge starts iTunesHA, which selects the iTunes AirPlay outputs over DACP and verifies the result.](images/speaker-selection.svg)

DACP speaker commands discover live outputs, resolve exact names, aliases and groups, and submit the complete desired set once. The client skips unchanged sets and reads back changed selections. The Windows compatibility backend reads the AirPlay panel, enables new outputs and then disables unwanted outputs through UI Automation. From Session 0, an on-demand Windows task can reach the signed-in user's desktop. If the experimental agent was started separately, the same command can reach it through a local Windows named pipe. [Agent operation and fallback](SPEAKERS.md#experimental-speaker-agent)

See the [speaker command reference](SPEAKERS.md) for command syntax, desktop requirements, JSON and recovery. [Back to the README](../README.md)
