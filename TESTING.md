# Testing requirements

## v0.3.0 Debian development checks

- Debian 13 x86_64 built the native release. Formatting, Clippy with warnings denied and all 18 automated tests passed.
- The ARM hard-float release linked against a Bookworm sysroot and used no glibc symbol version newer than 2.34. The staged executable returned version 0.3.0 on a Raspberry Pi 3 B+ with 32-bit Bookworm, and its SHA-256 matched the cross-build. ARMv7 Clippy passed, and all 15 unit tests and CLI smoke checks passed on the Pi.
- Both Linux clients reached the iTunes information endpoint over HTTP. That endpoint is unauthenticated. Both clients started their PIN callback listener and DNS-SD publication. The native Linux results below cover fresh pairing and authenticated testing.

## v0.3.0 native Linux live qualification

The fresh Linux pairing survived repeated client process exits and authenticated sessions. The profile directory and credential file were owner-only. The client discovered four outputs on the classic Windows x86 iTunes host.

| Case | Native Linux observation |
| --- | --- |
| Play and Pause | Play resumed the original track. The reported playhead advanced after startup. Pause toggled in both directions. |
| Next and Previous | Each moved one track in the tested queue and preserved playing state when starting from playback. From paused, the commands reported player state 2, whereas the Windows compatibility tests preserved paused state. The state persisted at a delayed read-back. See the later standard transport checks for subsequent playback behaviour. |
| Shuffle | The reported property toggled and was restored on the original track. Behaviour across other ordinary and Smart Playlist contexts remains open. |
| Ordinary and Smart Playlists | A GUID-only session enabled DAAP database, playlist and item reads. The native CLI listed 32 rows without a Smart Playlist marker and nine with it, and resolved a first item for each playlist type. Counts matched the item responses for both sampled playlists. Read-only probes also verified grouping, sorted browse and track artwork. A native playspec run started the first track of a named ordinary playlist. The 14 following queue entries matched the catalogue in order. Player status omitted the playlist container ID. Smart Playlist playback remains open. |
| Speakers | Exclusive and multiple selection, add and remove, alias and group no-ops, concurrent repeated selections, unknown names and final-output rejection passed. One exclusive switch preserved the reported playing track and playback state. |
| Recovery | A loopback server held a synthetic pairing, then dropped a Next reply, refused a new connection and restarted. The CLI reported the uncertain outcome, sent Next once, and recovered on a subsequent read. Live iTunes server restart remains open. |

In the later playlist run, the iTunes TCP listener accepted connections, but server-info and both paired login modes timed out after the first queue read. The subsequent navigation and pause could not be verified. No speaker or volume writes were issued in that run. Live restart recovery and the final paused state still require checking on the iTunes host.

The transport tests restored the original playback identity, paused playhead and shuffle. The paused output test restored the original selection and both reported volume readings. In the playing test, restoring the original output and paused playhead left a different reported master level and one different per-output value, including on delayed read-back. The test sent no volume writes. Apple Remote comparison and exact volume restoration in this case remain open.

| Speaker operation | CLI wall time | Selection HTTP | Through verified read-back |
| --- | ---: | ---: | ---: |
| Add second output while paused | 237.50 ms | 221.65 ms | 225.88 ms |
| Select alternate output while paused | 69.02 ms | 14.86 ms | 56.69 ms |
| Exclusive switch while playing | 327.00 ms | 267.55 ms | 310.04 ms |
| Restore original output after pause | 97.21 ms | 33.23 ms | 83.55 ms |

The table contains individual native Linux samples. Audible activation still requires a listener. The owner-reported complete CLI measurement was 208 to 293 milliseconds, the audible baseline was 6 to 8 seconds and the audible target is 1 to 3 seconds.

## iTunes 12.13.12.3 upgrade and playback checks

The native Linux client authenticated with its retained PIN pairing after the Windows iTunes application was terminated, upgraded from 12.13.10.3 and reopened. Paired player status, speaker and volume reads, and the library catalogue succeeded. Six concurrent read processes sharing the same profile completed successfully. The upgrade run ended in paused state 3 and the reported speaker and volume snapshot matched the initial snapshot.

