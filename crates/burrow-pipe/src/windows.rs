//! The pipe on Windows: a named pipe that only SYSTEM serves, and only those signed in at this computer may talk to.
//!
//! - The core runs as SYSTEM in the session on the screen, and makes the pipe first, with one instance, which it keeps
//!   for its whole life: nobody else can take the name, nor add an instance to it. The pipe's owner is SYSTEM.
//! - Its access list lets in SYSTEM and those signed in at this computer, at its screen or over Remote Desktop, never a
//!   remote client. Whoever signs in there does so with an account of this computer, to set Burrow up as they would at
//!   the screen, so nothing more is asked of them (#131).
//! - A window talks only to a pipe whose owner is SYSTEM or the administrators, so a pipe someone else made under the
//!   name gets nothing from it.

use std::ffi::c_void;
use std::io;
use std::os::windows::io::AsRawHandle;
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
    IsWellKnownSid, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES,
    WinBuiltinAdministratorsSid, WinLocalSystemSid,
};
use windows::Win32::Storage::FileSystem::SECURITY_IDENTIFICATION;
use windows::core::PCWSTR;

use crate::core_end::Listen;
use crate::window_end::{Error, Reach};

/// The pipe's name: the app's id, which no other program has reason to use.
const NAME: &str = r"\\.\pipe\io.github.bunny-holes.burrow";

/// Owned by SYSTEM; SYSTEM may do anything, and those signed in at this computer (interactive, on the screen or
/// remotely) may read and write. A remote client is refused by the pipe itself.
const ACCESS: &str = "O:SYD:P(A;;GA;;;SY)(A;;GRGW;;;IU)";

/// How soon a window looks again for the pipe of a core that is starting.
const OPEN_AGAIN: Duration = Duration::from_millis(200);

/// The core's end of the pipe: one instance, kept from the core's start to its end.
pub struct NamedPipe {
    /// Out while a window is served; `hang_up` puts it back.
    instance: Option<NamedPipeServer>,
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

    fn hang_up(&mut self, window: NamedPipeServer) {
        if let Err(error) = window.disconnect() {
            tracing::warn!(%error, "the pipe could not hang up on a window");
        }
        self.instance = Some(window);
    }
}

/// The core that runs for this computer's screen, whichever session that is.
pub struct CoreOfThisComputer;

impl Reach for CoreOfThisComputer {
    type Pipe = NamedPipeClient;

    /// Opens the core's pipe and checks that the system serves it.
    async fn open(&self, patience: Duration) -> Result<NamedPipeClient, Error> {
        let give_up = Instant::now() + patience;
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
                io::ErrorKind::PermissionDenied => return Err(Error::NotSignedIn),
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
        if served_by_the_system(handle(&pipe)).map_err(|error| Error::Failed(error.to_string()))? {
            Ok(pipe)
        } else {
            Err(Error::NotTheSystem)
        }
    }
}

fn pipe_busy() -> i32 {
    i32::try_from(ERROR_PIPE_BUSY.0).unwrap_or(i32::MAX)
}

fn handle(pipe: &impl AsRawHandle) -> HANDLE {
    HANDLE(pipe.as_raw_handle())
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
