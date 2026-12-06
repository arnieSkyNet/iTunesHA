# Speaker commands

Paired DACP clients run these commands directly against iTunes and keep separate local alias and group settings. DACP reports the number of outputs whose state changed in `toggles` and skips unchanged sets. Read active outputs after an uncertain write. Windows desktop, SSH and agent instructions below apply to the compatibility backend. [Direct DACP setup](DACP.md)

[Back to the README](../README.md) · [Speaker flowchart](HOW-IT-WORKS.md#speaker-selection)

## Discover and select outputs

```powershell
itunesha.exe --list-speakers
itunesha.exe --json --active-speakers
itunesha.exe 'speaker=Study,Hall Speaker'
itunesha.exe --set-speakers 'literal:Study, East' 'Hall Speaker'
itunesha.exe --add-speaker 'Hall Speaker'
itunesha.exe --remove-speaker 'Hall Speaker'
```

The legacy `speaker=` form splits on commas and preserves whitespace. Use the argument-per-name form to pass commas or other punctuation as part of a name. Quote each shell argument as needed. Name matching is exact and case-sensitive. A selector beginning with `literal:` consumes that prefix and treats everything after it as the displayed name. This also lets you identify a name that would otherwise resolve to a local alias or group.

Pass `--json` before a speaker or local configuration command for compact JSON. Successful speaker commands return an object containing `speakers`, keyed by displayed name with Boolean `selected` and `enabled` fields, and `toggles`, the number of control changes performed. A verified result can also include a `warnings` array if desktop cleanup could not restore focus or dismiss the panel. Active-only output contains just the selected entries. Default output is indented JSON. With --json, operational errors are JSON objects on stderr with an error field.

## Aliases and groups

```powershell
itunesha.exe --set-alias study 'Study Speaker'
itunesha.exe --set-group downstairs alias:study 'Hall Speaker'
itunesha.exe 'speaker=study'
itunesha.exe --add-speaker group:downstairs
itunesha.exe --list-aliases
itunesha.exe --list-groups
itunesha.exe --show-config
itunesha.exe --remove-group downstairs
itunesha.exe --remove-alias study
```

Keys use ASCII letters, digits, underscores or hyphens. Alias and group keys share one namespace. Bare selectors resolve to a local alias or group before matching a displayed name. `alias:` and `group:` require the corresponding key. Group creation resolves aliases to exact names when saved. Groups cannot contain other groups.

Configuration is stored at `%LOCALAPPDATA%\iTunesHA\speakers.json` for the current Windows user. Use the commands above to manage it. The configuration can name outputs that are temporarily disconnected. Selection requests validate availability before toggling the first control.

## Windows desktop and SSH

Keep iTunes open in the Windows desktop for the same account used by SSH. Use a reachable, unlocked desktop with the main iTunes window visible. Speaker control needs access to the AirPlay panel. It invokes and toggles Windows UI Automation controls. On providers with separate names and checkboxes, discovery uses the current label and panel bounds for UI Automation lookup. [Microsoft UI Automation hit-testing](https://learn.microsoft.com/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation-elementfrompoint)

```sh
ssh music-user@music-pc 'itunesha.exe --json --active-speakers'
ssh music-user@music-pc 'itunesha.exe speaker=study'
```

For Session 0, iTunesHA requests a one-shot Windows scheduled task with the caller's interactive token and least-privilege run level. Windows requires that user to be signed in and authorised to register and start the task. The task calls the same executable and uses a short-lived job directory with a Windows ACL for the caller and SYSTEM. Keep the executable and per-user data on a trusted local filesystem. Use SSH authentication with verified host keys. [Microsoft Task Scheduler logon types](https://learn.microsoft.com/windows/win32/taskschd/taskschedulerschema-logontype-principaltype-element)

## Errors and recovery

| Exit code | Meaning |
| --- | --- |
| 0 | The requested operation completed. |
| 1 | A configuration, Windows, iTunes, verification or recovery error occurred. Inspect stderr. |
| 2 | The command syntax or argument encoding is invalid. |

iTunesHA serialises its own requests and enables new outputs before disabling existing ones. It skips unchanged outputs, refuses to remove the last output and verifies the final selection. If a change fails after a toggle attempt, it reads the current state and attempts to restore the original selection. An interrupted process or inaccessible desktop can leave the selection unverified. Re-run `--active-speakers` before retrying. UI Automation verifies selections, while audible playback depends on the selected device and network.

If discovery fails, check that the expected iTunes window is visible and no other window covers the AirPlay panel. Ensure the SSH identity matches the signed-in user and the Task Scheduler permits interactive tasks. An ambiguous name or an unreadable state can prevent changes. Make sure the output can be selected normally in iTunes. If an exclusive switch fails during playback and recovery succeeds, check whether iTunes can connect to the new output before asking it to remove the current one.

## Performance tracing

Set `ITUNESHA_TIMING=1` before starting the executable. Speaker commands write a JSON timing record to stderr and keep their normal stdout format. The parent trace includes request preparation and lock wait, job creation, scheduler connection, task registration and start, result wait and both cleanup phases. A Session 0 result also carries the worker trace, with UI Automation discovery, preflight reads, toggle calls, verification, dismissal and focus restoration. Each span's start and duration are in microseconds relative to its own process entry. Spans can nest. The same-host difference between the two Unix timestamps estimates launch latency. Result wait also includes returning and publishing the worker result. Existing transport timing still reports connection and command timings.

For repeatable measurements, time a child process launched from the Windows host so network delay from the SSH client stays outside the sample. Compare requests with the same starting selection and playback state. Record an independent audible observation if measuring the time to hear the new output.

## Experimental speaker agent

Start, inspect and stop the agent from the same Windows account. Use the same path to the executable for all three commands and for speaker requests.

```sh
ssh music-user@music-pc 'itunesha.exe --start-speaker-agent'
ssh music-user@music-pc 'itunesha.exe --speaker-agent-status'
ssh music-user@music-pc 'itunesha.exe --json --active-speakers'
ssh music-user@music-pc 'itunesha.exe --json speaker=study'
ssh music-user@music-pc 'itunesha.exe --stop-speaker-agent'
```

The starter uses a temporary interactive task with no sign-in trigger. The agent handles speaker requests while waiting on a Windows named pipe. Alias management and all playback commands continue to use the existing CLI. Set `ITUNESHA_ONE_SHOT=1` on a speaker invocation to force the existing path for comparison. Combine it with `ITUNESHA_TIMING=1` to compare the timing records. An unreachable pipe before submission allows the existing route when the agent is absent. A busy agent, an untrusted pipe endpoint or an uncertain reply produces an error. A blocked Windows automation call can outlast the client timeout. Wait for the agent to respond, or inspect the interactive player before stopping it. Read the live selection before deciding whether to retry.

After an iTunes restart, the next request checks the old window and finds the new player. After an agent crash, sign-out or Windows restart, callers can use the existing route until the agent is started manually. A suspended VM can pause or interrupt an in-flight request. Once Windows and iTunes are responsive, check the active selection before issuing a new change. This release leaves startup at sign-in disabled. A future operator-managed logon task could run `itunesha.exe --speaker-agent` under the interactive iTunes account. [Task Scheduler interactive logon types](https://learn.microsoft.com/windows/win32/taskschd/taskschedulerschema-logontype-principaltype-element)
