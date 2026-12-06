use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{
    CloseHandle, ERROR_FILE_NOT_FOUND, HLOCAL, LocalFree, VARIANT_BOOL,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows::Win32::Storage::FileSystem::CreateDirectoryW;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateGuid, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{BSTR, Interface, PCWSTR, PWSTR, VARIANT};

use crate::speaker::{DesktopOperation, Report};
use crate::speaker_timing::{self as timing, Trace};

const START_WINDOW: Duration = Duration::from_secs(12);
const RESULT_WINDOW: Duration = Duration::from_secs(60);

#[derive(serde::Serialize, serde::Deserialize)]
struct Job {
    expires: u64,
    operation: DesktopOperation,
    timing: bool,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct WorkerResult {
    result: Result<Report, String>,
    timing: Option<Trace>,
}

fn io<T>(value: std::io::Result<T>) -> Result<T, String> {
    value.map_err(|error| error.to_string())
}

fn scheduler<T>(value: windows::core::Result<T>) -> Result<T, String> {
    value.map_err(|error| format!("Interactive speaker task: {error}"))
}

pub fn profile() -> Result<PathBuf, String> {
    let base =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is unavailable.")?);
    if !base.is_absolute() {
        return Err("LOCALAPPDATA must be an absolute directory.".into());
    }
    let directory = base.join("iTunesHA");
    io(fs::create_dir_all(&directory))?;
    Ok(directory)
}

pub fn session() -> Result<u32, String> {
    let mut session = 0;
    // SAFETY: The destination is a live U32 and the process ID is our own.
    scheduler(unsafe { ProcessIdToSessionId(std::process::id(), &mut session) })?;
    Ok(session)
}

pub fn lock(path: &Path, timeout: Duration) -> Result<File, String> {
    let file = io(OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path))?;
    let deadline = Instant::now() + timeout;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(std::fs::TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(error) => return Err(format!("Speaker lock unavailable: {error}")),
        }
    }
}

fn time() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: The scheduler's COM objects are dropped before this thread-local guard.
        unsafe { CoUninitialize() };
    }
}

pub fn current_sid() -> Result<String, String> {
    // SAFETY: This pseudohandle identifies this process.
    token_sid(unsafe { GetCurrentProcess() })
}

pub fn token_sid(process: windows::Win32::Foundation::HANDLE) -> Result<String, String> {
    // SAFETY: TokenUser lives in an aligned buffer for both calls, and the SID is
    // converted before releasing that buffer. Both Win32 resources are freed.
    unsafe {
        let mut token = Default::default();
        scheduler(OpenProcessToken(process, TOKEN_QUERY, &mut token))?;
        let mut length = 0;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut length);
        let mut buffer = vec![0usize; (length as usize).div_ceil(size_of::<usize>())];
        let result = GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            length,
            &mut length,
        );
        let _ = CloseHandle(token);
        scheduler(result)?;
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        let mut sid = PWSTR::null();
        scheduler(ConvertSidToStringSidW(user.User.Sid, &mut sid))?;
        let result = sid.to_string().map_err(|error| error.to_string());
        let _ = LocalFree(HLOCAL(sid.0.cast()));
        result
    }
}

fn create_private_directory(path: &Path, sid: &str) -> Result<(), String> {
    let sddl = format!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;{sid})");
    let sddl = sddl.encode_utf16().chain([0]).collect::<Vec<_>>();
    let path = path
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect::<Vec<_>>();
    // SAFETY: Security descriptor and path remain valid for CreateDirectoryW.
    unsafe {
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        scheduler(ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(sddl.as_ptr()),
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        ))?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: false.into(),
        };
        let result = scheduler(CreateDirectoryW(PCWSTR(path.as_ptr()), Some(&attributes)));
        let _ = LocalFree(HLOCAL(descriptor.0));
        result
    }
}

pub fn dispatch(directory: &Path, operation: DesktopOperation) -> Result<Report, String> {
    let _span = timing::span("dispatch");
    if let Some(report) = crate::speaker_agent::try_speakers(&operation)? {
        return Ok(report);
    }
    if session()? != 0 {
        return run_desktop(directory, operation, None);
    }
    let preparation = timing::span("job_prepare");
    let sid = current_sid()?;
    let id = format!("{:032x}", scheduler(unsafe { CoCreateGuid() })?.to_u128());
    let job_path = directory.join(format!("job-{id}"));
    create_private_directory(&job_path, &sid)?;
    let result = (|| {
        let job = Job {
            expires: time() + START_WINDOW.as_secs(),
            operation,
            timing: timing::requested(),
        };
        write_new(&job_path.join("request.json"), &job)?;
        drop(preparation);
        launch(&id, &sid, &job_path)
    })();
    let cleanup = {
        let _span = timing::span("job_cleanup");
        clean_job(&job_path)
    };
    match (result, cleanup) {
        (Ok(report), Ok(())) => Ok(report),
        (Err(error), Ok(())) => Err(error),
        (result, Err(cleanup)) => Err(format!(
            "Could not remove the private job directory: {cleanup}. {}",
            result.err().unwrap_or_default()
        )),
    }
}

