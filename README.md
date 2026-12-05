# iTunesHA

iTunesHA **0.1.5** is a standalone Windows command-line application for controlling desktop iTunes through COM. The primary qualification target is Windows 10 x86. The same Rust source supports i686-pc-windows-msvc and x86_64-pc-windows-msvc.

```powershell
itunesha.exe action=Play
itunesha.exe action=Pause
itunesha.exe action=Next
itunesha.exe action=Previous
itunesha.exe action=Shuffle
itunesha.exe 'playlist=Evening Mix'
itunesha.exe --check-playlist 'Evening Mix'
itunesha.exe --check-com
itunesha.exe --check-com --attach-only
```

Pause toggles playback in either direction. To resume explicitly, use action=Play. Literal action=Resume is a legacy no-op. The playlist command accepts ordinary and Smart Playlists by name. It reports a missing playlist on stderr with exit 1 before revealing a playlist or issuing a playback command. The read-only lookup attaches to an existing COM object and exits with an error if the running object is unavailable to the caller. Successful transport and playlist play commands are silent. See the [compatibility inventory](SOURCE-INVENTORY.md) for argument precedence, no-ops and exit codes.

Set the ITUNESHA_TIMING environment variable to 1 for a Play, Pause, Next or Previous invocation to print separate connection and command timings in microseconds on stderr. Successful commands are silent by default.

Next and Previous call the same iTunes COM methods as the legacy runner. They leave track selection and playback state transitions to iTunes. Navigation can update playback-history metadata as an iTunes side effect, even from a paused state. Use an isolated library for further navigation qualification where production history must stay unchanged.

## Checking COM connectivity

**COM activation can start iTunes.** Use --check-com to activate the local iTunes COM class and read Version and PlayerState. It prints the selected registration route and elapsed microseconds for registration selection, connection and property reads. Run it under the intended Windows user and desktop context. Use --check-com --attach-only when starting iTunes is unacceptable. That mode queries only the Running Object Table and can fail even while iTunes is visible. The playlist check remains attach-only.

The CLI checks the classic iTunes ProgID registration with a read-only registry API. If the mapping is absent, it asks Windows to activate the known iTunes CLSID, which also supports the packaged Store COM server. Windows resolves the registered server and applies its activation and session policy. [Microsoft COM EXE server registration](https://learn.microsoft.com/en-us/windows/win32/com/registering-a-running-exe-server)

## Building

Build on Windows with Rust, the MSVC linker for the target architecture and a Windows SDK. Use an installed target when running these commands.

```powershell
cargo build --locked --release --target x86_64-pc-windows-msvc
cargo build --locked --release --target i686-pc-windows-msvc
cargo test --locked --target x86_64-pc-windows-msvc
cargo test --locked --target i686-pc-windows-msvc
```

Both release builds and automated test suites passed. Use the PE32 x86 binary on 32-bit Windows 10 and the PE32+ x64 binary on 64-bit Windows. Both binaries import the Microsoft Visual C++ runtime (VCRUNTIME140 and Universal CRT). The main executable can probe live COM Version and PlayerState. Play, Pause toggle and resume were verified on 32-bit desktop and 64-bit Store iTunes. Live playlist lookup and audible playback qualification remain pending. Speaker selection and a persistent interactive agent are deferred.

See the [architecture](ARCHITECTURE.md), [roadmap](ROADMAP.md), [test requirements](TESTING.md), [deployment and rollback](DEPLOYMENT.md) and [repository policy](REPOSITORY.md).