| Case | Live observation |
| --- | --- |
| Named ordinary and Smart Playlists | The normal `playlist=NAME` command started the first item of each sampled playlist. All 14 following ordinary entries and all six following Smart entries matched the catalogue in order. The player status omitted the playlist container ID. |
| Command time | The Smart and ordinary playlist invocations completed in about 874 and 1,024 milliseconds respectively. These samples include command execution and player read-back. Audible onset was unmeasured. |
| Next and Previous | Both navigated to the expected track while playing. Navigation from a paused queue selected a different track and remained non-playing. Starting from state 3, iTunes reported state 2 after navigation. Explicit Play resumed playback. |
| Shuffle | The property toggled and was restored while playing and while paused. The changed value carried across the two playlists in both directions. |
| Library selection research | An exact artist query returned matching entries. The sampled track-name and album queries returned no matches in that request form. A single-track cue returned HTTP and DMAP status 200 without verified playback of the requested track. |

The standard CLI entries `action=Next`, `action=Previous` and `action=Shuffle` passed in both a sampled ordinary playlist and a sampled Smart Playlist. After paused Next or Previous reported state 2, both explicit Play and the Pause toggle started the newly selected track and its playhead advanced. The legacy `action=Resume` left the selected track and paused state untouched. The run ended in state 3 with unchanged speaker and volume read-back.

Earlier HTTP timeouts coincided with an operator-observed software update dialogue. Restart and upgrade restored service with the retained pairing. The effect of dismissing the dialogue alone and the behaviour of missing-file notifications remain unverified.

### Independent ARMv7 PIN pairing

An ARMv7 client reached the PIN confirmation in iTunes 12.13.12.3, then received HTTP 503 during its first authenticated login and left no saved profile. An unauthorised synthetic login returned the same status from both ARMv7 and x86_64. The revised client kept the discovery advertisement active during verification and used bounded login-only retries. A fresh ARMv7 pairing then saved an owner-only profile, and subsequent independent processes authenticated with it. The two changes were qualified together, so the live result cannot distinguish the effect of the advertisement lifetime from the retry window.

### Native ARMv7 production migration

Manual acceptance on the ARMv7 host confirmed exact-name speaker selection and audible playlist playback. One named playlist invocation completed in 1.800 seconds. The production bridge verified all seven migrated action mappings through its running service, and the device IDs and unique IDs matched the backup. The independent pairing authenticated across separate service-account processes. The shutdown pause step paused playing iTunes and skipped a second pause. The test exercised the isolated pause step. The rollback rehearsal restored the original action mappings and shutdown hook, reloaded the bridge and then reapplied the native configuration. Reported speaker selection and volumes matched their initial snapshot after verification.

## v0.3.0 direct DACP qualification

An independent PIN-paired diagnostic client reached classic 32-bit Windows iTunes directly. Speaker discovery took 4.26–30.28 ms. Changed selection read-back took about 0.18–2.95 seconds across the measured cases. The unchanged diagnostic write and read-back took 41.80 ms. The diagnostic restored the original selection and paused playhead. The reported audible baseline was 6 to 8 seconds and the target is 1 to 3 seconds. Supervised listening is pending.

The Windows x64 Rust client imported the existing independent pairing, authenticated to classic x86 iTunes and discovered four speakers. A repeated selection returned zero changes and omitted the write. A paused-state switching run yielded the following single samples:

| Operation | Selection HTTP | Through verified read-back | Complete CLI wall time |
| --- | ---: | ---: | ---: |
| Multiple outputs | 211.40 ms | 223.16 ms | 293.23 ms |
| Unchanged multiple outputs | No write | Initial read only | 63.21 ms |
| Exclusive output | 31.85 ms | 89.09 ms | 207.84 ms |
| Restore initial outputs | 41.03 ms | 58.94 ms | 267.24 ms |

On a follow-up run, the read-back matched the original output set and the playback state, track, playhead and shuffle fields that iTunes supplied. Reported master and individual volume state differed across the switch and restoration, with no explicit volume write by the client. Exact volume restoration was not verified. The first run also observed HTTP 403 when reading through a second concurrent session using the same pairing. Use an independent pairing per active client profile and open a fresh session for reconciliation.

