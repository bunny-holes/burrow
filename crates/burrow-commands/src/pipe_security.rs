//! The Windows security of the pipe: only this user may open it and this user owns it, so a terminal can check that
//! the pipe it opened is this user's Burrow and not one another user made first under the same name.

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
    EqualSid, GetTokenInformation, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{HSTRING, PWSTR};

/// A pipe instance for `name` that this user owns and alone may open, refusing remote clients. The first instance
/// fails when the name is taken, by an earlier Burrow of this user or by anything else.
pub(crate) fn create_pipe(name: &str, first: bool) -> io::Result<NamedPipeServer> {
    let user = ThisUser::read()?;
    let sid = user.sid_string()?;
    let descriptor = Descriptor::parse(&format!("O:{sid}D:P(A;;GA;;;{sid})"))?;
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

/// Whether the pipe a terminal opened is owned by the user this terminal runs as.
pub(crate) fn made_by_this_user(pipe: &File) -> io::Result<bool> {
    let user = ThisUser::read()?;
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
    // SAFETY: both are valid SIDs: `owner` inside `descriptor`, the user's inside `user`.
    let same = unsafe { EqualSid(owner, user.sid()) }.is_ok();
    drop(descriptor);
    Ok(same)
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
