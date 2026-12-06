use std::collections::{BTreeMap, BTreeSet};
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{BOOL, CloseHandle, HANDLE, HWND, LPARAM, POINT, WAIT_TIMEOUT};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId,
    IsChild, IsWindow, IsWindowVisible, MSG, PM_NOREMOVE, PeekMessageW, SetForegroundWindow,
};
use windows::core::{BSTR, PWSTR, VARIANT};

use crate::speaker::{Backend, Report, Snapshot, Speaker};
use crate::speaker_timing as timing;

const POLL: Duration = Duration::from_millis(100);
const SETTLE: Duration = Duration::from_secs(3);

fn uia<T>(result: windows::core::Result<T>) -> Result<T, String> {
    result.map_err(|error| format!("Windows speaker automation: {error}"))
}

struct Apartment;

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: This guard is confined to the thread that initialised COM.
        unsafe { CoUninitialize() };
    }
}

struct Control {
    state: Speaker,
    element: IUIAutomationElement,
    pattern: IUIAutomationTogglePattern,
}

#[derive(Clone)]
struct Panel {
    window: HWND,
    table: HWND,
    element: IUIAutomationElement,
}

pub struct Desktop {
    automation: IUIAutomation,
    button: IUIAutomationElement,
    process: i32,
    main: HWND,
    owns_popup: bool,
    foreground: HWND,
    foreground_thread: u32,
    foreground_process: u32,
    focus: Option<IUIAutomationElement>,
    checkbox_column: Option<i32>,
    panel: Option<Panel>,
}

struct Target {
    identity: HANDLE,
    pid: u32,
    thread: u32,
    main: HWND,
    button: IUIAutomationElement,
}

impl Drop for Target {
    fn drop(&mut self) {
        // SAFETY: This is an owned process handle acquired during discovery.
        unsafe {
            let _ = CloseHandle(self.identity);
        }
    }
}

impl Target {
    fn valid(&self) -> bool {
        let _span = timing::span("uia_validate_cached_player");
        // SAFETY: The retained process handle prevents PID reuse and each
        // window and UIA read is independently checked before reuse.
        unsafe {
            WaitForSingleObject(self.identity, 0) == WAIT_TIMEOUT
                && IsWindowVisible(self.main).as_bool()
                && owner(self.main) == self.pid
                && GetWindowThreadProcessId(self.main, None) == self.thread
                && self
                    .button
                    .CurrentProcessId()
                    .is_ok_and(|id| id as u32 == self.pid)
                && self
                    .button
                    .CurrentAutomationId()
                    .is_ok_and(|id| id == "ITID:4001")
                && self
                    .button
                    .CurrentIsOffscreen()
                    .is_ok_and(|value| !value.as_bool())
        }
    }
}

pub struct Runtime {
    target: Option<Target>,
    automation: Option<IUIAutomation>,
    _apartment: Apartment,
}

impl Runtime {
    pub fn new() -> Result<Self, String> {
        let _span = timing::span("uia_com_initialise");
        // SAFETY: The runtime and its apartment stay on the creating thread.
        unsafe {
            let mut session = 0;
            uia(ProcessIdToSessionId(std::process::id(), &mut session))?;
            if session == 0 {
                return Err("Speaker control needs the signed-in Windows desktop. Session 0 cannot access the iTunes window.".into());
            }
            uia(CoInitializeEx(None, COINIT_MULTITHREADED).ok())?;
        }
        Ok(Self {
            target: None,
            automation: None,
            _apartment: Apartment,
        })
    }

    pub fn run(
        &mut self,
        f: impl FnOnce(&mut Desktop) -> Result<Report, String>,
    ) -> Result<Report, String> {
        let result = self.run_request(f);
        if result.as_ref().is_err()
            || result
                .as_ref()
                .is_ok_and(|report| !report.warnings.is_empty())
        {
            self.target = None;
            self.automation = None;
        }
        result
    }

