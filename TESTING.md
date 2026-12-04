# Testing requirements

Verify PE32 output and runtime dependencies on 32-bit Windows 10. Compare legacy and candidate commands from equivalent player state. Test case sensitivity, Unicode and shell quoting, duplicate and mixed arguments, missing playlists, track boundaries, shuffle, exit status and output streams.

For speakers, cover all valid aliases, no-op requests including a disabled last checkbox, missing outputs, concurrent requests, changing foreground and DPI, partial failure and verified restoration. Check selection, focus, playback state, playhead and audible output separately. Exercise interactive and noninteractive contexts, logon, lock, suspend/resume, restarts and recovery. Ensure expired requests do not mutate state and ambiguous toggles are never replayed.

Validate existing HA Bridge and voice routine behaviour, cold boot and checkpoint restore, and shutdown callers that conditionally pause before suspension. Use a controlled test environment for power and relay tests. Record repeated monotonic timing samples for client, transport, worker startup, UI operations, reply and observable audio readiness. Agree regression thresholds after establishing a baseline.
