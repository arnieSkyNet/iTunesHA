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

The direct route supports Play, Pause toggle, speaker discovery, exact and multiple output selection, add and remove, aliases and groups. Legacy literal `action=Resume` is a silent no-op. Use `action=Play` to resume.

Use the explicit qualification commands with a paired test profile:

    itunesha --dacp-transport Next
    itunesha --dacp-transport Previous
    itunesha --dacp-transport Shuffle
    itunesha --dacp-volumes

The navigation commands send one request. On the classic Windows x86 iTunes host, both preserved playing state from playback. From paused, both navigated and reported player state 2 instead of preserving the paused state as COM did. Track boundaries still need qualification. The shuffle command reads the reported two-state property, writes the opposite value once and checks the result. The native Linux client verified a reversible shuffle change on the classic host. Whether it changes the current playlist setting in the same way as COM remains open. The classic host accepted a play queue request and declined DAAP database and container enumeration with HTTP 403. Direct ordinary and Smart Playlist lookup, playback and reveal remain open. To collect separate request timing for these transport probes, set `ITUNESHA_TIMING=1`.

The read-only volume command reports the master value, reported per-output values and active speaker names. Its two requests are separate observations. Save the output privately because it can contain speaker names. To compare with Apple Remote, capture the starting snapshot, repeat the same output selection through Apple Remote without touching its volume controls, then capture another snapshot. Record the starting and ending output sets and both master and individual levels, including inactive outputs. Switching changed reported volume values in the existing direct-client tests. In a later native Linux playing test, restoring the original output left a different master level and one different per-output value. Apple Remote parity and exact restoration for that case remain unverified.

For Next, Previous, Shuffle and playlist commands, use `ITUNESHA_BACKEND=legacy` on the Windows iTunes computer. In PowerShell set `$env:ITUNESHA_BACKEND = 'legacy'` before invoking the CLI. Windows uses its legacy backend by default until that user pairs a DACP profile. Linux and macOS use DACP. The DACP profile has its own aliases and groups.

## Legacy versions

- **v0.2.1** is the established Windows production baseline. It uses COM and UI Automation with a direct or one-shot interactive worker. Build from commit `bf49e83c8c119a781a8871dd57ec780bc7f978b1`.
- **v0.2.2** is the Windows resident speaker-agent experiment. It retains COM playback and uses an optional local named-pipe agent for UI Automation. Build from commit `872bc410b22d440909f36c03a484702549bfadd7`.

Use a separate checkout for each version and follow its build instructions.

## Protocol references

iTunesHA uses original Rust code informed by the existing interoperability projects and specifications below.

- Apple documents the user-authorised four-digit workflow. [Pair iTunes Remote with iTunes for Windows](https://support.apple.com/en-mide/guide/itunes/itnsa1c27e74/12.13/windows/10)
- pyatv documents a DMAP pairing dialogue. OwnTone provides an independent DACP server reference, including volume property routes. [pyatv pairing implementation](https://github.com/postlund/pyatv/blob/master/pyatv/protocols/dmap/pairing.py) · [OwnTone DACP implementation](https://github.com/owntone/owntone-server/blob/master/src/httpd_dacp.c)
- The legacy pairing digest and service discovery follow published protocol primitives. [RFC 1321](https://www.rfc-editor.org/rfc/rfc1321) · [RFC 6762](https://www.rfc-editor.org/rfc/rfc6762) · [RFC 6763](https://www.rfc-editor.org/rfc/rfc6763)
