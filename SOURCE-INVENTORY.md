# Compatibility inventory

The production source and machine-specific evidence are kept locally in an ignored archive. This document records behavioural requirements for designing and testing a new implementation.

| Input | Compatibility requirement |
| --- | --- |
| action=Play | Explicit play or resume. |
| action=Pause | Toggle playback. Audit lifecycle callers that guard the toggle based on current player state. |
| action=Next, action=Previous | Move by one track in the corresponding direction. |
| action=Shuffle | Invert the current playlist shuffle setting. |
| playlist=NAME | Select the named playlist, reveal it and play its first track. A nonempty name takes precedence over song and action. |
| song=NAME | Legacy logged no-op when no playlist wins. A nonempty song suppresses action. |
| action=Resume, absent or unknown action | Legacy no-op after setup. |
| speaker=SELECTION | Standalone case-insensitive exact selection. Support either output or both in either order. Return 0 for verified success, 1 for execution failure and 2 for invalid input. |

Capture transport key and action case sensitivity, unknown inputs, duplicate last-wins behaviour, empty values and legacy key replacement behaviour as fixtures. Preserve the distinction between an explicit Play and a toggle. Verify callers and error semantics for missing or empty playlists and whether relative legacy logging has consumers. Inventory fixed-playlist launchers separately.

Speaker selection requires the interactive desktop. Enable requested outputs before disabling unwanted outputs, skip matching state, verify each transition and exact final selection, restore focus and attempt recovery after partial mutation. Keep output names configurable. Report observed state and toggle count. Automated launchers need a stable argument, exit and timing contract.