    fn run_request(
        &mut self,
        f: impl FnOnce(&mut Desktop) -> Result<Report, String>,
    ) -> Result<Report, String> {
        let discovery = timing::span("uia_initialise_and_find_player");
        // SAFETY: All UIA references are confined to this COM thread.
        unsafe {
            if self.automation.is_none() {
                let _span = timing::span("uia_create_client");
                self.automation = Some(uia(CoCreateInstance(
                    &CUIAutomation,
                    None,
                    CLSCTX_INPROC_SERVER,
                ))?);
            }
            let automation = self.automation.as_ref().unwrap().clone();
            if !self.target.as_ref().is_some_and(Target::valid) {
                self.target = Some(find_target(&automation)?);
            }
            let target = self.target.as_ref().unwrap();
            let foreground = GetForegroundWindow();
            let mut desktop = Desktop {
                foreground,
                foreground_thread: GetWindowThreadProcessId(foreground, None),
                foreground_process: owner(foreground),
                focus: automation.GetFocusedElement().ok(),
                automation,
                button: target.button.clone(),
                process: target.pid as i32,
                main: target.main,
                owns_popup: false,
                checkbox_column: None,
                panel: None,
            };
            drop(discovery);
            let result = f(&mut desktop);
            let cleanup = {
                let _span = timing::span("desktop_cleanup");
                desktop.close()
            };
            match (result, cleanup) {
                (Ok(result), Ok(())) => Ok(result),
                (Err(error), Ok(())) => Err(error),
                (Ok(mut report), Err(error)) => {
                    report.warnings.push(error);
                    Ok(report)
                }
                (Err(error), Err(cleanup)) => Err(format!("{error} Desktop cleanup: {cleanup}")),
            }
        }
    }
}

pub fn with_backend(
    f: impl FnOnce(&mut Desktop) -> Result<Report, String>,
) -> Result<Report, String> {
    Runtime::new()?.run(f)
}

fn find_target(automation: &IUIAutomation) -> Result<Target, String> {
    let _span = timing::span("uia_find_player_window");
    // SAFETY: All window and automation references are used on the owning thread.
    unsafe {
        let id: VARIANT = BSTR::from("ITID:4001").into();
        let condition = uia(automation.CreatePropertyCondition(UIA_AutomationIdPropertyId, &id))?;
        let candidates = itunes_processes()?;
        let visible = cache(automation, &[UIA_IsOffscreenPropertyId])?;
        let mut buttons = Vec::new();
        for hwnd in visible_windows()? {
            let pid = owner(hwnd);
            if !candidates.contains(&pid) || !is_itunes(pid) {
                continue;
            }
            let window = uia(automation.ElementFromHandle(hwnd))?;
            let matches =
                uia(window.FindAllBuildCache(TreeScope_Descendants, &condition, &visible))?;
            for index in 0..uia(matches.Length())? {
                let button = uia(matches.GetElement(index))?;
                if !uia(button.CachedIsOffscreen())?.as_bool() {
                    buttons.push((button, pid, hwnd));
                }
            }
        }
        let [(button, pid, main)] = buttons.as_slice() else {
            return Err("Expected one visible iTunes AirPlay control. Open the main iTunes window on the signed-in desktop.".into());
        };
        let identity = uia(OpenProcess(PROCESS_SYNCHRONIZE, false, *pid))?;
        Ok(Target {
            identity,
            pid: *pid,
            thread: GetWindowThreadProcessId(*main, None),
            main: *main,
            button: button.clone(),
        })
    }
}

fn owner(hwnd: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: The window handle is a value and the PID destination is live.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

fn visible_windows() -> Result<Vec<HWND>, String> {
    unsafe extern "system" fn visit(hwnd: HWND, windows: LPARAM) -> BOOL {
        // SAFETY: EnumWindows synchronously passes the original vector address.
        unsafe {
            if IsWindowVisible(hwnd).as_bool() {
                (*(windows.0 as *mut Vec<HWND>)).push(hwnd);
            }
        }
        true.into()
    }
    let mut windows = Vec::new();
    // SAFETY: EnumWindows does not retain the context pointer.
    uia(unsafe { EnumWindows(Some(visit), LPARAM(&mut windows as *mut Vec<HWND> as isize)) })?;
    Ok(windows)
}

fn cache(
    automation: &IUIAutomation,
    properties: &[UIA_PROPERTY_ID],
) -> Result<IUIAutomationCacheRequest, String> {
    // SAFETY: The request and properties stay on the automation thread.
    unsafe {
        let request = uia(automation.CreateCacheRequest())?;
        for property in properties {
            uia(request.AddProperty(*property))?;
        }
        Ok(request)
    }
}

fn itunes_processes() -> Result<BTreeSet<u32>, String> {
    use windows::Win32::Foundation::ERROR_NO_MORE_FILES;
    // SAFETY: The snapshot is closed on all paths, and the entry is sized for Toolhelp.
    unsafe {
        let snapshot = uia(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0))?;
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut status = Process32FirstW(snapshot, &mut entry);
        let mut ids = BTreeSet::new();
        while status.is_ok() {
            let name = entry
                .szExeFile
                .split(|unit| *unit == 0)
                .next()
                .unwrap_or_default();
            if String::from_utf16_lossy(name).eq_ignore_ascii_case("iTunes.exe") {
                ids.insert(entry.th32ProcessID);
            }
            status = Process32NextW(snapshot, &mut entry);
        }
        let _ = CloseHandle(snapshot);
        if status.is_err_and(|error| error.code() != ERROR_NO_MORE_FILES.to_hresult()) {
            return Err("Could not enumerate the iTunes process.".into());
        }
        Ok(ids)
    }
}

