//! Burrow's core as a process: started as SYSTEM in the session on the screen, told to stop by the end of its input,
//! and ended when it does not stop in time.

use std::ffi::c_void;
use std::io::{self, PipeWriter};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::path::Path;
use std::sync::Arc;
use std::thread;

use windows::Win32::Foundation::{HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation};
use windows::Win32::Security::{
    DuplicateTokenEx, SecurityImpersonation, SetTokenInformation, TOKEN_ADJUST_DEFAULT,
    TOKEN_ADJUST_SESSIONID, TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_QUERY, TokenPrimary,
    TokenSessionId,
};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CreateProcessAsUserW, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess, GetExitCodeProcess, INFINITE,
    InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST, OpenProcessToken,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROCESS_INFORMATION, STARTF_USESTDHANDLES, STARTUPINFOEXW,
    STARTUPINFOW, TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
};
use windows::core::{PCWSTR, PWSTR};

use super::handle;
use crate::command_line::command_line;
use crate::supervisor::SessionId;

/// The window station and desktop the core starts on. It moves to the desktop that takes input itself.
const DESKTOP: &str = r"winsta0\default";

/// A core that runs, or ran: the service keeps it until it hears that it ended.
pub(super) struct Core {
    process: Arc<OwnedHandle>,
    /// The other end of the core's input. Closing it tells the core to stop.
    input: Option<PipeWriter>,
}

impl Core {
    /// Starts `program` with `arguments` as SYSTEM in `session`. `ended` is called once its process ended, however it
    /// ended.
    pub(super) fn start(
        program: &Path,
        arguments: &[&str],
        session: SessionId,
        ended: impl FnOnce() + Send + 'static,
    ) -> io::Result<Self> {
        let token = system_token_in(session)?;
        let (input, told) = io::pipe()?;
        let input = OwnedHandle::from(input);
        let process = Arc::new(launch(&token, program, arguments, &input)?);
        // The core holds its end now: this end closes, so the input ends once the service lets go of `told`.
        drop(input);
        let watched = Arc::clone(&process);
        let watching = thread::Builder::new()
            .name("core's end".into())
            .spawn(move || {
                let code = wait(&watched);
                tracing::info!(code, "the core ended");
                ended();
            });
        if let Err(error) = watching {
            end(&process);
            return Err(error);
        }
        Ok(Self {
            process,
            input: Some(told),
        })
    }

    /// Tells the core to stop: it lets go of what it put in and ends.
    pub(super) fn tell_to_stop(&mut self) {
        self.input = None;
    }

    /// Ends the core's process now.
    pub(super) fn end(&self) {
        end(&self.process);
    }
}

fn end(process: &OwnedHandle) {
    // SAFETY: process is the handle of a process this service started, with every right.
    if let Err(error) = unsafe { TerminateProcess(handle(process), 1) } {
        tracing::error!(%error, "the core could not be ended");
    }
}

/// Waits for the process to end, and says how it ended.
fn wait(process: &OwnedHandle) -> u32 {
    // SAFETY: process is the handle of a process this service started, open while `process` lives.
    unsafe { WaitForSingleObject(handle(process), INFINITE) };
    let mut code = 0;
    // SAFETY: as above; code is a u32 to write.
    let _ = unsafe { GetExitCodeProcess(handle(process), &raw mut code) };
    code
}

/// This service's own token, SYSTEM's, moved to `session`: a process started with it runs as SYSTEM there. Only a
/// process that holds the privilege to act as the system may move a token, as the service does.
fn system_token_in(session: SessionId) -> io::Result<OwnedHandle> {
    let mut own = HANDLE::default();
    // SAFETY: the pseudo handle of this process; own is a HANDLE to write.
    unsafe {
        OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_DUPLICATE | TOKEN_QUERY,
            &raw mut own,
        )
    }?;
    // SAFETY: the token OpenProcessToken just gave, closed once as it is dropped.
    let own = unsafe { OwnedHandle::from_raw_handle(own.0) };
    let mut token = HANDLE::default();
    // SAFETY: own is an open token with the right to be duplicated; token is a HANDLE to write.
    unsafe {
        DuplicateTokenEx(
            handle(&own),
            TOKEN_ASSIGN_PRIMARY
                | TOKEN_DUPLICATE
                | TOKEN_QUERY
                | TOKEN_ADJUST_DEFAULT
                | TOKEN_ADJUST_SESSIONID,
            None,
            SecurityImpersonation,
            TokenPrimary,
            &raw mut token,
        )
    }?;
    // SAFETY: the token DuplicateTokenEx just gave, closed once as it is dropped.
    let token = unsafe { OwnedHandle::from_raw_handle(token.0) };
    let id = session.get();
    // SAFETY: token was opened with the right to change its session; the value is a u32 that lives for the call.
    unsafe {
        SetTokenInformation(
            handle(&token),
            TokenSessionId,
            (&raw const id).cast::<c_void>(),
            u32::try_from(size_of::<u32>()).unwrap_or(4),
        )
    }?;
    Ok(token)
}

