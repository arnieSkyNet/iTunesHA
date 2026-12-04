# Roadmap

| Milestone | Gate |
| --- | --- |
| 0.1.0 preparation | Agree the compatibility contract, access boundaries, test environment and architecture experiment. |
| 0.1.x development | Qualify an x86 CLI, parser, COM playback and playlist operations. Establish a latency baseline. |
| 0.2.x | Prototype x86 interactive UI Automation. Compare a one-shot worker and resident agent. |
| 0.3.x | If justified, add local IPC, readiness, recovery and a compatibility adapter. |
| 0.9.x | Rehearse canaries, deployment and rollback. Validate automation and audio end to end. |
| 1.0.0 | Release after acceptance, licensing review and owner approval. |

Open decisions include the test environment, missing-playlist behaviour, logged no-op compatibility, migration of fixed-playlist entry points, native x86 UI Automation support, locked-desktop behaviour and performance thresholds. Use observed data to decide whether to ship a resident worker.
