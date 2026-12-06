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

The [test record](../TESTING.md) distinguishes automated checks, live observations and outstanding qualification. The [compatibility inventory](../SOURCE-INVENTORY.md) describes legacy argument precedence, no-ops and diagnostic commands. The diagram icons are original vector shapes created for this project.
