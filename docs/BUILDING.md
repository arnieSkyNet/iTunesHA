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

## Manual GitHub Actions builds

In the private repository, open **Actions → Build iTunesHA v0.3.0 → Run workflow**. Select `main` and one target, or choose `all` for the seven targets. The equivalent CLI command for a single target is:

```sh
gh workflow run manual-build.yml --ref main -f target=linux-armv7-hardfloat
```

Use this command only when ready to start a build. The workflow runs on explicit dispatch and jobs in an all-target run are limited to two concurrently. Builds use Rust 1.98.1 and the checked-in dependency lockfile. The workflow checks the declared version, formatting and Clippy, runs automated tests on native runners and checks the reported version of the resulting executable where it can run locally. The ARMv7 job cross-compiles and checks ELF class, architecture, float ABI, loader and glibc imports. Repeat runtime acceptance on the physical ARMv7 device before deploying a new artifact.

Each job uploads an artifact containing one executable archive and its `.sha256` sidecar. Download and extract the outer Actions artifact before verifying the inner archive. Each distribution archive contains only the executable. Keep pairing profiles, local configuration, diagnostics and private references separate.

| Manual target | Runner | Distribution archive |
| --- | --- | --- |
| `windows-x86` | `windows-2025` | `itunesha-v0.3.0-windows-x86.zip` |
| `windows-x64` | `windows-2025` | `itunesha-v0.3.0-windows-x64.zip` |
| `linux-x86_64` | `ubuntu-24.04` | `itunesha-v0.3.0-linux-x86_64.tar.gz` |
| `linux-armv7-hardfloat` | `ubuntu-24.04` with the Bookworm ARM hard-float sysroot | `itunesha-v0.3.0-linux-armv7-hardfloat.tar.gz` |
| `linux-arm64` | `ubuntu-24.04-arm` | `itunesha-v0.3.0-linux-arm64.tar.gz` |
| `macos-intel` | `macos-15-intel` | `itunesha-v0.3.0-macos-intel.tar.gz` |
| `macos-apple-silicon` | `macos-15` | `itunesha-v0.3.0-macos-apple-silicon.tar.gz` |

On Linux, run `sha256sum --check <archive>.sha256` in the download directory. On macOS use `shasum -a 256 -c <archive>.sha256`. In PowerShell, compare `(Get-FileHash <archive> -Algorithm SHA256).Hash` with the first field of the sidecar. The [private v0.3.0 release](https://github.com/arnieSkyNet/iTunesHA/releases/tag/v0.3.0) provides these same archives and checksum files directly. The macOS binaries have no Developer ID signing or notarisation.

The Linux executables use glibc. ARMv7 links against checksum-verified Debian Bookworm packages and rejects glibc imports newer than 2.36. The native x86-64 and ARM64 jobs use the runner's system libraries, so validate their runtime dependencies on the intended distribution. Linux PIN pairing needs an Avahi DNS-SD compatibility library and running Avahi service, and Linux discovery uses `avahi-browse`. The workflow tests require no local iTunes installation or pairing. [GitHub runner images](https://docs.github.com/en/actions/reference/runners/github-hosted-runners) · [Debian Bookworm ARM hard-float runtime](https://packages.debian.org/bookworm/libc6-armhf-cross)

## Development from macOS or Linux

Build natively with Rust and a platform linker. The command parser and DACP client are shared across platforms. Windows COM, UI Automation and the session agent compile only on Windows.

| Client platform | Rust release target | Prior live iTunes qualification on development builds |
| --- | --- | --- |
| Windows x86 | `i686-pc-windows-msvc` | Historical COM qualification and limited v0.3.0 DACP checks. |
| Windows x64 | `x86_64-pc-windows-msvc` | Historical COM qualification and limited v0.3.0 DACP checks. |
| Raspberry Pi 3 B+ with 32-bit Bookworm | `armv7-unknown-linux-gnueabihf` | Native v0.3.0 playback and production bridge verified on 32-bit Bookworm. See the test record. |
| Linux x64 | `x86_64-unknown-linux-gnu` | Native v0.3.0 build, automated suite and live DACP qualification. |
| Linux ARM64 | `aarch64-unknown-linux-gnu` | Live runtime qualification pending. |
| macOS Intel | `x86_64-apple-darwin` | Live runtime qualification pending. |
| macOS Apple Silicon | `aarch64-apple-darwin` | Live runtime qualification pending. |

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

All seven build jobs passed in [GitHub Actions run 47901650710](https://github.com/arnieSkyNet/iTunesHA/actions/runs/47901650710). The release archives passed SHA-256 verification. Live iTunes acceptance of the exact CI executables remains pending.

The [test record](../TESTING.md) distinguishes automated checks, live observations and outstanding qualification. The diagram icons are original vector shapes created for this project.
