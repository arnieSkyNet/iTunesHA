# Roadmap

| Milestone | Gate |
| --- | --- |
| 0.1.0 preparation | Agree the compatibility contract, access boundaries, test environment and architecture experiment. |
| 0.1.1 | Implement the shared Windows CLI and COM playback and playlist operations. Compile and run offline tests on available targets. |
| 0.1.2 | Build and test both MSVC architectures, verify x86 guest startup, and characterise attach-only COM access. |
| 0.1.3 | Qualify classic and packaged COM activation through the main executable with live read-only property checks. |
| 0.1.4 | Qualify Play, Pause toggle and resume, with separate COM connection and command timings. |
| 0.1.5 | Add optional navigation timings and qualify Next and Previous. Further live tests require an isolated library after a playback-history side effect on the first case. |
| 0.1.6 | Qualify all implemented transport, playlist and error paths on x86 desktop and x64 Store iTunes. |
| 0.2.x | Prototype x86 interactive UI Automation. Compare a one-shot worker and resident agent. |
| 0.3.x | If justified, add local IPC, readiness, recovery and a compatibility adapter. |
| 0.9.x | Rehearse canaries, deployment and rollback. Validate automation and audio end to end. |
| 1.0.0 | Release after acceptance, licensing review and owner approval. |

Next, review a safe approach to live playlist qualification. Use an isolated library or an approved maintenance window for mutating playback tests. Open decisions include legacy log compatibility, migration of fixed-playlist entry points, native x86 UI Automation support, locked-desktop behaviour and performance thresholds. Use observed data to decide whether to ship a resident worker.
