# Deployment and rollback

The v0.3.0 candidate can run supported DACP commands on a separate bridge host after pairing and platform qualification. Stage the candidate alongside the established legacy executable. [Direct setup and manual acceptance](docs/DACP.md)

In a split deployment, HA Bridge runs the configured command on its host and SSH connects to the Windows iTunes computer. HA Bridge runs on Java and its upstream documentation covers Windows and Linux. A co-located Windows configuration can invoke iTunesHA locally using the appropriate account and desktop session. [Integration platforms and tested configurations](docs/HOW-IT-WORKS.md#where-the-applications-run)

Use existing authorised, host-key-verified SSH access. Keep identities and trust material outside the repository. Run UI Automation in the signed-in user session with limited privileges. Document site-specific commands, account and host settings in the ignored local archive.

After approval, stage a versioned, hash-verified x86 build alongside the current installation. Check the interactive worker's readiness where applicable. Canary a single existing route before promotion. Preserve automation device identities, routing, caller timeouts and existing startup and shutdown safeguards. Keep a compatibility entry point until all callers are verified.

On regression, stop admitting candidate work, reconcile any uncertain speaker selection and confirm the candidate worker has exited before restoring the approved pre-migration baseline and caller mappings. Verify playback, speakers and lifecycle canaries. Preserve the complete speaker-capable baseline for rollback.