/// Starts the process with `token`, on the desktop of the token's session, with no window and `input` as its input.
/// `input` is the only handle it inherits.
fn launch(
    token: &OwnedHandle,
    program: &Path,
    arguments: &[&str],
    input: &OwnedHandle,
) -> io::Result<OwnedHandle> {
    let input = handle(input);
    // SAFETY: input is an open handle this process owns; only the new process inherits it, as the list below says.
    unsafe { SetHandleInformation(input, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT) }?;
    let handed_down = HandedDown::only(vec![input])?;
    let program_name = program
        .to_str()
        .ok_or_else(|| io::Error::other("the program's path is not Unicode"))?;
    let application = wide(program_name);
    let mut line = wide(&command_line(program_name, arguments));
    let mut desktop = wide(DESKTOP);
    let startup = STARTUPINFOEXW {
        StartupInfo: STARTUPINFOW {
            cb: u32::try_from(size_of::<STARTUPINFOEXW>()).unwrap_or(0),
            lpDesktop: PWSTR(desktop.as_mut_ptr()),
            dwFlags: STARTF_USESTDHANDLES,
            hStdInput: input,
            ..STARTUPINFOW::default()
        },
        lpAttributeList: handed_down.list(),
    };
    let mut started = PROCESS_INFORMATION::default();
    // SAFETY: every string ends with a nul and lives for the call; the command line may be written to, as Windows
    // asks; startup is a STARTUPINFOEXW whose attribute list and handles live for the call.
    unsafe {
        CreateProcessAsUserW(
            Some(handle(token)),
            PCWSTR(application.as_ptr()),
            Some(PWSTR(line.as_mut_ptr())),
            None,
            None,
            true,
            EXTENDED_STARTUPINFO_PRESENT | CREATE_NO_WINDOW,
            None,
            PCWSTR::null(),
            (&raw const startup).cast::<STARTUPINFOW>(),
            &raw mut started,
        )
    }?;
    // SAFETY: the handles CreateProcessAsUserW just gave, each closed once as it is dropped.
    let (process, _thread) = unsafe {
        (
            OwnedHandle::from_raw_handle(started.hProcess.0),
            OwnedHandle::from_raw_handle(started.hThread.0),
        )
    };
    Ok(process)
}

/// The list of the only handles a new process inherits, so it gets none of the others the service holds.
struct HandedDown {
    /// The attribute list, aligned in u64s.
    list: Vec<u64>,
    /// The handles the list points at: they must not move while it lives, and a Vec's items stay where they are.
    handles: Vec<HANDLE>,
}

impl HandedDown {
    fn only(handles: Vec<HANDLE>) -> io::Result<Self> {
        let mut size = 0;
        // SAFETY: asks only for the size of a list of one attribute; nothing is written but size.
        let _ = unsafe { InitializeProcThreadAttributeList(None, 1, None, &raw mut size) };
        let mut list = vec![0_u64; size.div_ceil(size_of::<u64>())];
        // SAFETY: list holds at least `size` bytes, aligned.
        unsafe {
            InitializeProcThreadAttributeList(
                Some(LPPROC_THREAD_ATTRIBUTE_LIST(list.as_mut_ptr().cast())),
                1,
                None,
                &raw mut size,
            )
        }?;
        let handed_down = Self { list, handles };
        // SAFETY: the list was made above; the handles live as long as it, in handed_down.
        unsafe {
            UpdateProcThreadAttribute(
                handed_down.list(),
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                Some(handed_down.handles.as_ptr().cast::<c_void>()),
                size_of_val(handed_down.handles.as_slice()),
                None,
                None,
            )
        }?;
        Ok(handed_down)
    }

    fn list(&self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        LPPROC_THREAD_ATTRIBUTE_LIST(self.list.as_ptr().cast_mut().cast())
    }
}

impl Drop for HandedDown {
    fn drop(&mut self) {
        // SAFETY: the list InitializeProcThreadAttributeList made, deleted once.
        unsafe { DeleteProcThreadAttributeList(self.list()) };
    }
}

fn wide(text: &str) -> Vec<u16> {
    std::ffi::OsStr::new(text)
        .encode_wide()
        .chain([0])
        .collect()
}
