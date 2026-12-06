use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_FILE_NOT_FOUND, ERROR_IO_PENDING, ERROR_NO_DATA, ERROR_PIPE_BUSY,
    ERROR_PIPE_CONNECTED, GetLastError, HANDLE, HLOCAL, LocalFree, WAIT_OBJECT_0,
};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_READ_DATA,
    FILE_WRITE_ATTRIBUTES, FILE_WRITE_DATA, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile,
    SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, SYNCHRONIZE, WriteFile,
};
use windows::Win32::System::IO::{
    CancelIoEx, GetOverlappedResult, GetOverlappedResultEx, OVERLAPPED,
};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId,
    GetNamedPipeServerSessionId, PIPE_READMODE_MESSAGE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_MESSAGE, SetNamedPipeHandleState, WaitNamedPipeW,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{
    CreateEventW, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows::core::{PCWSTR, PWSTR};

use crate::speaker::{DesktopOperation, Report};
use crate::speaker_session::{current_sid, lock, profile, session, token_sid};
use crate::speaker_timing::{self as timing, Trace};
use crate::speaker_ui::Runtime;

const VERSION: u32 = 1;
const MAX_MESSAGE: usize = 256 * 1024;
const START_WINDOW_MS: u64 = 12_000;
const RESULT_WINDOW_MS: u32 = 60_000;
const HANDSHAKE_MS: u32 = 2_000;
const ACK: [u8; 1] = [1];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    version: u32,
    expires: u64,
    trace: bool,
    operation: Operation,
}

#[derive(Serialize, Deserialize)]
enum Operation {
    Status,
    Stop,
    Speakers(DesktopOperation),
}

#[derive(Serialize, Deserialize)]
enum Value {
    Status { pid: u32 },
    Stopping,
    Speakers(Report),
}

#[derive(Serialize, Deserialize)]
struct Reply {
    result: Result<Value, String>,
    timing: Option<Trace>,
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: Constructed only with an owned, valid Win32 handle.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn ticks() -> u64 {
    // SAFETY: This reads the machine's monotonic tick count.
    unsafe { GetTickCount64() }
}

impl Request {
    fn validate(&self, now: u64) -> Result<(), String> {
        if self.version != VERSION {
            return Err("The speaker agent IPC version is incompatible.".into());
        }
        if self.expires <= now || self.expires - now > START_WINDOW_MS {
            return Err("The speaker agent request expired or has an invalid deadline.".into());
        }
        Ok(())
    }
}

fn pipe_name(sid: &str) -> Vec<u16> {
    format!(r"\\.\pipe\iTunesHA-speaker-v{VERSION}-{sid}")
        .encode_utf16()
        .chain([0])
        .collect()
}

fn windows<T>(result: windows::core::Result<T>) -> Result<T, String> {
    result.map_err(|error| format!("Speaker agent IPC: {error}"))
}

fn create_pipe(sid: &str) -> Result<Handle, String> {
    let name = pipe_name(sid);
    let descriptor = format!("D:P(A;;FA;;;{sid})")
        .encode_utf16()
        .chain([0])
        .collect::<Vec<_>>();
    // SAFETY: The ACL and path outlive CreateNamedPipeW; the returned handle owns the pipe.
    unsafe {
        let mut security = PSECURITY_DESCRIPTOR::default();
        windows(ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(descriptor.as_ptr()),
            SDDL_REVISION_1,
            &mut security,
            None,
        ))?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: security.0,
            bInheritHandle: false.into(),
        };
        let pipe = CreateNamedPipeW(
            PCWSTR(name.as_ptr()),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED,
            PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            MAX_MESSAGE as u32,
            MAX_MESSAGE as u32,
            HANDSHAKE_MS,
            Some(&attributes),
        );
        let error = GetLastError();
        let _ = LocalFree(HLOCAL(security.0));
        if pipe.is_invalid() {
            return Err(format!(
                "Could not create the exclusive speaker agent pipe: {}",
                error.0
            ));
        }
        Ok(Handle(pipe))
    }
}

