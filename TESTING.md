# Testing requirements

Verify PE32 output and runtime dependencies on 32-bit Windows 10. Compare legacy and candidate commands from equivalent player state. Test case sensitivity, Unicode and shell quoting, duplicate and mixed arguments, missing playlists, track boundaries, shuffle, exit status and output streams.

For speakers, cover all valid aliases, no-op requests including a disabled last checkbox, missing outputs, concurrent requests, changing foreground and DPI, partial failure and verified restoration. Check selection, focus, playback state, playhead and audible output separately. Exercise interactive and noninteractive contexts, logon, lock, suspend/resume, restarts and recovery. Ensure expired requests do not mutate state and ambiguous toggles are never replayed.

Validate existing HA Bridge and voice routine behaviour, cold boot and checkpoint restore, and shutdown callers that conditionally pause before suspension. Use a controlled test environment for power and relay tests. Record repeated monotonic timing samples for client, transport, worker startup, UI operations, reply and observable audio readiness. Agree regression thresholds after establishing a baseline.

## 0.1.1 isolation sequence

1. Build the i686 release off the guest, verify PE32 x86 and record its SHA-256. Run the automated tests without opening iTunes. Keep any test binaries and results out of the production executable locations and automation paths.
2. In a separately authorised guest test window, use a temporary user-owned test directory with an explicit path. Verify the copied hash and run the candidate's help and version from the existing interactive desktop. Leave all automation callers on their existing commands.
3. With iTunes already running, record its process ID, session, and current playback state. Run only --check-playlist with an existing manual list, an existing Smart Playlist and an agreed absent name. The probe uses the Running Object Table and performs only property reads. Check that no process was started and playback and focus did not change. If the running object is unavailable or the probe stalls, record the outcome and end the probe. Use no activation fallback on the production guest.
4. Qualify Reveal, PlayFirstTrack, Pause in both playback states, track changes and Shuffle using a separate test iTunes library on an isolated VM, or an expressly approved maintenance window. Check empty, duplicate and missing playlists. Observe audible playback separately from the CLI's success. Clean up only the candidate artifacts after the approved test.

On the development host, automated tests cover argument selection, safe no-ops, CLI exit handling and Automation variants used for a missing object. They exercise no live playback.

## 0.1.2 verification

- Both architectures passed all nine automated tests, Clippy with warnings denied and formatting checks. MSVC inspection reported PE32 machine 0x014C for x86 and PE32+ machine 0x8664 for x64. Both are Windows console executables and import OLE32, OleAut32, the Visual C++ runtime and the Universal CRT.
- The staged x86 executable matched its development build hash and returned its version on a 32-bit Windows 10 guest. The SSH client process and the running player were in different sessions. Each attach-only probe returned MK_E_UNAVAILABLE (0x800401E3) from GetActiveObject before lookup. The player's process identity was unchanged. The observed probe durations measure process startup and failed attachment. Successful lookup and playback latency remain unmeasured.
- The unavailable object leaves ordinary, Smart and missing-playlist behaviour unverified against the running player. A saved library export can help select test cases. Its contents represent the export time. If attachment still fails from the existing interactive desktop, validate lookup in an isolated VM where controlled COM activation is safe.
