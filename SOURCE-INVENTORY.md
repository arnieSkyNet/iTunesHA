# Compatibility inventory

The production source and machine-specific evidence are kept locally in an ignored archive. This document records behavioural requirements for designing and testing a new implementation.

| Input | Compatibility requirement |
| --- | --- |
| action=Play | Explicit play or resume. |
| action=Pause | Toggle playback. Audit lifecycle callers that guard the toggle based on current player state. |
| action=Next, action=Previous | Move by one track in the corresponding direction. |
| action=Shuffle | Invert the current playlist shuffle setting. |
| playlist=NAME | Select the named playlist, reveal it and play its first track. A nonempty name takes precedence over song and action. |
| song=NAME | No-op when no playlist wins. A nonempty song suppresses action. The legacy runner wrote this to its log. |
| action=Resume, absent or unknown action | Silent no-op. The CLI skips COM and the legacy log for no-op requests. |
| speaker=SELECTION | Select the exact set of named outputs or configured aliases. Mixed requests are rejected with exit 2. See the [speaker reference](docs/SPEAKERS.md). |

Transport keys and action values are case-sensitive. Later arguments of the same key win, including empty values. Unknown arguments are ignored, and repeated occurrences of a recognised key literal within the argument are removed. A missing playlist returns exit 1 before any reveal or playback. COM errors return exit 1 and invalid probe usage returns exit 2. The CLI writes no legacy log. Verify any log consumers and empty-playlist behaviour before migration. Inventory fixed-playlist launchers separately.

Speaker selection requires the interactive desktop. Enable requested outputs before disabling unwanted outputs, skip matching state, verify each transition and exact final selection, restore focus and attempt recovery after partial mutation. Keep output names configurable. Report observed state and toggle count. Automated launchers need a stable argument, exit and timing contract.

## Playlist lookup

The CLI calls Sources.Item(1).Playlists.ItemByName and uses the first match returned by iTunes, preserving legacy source and duplicate-name selection. An empty or null COM object from the lookup is reported as a missing playlist. Manual and Smart Playlists share this path and keep their existing rules and track ordering in iTunes. A fixed-playlist launcher can pass its configured name as an argument. The live instance must still be checked for visibility of the named list and its first-track behaviour. [Apple iTunes COM SDK archive](https://documentation.help/iTunesCOM/interfaceIITPlaylistCollection.html) and [user playlist interface](https://documentation.help/iTunesCOM/interfaceIITUserPlaylist.html).
