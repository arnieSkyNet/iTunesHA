# Architecture proposal

Build a PE32 executable for Windows 10 x86 using the i686-pc-windows-msvc target. Qualify a short-lived CLI that talks to the signed-in iTunes player via COM. Compare a one-shot interactive worker and a resident limited-user agent for speakers. The remote shell and the iTunes desktop can be in different Windows sessions.

The resident option would use typed, bounded requests over a local named pipe with an explicit access policy, session validation and rejection of remote pipe clients. Give COM and UI Automation explicit thread ownership, acquire fresh menu controls per request, serialise mutations and revalidate after session or player changes. Treat uncertain completion separately from a safe pre-dispatch failure. Use a bounded recovery journal for speaker mutations and prevent replay of non-idempotent commands. Keep install, configuration and state paths independent of the interactive profile name.

Measure remote dispatch, process start, COM startup, interactive launch and UI Automation separately from iTunes menu readiness, AirPlay connection and audible output. The resident process can amortise script, task and runtime startup. Compare cold and warm requests, no-op selections, switching, concurrency and recovery before choosing the production design.
