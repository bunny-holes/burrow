//! The Windows security of the pipe: who may open it, and who made the one that answers, so a terminal never talks to a
//! pipe someone else made first under the name.
//!
//! - The pipe of a user's own Burrow is theirs, and nobody else may open it.
//! - The pipe of the core in the service is the system's. Whoever is signed in to this computer may talk on it, at the
//!   screen, over Remote Desktop or over SSH, and never a remote client. None of them may serve on it.

#![expect(
    unsafe_code,
    reason = "the security of a named pipe is set and read through Win32 calls the windows crate leaves unsafe"
)]

use std::ffi::c_void;
use std::fs::File;
use std::io;
use std::os::windows::io::AsRawHandle;

use tokio::net::windows::named_pipe::{NamedPipeServer, PipeMode, ServerOptions};
use windows::Win32::Foundation::{HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_KERNEL_OBJECT,
};
use windows::Win32::Security::{
    EqualSid, GetTokenInformation, IsWellKnownSid, OWNER_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
    WinBuiltinAdministratorsSid, WinLocalSystemSid,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{HSTRING, PWSTR};

use crate::endpoint::{Endpoint, ServedBy};

/// To read and write a pipe and see who made it: `FILE_GENERIC_READ | FILE_GENERIC_WRITE` without
/// `FILE_CREATE_PIPE_INSTANCE`, with which one could take the place of the next instance and hear another's terminal.
pub(crate) const TALK: u32 = 0x0012_019B;

/// Who may talk on the system's pipe: those signed in at the screen or over Remote Desktop (interactive), those signed in
/// over SSH, whom Windows counts as come over the network (the pipe itself refuses a client on another computer), and
/// the administrators however they came.
const SIGNED_IN: [&str; 3] = ["IU", "NU", "BA"];

/// A pipe instance for `endpoint`, refusing remote clients. The first instance fails when the name is taken, by an
/// earlier Burrow or by anything else.
pub(crate) fn create_pipe(endpoint: &Endpoint, first: bool) -> io::Result<NamedPipeServer> {
    let access = match endpoint.served_by() {
        ServedBy::ThisUser => {
            let user = ThisUser::read()?.sid_string()?;
            format!("O:{user}D:P(A;;GA;;;{user})")
        }
        ServedBy::TheSystem => system_access("SY"),
    };
    create_with(endpoint.name(), first, &access)
}

/// The pipe is `owner`'s, who may do anything with it; those signed in may talk on it.
fn system_access(owner: &str) -> String {
    let talkers = SIGNED_IN
        .map(|who| format!("(A;;{TALK:#x};;;{who})"))
        .concat();
    format!("O:{owner}D:P(A;;GA;;;SY){talkers}")
}

fn create_with(name: &str, first: bool, access: &str) -> io::Result<NamedPipeServer> {
    let descriptor = Descriptor::parse(access)?;
    let mut attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0.0,
        bInheritHandle: false.into(),
    };
    let mut options = ServerOptions::new();
    options
        .first_pipe_instance(first)
        .reject_remote_clients(true)
        .pipe_mode(PipeMode::Byte);
    // SAFETY: `attributes` is a whole SECURITY_ATTRIBUTES whose descriptor lives until this returns; the pipe copies
    // what it needs when it is made.
    unsafe {
        options.create_with_security_attributes_raw(name, (&raw mut attributes).cast::<c_void>())
    }
}

/// Whether the pipe a terminal opened was made by who `should` serve it. Its owner says so, whom nobody can make an
/// object for but themselves: this user, or the system. The administrators could be the system anyway.
pub(crate) fn made_by_burrow(pipe: &File, should: ServedBy) -> io::Result<bool> {
    let mut owner = PSID::default();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the handle is the open pipe; `owner` points into `descriptor`, which is freed by `Descriptor` below.
    let read = unsafe {
        GetSecurityInfo(
            HANDLE(pipe.as_raw_handle()),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&raw mut owner),
            None,
            None,
            None,
            Some(&raw mut descriptor),
        )
    };
    let descriptor = Descriptor(descriptor);
    read.ok().map_err(|error| os(&error))?;
    let burrow = match should {
        ServedBy::ThisUser => {
            let user = ThisUser::read()?;
            // SAFETY: both are valid SIDs: `owner` inside `descriptor`, the user's inside `user`.
            unsafe { EqualSid(owner, user.sid()) }.is_ok()
        }
        // SAFETY: `owner` is a valid SID inside `descriptor`.
        ServedBy::TheSystem => unsafe {
            IsWellKnownSid(owner, WinLocalSystemSid).as_bool()
                || IsWellKnownSid(owner, WinBuiltinAdministratorsSid).as_bool()
        },
    };
    drop(descriptor);
    Ok(burrow)
}

/// The `TOKEN_USER` of this process, in a buffer of the size Windows asked for.
struct ThisUser(Vec<u64>);

