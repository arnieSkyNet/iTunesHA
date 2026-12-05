# iTunesHA

iTunesHA **0.1.1** is a standalone Windows command-line application for controlling desktop iTunes through COM. The primary qualification target is Windows 10 x86. The same Rust source supports i686-pc-windows-msvc and x86_64-pc-windows-msvc.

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
```

The x64 build and automated tests have run on the development host. The x64 release imports the Microsoft Visual C++ runtime. Check runtime imports and availability for the x86 release before running it on a Windows 10 guest. The Rust i686 standard-library target is required before building the primary x86 executable. Live iTunes interoperability and audible playback are pending. Speaker selection and a persistent interactive agent are deferred.

See the [architecture](ARCHITECTURE.md), [roadmap](ROADMAP.md), [test requirements](TESTING.md), [deployment and rollback](DEPLOYMENT.md) and [repository policy](REPOSITORY.md).