fn clean_job(directory: &Path) -> std::io::Result<()> {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match remove_job_files(directory) {
            Err(error)
                if matches!(error.raw_os_error(), Some(32 | 33)) && Instant::now() < deadline =>
            {
                // A just-published result can still be held by Windows or a scanner.
                std::thread::sleep(Duration::from_millis(50));
            }
            result => return result,
        }
    }
}

fn remove_job_files(directory: &Path) -> std::io::Result<()> {
    for name in [
        "request.json",
        "started.json",
        "result.pending",
        "result.json",
    ] {
        match fs::remove_file(directory.join(name)) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    fs::remove_dir(directory)
}

fn write_new(path: &Path, value: &impl serde::Serialize) -> Result<(), String> {
    let mut file = io(OpenOptions::new().write(true).create_new(true).open(path))?;
    let bytes = serde_json::to_vec(value).map_err(|error| error.to_string())?;
    io(file.write_all(&bytes))?;
    io(file.sync_all())
}

fn register_task(
    service: &ITaskService,
    folder: &ITaskFolder,
    name: &BSTR,
    sid: &str,
    executable: &str,
    arguments: &str,
    limit: &str,
) -> Result<IRegisteredTask, String> {
    // SAFETY: All Task Scheduler objects stay on their initialised COM thread.
    unsafe {
        let empty = VARIANT::default();
        let task = scheduler(service.NewTask(0))?;
        let principal = scheduler(task.Principal())?;
        scheduler(principal.SetUserId(&BSTR::from(sid)))?;
        scheduler(principal.SetLogonType(TASK_LOGON_INTERACTIVE_TOKEN))?;
        scheduler(principal.SetRunLevel(TASK_RUNLEVEL_LUA))?;
        let settings = scheduler(task.Settings())?;
        scheduler(settings.SetMultipleInstances(TASK_INSTANCES_IGNORE_NEW))?;
        scheduler(settings.SetExecutionTimeLimit(&BSTR::from(limit)))?;
        scheduler(settings.SetDisallowStartIfOnBatteries(VARIANT_BOOL(0)))?;
        scheduler(settings.SetStopIfGoingOnBatteries(VARIANT_BOOL(0)))?;
        let action: IExecAction =
            scheduler(scheduler(scheduler(task.Actions())?.Create(TASK_ACTION_EXEC))?.cast())?;
        scheduler(action.SetPath(&BSTR::from(executable)))?;
        scheduler(action.SetArguments(&BSTR::from(arguments)))?;
        scheduler(folder.RegisterTaskDefinition(
            name,
            &task,
            TASK_CREATE.0,
            &VARIANT::from(sid),
            &empty,
            TASK_LOGON_INTERACTIVE_TOKEN,
            &empty,
        ))
    }
}

fn launch(id: &str, sid: &str, directory: &Path) -> Result<Report, String> {
    let executable = io(std::env::current_exe())?;
    let executable = executable
        .to_str()
        .ok_or("Task executable path must be Unicode.")?;
    let name = BSTR::from(format!("iTunesHA-Speaker-{id}"));
    // SAFETY: Scheduler interfaces stay on this COM thread. The action runs only
    // this executable with a validated hexadecimal job ID under the caller's SID.
    unsafe {
        let connection = timing::span("scheduler_connect");
        scheduler(CoInitializeEx(None, COINIT_MULTITHREADED).ok())?;
        let _apartment = Apartment;
        let service: ITaskService =
            scheduler(CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER))?;
        let empty = VARIANT::default();
        scheduler(service.Connect(&empty, &empty, &empty, &empty))?;
        let folder = scheduler(service.GetFolder(&BSTR::from("\\")))?;
        drop(connection);
        let registration = timing::span("task_register");
        let registered = register_task(
            &service,
            &folder,
            &name,
            sid,
            executable,
            &format!("--speaker-worker {id}"),
            "PT65S",
        )?;
        drop(registration);
        let result = (|| {
            let start = timing::span("task_run");
            scheduler(registered.Run(&empty))?;
            drop(start);
            let _wait = timing::span("result_wait");
            let deadline = Instant::now() + RESULT_WINDOW;
            loop {
                match fs::read(directory.join("result.json")) {
                    Ok(bytes) => {
                        let envelope: WorkerResult =
                            serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
                        timing::set_worker(envelope.timing);
                        return envelope.result;
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error.to_string()),
                }
                if Instant::now() >= deadline {
                    let stopped = scheduler(registered.Stop(0));
                    return Err(format!(
                        "Interactive speaker task timed out. Selection is unverified. {}",
                        stopped.err().unwrap_or_default()
                    ));
                }
                std::thread::sleep(Duration::from_millis(125));
            }
        })();
        let _cleanup = timing::span("task_delete");
        let deleted = scheduler(folder.DeleteTask(&name, 0));
        match (result, deleted) {
            (result, Ok(())) => result,
            (result, Err(error)) => Err(format!(
                "Could not delete the one-shot task: {error}. {}",
                result.err().unwrap_or_default()
            )),
        }
    }
}