The classic host returned HTTP 200 and a shuffle property for an authenticated read. DAAP database enumeration returned HTTP 403 using the same paired session. This leaves playlist selection and shuffle write semantics unqualified. The Windows x86 candidate passed an authenticated speaker read, an alias and group no-op, an unavailable name with exit 1 and malformed syntax with exit 2.

The intended ARMv7 client host returned HTTP 200 from the iTunes information endpoint. This confirms connectivity. Authenticated ARMv7 execution, macOS and x64 Store DACP runtime, PIN callback acceptance in the Rust client, restart and VM lifecycle behaviour remain open. Test server restart, network loss, concurrent requests, dynamic and unavailable outputs and uncertain writes before deployment.

Verify PE32 output and runtime dependencies on 32-bit Windows 10. Compare legacy and candidate commands from equivalent player state. Test case sensitivity, Unicode and shell quoting, duplicate and mixed arguments, missing playlists, track boundaries, shuffle, exit status and output streams.

For speakers, cover all valid aliases, no-op requests including a disabled last checkbox, missing outputs, concurrent requests, changing foreground and DPI, partial failure and verified restoration. Check selection, focus, playback state, playhead and audible output separately. Exercise interactive and noninteractive contexts, logon, lock, suspend/resume, restarts and recovery. Ensure expired requests do not mutate state and ambiguous toggles are never replayed.

Validate existing HA Bridge and voice routine behaviour, cold boot and checkpoint restore, and shutdown callers that conditionally pause before suspension. Use a controlled test environment for power and relay tests. Record repeated monotonic timing samples for client, transport, worker startup, UI operations, reply and observable audio readiness. Agree regression thresholds after establishing a baseline.

## v0.3.0 handover probes

- On classic x86 iTunes, a direct paired protocol probe resumed the same paused track with Play and returned it to pause. Writing the opposite shuffle value changed the reported shuffle state and kept the same track. The probe then verified restoration of the original track, paused state, playhead and shuffle value. It sent no volume writes.
- The paired session returned HTTP 200 for remote capabilities and play queue metadata, and HTTP 403 for DAAP database and container enumeration. Omitting the viewer header did not grant DAAP enumeration and caused the tested controller reads to return HTTP 501.
- The opt-in Next, Previous and Shuffle commands have an automated request-sequence test. Live navigation parity, per-playlist shuffle semantics, new PIN callback and restart persistence, VM and network lifecycle, Apple Remote volume comparison, and audible switching acceptance remain open. The ARMv7 standard library was installed on the Windows development machine. The interrupted linker setup produced no ARM executable for staging.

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

In the measured x86 guest runs, Next/Previous process wall time was approximately 360–1,253 ms for Rust and 519–806 ms for the original. Shuffle took 234–263 ms and 386–438 ms respectively. The measured playlist calls overlapped in wall time. Rust timing output separates transport invocation from COM connection. Process wall time includes startup and excludes SSH. Sample times vary with the operation and iTunes state.

## 0.2.0 qualification

Both native MSVC targets passed formatting, Clippy with all warnings denied and 15 automated tests each. Both release binaries were built and examined as PE32 (x86) and PE32+ (x64). Automated speaker cases exercise exact names and selectors, no-op and invalid requests, enable-before-disable ordering, the sole-active checkbox guard and rollback following a lost toggle acknowledgement.

The existing COM transport uses the same adapter. Regression runs covered Play and Pause in both starting states, resume via Play, the literal Resume no-op, Next and Previous, shuffle, ordinary and Smart Playlists, diagnostic failures and invalid arguments.

On the classic guest, per-process Next and Previous times overlapped between Rust (about 0.50–2.06 s) and VBScript (about 0.54–1.54 s). The two measured Rust shuffle samples were 99–142 ms versus 303–361 ms for the original. These measurements include process startup and exclude SSH transport. They describe the observed samples and do not isolate installation or system load effects.

The private local HA Bridge migration fixture verified dry run, backup, targeting, read-back and rollback with simulated API responses. No production bridge write was exercised.

### Live speaker and session observations

