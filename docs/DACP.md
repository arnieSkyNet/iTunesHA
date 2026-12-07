# Direct DACP control

[Back to the README](../README.md)

## Pair and configure

Run the client as the user that will invoke playback commands. Keep iTunes running and connect both computers to a trusted local network. On Windows and macOS, discovery uses the installed `dns-sd` tool. On Linux, it uses `avahi-browse`. PIN pairing calls the local DNS-SD library, which comes with macOS and Bonjour for Windows. Linux requires an Avahi DNS-SD compatibility library and running Avahi service.

1. Run `itunesha --discover-dacp` to browse iTunes Remote advertisements, or use a hostname supplied by your network administrator. Use the DNS-SD target hostname and port when available. The default port is 3689.
2. Run `itunesha --pair-dacp music-pc.local`. For a custom port, append it as a separate argument.
3. In desktop iTunes, select **iTunesHA** under Devices or Remotes and enter the four-digit PIN shown by the CLI. The iTunes host must reach the temporary callback interface selected by the client. The listener expires after three minutes.
4. Run `itunesha --json --list-speakers` to test paired authentication and enumerate outputs. Each pairing is separate from any existing phone Remote.

On Windows, pair under the Windows account running the CLI. The profile is `%LOCALAPPDATA%\iTunesHA-DACP` and credentials use user-scoped DPAPI. Linux and macOS store the profile under `${XDG_CONFIG_HOME:-$HOME/.config}/iTunesHA-DACP` with private directory and credential file permissions. The profile includes the iTunes hostname and port. To use a different host, move the current profile to a private backup before pairing again. A privately held independent diagnostic pairing can be imported with `itunesha --import-dacp /private/path/pairing.local.json`. Import validates the hostname and credential and attempts a paired login. Keep the original import file private.

Legacy DACP sends credentials and commands over HTTP. Keep this traffic on a trusted LAN and keep TCP 3689 off the public internet. This client disables HTTP proxies and redirects. CLI timing traces omit URLs, session IDs and pairing GUIDs. Speaker JSON can contain private display names.

## Manual acceptance

Run these commands from the directory containing a separately staged versioned Linux candidate. The hostname and speaker below are examples.

    ./itunesha-v0.3.0-armv7 --version
    ./itunesha-v0.3.0-armv7 --discover-dacp
    ./itunesha-v0.3.0-armv7 --pair-dacp music-pc.local
    ./itunesha-v0.3.0-armv7 --json --list-speakers
    ./itunesha-v0.3.0-armv7 --json --active-speakers
    ./itunesha-v0.3.0-armv7 --dacp-status
    ./itunesha-v0.3.0-armv7 --dacp-volumes
    ./itunesha-v0.3.0-armv7 action=Play
    ./itunesha-v0.3.0-armv7 action=Pause
    ITUNESHA_TIMING=1 ./itunesha-v0.3.0-armv7 --set-speakers "Study Speaker"
    ./itunesha-v0.3.0-armv7 --set-speakers "Study Speaker" "Hall Speaker"

Use a dedicated absolute `XDG_CONFIG_HOME` on each development client. Pair independently, one client at a time. The CLI verifies authenticated speaker access before saving a pairing. Record the current playlist in iTunes and use `--dacp-status` to capture the reported track name, playback state, shuffle and time fields. This snapshot may contain private track names. An unavailable optional field appears as null.

Capture the initial playlist, track, playhead, playback, shuffle, output and volume settings before making changes. Repeat the unchanged selection and check for zero toggles. Restore the initial output set and playback state through iTunes and verify the remaining settings there. Use a supervised listener and time from command invocation until audible playback on the requested output. Time request completion, CLI wall time and selected-output read-back independently.

Only one invocation per DACP profile executes at a time. Other client computers and phone Remotes can still race it. Give each active client profile its own pairing, since a second session using the same pairing returned HTTP 403 during testing. Reads can renew once after HTTP 401 or 403. Every CLI operation starts a fresh paired session. A failed or interrupted write can leave the outcome uncertain. Read current playback or speakers before attempting another change.

## Compatibility and research

