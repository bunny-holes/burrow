//! The pipe on Windows: a named pipe that only SYSTEM serves, and only the person signed in on the computer's own
//! screen may talk to.
//!
//! - The core runs as SYSTEM in the session on the screen, and makes the pipe first, with one instance, which it keeps
//!   for its whole life: nobody else can take the name, nor add an instance to it. The pipe's owner is SYSTEM.
//! - Its access list lets in SYSTEM and those signed in at this computer, never a remote client. Of those, the core
//!   keeps a window only when it runs in the core's own session as the person signed in there.
//! - A window talks only to a pipe whose owner is SYSTEM or the administrators, so a pipe someone else made under the
//!   name gets nothing from it.

use std::ffi::c_void;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::time::{Duration, Instant};

use tokio::net::windows::named_pipe::{
    ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions,
};
use tokio::runtime::Handle;
use windows::Win32::Foundation::{ERROR_PIPE_BUSY, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION_1,
    SE_KERNEL_OBJECT,
};
use windows::Win32::Security::{
    GetLengthSid, GetTokenInformation, IsWellKnownSid, OWNER_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, RevertToSelf, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser, WinBuiltinAdministratorsSid, WinLocalSystemSid,
};
use windows::Win32::Storage::FileSystem::SECURITY_IDENTIFICATION;
use windows::Win32::System::Pipes::{GetNamedPipeClientSessionId, ImpersonateNamedPipeClient};
use windows::Win32::System::RemoteDesktop::{ProcessIdToSessionId, WTSQueryUserToken};
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThread, OpenThreadToken};
use windows::core::PCWSTR;

use crate::core_end::Listen;
use crate::window_end::{Error, Greeted, greet};
use crate::wire::Refusal;

/// The pipe's name: the app's id, which no other program has reason to use.
const NAME: &str = r"\\.\pipe\io.github.bunny-holes.burrow";

/// Owned by SYSTEM; SYSTEM may do anything, and those signed in at this computer (interactive, on the screen or
/// remotely) may read and write. A remote client is refused by the pipe itself.
const ACCESS: &str = "O:SYD:P(A;;GA;;;SY)(A;;GRGW;;;IU)";

/// How long a window waits for the core to make its pipe, as when the service is starting the core again.
const OPEN_PATIENCE: Duration = Duration::from_secs(5);
const OPEN_AGAIN: Duration = Duration::from_millis(200);

/// The core's end of the pipe: one instance, kept from the core's start to its end.
pub struct NamedPipe {
    /// Out while a window is served; `hang_up` puts it back.
    instance: Option<NamedPipeServer>,
    /// The session the core runs in: the one on the computer's screen.
    session: u32,
}

impl NamedPipe {
    /// Makes the pipe on `runtime`, which serves it. Fails when the name is taken: by another core, or by someone who
    /// made it first.
    pub fn create(runtime: &Handle) -> io::Result<Self> {
        let _on_runtime = runtime.enter();
        let access = Descriptor::from_sddl(ACCESS)?;
        let mut attributes = SECURITY_ATTRIBUTES {
            nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
            lpSecurityDescriptor: access.0.0,
            bInheritHandle: false.into(),
        };
        // SAFETY: attributes is a SECURITY_ATTRIBUTES whose descriptor `access` keeps alive for this call.
        let instance = unsafe {
            ServerOptions::new()
                .first_pipe_instance(true)
                .max_instances(1)
                .reject_remote_clients(true)
                .create_with_security_attributes_raw(NAME, (&raw mut attributes).cast::<c_void>())
        }?;
        Ok(Self {
            instance: Some(instance),
            session: this_session()?,
        })
    }
}

impl Listen for NamedPipe {
    type Window = NamedPipeServer;

