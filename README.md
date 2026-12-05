# iTunesHA

iTunesHA **0.1.2** is a standalone Windows command-line application for controlling desktop iTunes through COM. The primary qualification target is Windows 10 x86. The same Rust source supports i686-pc-windows-msvc and x86_64-pc-windows-msvc.

```powershell
itunesha.exe action=Play
itunesha.exe action=Pause
itunesha.exe action=Next
itunesha.exe action=Previous
itunesha.exe action=Shuffle
itunesha.exe 'playlist=Evening Mix'
itunesha.exe --check-playlist 'Evening Mix'
```

Pause toggles playback. The playlist command accepts ordinary and Smart Playlists by name. It reports a missing playlist on stderr with exit 1 before revealing a playlist or issuing a playback command. The read-only lookup attaches to an existing COM object and exits with an error if the running object is unavailable to the caller. Successful transport and playlist play commands are silent. See the [compatibility inventory](SOURCE-INVENTORY.md) for argument precedence, no-ops and exit codes.

## Building

Build on Windows with Rust, the MSVC linker for the target architecture and a Windows SDK. Use an installed target when running these commands.

```powershell
cargo build --locked --release --target x86_64-pc-windows-msvc
cargo build --locked --release --target i686-pc-windows-msvc
cargo test --locked --target x86_64-pc-windows-msvc
cargo test --locked --target i686-pc-windows-msvc
```

Both release builds and automated test suites passed. Use the PE32 x86 binary on 32-bit Windows 10 and the PE32+ x64 binary on 64-bit Windows. Both binaries import the Microsoft Visual C++ runtime (VCRUNTIME140 and Universal CRT). The x86 binary ran on the test guest, where the SSH playlist probes stopped at COM attachment. Live playlist lookup, transport and audible playback remain pending. Speaker selection and a persistent interactive agent are deferred.

See the [architecture](ARCHITECTURE.md), [roadmap](ROADMAP.md), [test requirements](TESTING.md), [deployment and rollback](DEPLOYMENT.md) and [repository policy](REPOSITORY.md).
