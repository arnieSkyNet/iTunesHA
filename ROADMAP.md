# Roadmap

| Milestone | Gate |
| --- | --- |
| 0.1.0 preparation | Agree the compatibility contract, access boundaries, test environment and architecture experiment. |
| 0.1.1 | Implement the shared Windows CLI and COM playback and playlist operations. Compile and run offline tests on available targets. |
| 0.2.x | Prototype x86 interactive UI Automation. Compare a one-shot worker and resident agent. |
| 0.3.x | If justified, add local IPC, readiness, recovery and a compatibility adapter. |
| 0.9.x | Rehearse canaries, deployment and rollback. Validate automation and audio end to end. |
| 1.0.0 | Release after acceptance, licensing review and owner approval. |

Next, qualify the x86 build and the attach-only lookup on the target desktop, then run mutating playback tests in an isolated environment. Open decisions include legacy log compatibility, migration of fixed-playlist entry points, native x86 UI Automation support, locked-desktop behaviour and performance thresholds. Use observed data to decide whether to ship a resident worker.