fn transfer(
    pipe: &Handle,
    timeout: Option<u32>,
    issue: impl FnOnce(*mut OVERLAPPED) -> windows::core::Result<()>,
) -> windows::core::Result<usize> {
    // SAFETY: Each submitted operation is completed or cancelled and drained
    // before its event, OVERLAPPED and caller-owned buffers are released.
    unsafe {
        let event = Handle(CreateEventW(None, true, false, PCWSTR::null())?);
        let mut ov = OVERLAPPED {
            hEvent: event.0,
            ..Default::default()
        };
        let mut count = 0;
        match issue(&mut ov) {
            Ok(()) => GetOverlappedResult(pipe.0, &ov, &mut count, false)?,
            Err(error) if error.code() == ERROR_IO_PENDING.to_hresult() => {
                let result = if let Some(ms) = timeout {
                    GetOverlappedResultEx(pipe.0, &ov, &mut count, ms, false)
                } else {
                    GetOverlappedResult(pipe.0, &ov, &mut count, true)
                };
                if let Err(error) = result {
                    let _ = CancelIoEx(pipe.0, Some(&ov));
                    let _ = GetOverlappedResult(pipe.0, &ov, &mut count, true);
                    return Err(error);
                }
            }
            Err(error) => return Err(error),
        }
        Ok(count as usize)
    }
}

fn read(pipe: &Handle, buffer: &mut [u8], timeout: u32) -> Result<usize, String> {
    windows(transfer(pipe, Some(timeout), |ov| {
        // SAFETY: transfer waits for completion while these buffers remain live.
        unsafe { ReadFile(pipe.0, Some(buffer), None, Some(ov)) }
    }))
}

fn write(pipe: &Handle, buffer: &[u8], timeout: u32) -> Result<(), String> {
    let count = windows(transfer(pipe, Some(timeout), |ov| {
        // SAFETY: transfer waits for completion while these buffers remain live.
        unsafe { WriteFile(pipe.0, Some(buffer), None, Some(ov)) }
    }))?;
    if count != buffer.len() {
        return Err("The speaker agent message was only partially written.".into());
    }
    Ok(())
}

fn encode(value: &impl Serialize) -> Result<Vec<u8>, String> {
    let bytes = serde_json::to_vec(value).map_err(|error| error.to_string())?;
    if bytes.len() > MAX_MESSAGE {
        return Err("The speaker agent message exceeds the size limit.".into());
    }
    Ok(bytes)
}

fn connect(sid: &str, desktop_request: bool) -> Result<Option<(Handle, Handle)>, String> {
    let name = pipe_name(sid);
    let deadline = Instant::now() + Duration::from_secs(2);
    // SAFETY: The name remains live for each pipe call and owned handles are wrapped.
    unsafe {
        let pipe = loop {
            match CreateFileW(
                PCWSTR(name.as_ptr()),
                (FILE_READ_DATA | FILE_WRITE_DATA | FILE_WRITE_ATTRIBUTES | SYNCHRONIZE).0,
                Default::default(),
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                HANDLE::default(),
            ) {
                Ok(pipe) => break Handle(pipe),
                Err(error) if error.code() == ERROR_FILE_NOT_FOUND.to_hresult() => return Ok(None),
                Err(error)
                    if error.code() == ERROR_PIPE_BUSY.to_hresult()
                        && Instant::now() < deadline =>
                {
                    let _ = WaitNamedPipeW(PCWSTR(name.as_ptr()), 100);
                }
                Err(error) => return windows(Err(error)),
            }
        };
        let mut pid = 0;
        let mut session_id = 0;
        windows(GetNamedPipeServerProcessId(pipe.0, &mut pid))?;
        windows(GetNamedPipeServerSessionId(pipe.0, &mut session_id))?;
        let caller_session = session()?;
        if session_id == 0 || (caller_session != 0 && caller_session != session_id) {
            return Err("The speaker agent is in an unexpected Windows session.".into());
        }
        let process = Handle(windows(OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            false,
            pid,
        ))?);
        let mut image = vec![0; 32768];
        let mut length = image.len() as u32;
        windows(QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(image.as_mut_ptr()),
            &mut length,
        ))?;
        let image = PathBuf::from(String::from_utf16_lossy(&image[..length as usize]));
        let executable = std::env::current_exe().map_err(|error| error.to_string())?;
        if token_sid(process.0)? != sid || image != executable {
            return Err(
                "The speaker agent identity does not match this account and executable.".into(),
            );
        }
        if desktop_request && caller_session == session_id {
            // Windows only grants this when the caller already has foreground permission.
            let _ = AllowSetForegroundWindow(pid);
        }
        windows(SetNamedPipeHandleState(
            pipe.0,
            Some(&PIPE_READMODE_MESSAGE),
            None,
            None,
        ))?;
        Ok(Some((pipe, process)))
    }
}