    async fn accept(&mut self) -> io::Result<NamedPipeServer> {
        let instance = self
            .instance
            .as_ref()
            .ok_or_else(|| io::Error::other("the pipe's instance is serving a window"))?;
        if let Err(error) = instance.connect().await {
            // A window that came and went before it was taken leaves the instance to be reset.
            let _ = instance.disconnect();
            return Err(error);
        }
        self.instance
            .take()
            .ok_or_else(|| io::Error::other("the pipe's instance went missing"))
    }

    fn admit(&self, window: &NamedPipeServer) -> Result<(), Refusal> {
        let pipe = handle(window);
        let mut session = 0;
        // SAFETY: pipe is the server end of a connected pipe; session is a u32 to write.
        unsafe { GetNamedPipeClientSessionId(pipe, &raw mut session) }
            .map_err(|_| Refusal::NotOnTheScreen)?;
        if session != self.session {
            return Err(Refusal::NotOnTheScreen);
        }
        let signed_in = signed_in_user(self.session).ok_or(Refusal::NotSignedInThere)?;
        let window_user = window_user(pipe).ok_or(Refusal::NotSignedInThere)?;
        if window_user == signed_in {
            Ok(())
        } else {
            Err(Refusal::NotSignedInThere)
        }
    }

    fn hang_up(&mut self, window: NamedPipeServer) {
        if let Err(error) = window.disconnect() {
            tracing::warn!(%error, "the pipe could not hang up on a window");
        }
        self.instance = Some(window);
    }
}

/// Opens the pipe of the core that runs for this computer's screen, checks that the system serves it, and says
/// hello. Waits a little for a core that is starting.
pub fn connect(runtime: &Handle) -> Result<Greeted<NamedPipeClient>, Error> {
    runtime.block_on(async {
        let give_up = Instant::now() + OPEN_PATIENCE;
        let pipe = loop {
            let error = match ClientOptions::new()
                .security_qos_flags(SECURITY_IDENTIFICATION.0)
                .open(NAME)
            {
                Ok(pipe) => break pipe,
                Err(error) => error,
            };
            let waited_enough = Instant::now() >= give_up;
            match error.kind() {
                io::ErrorKind::NotFound if waited_enough => return Err(Error::NoCore),
                io::ErrorKind::PermissionDenied => return Err(Refusal::NotOnTheScreen.into()),
                _ if error.raw_os_error() == Some(pipe_busy()) => {
                    if waited_enough {
                        return Err(Error::Busy);
                    }
                }
                io::ErrorKind::NotFound => {}
                _ => return Err(Error::Failed(error.to_string())),
            }
            tokio::time::sleep(OPEN_AGAIN).await;
        };
        if !served_by_the_system(handle(&pipe)).map_err(|error| Error::Failed(error.to_string()))? {
            return Err(Error::NotTheSystem);
        }
        greet(pipe).await
    })
}

fn pipe_busy() -> i32 {
    i32::try_from(ERROR_PIPE_BUSY.0).unwrap_or(i32::MAX)
}

fn handle(pipe: &impl AsRawHandle) -> HANDLE {
    HANDLE(pipe.as_raw_handle())
}

/// The session this process runs in.
fn this_session() -> io::Result<u32> {
    let mut session = 0;
    // SAFETY: session is a u32 to write.
    unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &raw mut session) }?;
    Ok(session)
}

/// The user signed in to `session`, as the bytes of their SID; none when nobody is, as on the sign-in screen.
fn signed_in_user(session: u32) -> Option<Vec<u8>> {
    let mut token = HANDLE::default();
    // SAFETY: token is a HANDLE to write. SYSTEM holds the privilege this needs.
    unsafe { WTSQueryUserToken(session, &raw mut token) }.ok()?;
    // SAFETY: the token WTSQueryUserToken just gave, closed once as it is dropped.
    let token = unsafe { OwnedHandle::from_raw_handle(token.0) };
    token_user(&token).ok()
}