fn is_itunes(pid: u32) -> bool {
    // SAFETY: OpenProcess returns an owned handle and QueryFullProcessImageNameW writes within path.
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut path = [0; 32768];
        let mut length = path.len() as u32;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(handle);
        result.is_ok()
            && String::from_utf16_lossy(&path[..length as usize])
                .rsplit('\\')
                .next()
                .is_some_and(|name| name.eq_ignore_ascii_case("iTunes.exe"))
    }
}

fn table_window(hwnd: HWND) -> Option<HWND> {
    unsafe extern "system" fn visit(child: HWND, found: LPARAM) -> BOOL {
        let mut class = [0u16; 80];
        // SAFETY: The pointer is the HWND destination passed to EnumChildWindows.
        unsafe {
            let size = GetClassNameW(child, &mut class) as usize;
            if IsWindowVisible(child).as_bool()
                && String::from_utf16_lossy(&class[..size]) == "iTunesTableView"
            {
                *(found.0 as *mut HWND) = child;
                return false.into();
            }
        }
        true.into()
    }
    let mut found = HWND::default();
    // SAFETY: EnumChildWindows calls visit synchronously and does not retain LPARAM.
    unsafe {
        let _ = EnumChildWindows(hwnd, Some(visit), LPARAM(&mut found as *mut HWND as isize));
    }
    (!found.is_invalid()).then_some(found)
}

fn focus_window(hwnd: HWND) -> bool {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    // SAFETY: Any attached input queues are detached immediately on this thread.
    unsafe {
        let original = GetForegroundWindow();
        if original == hwnd {
            return true;
        }
        if SetForegroundWindow(hwnd).as_bool() && wait_for_foreground(hwnd) {
            return true;
        }
        // A different application took focus during the attempt. Leave it there.
        if GetForegroundWindow() != original {
            return false;
        }
        // AttachThreadInput requires a message queue on the automation thread.
        let mut message = MSG::default();
        let _ = PeekMessageW(&mut message, HWND::default(), 0, 0, PM_NOREMOVE);
        let current = GetCurrentThreadId();
        let foreground = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let attached = foreground != 0
            && foreground != current
            && AttachThreadInput(current, foreground, true).as_bool();
        let accepted = SetForegroundWindow(hwnd).as_bool();
        if attached {
            let _ = AttachThreadInput(current, foreground, false);
        }
        if accepted {
            wait_for_foreground(hwnd)
        } else {
            GetForegroundWindow() == hwnd
        }
    }
}