fn exchange(operation: Operation, trace: bool) -> Result<Option<Value>, String> {
    let _span = timing::span("agent_ipc");
    let sid = current_sid()?;
    let connection = timing::span("agent_connect");
    let Some((pipe, process)) = connect(&sid, matches!(operation, Operation::Speakers(_)))? else {
        return Ok(None);
    };
    drop(connection);
    let stopping = matches!(operation, Operation::Stop);
    let request = Request {
        version: VERSION,
        expires: ticks() + START_WINDOW_MS,
        trace,
        operation,
    };
    let payload = encode(&request)?;
    let result = (|| {
        write(&pipe, &payload, HANDSHAKE_MS)?;
        let _wait = timing::span("agent_result_wait");
        let mut buffer = vec![0; MAX_MESSAGE];
        let count = read(&pipe, &mut buffer, RESULT_WINDOW_MS)?;
        let reply: Reply = serde_json::from_slice(&buffer[..count]).map_err(|error| error.to_string())?;
        // The acknowledgement only tells the agent it can disconnect; the
        // verified result is authoritative even if this write fails.
        let _ = write(&pipe, &ACK, HANDSHAKE_MS);
        Ok::<Reply, String>(reply)
    })()
    .map_err(|error| format!("The speaker agent did not return a valid result. Request outcome is unverified; it was not replayed. {error}"))?;
    timing::set_worker(result.timing);
    let value = result.result?;
    if stopping && matches!(value, Value::Stopping) {
        // SAFETY: process is the authenticated server's waitable handle.
        if unsafe { WaitForSingleObject(process.0, 5000) } != WAIT_OBJECT_0 {
            return Err("The speaker agent acknowledged shutdown but has not exited.".into());
        }
    }
    Ok(Some(value))
}

pub fn try_speakers(operation: &DesktopOperation) -> Result<Option<Report>, String> {
    if std::env::var_os("ITUNESHA_ONE_SHOT").is_some_and(|value| value == "1") {
        return Ok(None);
    }
    match exchange(Operation::Speakers(operation.clone()), timing::requested())? {
        Some(Value::Speakers(report)) => Ok(Some(report)),
        Some(_) => Err("The speaker agent returned an unexpected response.".into()),
        None => Ok(None),
    }
}

pub fn status() -> Result<Option<u32>, String> {
    match exchange(Operation::Status, false)? {
        Some(Value::Status { pid }) => Ok(Some(pid)),
        Some(_) => Err("The speaker agent returned an unexpected status.".into()),
        None => Ok(None),
    }
}

pub fn stop() -> Result<(), String> {
    match exchange(Operation::Stop, false)? {
        Some(Value::Stopping) => {
            println!("Speaker agent stopped.");
            Ok(())
        }
        None => {
            println!("Speaker agent is not running.");
            Ok(())
        }
        Some(_) => Err("The speaker agent returned an unexpected shutdown reply.".into()),
    }
}

