# Deployment and rollback

iTunesHA v0.3.0 can run natively on a Linux bridge host with a compatible ARMv7 hard-float executable and an independently paired DACP profile. The Windows COM and desktop implementations remain available for legacy routes. [Direct setup and manual acceptance](docs/DACP.md)

## Native bridge deployment

1. Check the binary's hash, version and runtime dependencies on the target. On 32-bit Bookworm, check its ARM hard-float ABI and versioned glibc imports. [Build and compatibility matrix](docs/BUILDING.md)
2. Test the independently paired profile before promotion. Install the verified credential for the service account in an owner-only directory and keep the credential owner-read/write only. Use an absolute `XDG_CONFIG_HOME` for the service and lifecycle hooks. Keep the executable and any command adapters writable only by the deployment administrator.
3. Back up the active device database, bridge settings and shutdown integration. Replace the command fields of the existing iTunes devices in place. Preserve the device IDs, unique IDs, trigger mapping and non-iTunes actions. Test the actual bridge invocation path. If a bridge splits command strings on whitespace, use a bounded local adapter that passes each exact speaker name as a single argument.
4. Verify playback, speakers and authentication under the running service account. Keep the old Windows installation and bridge command mappings available through acceptance.

## Shutdown integration

Use `itunesha --dacp-pause-if-playing` in the existing pause step. It reads playback under the profile lock, sends one pause when iTunes reports playing, and checks that the player becomes non-playing. A paused or stopped player needs no command. A write with an uncertain outcome requires a fresh state read before any retry. Keep the caller's original deadline, failure handling and subsequent shutdown safeguards.

Test the pause step in isolation with playing and already-paused input before relying on it during shutdown. A successful pause-step test exercises neither VM suspension nor host power-off.

## Rollback

Restore the backed-up device command mappings and shutdown hook, then reload the bridge. Verify the active command mappings and device identities against the backup. Preserve later unrelated bridge changes and leave the retained native pairing available for diagnosis. Use the site-specific rollback runbook for exact paths and the tested commands. Keep those details and the backup contents outside Git.

The legacy split deployment invokes Windows iTunes over authorised, host-key-verified SSH. A co-located Windows configuration can use its normal account and desktop session. [Integration platforms and tested configurations](docs/HOW-IT-WORKS.md#where-the-applications-run)
