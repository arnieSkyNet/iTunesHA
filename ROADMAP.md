# Roadmap

The v0.3.0 milestone adds direct DACP and tracks client and host qualification independently. [DACP setup and compatibility](docs/DACP.md)

| Milestone | Gate |
| --- | --- |
| 0.1.0 preparation | Agree the compatibility contract, access boundaries, test environment and architecture experiment. |
| 0.1.1 | Implement the shared Windows CLI and COM playback and playlist operations. Compile and run offline tests on available targets. |
| 0.1.2 | Build and test both MSVC architectures, verify x86 guest startup, and characterise attach-only COM access. |
| 0.1.3 | Qualify classic and packaged COM activation through the main executable with live read-only property checks. |
| 0.1.4 | Qualify Play, Pause toggle and resume, with separate COM connection and command timings. |
| 0.1.5 | Add optional navigation timings and qualify Next and Previous. Further live tests require an isolated library after a playback-history side effect on the first case. |
| 0.1.6 | Qualify all implemented transport, playlist and error paths on x86 desktop and x64 Store iTunes. |
| 0.2.0 | Implement and qualify native speaker controls, per-user aliases and groups and one-shot interactive execution. |
| 0.2.1 | Measure and optimise the one-shot speaker route and document bridge platform options. |
| 0.2.2 | Evaluate an optional interactive agent and its impact on speaker command latency. |
| 0.3.x | Qualify native ARMv7 DACP, Windows and macOS clients, protocol parity, recovery and supervised audible switching. |
| 0.9.x | Rehearse canaries, deployment and rollback. Validate automation and audio end to end. |
| 1.0.0 | Release after acceptance, licensing review and owner approval. |

Use qualification results to assess speaker compatibility across iTunes versions, display arrangements and locked desktops. Production rollout requires owner approval.