pub fn serve() -> Result<(), String> {
    if session()? == 0 {
        return Err("Start the speaker agent in a signed-in interactive Windows session.".into());
    }
    // SAFETY: The agent communicates via its private pipe after detaching the console.
    let _ = unsafe { windows::Win32::System::Console::FreeConsole() };
    let directory = profile()?;
    let pipe = create_pipe(&current_sid()?)?;
    let mut runtime = Runtime::new()?;
    let mut buffer = vec![0; MAX_MESSAGE];
    loop {
        // SAFETY: transfer blocks on an event while idle and owns the OVERLAPPED.
        let connection = transfer(&pipe, None, |ov| unsafe {
            ConnectNamedPipe(pipe.0, Some(ov))
        });
        if let Err(error) = connection
            && error.code() != ERROR_PIPE_CONNECTED.to_hresult()
        {
            if error.code() == ERROR_NO_DATA.to_hresult() {
                // SAFETY: Reset this pipe instance after a disconnected peer.
                let _ = unsafe { DisconnectNamedPipe(pipe.0) };
                continue;
            }
            return windows(Err(error));
        }
        let mut stopping = false;
        if let Ok(size) = read(&pipe, &mut buffer, HANDSHAKE_MS) {
            let request = serde_json::from_slice::<Request>(&buffer[..size])
                .map_err(|_| "Invalid speaker agent request.".to_owned());
            let result = request.and_then(|request| {
                request.validate(ticks())?;
                timing::start(request.trace, Instant::now());
                match request.operation {
                    Operation::Status => Ok(Value::Status {
                        pid: std::process::id(),
                    }),
                    Operation::Stop => {
                        stopping = true;
                        Ok(Value::Stopping)
                    }
                    Operation::Speakers(operation) => {
                        let waiting = timing::span("desktop_lock");
                        let _lock = lock(
                            &directory.join("desktop.lock"),
                            Duration::from_millis(START_WINDOW_MS),
                        )?;
                        drop(waiting);
                        request_deadline(request.expires)?;
                        runtime
                            .run(|backend| crate::speaker::execute_on(backend, operation))
                            .map(Value::Speakers)
                    }
                }
            });
            let reply = Reply {
                result,
                timing: timing::finish(),
            };
            let message = encode(&reply).or_else(|error| {
                encode(&Reply {
                    result: Err(error),
                    timing: None,
                })
            })?;
            if write(&pipe, &message, HANDSHAKE_MS).is_ok() {
                let mut ack = [0];
                let _ = read(&pipe, &mut ack, HANDSHAKE_MS);
            }
        }
        // SAFETY: No overlapped operation is pending when disconnecting.
        let _ = unsafe { DisconnectNamedPipe(pipe.0) };
        if stopping {
            return Ok(());
        }
    }
}

fn request_deadline(expires: u64) -> Result<(), String> {
    if ticks() >= expires {
        return Err("The speaker agent request expired before desktop access.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_expires_and_rejects_incompatible_versions() {
        let mut request = Request {
            version: VERSION,
            expires: 1000,
            trace: false,
            operation: Operation::Stop,
        };
        assert!(request.validate(999).is_ok());
        assert!(request.validate(1000).is_err());
        request.expires = START_WINDOW_MS + 1;
        assert!(request.validate(0).is_err());
        request.version += 1;
        assert!(request.validate(10).is_err());
    }

    #[test]
    fn protocol_is_bounded_and_rejects_unknown_operations() {
        assert!(
            String::from_utf16(&pipe_name("S-1-5-21-1"))
                .unwrap()
                .starts_with(r"\\.\pipe\")
        );
        assert!(encode(&"x".repeat(MAX_MESSAGE)).is_err());
        assert!(
            serde_json::from_str::<Request>(
                r#"{"version":1,"expires":1000,"trace":false,"operation":"Command"}"#
            )
            .is_err()
        );
    }
}
