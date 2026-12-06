# Changelog

## 0.3.0 candidate

- Add a cross-platform paired DACP path for Play, Pause toggle, and verified AirPlay output selection.
- Preserve the Windows COM, UI Automation, one-shot worker and experimental agent backends.
- Add a Bonjour PIN workflow, account-local credential storage and per-request timing. [DACP setup and limits](docs/DACP.md)

## 0.2.2

- Add an opt-in interactive speaker agent, per-account named pipe and temporary launch command.
- Keep the one-shot speaker route and add comparison timings for warm and cold requests.

## 0.2.1

- Add optional per-stage timings for local and Session 0 speaker commands.
- Reduce repeated Windows UI Automation work and verify foreground restoration without taking focus back from a different application.
- Clarify where iTunesHA and HA Bridge can run.

## 0.2.0

- Add native Windows UI Automation speaker discovery and selection, compact JSON, per-user aliases and saved groups.
- Add add/remove operations, read-back verification, selection recovery and an on-demand interactive task for Session 0 requests.
- Document the optional Alexa command path and preserve the legacy transport and playlist interface.

## 0.1.6

- Qualify existing COM commands on classic x86 and Microsoft Store x64 iTunes.
- Verify playback, track navigation, shuffle and ordinary and Smart Playlist selection.