The direct route supports Play, Pause toggle, Next, Previous, Shuffle, named playlists, speaker discovery, exact and multiple output selection, add and remove, aliases and groups. Legacy literal `action=Resume` is a silent no-op. Use `action=Play` to resume.

Use the standard commands with a paired profile:

    itunesha action=Next
    itunesha action=Previous
    itunesha action=Shuffle
    itunesha --dacp-volumes

The navigation commands send one request. On the classic Windows x86 iTunes host, both preserved playing state from playback. From paused, both selected a different track and remained non-playing. On iTunes 12.13.12.3 the reported state moved from 3 to 2. Both explicit Play and the Pause toggle started the newly selected track and advanced its playhead. Track boundaries still need qualification. The shuffle command reads the reported two-state property, writes the opposite value once and checks the result. The native Linux client verified reversible shuffle changes while playing and paused. On iTunes 12.13.12.3 the changed value carried across ordinary and Smart Playlists in both directions, unlike the per-playlist setting used by COM. The classic host accepted play queue reads in both session modes. Direct playlist browsing uses the separate library session described below. To collect separate request timing for these transport probes, set `ITUNESHA_TIMING=1`.

The read-only volume command reports the master value, reported per-output values and active speaker names. Its two requests are separate observations. Save the output privately because it can contain speaker names. To compare with Apple Remote, capture the starting snapshot, repeat the same output selection through Apple Remote without touching its volume controls, then capture another snapshot. Record the starting and ending output sets and both master and individual levels, including inactive outputs. Switching changed reported volume values in the existing direct-client tests. In a later native Linux playing test, restoring the original output left a different master level and one different per-output value. Apple Remote parity and exact restoration for that case remain unverified.

For the original COM transport and per-playlist shuffle, use `ITUNESHA_BACKEND=legacy` on the Windows iTunes computer. In PowerShell set `$env:ITUNESHA_BACKEND = 'legacy'` before invoking the CLI. Windows uses its legacy backend by default until that user pairs a DACP profile. Linux and macOS use DACP. The DACP profile has its own aliases and groups.

## Playlist browsing and playback research

    itunesha --dacp-playlists
    itunesha --dacp-playlist-first-item "Evening Mix"

These commands are read-only. Their JSON includes private library names or identifiers. The catalogue also reports the server's item count (`mimc`), base-library marker (`abpl`) and special-playlist code (`aePS`) when available. The first-item command matches an exact name, rejects ambiguity, and returns null for an empty list.