- Store x64 passed the desktop speaker matrix, including exact single and multiple selection, both legacy orderings, aliases, groups, add/remove, zero-output and invalid-name rejection, repeated no-op requests and two concurrent calls. One live exclusive switch while playing was rejected and the original selection was recovered and verified. Removing one of two active outputs during playback preserved track identity, playing state and advancing playhead.
- Classic x86 was exercised through an authenticated SSH session in Session 0. The worker ran in the existing iTunes desktop session. The same selection, configuration, error, idempotence and concurrency matrix passed over SSH. Speaker selection while playing preserved track identity, playing state and advancing playhead. The harness restored the original outputs and paused playhead.
- Store x64 desktop tests ran on the signed-in Windows desktop. The existing SSH service did not accept the available unattended credentials for that account. Store Session 0 remains unqualified.
- Automated read-back observes iTunes selection and playback state. Audible output and gap duration were outside observation. Other iTunes versions, unusually large or clipped AirPlay panels and locked desktops remain outside this matrix.

In the measured Store desktop speaker run, discovery took 1.55 s, single-output switches took 1.56–1.92 s and the playing removal took 4.59 s. On the classic guest, CLI wall time including interactive task launch was 8.60 s for discovery, 10.35–14.80 s for single-output switches, 5.95 s for an identical selection and 30.47 s for a playing switch. These are individual observations and do not measure audible readiness or the SSH network round trip.

## 0.2.1 acceptance and performance

On 6 December 2026 the owner manually verified v0.2.0 switching between each individual output and both outputs over SSH to classic x86 iTunes. Music remained audible throughout. The Rust CLI returned in 15.318 s for an exclusive switch and 8.369 s for a two-output request. The owner noted an audible switch approximately 6 to 8 seconds after invocation and observed one foreground restoration warning.

The original VBScript took 27.083 s from both outputs to the second output, 20.833 s from the second output to the first, and 20.394 s from the first output to both. These owner measurements are individual observations. CLI completion, UI Automation selection confirmation and audible routing are separate observations. The target of 1 to 3 seconds applies to audible switching and requires listening or an external audio measurement.

### Classic guest timings

A Windows child-process stopwatch excluded the SSH network round trip. Each timed cycle used the same paused playback state and selection order. The instrumented v0.2.0 run completed one comparable cycle through the invalid-request case. A transient sharing violation during cleanup then stopped that run, and the harness restored the original selection. The final v0.2.1 run exercised three cycles and returned the expected status for each request. Untimed v0.2.0 startup probes measured 36–56 ms, and three active-output queries were 6.15–7.10 s.

| Case | Instrumented v0.2.0 | v0.2.1, three samples |
| --- | ---: | ---: |
| Launch and exit with --version | 113 ms | 72–184 ms |
| List all outputs | 7.00 s | 5.44–10.47 s |
| Exclusive switch | 8.82 s | 7.90–12.47 s |
| Select both outputs | 9.68 s | 7.39–7.85 s |
| Repeat the same selection | 9.83 s | 6.69–7.51 s |
| Reject an invalid output | 7.50 s | 6.02–7.04 s |

For the v0.2.1 discovery, exclusive, both-output and no-op cases, the observed stages were as follows. Snapshot and verification spans can overlap. Launch and delivery are approximate same-host clock differences.

| Stage | v0.2.1 observed range |
| --- | ---: |
| Request preparation and configuration | 1–3 ms |
| Private job setup | 5–92 ms |
| Scheduler connection | 7–49 ms |
| Task registration | 35–212 ms |
| Task launch to worker entry | 0.61–1.70 s |
| Worker entry to decoded request | 2–203 ms |
| Initialise UI Automation and find iTunes | 1.49–5.01 s |
| Read AirPlay snapshots, combined | 2.08–7.10 s |
| Resolve or open the AirPlay panel, within snapshots | 1.15–3.67 s |
| Locate and read fallback rows, within snapshots | 0.28–1.58 s |
| Toggle API calls, combined where applicable | 7–27 ms |
| Verify requested toggles | 0.50–1.33 s |
| Dismiss panel and verify foreground | 0.23–0.55 s plus 0.42–0.79 s |
| Worker result publishing and parent receipt, estimated | 25–141 ms |
| Delete task and remove job files | 4–9 ms combined |

The measured work is mainly UI Automation initialisation and panel reads. Task registration and deletion are comparatively small. The two-output and no-op samples were faster than the instrumented baseline. Exclusive switch and discovery times varied across samples. A resident process would add lifecycle and security work, and these traces do not establish an audible benefit from that design. The one-shot architecture remains in use. No foreground warning occurred in the final three-cycle guest run. Playback-state checks cannot establish the audible target of 1 to 3 seconds.

