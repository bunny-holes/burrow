//! On Windows the identity key and the desk are this computer's, not one user's: Burrow's core runs as SYSTEM for
//! whoever is at the screen, the sign-in screen included, and must be the same computer to the desk whoever signs in.
//! They are kept under `ProgramData`, in a folder only SYSTEM and the administrators may open.

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::{env, fs};

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetNamedSecurityInfoW, SDDL_REVISION_1,
    SE_FILE_OBJECT, SetNamedSecurityInfoW,
};
use windows::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, GetSecurityDescriptorDacl, IsWellKnownSid,
    OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SECURITY_ATTRIBUTES, WinBuiltinAdministratorsSid, WinLocalSystemSid,
};
use windows::Win32::Storage::FileSystem::{CreateDirectoryW, FILE_ATTRIBUTE_REPARSE_POINT};
use windows::core::{BOOL, PCWSTR};

use crate::FileStore;

/// The folder under `ProgramData`: the app's id. Burrow 1.x kept its files in `ProgramData\Burrow`, open to every user,
/// so that name is not used.
const FOLDER: &str = "io.github.bunny-holes.burrow";

/// SYSTEM and the administrators may do anything, and what is made inside inherits that. Nothing comes from
/// `ProgramData`, where every user may add files.
const ACCESS: &str = "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)";

impl FileStore {
    /// The store of this computer: `%ProgramData%\io.github.bunny-holes.burrow`, which only SYSTEM and the
    /// administrators may open. Made now, or secured again when it is there; refused when someone else owns it, since
    /// they could read what goes in.
    pub fn for_this_computer() -> io::Result<Self> {
        let program_data =
            env::var_os("ProgramData").ok_or_else(|| io::Error::other("ProgramData is not set"))?;
        let folder = PathBuf::from(program_data).join(FOLDER);
        make_computer_folder(&folder)?;
        Ok(Self::at(folder))
    }
}

fn make_computer_folder(folder: &Path) -> io::Result<()> {
    let access = Descriptor::from_sddl(ACCESS)?;
    let path = wide(folder);
    let attributes = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
        lpSecurityDescriptor: access.0.0,
        bInheritHandle: false.into(),
    };
    // Made with its access list, so nobody can put a file in between making it and securing it.
    // SAFETY: path ends with a nul; attributes holds a descriptor that `access` keeps alive for the call.
    match unsafe { CreateDirectoryW(PCWSTR(path.as_ptr()), Some(&raw const attributes)) } {
        Ok(()) => return Ok(()),
        // windows-core keeps the HRESULT, so an io::Error made from it never has the kind AlreadyExists.
        Err(error) if error.code() == ERROR_ALREADY_EXISTS.to_hresult() => {}
        Err(error) => return Err(error.into()),
    }
    // A link would lead the access list, and the key, to wherever it points.
    if fs::symlink_metadata(folder)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(refused(folder, "is a link"));
    }
    if !owned_by_the_system(&path)? {
        return Err(refused(
            folder,
            "belongs to someone other than SYSTEM and the administrators",
        ));
    }
    secure(&path, &access)
}

fn refused(folder: &Path, why: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!(
            "{} {why}: an administrator should remove it",
            folder.display()
        ),
    )
}

/// Whether the folder's owner is SYSTEM or the administrators. Its owner may change its access list whatever it says.
fn owned_by_the_system(path: &[u16]) -> io::Result<bool> {
    let mut owner = PSID::default();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: path ends with a nul; owner and descriptor are written, and the descriptor holds the owner until it is
    // freed below.
    unsafe {
        GetNamedSecurityInfoW(
            PCWSTR(path.as_ptr()),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&raw mut owner),
            None,
            None,
            None,
            &raw mut descriptor,
        )
    }
    .ok()?;
    // SAFETY: owner points into the descriptor, which lives until it is freed below.
    let system = unsafe {
        IsWellKnownSid(owner, WinLocalSystemSid).as_bool()
            || IsWellKnownSid(owner, WinBuiltinAdministratorsSid).as_bool()
    };
    // SAFETY: the descriptor GetNamedSecurityInfoW allocated, freed once.
    unsafe { LocalFree(Some(HLOCAL(descriptor.0))) };
    Ok(system)
}

/// Gives the folder `access` as its whole access list, inherited by what is inside.
fn secure(path: &[u16], access: &Descriptor) -> io::Result<()> {
    let mut present = BOOL::default();
    let mut defaulted = BOOL::default();
    let mut list: *mut ACL = std::ptr::null_mut();
    // SAFETY: the descriptor is valid while `access` lives; the three are written.
    unsafe {
        GetSecurityDescriptorDacl(
            access.0,
            &raw mut present,
            &raw mut list,
            &raw mut defaulted,
        )
    }?;
    // SAFETY: path ends with a nul; list points into the descriptor `access` keeps alive for the call.
    unsafe {
        SetNamedSecurityInfoW(
            PCWSTR(path.as_ptr()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(list.cast_const()),
            None,
        )
    }
    .ok()?;
    Ok(())
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

/// A security descriptor made from its SDDL, freed when dropped.
struct Descriptor(PSECURITY_DESCRIPTOR);

impl Descriptor {
    fn from_sddl(sddl: &str) -> io::Result<Self> {
        let wide: Vec<u16> = sddl.encode_utf16().chain([0]).collect();
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: wide ends with a nul; descriptor is written.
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The service makes the folder and its core opens it a moment later: a folder already there is kept, or refused
    /// for its owner when the test does not run as an administrator, and never fails to be made.
    #[test]
    fn a_folder_already_there_is_kept() {
        let folder = env::temp_dir().join(format!("burrow-this-computer-{}", std::process::id()));
        make_computer_folder(&folder).expect("the folder is made");
        let again = make_computer_folder(&folder);
        fs::remove_dir(&folder).ok();
        match again {
            Ok(()) => {}
            Err(error) => assert_eq!(error.kind(), io::ErrorKind::PermissionDenied, "{error}"),
        }
    }
}
