# Build iTunesHA

[Back to the README](../README.md)

Build on Windows with Rust, the MSVC linker for each architecture and a Windows SDK.

```powershell
cargo fmt --check
foreach ($architecture in 'i686-pc-windows-msvc', 'x86_64-pc-windows-msvc') {
    cargo clippy --locked --target $architecture --all-targets -- -D warnings
    cargo test --locked --target $architecture
    cargo build --locked --release --target $architecture
}
```

Find the binaries at `target/<architecture>/release/itunesha.exe`. These binaries use the Microsoft Visual C++ runtime and Universal CRT. The same Rust source builds both variants.

## Development from macOS or Linux

Build natively with Rust and a platform linker. The command parser and DACP client are shared across platforms. Windows COM, UI Automation and the session agent compile only on Windows.

| Client platform | Rust release target | Qualification |
| --- | --- | --- |
| Windows x86 | `i686-pc-windows-msvc` | Historical COM and local Windows candidate build. |
| Windows x64 | `x86_64-pc-windows-msvc` | Historical COM and local Windows candidate build. |
| Raspberry Pi 3 B+ with 32-bit Bookworm | `armv7-unknown-linux-gnueabihf` | Bookworm-compatible build and version smoke test. See the test record. |
| Linux x64 or ARM64 | `x86_64-unknown-linux-gnu` or `aarch64-unknown-linux-gnu` | Native x86_64 build and automated suite. ARM64 remains a candidate. |
| macOS Intel or Apple silicon | `x86_64-apple-darwin` or `aarch64-apple-darwin` | Candidate targets. |

Native Linux DACP playback and retained pairing were verified against classic 32-bit iTunes 12.13.12.3 for Windows after an upgrade from 12.13.10.3. See the [test record](../TESTING.md#itunes-1213123-upgrade-and-playback-checks) for the tested commands and compatibility differences.

For 32-bit Raspberry Pi OS, confirm the running userland with `getconf LONG_BIT` and `dpkg --print-architecture`. Expect 32 and armhf. A Bookworm-compatible ARM hard-float linker and sysroot are needed for cross-compilation. On a native ARMv7 Rust toolchain, run:

    cargo fmt --check
    cargo clippy --locked --all-targets --target armv7-unknown-linux-gnueabihf -- -D warnings
    cargo test --locked --target armv7-unknown-linux-gnueabihf
    cargo build --locked --release --target armv7-unknown-linux-gnueabihf
    file target/armv7-unknown-linux-gnueabihf/release/itunesha
    readelf -h -l -A target/armv7-unknown-linux-gnueabihf/release/itunesha
    target/armv7-unknown-linux-gnueabihf/release/itunesha --version

When cross-building from a newer Debian release, set `CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_LINKER` to a wrapper that invokes ARM hard-float GCC with a Bookworm ARM hard-float sysroot. Give the wrapper the sysroot's C runtime startup objects and library search path. Check the executable's versioned glibc imports with `readelf --version-info`. Bookworm provides glibc 2.36.

Check ELF32, ARM, hard-float ABI and the interpreter available on the target. The same source can be tried on native macOS and Linux using their own target and toolchain. [Rust Arm Linux targets](https://doc.rust-lang.org/stable/rustc/platform-support/arm-linux.html)

The [test record](../TESTING.md) distinguishes automated checks, live observations and outstanding qualification. The diagram icons are original vector shapes created for this project.