### Store desktop and regression coverage

The Store x64 desktop run passed discovery (1.11 s), both exclusive directions (1.56 s and 1.59 s), both-output selection (1.40 s), a repeated no-op (1.26 s), invalid output (1.13 s), last-output rejection and concurrent no-ops. Removing one of two outputs while playing took 4.20 s. COM read-back confirmed the same track, playing state and advancing playhead. The earlier instrumented Store run encountered an exclusive switch that iTunes did not confirm and successfully restored the prior selection. The final run restored the starting output set and closed the qualification instance. The existing Store SSH access limitation was outside this rerun.

Both native Windows targets passed formatting, Clippy with warnings denied, 16 automated tests each and release builds. On classic x86, the candidate also passed concurrent requests and a playing output removal, then restored the original paused playhead and selected outputs. Both installations passed Play, Pause, resume, Next, Previous, Shuffle and ordinary and Smart Playlist regression cases. The classic regression observed normal playback-history updates. The deployed executable's hash matched before and after staging and live qualification.

## 0.2.2 experimental agent qualification

The owner manually accepted v0.2.1 on the classic guest. Exclusive switch commands took 8.850–14.139 seconds, with no foreground restoration warnings. The owner heard no significant change in audible switching speed compared with v0.2.0. The original audible observation was approximately **6 to 8 seconds**. The target is **1 to 3 seconds to audible switching**.

The experiment compares the same executable with `ITUNESHA_ONE_SHOT=1` and with the interactive agent running. Speaker state is read back after each operation. Windows child-process wall time excludes the SSH network round trip. Audible output requires a separate observation.

| Classic guest case | One-shot, two samples | Warm agent, two samples |
| --- | ---: | ---: |
| Discover outputs | 9.23–15.30 s | 2.73–2.88 s |
| Exclusive switch between single outputs | 14.06–20.15 s | 5.51–5.58 s |
| Select both outputs | 9.21–10.57 s | 5.11–5.13 s |
| Repeat the same selection | 7.14–8.61 s | 4.15–4.24 s |
| Reject an invalid name | 6.78–13.65 s | 3.63–4.00 s |
| Return from two outputs to one | 13.94–18.13 s | 10.56–10.66 s |

The median exclusive command time fell from 17.11 s to 5.55 s in this run. The first agent request took 7.07 s and agent startup took 1.22 s. In the timed cases above, player discovery and setup accounted for 1.78–4.83 s in the one-shot worker. Warm validation and setup took 20–46 ms. AirPlay panel reads and toggle verification still accounted for much of the remaining time. The benchmark showed a command-time benefit from keeping the UI Automation client and player reference. It did not measure how soon the new output became audible.

The Store desktop agent reacquired iTunes after the test instance exited and restarted, and handled concurrent queries. An exclusive switch that Store iTunes did not verify returned an error. The harness read back the starting selection using the direct route. The first Store run also encountered a foreground activation error. Foreground access remains subject to Windows and the interactive desktop. Store SSH, Windows restart and VM suspend/resume were outside this live matrix.

The staged classic binary rejected a client launched from a different executable path. After terminating the idle test agent, a subsequent speaker read used the one-shot route and returned the same active selection. A manual agent restart succeeded and two concurrent requests retained both outputs. After warm-up, the agent showed no measurable CPU-time increase during a 10-second idle sample, with 1.83 MiB private memory and 10.31 MiB working set.

The measured CLI improvement supports keeping the agent available for manual acceptance. Automatic sign-in startup and production rollout remain disabled. Compare audible completion using the same music, outputs and network conditions before changing that policy.

Both native builds passed formatting, Clippy with warnings denied and 18 automated tests per architecture. Existing Play, Pause, resume, navigation, Shuffle and ordinary and Smart Playlist cases passed on both iTunes installations. The deployed Windows guest executable's SHA-256 was unchanged after staging and the first live qualification. The stage and recovery check found no remaining scheduled tasks or job directories.

The staged classic agent also passed a playing output removal. COM reported the same track, playing state and advancing playhead. The harness paused again and restored the starting speaker set and exact near-end playhead. Audible continuity and audible switching latency still need manual observation.