fn wait_for_foreground(hwnd: HWND) -> bool {
    let deadline = Instant::now() + Duration::from_millis(250);
    loop {
        // SAFETY: GetForegroundWindow returns a handle by value.
        if unsafe { GetForegroundWindow() } == hwnd {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        sleep(Duration::from_millis(10));
    }
}

fn visible_children(hwnd: HWND) -> Vec<HWND> {
    unsafe extern "system" fn visit(child: HWND, children: LPARAM) -> BOOL {
        // SAFETY: EnumChildWindows synchronously passes the original vector address.
        unsafe {
            if IsWindowVisible(child).as_bool() {
                (*(children.0 as *mut Vec<HWND>)).push(child);
            }
        }
        true.into()
    }
    let mut children = Vec::new();
    // SAFETY: EnumChildWindows does not retain the context pointer.
    unsafe {
        let _ = EnumChildWindows(
            hwnd,
            Some(visit),
            LPARAM(&mut children as *mut Vec<HWND> as isize),
        );
    }
    children
}

impl Desktop {
    fn popup_handles(&self) -> Result<Option<(HWND, HWND)>, String> {
        let mut found = None;
        for hwnd in visible_windows()? {
            if hwnd != self.main
                && owner(hwnd) == self.process as u32
                && let Some(table) = table_window(hwnd)
                && found.replace((hwnd, table)).is_some()
            {
                return Err("Multiple iTunes AirPlay panels are visible.".into());
            }
        }
        Ok(found)
    }

    fn read_panel(&mut self, window: HWND, table: HWND) -> Result<Panel, String> {
        // SAFETY: The panel HWND was enumerated from the iTunes desktop.
        let element = uia(unsafe { self.automation.ElementFromHandle(window) })?;
        let panel = Panel {
            window,
            table,
            element,
        };
        self.panel = Some(panel.clone());
        Ok(panel)
    }

    fn open(&mut self) -> Result<Panel, String> {
        let _span = timing::span("airplay_open_or_find");
        // SAFETY: Validate the live panel identity before reusing its UIA root.
        unsafe {
            if let Some(panel) = &self.panel
                && GetForegroundWindow() == panel.window
                && IsWindowVisible(panel.window).as_bool()
                && IsWindowVisible(panel.table).as_bool()
                && owner(panel.window) == self.process as u32
                && IsChild(panel.window, panel.table).as_bool()
            {
                return Ok(panel.clone());
            }
        }
        self.panel = None;
        if let Some((window, table)) = self.popup_handles()? {
            // SAFETY: Reclaim focus only from this request's iTunes main window.
            if self.owns_popup && unsafe { GetForegroundWindow() } == self.main {
                let _ = focus_window(window);
            }
            return self.read_panel(window, table);
        }
        // SAFETY: Invoke and Focus are UIA operations on the discovered iTunes control.
        unsafe {
            if !uia(self.button.CurrentIsEnabled())?.as_bool() {
                return Err("The AirPlay button is disabled.".into());
            }
            let invoke: IUIAutomationInvokePattern =
                uia(self.button.GetCurrentPatternAs(UIA_InvokePatternId))?;
            let foreground = GetForegroundWindow();
            if self.owns_popup
                && foreground != self.foreground
                && owner(foreground) != self.process as u32
            {
                return Err(
                    "Another application took focus while the AirPlay panel was open.".into(),
                );
            }
            self.owns_popup = true;
            let _ = focus_window(self.main);
            uia(self.button.SetFocus())?;
            sleep(POLL);
            if GetForegroundWindow() != self.main {
                return Err("Could not activate the iTunes main window.".into());
            }
            uia(invoke.Invoke())?;
        }
        let deadline = Instant::now() + SETTLE;
        loop {
            if let Some((window, table)) = self.popup_handles()? {
                // SAFETY: This reads the current foreground handle without dereferencing it.
                if unsafe { GetForegroundWindow() } == self.main {
                    let _ = focus_window(window);
                }
                return self.read_panel(window, table);
            }
            if Instant::now() >= deadline {
                return Err("The iTunes AirPlay panel did not open.".into());
            }
            sleep(POLL);
        }
    }

    fn close(&self) -> Result<(), String> {
        if !self.owns_popup {
            return Ok(());
        }
        let dismissal = timing::span("airplay_dismiss");
        // SAFETY: The focused AirPlay panel is verified before sending Escape.
        unsafe {
            if let Some((hwnd, _)) = self.popup_handles()? {
                if GetForegroundWindow() != hwnd {
                    return Err("The AirPlay panel lost focus before cleanup.".into());
                }
                use windows::Win32::UI::Input::KeyboardAndMouse::{
                    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
                    VK_ESCAPE,
                };
                let keyboard = INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_ESCAPE,
                            ..Default::default()
                        },
                    },
                };
                let mut release = keyboard;
                release.Anonymous.ki.dwFlags = KEYEVENTF_KEYUP;
                if SendInput(&[keyboard, release], size_of::<INPUT>() as i32) != 2 {
                    return Err("Could not close the iTunes AirPlay panel with Escape.".into());
                }
                let deadline = Instant::now() + SETTLE;
                while self.popup_handles()?.is_some() {
                    if Instant::now() >= deadline {
                        return Err("The AirPlay panel did not close.".into());
                    }
                    sleep(POLL);
                }
            }
            drop(dismissal);
            let _span = timing::span("foreground_restore");
            if !IsWindow(self.foreground).as_bool()
                || owner(self.foreground) != self.foreground_process
                || GetWindowThreadProcessId(self.foreground, None) != self.foreground_thread
                || !IsWindowVisible(self.foreground).as_bool()
            {
                return Ok(());
            }
            let current = GetForegroundWindow();
            if current != self.foreground {
                if owner(current) != self.process as u32 {
                    // Windows or the user has already selected a different application.
                    return Ok(());
                }
                if !focus_window(self.foreground) {
                    return Err(
                        "Windows did not allow restoration of the original foreground window."
                            .into(),
                    );
                }
            }
            if let Some(original) = &self.focus {
                let focused = uia(self.automation.GetFocusedElement())?;
                if !uia(self.automation.CompareElements(original, &focused))?.as_bool() {
                    uia(original.SetFocus())?;
                }
            }
        }
        Ok(())
    }

    fn controls(&mut self) -> Result<BTreeMap<String, Control>, String> {
        let _span = timing::span("uia_snapshot");
        let Panel {
            window: hwnd,
            table,
            element: pane,
        } = self.open()?;
        // SAFETY: Tree and hit-testing calls only inspect current UIA properties.
        unsafe {
            if GetForegroundWindow() != hwnd {
                return Err("The iTunes AirPlay panel is not in the foreground.".into());
            }
            let checkbox = uia(self.automation.CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_CheckBoxControlTypeId.0),
            ))?;
            let elements = uia(pane.FindAll(TreeScope_Descendants, &checkbox))?;
            let mut controls = BTreeMap::new();
            for index in 0..uia(elements.Length())? {
                let element = uia(elements.GetElement(index))?;
                if !uia(element.CurrentIsOffscreen())?.as_bool() {
                    let label = element
                        .CurrentLabeledBy()
                        .unwrap_or_else(|_| element.clone());
                    let name = uia(label.CurrentName())?.to_string();
                    if name.is_empty() {
                        controls.clear();
                        break;
                    }
                    insert(&mut controls, name, element, false)?;
                }
            }
            if controls.is_empty() {
                controls = self.provider_rows(hwnd, table)?;
            }
            if controls.is_empty() || GetForegroundWindow() != hwnd {
                return Err("Could not read the iTunes AirPlay output controls.".into());
            }
            Ok(controls)
        }
    }

    fn provider_rows(
        &mut self,
        hwnd: HWND,
        table: HWND,
    ) -> Result<BTreeMap<String, Control>, String> {
        // Classic iTunes exposes separate label HWNDs and virtual checkboxes.
        // Probe the live row bounds through UIA, with no mouse input.
        let _span = timing::span("uia_provider_rows");
        let mut controls = BTreeMap::new();
        // SAFETY: The UIA points are computed from the current panel and label bounds.
        unsafe {
            let table = uia(self.automation.ElementFromHandle(table))?;
            let area = uia(table.CurrentBoundingRectangle())?;
            if area.left >= area.right || area.right - area.left > 8192 {
                return Err("The AirPlay panel exceeds the discovery safety budget.".into());
            }
            let deadline = Instant::now() + Duration::from_secs(10);
            let mut seen = Vec::new();
            let rows = cache(
                &self.automation,
                &[
                    UIA_ControlTypePropertyId,
                    UIA_NamePropertyId,
                    UIA_BoundingRectanglePropertyId,
                ],
            )?;
            let hits = cache(
                &self.automation,
                &[
                    UIA_ProcessIdPropertyId,
                    UIA_ControlTypePropertyId,
                    UIA_IsEnabledPropertyId,
                    UIA_ToggleToggleStatePropertyId,
                ],
            )?;
            uia(hits.AddPattern(UIA_TogglePatternId))?;
            let mut labels = 0;
            let mut checkbox_column = self
                .checkbox_column
                .filter(|x| (area.left..area.right).contains(x));
            for handle in visible_children(hwnd) {
                let label = uia(self.automation.ElementFromHandleBuildCache(handle, &rows))?;
                if uia(label.CachedControlType())? != UIA_TextControlTypeId {
                    continue;
                }
                let name = uia(label.CachedName())?.to_string();
                let rect = uia(label.CachedBoundingRectangle())?;
                if name.is_empty() || rect.bottom <= rect.top {
                    continue;
                }
                let y = rect.top + (rect.bottom - rect.top) / 2;
                if !(area.top..area.bottom).contains(&y) {
                    continue;
                }
                labels += 1;
                // A virtual checkbox can be outside the label's HWND.
                let split = rect.right.clamp(area.left, area.right);
                let stride = ((rect.bottom - rect.top) / 4).max(1) as usize;
                let row = (split..area.right)
                    .step_by(stride)
                    .chain((area.left..split).step_by(stride));
                for x in checkbox_column.into_iter().chain(row) {
                    if GetForegroundWindow() != hwnd {
                        return Err("The AirPlay panel lost focus during discovery.".into());
                    }
                    if Instant::now() >= deadline {
                        return Err("The AirPlay panel discovery timed out.".into());
                    }
                    let Ok(element) = self
                        .automation
                        .ElementFromPointBuildCache(POINT { x, y }, &hits)
                    else {
                        continue;
                    };
                    if uia(element.CachedProcessId())? != self.process
                        || uia(element.CachedControlType())? != UIA_CheckBoxControlTypeId
                    {
                        continue;
                    }
                    for previous in &seen {
                        if uia(self.automation.CompareElements(previous, &element))?.as_bool() {
                            return Err(
                                "An AirPlay checkbox corresponds to multiple labels.".into()
                            );
                        }
                    }
                    seen.push(element.clone());
                    checkbox_column = Some(x);
                    insert(&mut controls, name, element, true)?;
                    break;
                }
            }
            if controls.is_empty() {
                return Err(format!(
                    "No readable output checkboxes for {labels} AirPlay labels."
                ));
            }
            self.checkbox_column = checkbox_column;
        }
        Ok(controls)
    }
}

