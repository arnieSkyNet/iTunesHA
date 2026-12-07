# Native DACP acceptance

Use a Bash terminal in the iTunesHA checkout. Run the native release against your existing pairing. If you paired with a dedicated profile, set `XDG_CONFIG_HOME` to its absolute configuration root before running these commands.

```bash
cargo build --release --locked --offline
cli="$PWD/target/release/itunesha"
umask 077
mkdir -p "$PWD/local"
run=$(mktemp -d "$PWD/local/acceptance.XXXXXX")
"$cli" --version
"$cli" --dacp-status >"$run/player-start.json"
"$cli" --dacp-volumes >"$run/volumes-start.json"
"$cli" --json --list-speakers >"$run/speakers.json"
"$cli" --json --active-speakers >"$run/active-start.json"
"$cli" --dacp-playlists >"$run/playlists.json"
```

Keep the files in the private run directory. Record the initial playlist, track, playhead, shuffle and active output names in iTunes. Choose a known-playable ordinary playlist and Smart Playlist with at least three tracks each. Enter the exact names locally.

```bash
read -r -p 'Ordinary playlist: ' ordinary
read -r -p 'Smart Playlist: ' smart
"$cli" --check-playlist "$ordinary"
"$cli" --check-playlist "$smart"
```

## Playback and shuffle

Use `"$cli" --dacp-status` after each observation. State 4 is playing. In the live tests, state 3 was reported after pausing a track with an advancing playhead and state 2 was reported after navigating from pause. Observe iTunes or listen when checking track order, audible playback and pauses.

1. Run `"$cli" "playlist=$ordinary"`. Confirm the first track and the playlist's upcoming tracks. If shuffle is enabled, record that fact and toggle it off with `"$cli" action=Shuffle` before checking sequential order.
2. While playing, run `"$cli" action=Next` and then `"$cli" action=Previous`. Check the track after each command and confirm playback continues.
3. After the playhead has advanced, run `"$cli" action=Pause`. Confirm playback pauses. Run `"$cli" action=Resume` and confirm the track and paused playhead stay put. Run `"$cli" action=Play` and confirm the same track advances from its paused position. Also check that `action=Pause` toggles from playing to paused and back.
4. Pause after the playhead has advanced, then run `"$cli" action=Next`. Check that iTunes selects the next track and remains non-playing. Run `"$cli" action=Play` and confirm the selected track advances. After it has advanced, pause again, run `"$cli" action=Previous`, confirm no playback, then run `"$cli" action=Pause` and confirm it starts the selected track.
5. While paused, run `"$cli" action=Shuffle` twice, taking a status reading after each command. Check that the value changes once per invocation, returns to its starting value and leaves the same track paused. Repeat while playing and confirm the track continues.
6. Run `"$cli" "playlist=$smart"` and repeat the same sequence. Check the actual Smart Playlist contents in iTunes, since its membership can change.
7. Record shuffle for both playlists. Toggle on one playlist, open the other and check its value. Repeat in the reverse direction. The changed value carried between both lists on iTunes 12.13.12.3. Restore the starting shuffle value after these checks and confirm it by reading status.

## Timed speaker combinations

Use a known long track and have a listener at each output under test. Fill in `outputs` with the exact names of every selectable output and `original` with the exact names active in the initial snapshot. Use one quoted Bash array element for each name, even if it contains spaces or commas.

```bash
outputs=('First output' 'Second output')
original=('First output')

switch_sample() {
    local label=$1
    shift
    local names=()
    local name
    for name in "$@"; do names+=("literal:$name"); done

    "$cli" --dacp-status >"$run/$label-player-before.json" || return
    "$cli" --dacp-volumes >"$run/$label-volumes-before.json" || return
    printf 'Switching now\n'
    ITUNESHA_TIMING=1 /usr/bin/time -f 'cli_wall_seconds=%e' \
        "$cli" --json --set-speakers "${names[@]}" \
        >"$run/$label-selection.json" 2>"$run/$label-timing.log" || return
    "$cli" --dacp-status >"$run/$label-player-after.json" || return
    "$cli" --dacp-volumes >"$run/$label-volumes-after.json"
}

for ((mask=1; mask < (1 << ${#outputs[@]}); mask++)); do
    selected=()
    for i in "${!outputs[@]}"; do
        if ((mask & (1 << i))); then selected+=("${outputs[i]}"); fi
    done
    printf 'Target outputs: %s\n' "${selected[*]}"
    read -r -p 'Confirm listeners are ready and playback is active, then press Enter (Ctrl-C to stop). '
    switch_sample "combination-$mask" "${selected[@]}" || break
    read -r -p 'Record audible activation and continuity before pressing Enter. '
    "$cli" --dacp-volumes >"$run/combination-$mask-volumes-delayed.json" || break
done
```

For each combination, time audible activation from **Switching now** to the first sound at each newly selected output. Note whether playback stays continuous at retained outputs, stops at removed outputs and remains on the same track. In the logs, compare CLI wall time, the `setspeakers` request span and the `selection_through_readback` span separately. Earlier complete CLI measurements were 208 to 293 milliseconds. The audible baseline is 6 to 8 seconds and the audible target is 1 to 3 seconds.

Repeat the most important exclusive switch in both directions. Run `switch_sample repeat "${selected[@]}"` immediately after a successful sample to check a no-op. Compare reported master and per-output levels before, immediately after and after the listening interval. If comparing Apple Remote, repeat the same transition from the same starting selection and track while leaving its volume sliders alone.

## Restore and verify

Read the player state after the final sample. If it is playing, run `"$cli" action=Pause` once and verify the paused state. Run `switch_sample restore "${original[@]}"` and verify the original active set and reported volume snapshot. If any volume reading differs, record the difference and use only the original observed levels if restoring manually. Keep the final playback state paused. If a command response is uncertain, read player status and active speakers before deciding what to do next.

For a dialogue that occurs during acceptance, follow the [read-only modal checks](DACP.md#modal-dialogue-checks) before resuming playback tests.
