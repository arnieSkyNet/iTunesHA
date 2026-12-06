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

## 0.1.3 connection qualification

Both native MSVC release builds and ten automated tests per target passed. The x86 main executable also ran on a 32-bit Windows guest. An eight-sample read-only check on each of three client/server combinations returned Version and PlayerState and retained the sole existing player process. This covered classic x86 activation and packaged x64 activation from both x64 and x86 clients. Attach-only lookup returned MK_E_UNAVAILABLE in each tested context.

Measure registration selection, acquisition of IDispatch, property reads and wall time independently. Wall time includes client process startup and exit and excludes SSH. Registration selection was below one millisecond in this run. Repeated traces did not reproduce the earlier multi-second packaged acquisition samples. Measurements across different Windows sessions, installations and machines cannot isolate an OS, package, or server cause. An x86 and x64 client comparison against the same packaged server measures the client bitness difference under those test conditions. Cold launch was excluded from this live test.

## Play, Pause and resume qualification

Use an ordinary existing track that is already paused, with a known track ID, position and ample time remaining. Obtain approval before interrupting any existing playback. Read the current player process and COM state, track and position before and after each command. Test explicit Play from paused, Pause from playing, explicit Play to resume, and Pause from paused. Confirm progress when playing and stable position when paused. Literal action=Resume leaves the paused state and position unchanged.

Measure process wall time separately from the optional ITUNESHA_TIMING output. Connection includes registration selection, activation and interface acquisition. Command time measures the transport dispatch and excludes observing the resulting player state. Legacy wall time also includes script startup and setup. If the track and process remain the same, restore the original paused state and playhead, then read both back. Leave files, tags, playlists and library entries untouched.

The 0.1.4 x86 live sequence passed with the candidate and the original runner. COM read-back confirmed the same player and track across commands, advancement while playing, a steady playhead while paused and restoration of the starting paused position. The legacy runner's wall time was measured from a separate test working directory. The x64 Store installation passed the same candidate sequence once an existing track was available at a known paused position. On both installations, Play resumed the original track at the paused position, literal Resume left the state alone, and Pause toggled from either state. The harness restored and read back each original playhead. The x64 comparison used the candidate only.

## Next and Previous qualification

The legacy Next and Previous commands call NextTrack and PreviousTrack respectively. Keep those mappings and leave restart, track changes and playback transitions to iTunes. PreviousTrack is distinct from BackTrack, which the iTunes COM reference describes as restarting the current track or going back when already at its start. [iTunes COM reference](https://documentation.help/iTunesCOM/interfaceIiTunes.html)

Both native builds and ten automated tests per architecture passed for 0.1.5, including the existing Play, Pause and Resume argument regressions. On x64 Store iTunes, Next from paused advanced to the next track and stayed paused. Previous from that track's start returned to the original track and stayed paused. The original playhead was restored and verified. The playback-history check detected a freshly updated skip timestamp during this sequence, so the remaining live tests were stopped without attempting to edit history. Playing cases, Previous later in a track, live regressions, x86 navigation and the legacy timing comparison remain pending. Use an isolated library before running further navigation tests under a no-metadata-changes requirement.

## 0.1.6 live matrix

The following results apply to the two tested installations. The x86 comparison used the original script in a separate working directory, with its log confined there.

| Case | Observed result |
| --- | --- |
| COM activation | The classic x86 and packaged x64 routes both returned Version and PlayerState. |
| Attach-only COM and playlist diagnostics | Both returned MK_E_UNAVAILABLE and exit 1 before inspecting playlists. The running player was unaffected. |
| Play, Pause and resume | COM observed progress when playing and a stable playhead when paused. Pause toggled in either direction. Play resumed the same track from its paused position. Literal Resume was a no-op. |
| Next and Previous | Both moved one track in the expected direction and preserved playing or paused state. Previous did so at both 0 and 45 seconds. The x86 legacy route matched. |
| Shuffle | Toggled on and back off with an unchanged track and paused position. The x86 legacy route matched. |
| Ordinary and Smart Playlist playback | Selected the expected playlist and played a verified member. The x86 legacy runner started the same track for each list, including the fixed-name Smart Playlist. COM collection order can differ from the order used by PlayFirstTrack. |
| Missing playlist | The Rust CLI returned exit 1 with a specific error and left playback unchanged even when a Play argument accompanied it. The legacy batch invocation returned 0 and left playback unchanged. |
| Invalid and ignored arguments | Malformed diagnostic requests and deferred speaker requests returned exit 2 without a mutation. Unknown or wrongly cased actions, song precedence and the last empty action remained no-ops. Help and version returned 0. |

The original track, playhead, playback context, paused state and shuffle setting were read back after testing on each player. Normal playback history was permitted during the exercise. No deliberate library edits were used in the matrix. No compatibility change to the transport or playlist dispatch code was needed.

In the measured x86 guest runs, Next/Previous process wall time was approximately 360?1,253 ms for Rust and 519?806 ms for the original. Shuffle took 234?263 ms and 386?438 ms respectively. The measured playlist calls overlapped in wall time. Rust timing output separates transport invocation from COM connection. Process wall time includes startup and excludes SSH. Sample times vary with the operation and iTunes state.

## 0.2.0 qualification

Both native MSVC targets passed formatting, Clippy with all warnings denied and 15 automated tests each. Both release binaries were built and examined as PE32 (x86) and PE32+ (x64). Automated speaker cases exercise exact names and selectors, no-op and invalid requests, enable-before-disable ordering, the sole-active checkbox guard and rollback following a lost toggle acknowledgement.

The existing COM transport uses the same adapter. Regression runs covered Play and Pause in both starting states, resume via Play, the literal Resume no-op, Next and Previous, shuffle, ordinary and Smart Playlists, diagnostic failures and invalid arguments.

On the classic guest, per-process Next and Previous times overlapped between Rust (about 0.50â€“2.06 s) and VBScript (about 0.54â€“1.54 s). The two measured Rust shuffle samples were 99â€“142 ms versus 303â€“361 ms for the original. These measurements include process startup and exclude SSH transport. They describe the observed samples and do not isolate installation or system load effects.

The private local HA Bridge migration fixture verified dry run, backup, targeting, read-back and rollback with simulated API responses. No production bridge write was exercised.

### Live speaker and session observations

- Store x64 passed the desktop speaker matrix, including exact single and multiple selection, both legacy orderings, aliases, groups, add/remove, zero-output and invalid-name rejection, repeated no-op requests and two concurrent calls. One live exclusive switch while playing was rejected and the original selection was recovered and verified. Removing one of two active outputs during playback preserved track identity, playing state and advancing playhead.
- Classic x86 was exercised through an authenticated SSH session in Session 0. The worker ran in the existing iTunes desktop session. The same selection, configuration, error, idempotence and concurrency matrix passed over SSH. Speaker selection while playing preserved track identity, playing state and advancing playhead. The harness restored the original outputs and paused playhead.
- Store x64 desktop tests ran on the signed-in Windows desktop. The existing SSH service did not accept the available unattended credentials for that account. Store Session 0 remains unqualified.
- Automated read-back observes iTunes selection and playback state. Audible output and gap duration were outside observation. Other iTunes versions, unusually large or clipped AirPlay panels and locked desktops remain outside this matrix.

In the measured Store desktop speaker run, discovery took 1.55 s, single-output switches took 1.56–1.92 s and the playing removal took 4.59 s. On the classic guest, CLI wall time including interactive task launch was 8.60 s for discovery, 10.35–14.80 s for single-output switches, 5.95 s for an identical selection and 30.47 s for a playing switch. These are individual observations and do not measure audible readiness or the SSH network round trip.