fn insert(
    controls: &mut BTreeMap<String, Control>,
    name: String,
    element: IUIAutomationElement,
    cached: bool,
) -> Result<(), String> {
    // SAFETY: Read the supported pattern and current state from this UIA element.
    unsafe {
        let (pattern, selected, enabled) = if cached {
            let pattern: IUIAutomationTogglePattern =
                uia(element.GetCachedPatternAs(UIA_TogglePatternId))?;
            let selected = uia(pattern.CachedToggleState())?;
            let enabled = uia(element.CachedIsEnabled())?;
            (pattern, selected, enabled)
        } else {
            let pattern: IUIAutomationTogglePattern =
                uia(element.GetCurrentPatternAs(UIA_TogglePatternId))?;
            let selected = uia(pattern.CurrentToggleState())?;
            let enabled = uia(element.CurrentIsEnabled())?;
            (pattern, selected, enabled)
        };
        let selected = match selected {
            value if value == ToggleState_On => true,
            value if value == ToggleState_Off => false,
            _ => return Err(format!("Indeterminate speaker state: {name:?}")),
        };
        let enabled = enabled.as_bool();
        if controls
            .insert(
                name.clone(),
                Control {
                    state: Speaker { selected, enabled },
                    element,
                    pattern,
                },
            )
            .is_some()
        {
            return Err(format!("Ambiguous duplicate speaker name: {name:?}"));
        }
        Ok(())
    }
}

