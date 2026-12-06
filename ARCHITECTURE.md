# Architecture

v0.3.0 adds a short-lived, paired DACP client for Play, Pause and speaker selection. The client locks per profile, logs in, reads live state, submits a change at most once and verifies output selection by both ID and exact name. Windows compatibility paths remain available below. [DACP setup and protocol notes](docs/DACP.md)

The command parser preserves legacy transport and playlist precedence. Playback commands use a synchronous COM adapter with a thread-owned STA and late-bound IDispatch. The same Rust source and Windows bindings build native Windows x86 and x64 executables.

## Speaker selection

The speaker adapter runs Windows UI Automation from an MTA. It identifies the running iTunes process and AirPlay panel, invokes the AirPlay control and resolves exact output names and states from accessible checkboxes. The classic provider can present separate name windows and virtual checkboxes. In that case the adapter queries the checkbox at positions derived from the current panel and label bounds. The adapter uses the Toggle pattern for output changes.

The transaction engine validates the requested names, plans additions before removals, checks each transition and rereads the final selection. It rejects a zero-output target. iTunes can disable its sole active checkbox, so the transaction checks a removal against the state after additions. On ambiguous or partial failure it reads the live selection and attempts to restore the original active set. Recovery information is returned to the caller. Killing the process can interrupt recovery.

## Interactive worker

The CLI serialises config and speaker requests with a per-user file lock. Desktop operations take an independent lock that covers direct and scheduled invocations. A Session 0 client registers one task with the current user's interactive token and limited run level. The task has no trigger and runs the same binary with a privately generated job ID. Its private job directory contains an expiring request, which the worker claims once by renaming it, and an atomically published result. The caller removes its temporary task and job files. A task interrupted by an external process kill can require manual cleanup.
## Speaker timing in 0.2.1

An opt-in parent and worker trace measures the one-shot path without creating a background service. The worker validates the foreground panel handle, ownership and table relationship before reusing the UI Automation root. Each snapshot still reads the current controls and state. Process enumeration narrows the initial window search and UI Automation cache requests batch properties for each fresh scan. The operation keeps its existing expiry and verification rules.

Foreground restoration checks the original window and thread identity and confirms asynchronous activation when Windows accepts the request. If another application has gained focus, the worker leaves it there. A denied restoration is reported separately from verified speaker selection. [Microsoft foreground-window rules](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setforegroundwindow) Job cleanup retries transient Windows sharing and lock violations within a bounded window.
## Experimental interactive speaker agent

The v0.2.2 agent listens on a versioned local named pipe scoped to the Windows account SID. A protected discretionary ACL admits that account and the pipe rejects remote clients. The CLI uses explicit read and write rights, requests identification-level security quality of service and checks the server account, executable path and interactive session before submitting a request. Windows SSH still starts a local client process in Session 0. The pipe is never exposed as a network endpoint. [Named pipe security](https://learn.microsoft.com/windows/win32/ipc/named-pipe-security-and-access-rights)

The agent sleeps on overlapped connect with no idle polling. The protocol accepts bounded, versioned requests for speaker operations, status and stop. Requests expire if execution has been delayed. The CLI sends each operation once. It falls back to the existing one-shot or direct path if the pipe is absent before submission. An uncertain outcome after sending produces an error for the caller to reconcile by reading the active selection. The desktop lock still serialises agent, direct and one-shot requests.

A thread-owned MTA and UI Automation client survive between operations. The retained player has a process handle and a validated window, thread and AirPlay button. Panels, checkboxes, output states and foreground snapshots are acquired for each request. Errors and cleanup warnings invalidate the cached resources. The following request rediscovers iTunes without replaying the failed command. Existing transport and playlist commands keep their own COM adapter.

The launch command registers one triggerless interactive task, waits for an authenticated status reply and deletes the registration. The agent then lives until stopped, terminated or its desktop session ends. An explicit interactive logon task could start the agent again under the same account after sign-in, subject to acceptance and deployment approval. [Interactive logon triggers](https://learn.microsoft.com/windows/win32/taskschd/logontrigger) · [Task deletion behaviour](https://learn.microsoft.com/windows-server/administration/windows-commands/schtasks-delete)

## COM activation in 0.1.3

The classic route validates the ProgID mapping in the current merged registry view. If the mapping is absent, the client supplies the known iTunes class identifier to COM, which can resolve packaged registration for the current user. An unreadable or unexpected mapping produces an error. Both routes request the local EXE server and obtain IDispatch from IUnknown. Selection uses registration, independent of hostname or client bitness. The registry lookup avoids the legacy ProgID API's ability to create a registry entry for an unknown name. [CLSIDFromProgID documentation](https://learn.microsoft.com/windows/win32/api/combaseapi/nf-combaseapi-clsidfromprogid)

Class activation and Running Object Table lookup are separate. COM can start the EXE server when the class factory is unavailable to the caller, even when an iTunes process exists in another context. A process preflight cannot guarantee reuse. Use attach-only mode when activation is unacceptable. It never falls back to class activation. [COM class registration](https://learn.microsoft.com/en-us/windows/win32/com/registering-a-running-exe-server)