/// The user who opened the pipe, read from their token while this thread stands in for them. The window opens the pipe
/// with identification only, which lets this thread read the token and nothing more. Windows lets a pipe's server do
/// this only once it read from the pipe, which the hello did.
fn window_user(pipe: HANDLE) -> Option<Vec<u8>> {
    // SAFETY: pipe is the server end of a connected pipe that was read from.
    unsafe { ImpersonateNamedPipeClient(pipe) }.ok()?;
    let mut token = HANDLE::default();
    // SAFETY: the pseudo handle of this thread, which stands in for the window's user; token is a HANDLE to write. Opened as
    // this process, since the window's user may not open this thread.
    let opened = unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, true, &raw mut token) };
    // SAFETY: no arguments: this thread stops standing in for the window's user.
    if unsafe { RevertToSelf() }.is_err() {
        // A thread of the core that went on as the window's user would act for them: that must never be.
        tracing::error!("a thread could not stop standing in for the window's user");
        std::process::abort();
    }
    opened.ok()?;
    // SAFETY: the token OpenThreadToken just gave, closed once as it is dropped.
    let token = unsafe { OwnedHandle::from_raw_handle(token.0) };
    token_user(&token).ok()
}

/// The bytes of the SID of a token's user. Two SIDs are the same exactly when their bytes are.
fn token_user(token: &OwnedHandle) -> io::Result<Vec<u8>> {
    let token = handle(token);
    let mut needed = 0;
    // SAFETY: asks only for the size; no buffer is written.
    let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &raw mut needed) };
    // u64s, so the TOKEN_USER at its start, which holds a pointer, is aligned.
    let mut buffer = vec![0_u64; (needed as usize).div_ceil(size_of::<u64>())];
    // SAFETY: buffer holds at least `needed` bytes, aligned for a TOKEN_USER.
    unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            needed,
            &raw mut needed,
        )
    }?;
    // SAFETY: GetTokenInformation wrote a TOKEN_USER at the start of buffer, which lives below.
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    let sid = user.User.Sid;
    // SAFETY: sid points into buffer, at a valid SID.
    let length = unsafe { GetLengthSid(sid) } as usize;
    // SAFETY: the SID is `length` bytes long, inside buffer.
    let bytes = unsafe { std::slice::from_raw_parts(sid.0.cast::<u8>(), length) };
    Ok(bytes.to_vec())
}

/// Whether the pipe's owner is SYSTEM, or the administrators, who could be SYSTEM anyway. Nobody else can make an object
/// they own.
fn served_by_the_system(pipe: HANDLE) -> io::Result<bool> {
    let mut owner = PSID::default();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: pipe is an open pipe this process may read the owner of; owner and descriptor are written, and the
    // descriptor holds the owner until it is freed below.
    let read = unsafe {
        GetSecurityInfo(
            pipe,
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&raw mut owner),
            None,
            None,
            None,
            Some(&raw mut descriptor),
        )
    };
    read.ok()?;
    // SAFETY: owner points into the descriptor, which lives until the end of this function.
    let system = unsafe {
        IsWellKnownSid(owner, WinLocalSystemSid).as_bool()
            || IsWellKnownSid(owner, WinBuiltinAdministratorsSid).as_bool()
    };
    // SAFETY: the descriptor GetSecurityInfo allocated, freed once.
    unsafe { LocalFree(Some(HLOCAL(descriptor.0))) };
    Ok(system)
}

/// A security descriptor made from its SDDL, freed when dropped.
struct Descriptor(PSECURITY_DESCRIPTOR);

impl Descriptor {
    fn from_sddl(sddl: &str) -> io::Result<Self> {
        let wide: Vec<u16> = sddl.encode_utf16().chain([0]).collect();
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: wide is a string with its end; descriptor is written.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(wide.as_ptr()),
                SDDL_REVISION_1,
                &raw mut descriptor,
                None,
            )
        }?;
        Ok(Self(descriptor))
    }
}

impl Drop for Descriptor {
    fn drop(&mut self) {
        // SAFETY: the descriptor ConvertStringSecurityDescriptorToSecurityDescriptorW allocated, freed once.
        unsafe { LocalFree(Some(HLOCAL(self.0.0))) };
    }
}