impl ThisUser {
    fn read() -> io::Result<Self> {
        let mut token = HANDLE::default();
        // SAFETY: the pseudo handle of this process needs no closing; `token` is closed below.
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) }
            .map_err(|error| os(&error))?;
        let token = Owned(token);
        let mut size = 0_u32;
        // SAFETY: a first call with no buffer only says the size; it fails with ERROR_INSUFFICIENT_BUFFER.
        let _ = unsafe { GetTokenInformation(token.0, TokenUser, None, 0, &raw mut size) };
        // u64s, so the buffer is aligned for TOKEN_USER.
        let mut buffer = vec![0_u64; (size as usize).div_ceil(size_of::<u64>())];
        // SAFETY: `buffer` holds `size` bytes.
        unsafe {
            GetTokenInformation(
                token.0,
                TokenUser,
                Some(buffer.as_mut_ptr().cast::<c_void>()),
                size,
                &raw mut size,
            )
        }
        .map_err(|error| os(&error))?;
        Ok(Self(buffer))
    }

    fn sid(&self) -> PSID {
        // SAFETY: the buffer holds a TOKEN_USER, aligned, as GetTokenInformation wrote it.
        unsafe { (*self.0.as_ptr().cast::<TOKEN_USER>()).User.Sid }
    }

    fn sid_string(&self) -> io::Result<String> {
        let mut text = PWSTR::null();
        // SAFETY: the SID is valid while `self` lives; `text` is freed below.
        unsafe { ConvertSidToStringSidW(self.sid(), &raw mut text) }.map_err(|error| os(&error))?;
        // SAFETY: Windows wrote a terminated string at `text`.
        let sid = unsafe { text.to_string() };
        // SAFETY: `text` was allocated by LocalAlloc in ConvertSidToStringSidW.
        let _ = unsafe { LocalFree(Some(HLOCAL(text.0.cast::<c_void>()))) };
        sid.map_err(|_| io::Error::other("the user's SID is not text"))
    }
}

/// A Windows error as the I/O error it is: a Win32 code where it has one.
fn os(error: &windows::core::Error) -> io::Error {
    let code = error.code().0 as u32;
    if code & 0xFFFF_0000 == 0x8007_0000 {
        io::Error::from_raw_os_error(i32::from((code & 0xFFFF) as u16))
    } else {
        io::Error::other(format!("Windows error {code:#010x}"))
    }
}

/// A security descriptor Windows allocated, freed when dropped.
struct Descriptor(PSECURITY_DESCRIPTOR);

impl Descriptor {
    fn parse(sddl: &str) -> io::Result<Self> {
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: `sddl` lives through the call; the descriptor is freed by `Drop`.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &HSTRING::from(sddl),
                SDDL_REVISION_1,
                &raw mut descriptor,
                None,
            )
        }
        .map_err(|error| os(&error))?;
        Ok(Self(descriptor))
    }
}

impl Drop for Descriptor {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            // SAFETY: the descriptor was allocated by LocalAlloc and is freed once.
            let _ = unsafe { LocalFree(Some(HLOCAL(self.0.0))) };
        }
    }
}

/// A handle closed when dropped.
struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by this module and is closed once.
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;

    use tokio::runtime::Runtime;

    use super::*;

    /// The system's pipe, but of this user, as only the system can make one of its own.
    fn as_the_systems(name: &str, first: bool) -> io::Result<NamedPipeServer> {
        let user = ThisUser::read()?.sid_string()?;
        create_with(name, first, &system_access(&user))
    }

    fn name_for(test: &str) -> String {
        format!(r"\\.\pipe\burrow-test-{test}-{}", std::process::id())
    }

    #[test]
    fn someone_signed_in_may_talk_on_the_systems_pipe_and_not_serve_on_it() {
        let runtime = Runtime::new().expect("a runtime");
        let _on_runtime = runtime.enter();
        let name = name_for("talk");
        let _pipe = as_the_systems(&name, true).expect("the first instance is made");

        let talks = OpenOptions::new().access_mode(TALK).open(&name);
        let serves = as_the_systems(&name, false);

        assert!(talks.is_ok(), "{talks:?}");
        assert_eq!(
            serves.err().and_then(|error| error.raw_os_error()),
            Some(5),
            "another instance is for the system alone"
        );
    }

    #[test]
    fn a_pipe_of_someone_else_is_not_taken_for_the_systems() {
        let runtime = Runtime::new().expect("a runtime");
        let _on_runtime = runtime.enter();
        let name = name_for("owner");
        let _pipe = as_the_systems(&name, true).expect("the first instance is made");

        let opened = OpenOptions::new()
            .access_mode(TALK)
            .open(&name)
            .expect("it lets this user in");

        assert!(!made_by_burrow(&opened, ServedBy::TheSystem).expect("its owner is read"));
        assert!(made_by_burrow(&opened, ServedBy::ThisUser).expect("its owner is read"));
    }

    #[test]
    fn windows_reads_the_systems_access_list() {
        assert!(Descriptor::parse(&system_access("SY")).is_ok());
    }
}