fn run_desktop(
    directory: &Path,
    operation: DesktopOperation,
    expires: Option<u64>,
) -> Result<Report, String> {
    let _lock = {
        let _span = timing::span("desktop_lock");
        lock(&directory.join("desktop.lock"), START_WINDOW)?
    };
    if expires.is_some_and(|expiry| time() >= expiry) {
        return Err("The interactive speaker request expired before starting.".into());
    }
    crate::speaker::execute(operation)
}

pub fn worker(id: &str, entered: Instant) -> Result<(), String> {
    if id.len() != 32 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) || session()? == 0 {
        return Err("Invalid interactive speaker worker invocation.".into());
    }
    // SAFETY: A scheduled worker reports through its private job directory.
    let _ = unsafe { windows::Win32::System::Console::FreeConsole() };
    let directory = profile()?;
    let job_path = directory.join(format!("job-{id}"));
    let request = job_path.join("request.json");
    let job: Job =
        serde_json::from_slice(&io(fs::read(&request))?).map_err(|error| error.to_string())?;
    timing::start(job.timing, entered);
    timing::record_startup("worker_startup_and_request_read", entered);
    let startup = timing::span("worker_claim");
    // Renaming the request grants one worker permission to execute it exactly once.
    io(fs::rename(request, job_path.join("started.json")))?;
    drop(startup);
    let result = run_desktop(&directory, job.operation, Some(job.expires));
    let result = WorkerResult {
        result,
        timing: timing::finish(),
    };
    let pending = job_path.join("result.pending");
    write_new(&pending, &result)?;
    io(fs::rename(pending, job_path.join("result.json")))
}

pub fn agent_command(args: &[std::ffi::OsString]) -> Option<Result<(), String>> {
    let [command] = args else {
        return None;
    };
    match command.to_str()? {
        "--speaker-agent" => Some(crate::speaker_agent::serve()),
        "--speaker-agent-status" => Some(crate::speaker_agent::status().map(|pid| match pid {
            Some(pid) => println!("Speaker agent running (PID {pid})."),
            None => println!("Speaker agent is not running."),
        })),
        "--start-speaker-agent" => Some(control_agent(start_agent)),
        "--stop-speaker-agent" => Some(control_agent(crate::speaker_agent::stop)),
        _ => None,
    }
}

fn control_agent(action: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let directory = profile()?;
    let _lock = lock(&directory.join("speakers.lock"), Duration::from_secs(75))?;
    action()
}

fn start_agent() -> Result<(), String> {
    if let Some(pid) = crate::speaker_agent::status()? {
        println!("Speaker agent already running (PID {pid}).");
        return Ok(());
    }
    let executable = io(std::env::current_exe())?;
    let executable = executable
        .to_str()
        .ok_or("Agent executable path must be Unicode.")?;
    let sid = current_sid()?;
    // SAFETY: Runtime objects stay on this initialised COM thread and the task
    // uses the caller's interactive token and the verified executable path.
    unsafe {
        let name = BSTR::from(format!(
            "iTunesHA-Agent-{:032x}",
            scheduler(CoCreateGuid())?.to_u128()
        ));
        scheduler(CoInitializeEx(None, COINIT_MULTITHREADED).ok())?;
        let _apartment = Apartment;
        let service: ITaskService =
            scheduler(CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER))?;
        let empty = VARIANT::default();
        scheduler(service.Connect(&empty, &empty, &empty, &empty))?;
        let folder = scheduler(service.GetFolder(&BSTR::from("\\")))?;
        let task = register_task(
            &service,
            &folder,
            &name,
            &sid,
            executable,
            "--speaker-agent",
            "PT0S",
        )?;
        let result: Result<u32, String> = (|| {
            scheduler(task.Run(&empty))?;
            let deadline = Instant::now() + START_WINDOW;
            loop {
                if let Some(pid) = crate::speaker_agent::status()? {
                    return Ok(pid);
                }
                if Instant::now() >= deadline {
                    return Err(
                        "The interactive speaker agent did not start before the deadline.".into(),
                    );
                }
                std::thread::sleep(Duration::from_millis(125));
            }
        })();
        if result.is_err() {
            let _ = task.Stop(0);
        }
        // The running program survives removal of the triggerless registration.
        if let Err(error) = folder.DeleteTask(&name, 0)
            && error.code() != ERROR_FILE_NOT_FOUND.to_hresult()
        {
            return Err(format!(
                "Could not remove the temporary agent launch task: {error}"
            ));
        }
        let pid = result?;
        println!("Speaker agent started (PID {pid}).");
        Ok(())
    }
}
