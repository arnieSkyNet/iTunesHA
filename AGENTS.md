# iTunesHA workspace

iTunesHA is at 0.1.6. The current authorised scope is live qualification and compatibility fixes for the implemented controls. Normal iTunes playback-history updates during this exercise are permitted. Deliberate edits to tracks, metadata or library entries are excluded. Dependency installation, production tests, configuration changes, deployment and subsequent implementation stages require separate approval. Use British English and distinguish design hypotheses from verified behaviour.

## Permanent Git boundary

Original production scripts and all 17 copied reference files must remain exclusively in the ignored local reference directory. This rule applies to every Git branch, tag, commit, remote and GitHub upload, including private repositories. It covers original VBScript, PowerShell and playlist helpers, HA Bridge configurations, startup and shutdown scripts, and private operational documentation. Keep machine-specific planning, settings, logs, dumps, private network details, contact details, credentials, tokens and keys out of Git. Do not force-add ignored material or transfer it through issues, attachments or release assets.

Git and GitHub may contain new Rust code, generic tests, build configuration and publication-safe documentation. Before committing and pushing, inspect the index, staged diff and relevant history for prohibited material. Use explicit path staging and sanitised examples. If prohibited material has already been committed or pushed, stop and report the affected paths, commits and remotes before any corrective action. Keep the GitHub repository private until the owner explicitly approves publication after acceptance and release review.