fn snapshot(controls: &BTreeMap<String, Control>) -> Snapshot {
    controls
        .iter()
        .map(|(name, control)| (name.clone(), control.state.clone()))
        .collect()
}

impl Backend for Desktop {
    fn read(&mut self) -> Result<Snapshot, String> {
        Ok(snapshot(&self.controls()?))
    }

    fn toggle(&mut self, name: &str, before: &Snapshot) -> Result<Snapshot, String> {
        let preflight = timing::span("toggle_preflight");
        let controls = self.controls()?;
        if snapshot(&controls) != *before {
            return Err("The speaker controls changed before the toggle.".into());
        }
        let target = &controls[name];
        drop(preflight);
        let toggle = timing::span("toggle_call");
        // SAFETY: The control is freshly resolved within the foreground iTunes panel.
        unsafe {
            if !uia(target.element.CurrentIsEnabled())?.as_bool() {
                return Err(format!("The control became disabled: {name:?}"));
            }
            uia(target.pattern.Toggle())?;
        }
        drop(toggle);
        let _span = timing::span("toggle_verification");
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            sleep(POLL);
            match self.read() {
                Ok(state) if state.get(name).map(|s| s.selected) != Some(before[name].selected) => {
                    return Ok(state);
                }
                result if Instant::now() >= deadline => return result,
                _ => {}
            }
        }
    }
}