The classic Windows x86 host accepted `/login?pairing-guid=0x…` with the existing `Viewer-Only-Client: 1` and `Client-DAAP-Version: 3.0` headers. Adding `hasFP=1` still allowed controller reads but caused `/update`, `/databases` and container enumeration to return HTTP 403. The header set published from an iPhone capture reproduced that distinction. It used `Remote/1021`, `Client-DAAP-Version: 3.13`, `Client-ATV-Sharing-Version: 1.2`, `Client-iTunes-Sharing-Version: 3.15`, `Viewer-Only-Client: 1` and gzip. Changing version or sharing headers did not resolve the 403 with `hasFP=1`. The two session modes use the same legitimate PIN pairing and separate session IDs returned in `mlid`. The established command route keeps its existing login. The library commands open a GUID-only session and log out after the read. [pyatv iPhone Remote capture notes](https://github.com/postlund/pyatv/blob/master/docs/documentation/protocols.md) · [Historical Remote login sequence](https://theapplewiki.com/wiki/Remote.app)

Read `/databases` for the numeric database `miid`, `/databases/{database}/containers` for playlist `miid` and `aeSP`, and `/databases/{database}/containers/{playlist}/items` for track `miid` and playlist membership `mcti`. Use the same session for these reads. The first-item selector requests `index=0-0`. DAAP listing identifiers and `dmap.persistentid` serve different purposes. iTunes returned persistent IDs for the listed database and both playlist types. The CLI represents them as hexadecimal strings to preserve all 64 bits. The reference `/ctrl-int/1/playspec` request uses persistent IDs for `database-spec` and `container-spec`, and a container item ID for `container-item-spec`. Run `itunesha "playlist=Evening Mix"` for playback with a paired DACP profile. The explicit `--dacp-play-playlist NAME` qualification entry point uses the same implementation. The command resolves the exact name and sends one `playspec` request using the first music item. It checks for playback of that track in the expected database. When iTunes reports a playlist container in the player status, it must match the requested container. Both playlist types returned an unset container during live playback, so queue ordering provided independent evidence. Windows Reveal remains a COM side effect. [DAAP response fields](https://github.com/bjoernricks/daap-protocol) · [OwnTone playspec reference](https://github.com/owntone/owntone-server/blob/master/src/httpd_dacp.c)

## Additional library routes

Apple Remote displayed playlist counts and both playlist types, plus artists, albums, artwork, alphabetical navigation and other media views. A paired catalogue can include base-library and special containers as well as user playlists. The tested host returned 41 rows, while the phone displayed 33. The metadata distinguishes these row types. The phone's exact visibility rules remain to be measured.

| Capability | Read-only observation with the independently paired client |
| --- | --- |
| Playlist counts and items | `/databases/{database}/containers` returned `mimc`. In ordinary and Smart Playlist samples, that count matched `mtco` from the item endpoint. Item rows included artist, album and artwork-count fields when requested. |
| Artists, albums, genres and composers | `/databases/{database}/browse/{category}` returned lists. `/databases/{database}/groups` accepted `group-type=artists` and `group-type=albums`. Those group reads and the sorted artist browse returned `mshl` with `include-sort-headers=1`. |
| Artwork | `/databases/{database}/items/{item}/extra_data/artwork` returned images for the sampled tracks with `mw=64&mh=64`. A group-artwork specimen returned 404 and a paused now-playing artwork read returned 204. |
| Search and media kinds | A bounded `/databases/{database}/items` request accepted `query`, including synthetic name and extended-media-kind filters. This establishes the route. Exact Apple Remote filters and media coverage remain open. |
| Other screens | Playlist editing, internet radio, audiobooks, films, music videos, podcasts, TV programmes and shared libraries were observed in the phone interface. Their request mapping and any write semantics are outside the current implementation. |

The independent probe verified route behaviour on this host. See the open-source grouping, artwork and sorting references for the request shapes. [OwnTone DAAP handlers](https://github.com/owntone/owntone-server/blob/master/src/httpd_daap.c) · [Ruby DACP client](https://www.rubydoc.info/gems/dacpclient/DACPClient/Client)

For an exact phone comparison, supervise a brief request-only capture on the iTunes host. Filter to the paired phone and iTunes port. Exclude login, logout and pairing, use a sanitiser before persisting output, and keep only route templates, parameter names and allowlisted protocol header values. On separate passes, open an ordinary playlist, a Smart Playlist, a track in a restorable queue, and the artist and album lists. Keep packet data, captures and library names outside Git. Reproduce the observed playback request only with the existing independent client pairing and verify the selected track and queue before attempting further writes.

## Supervised iPhone Remote comparison

Use the existing paired profile and a track long enough for each sample. Record the original playlist or queue, track, playhead, shuffle, selected outputs and volume settings in iTunes. In the shell, set `cli` to the native executable. Replace the speaker names with the exact names returned by the first command.

```sh
cli=./target/release/itunesha
umask 077
run=$(mktemp -d)
"$cli" --json --list-speakers >"$run/speakers.json"
"$cli" --dacp-status >"$run/playback-before.json"
"$cli" --dacp-volumes >"$run/dacp-before.json"
ITUNESHA_TIMING=1 /usr/bin/time -f 'cli_wall_seconds=%e' \
  "$cli" --json --set-speakers 'literal:Study Speaker' \
  >"$run/dacp-selection.json" 2>"$run/dacp-timing.log"
"$cli" --dacp-volumes >"$run/dacp-after.json"
```

Have a listener at the destination record time to audible playback from command invocation. Use the `setspeakers` and `selection_through_readback` trace spans for HTTP and observed selection separately. Restore the starting output set and verify the master and individual levels in iTunes before comparing the phone. Repeat from the same playing state and playhead where feasible.

```sh
"$cli" --dacp-volumes >"$run/phone-before.json"
# Switch to the same destination in iPhone Remote without touching its volume sliders.
"$cli" --json --active-speakers >"$run/phone-selection.json"
"$cli" --dacp-volumes >"$run/phone-after.json"
```

Time audible activation from the phone tap with the same observer. Capture immediate and delayed volume readings for each client, including inactive outputs. Repeat in both directions and record a no-op control. Restore the original player and speaker state in iTunes using the recorded settings. The baseline is **6 to 8 seconds** and the target is **1 to 3 seconds** for audible activation.

## Supervised playlist and restart qualification

Use a disposable playback queue or a playlist and track that the operator can restore. Select an existing ordinary playlist in iPhone Remote, then an existing Smart Playlist. Confirm each selected item belongs to the intended list in iTunes. To check shuffle scope, record both playlists' initial shuffle states. Toggle it in the first playlist with `action=Shuffle`, inspect the second, return to the first and inspect it again. Repeat in the other direction and restore both original settings. A single queue cannot establish per-playlist semantics.

During a maintenance window, save `--dacp-status`, `--dacp-volumes` and `--json --active-speakers`, then have the operator quit iTunes normally. While it is closed, run only `--dacp-status` and verify that it fails. Reopen iTunes normally, then repeat the same reads and `--dacp-playlists`. Confirm authentication succeeds with the retained profile and restore the recorded state in iTunes if needed.

## PIN confirmation and authenticated login

The iTunes confirmation acknowledges the PIN callback. iTunesHA keeps its Remote advertisement active while it verifies authenticated login and speaker discovery. A new pairing retries only login if iTunes responds with HTTP 503, then writes the local profile after verification. The CLI prints `DACP pairing verified and saved.` when that step finishes.

On Linux, the Avahi Bonjour compatibility library may print a notice when registering the Remote. A successful PIN callback followed by HTTP 503 places the observed failure at authenticated login. An unrecognised pairing also returned HTTP 503 in the compatibility checks, so the status alone cannot determine why verification failed.

## Modal dialogue checks

During an earlier test, the TCP listener continued accepting connections while the unauthenticated server-information request and both paired login modes timed out. The operator found an iTunes software update dialogue during the lockup and restored service by terminating and upgrading iTunes. After the upgrade, the same listener accepted TCP connections, server information returned HTTP 200, and paired status read-back succeeded. Dismissal without restart remains untested.

For a supervised comparison, record a healthy status read, then repeat the read while the operator observes a dialogue and again after dismissal, before restarting iTunes. Record whether TCP connects, whether server information responds, and whether a paired status read succeeds. For a missing-file notification, use an already-known unavailable item with the operator present and dismiss any locate-file prompt without changing the library. If a paired status read still succeeds while a prompt is visible, record that separately from a playback failure. Preserve files and library entries. If a write timed out, read back the player before issuing another command.

## Legacy versions

- **v0.2.1** is the established Windows production baseline. It uses COM and UI Automation with a direct or one-shot interactive worker. Build from commit `bf49e83c8c119a781a8871dd57ec780bc7f978b1`.
- **v0.2.2** is the Windows resident speaker-agent experiment. It retains COM playback and uses an optional local named-pipe agent for UI Automation. Build from commit `872bc410b22d440909f36c03a484702549bfadd7`.

Use a separate checkout for each version and follow its build instructions.

## Protocol references

iTunesHA uses original Rust code informed by the existing interoperability projects and specifications below.

- Apple documents the user-authorised four-digit workflow. [Pair iTunes Remote with iTunes for Windows](https://support.apple.com/en-mide/guide/itunes/itnsa1c27e74/12.13/windows/10)
- pyatv documents a DMAP pairing dialogue. OwnTone provides an independent DACP server reference, including volume property routes. [pyatv pairing implementation](https://github.com/postlund/pyatv/blob/master/pyatv/protocols/dmap/pairing.py) · [OwnTone DACP implementation](https://github.com/owntone/owntone-server/blob/master/src/httpd_dacp.c)
- The legacy pairing digest and service discovery follow published protocol primitives. [RFC 1321](https://www.rfc-editor.org/rfc/rfc1321) · [RFC 6762](https://www.rfc-editor.org/rfc/rfc6762) · [RFC 6763](https://www.rfc-editor.org/rfc/rfc6763)
