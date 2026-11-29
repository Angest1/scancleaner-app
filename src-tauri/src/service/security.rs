//! Windows identity and access-list helpers used on both sides of the privilege boundary.

use std::ffi::c_void;
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
    GetNamedSecurityInfoW, GetSecurityInfo, SDDL_REVISION_1, SE_FILE_OBJECT, SE_KERNEL_OBJECT,
};
use windows::Win32::Security::{
    AclSizeInformation, GetAce, GetAclInformation, GetTokenInformation, TokenUser,
    ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, ACL_SIZE_INFORMATION, DACL_SECURITY_INFORMATION,
    OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, TOKEN_QUERY,
    TOKEN_USER,
};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

pub const SID_LOCAL_SYSTEM: &str = "S-1-5-18";
const SID_ADMINISTRATORS: &str = "S-1-5-32-544";
const SID_TRUSTED_INSTALLER: &str =
    "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464";
const SID_CREATOR_OWNER: &str = "S-1-3-0";

/// Rights that let a principal change the content, children or protection of a file or folder:
/// write/append data, delete child, write attributes, delete, write DAC/owner, generic write/all.
const MODIFY_RIGHTS: u32 = 0x0000_0002
    | 0x0000_0004
    | 0x0000_0010
    | 0x0000_0040
    | 0x0000_0100
    | 0x0001_0000
    | 0x0004_0000
    | 0x0008_0000
    | 0x1000_0000
    | 0x4000_0000;

const ACCESS_ALLOWED_ACE_KIND: u8 = 0;
const ACCESS_DENIED_ACE_KIND: u8 = 1;
const INHERIT_ONLY_FLAG: u8 = 0x08;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_path(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Owned kernel handle, closed on drop.
pub struct OwnedHandle(pub HANDLE);

// SAFETY: kernel handles are process-wide identifiers, usable from any thread.
unsafe impl Send for OwnedHandle {}
unsafe impl Sync for OwnedHandle {}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// Self-relative security descriptor allocated by the system.
pub struct SecurityDescriptor(PSECURITY_DESCRIPTOR);

impl SecurityDescriptor {
    pub fn from_sddl(sddl: &str) -> Result<Self, String> {
        let sddl_w = wide(sddl);
        let mut sd = PSECURITY_DESCRIPTOR::default();
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(sddl_w.as_ptr()),
                SDDL_REVISION_1,
                &mut sd,
                None,
            )
        }
        .map_err(|e| format!("SDDL inválido: {e}"))?;
        Ok(Self(sd))
    }

    /// Attributes for a non-inheritable object. Borrow: must not outlive `self`.
    pub fn attributes(&self) -> SECURITY_ATTRIBUTES {
        SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.0 .0,
            bInheritHandle: false.into(),
        }
    }
}

impl Drop for SecurityDescriptor {
    fn drop(&mut self) {
        if !self.0 .0.is_null() {
            unsafe {
                let _ = LocalFree(HLOCAL(self.0 .0));
            }
        }
    }
}

fn sid_to_string(sid: PSID) -> Result<String, String> {
    let mut text = PWSTR::null();
    unsafe {
        ConvertSidToStringSidW(sid, &mut text)
            .map_err(|e| format!("ConvertSidToStringSidW falló: {e}"))?;
        let out = text.to_string().map_err(|e| e.to_string());
        let _ = LocalFree(HLOCAL(text.0.cast()));
        out
    }
}

/// SID of the user a token belongs to.
pub fn token_user_sid(token: HANDLE) -> Result<String, String> {
    unsafe {
        let mut needed = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut needed);
        if needed == 0 {
            return Err("No se pudo obtener tamaño de TokenUser.".to_string());
        }
        // u64 storage keeps TOKEN_USER correctly aligned.
        let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
        GetTokenInformation(
            token,
            TokenUser,
            Some(buf.as_mut_ptr().cast::<c_void>()),
            needed,
            &mut needed,
        )
        .map_err(|e| format!("GetTokenInformation(TokenUser) falló: {e}"))?;
        sid_to_string((*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid)
    }
}

/// Returns the current user's Windows SID string (e.g. `S-1-5-21-...`).
pub fn current_user_sid_string() -> Result<String, String> {
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }
        .map_err(|e| format!("OpenProcessToken falló: {e}"))?;
    let token = OwnedHandle(token);
    token_user_sid(token.0)
}

/// Owner SID of a kernel object (a connected pipe). Requires `READ_CONTROL` on the handle.
pub fn kernel_object_owner_sid(handle: HANDLE) -> Result<String, String> {
    let mut owner = PSID::default();
    let mut sd = PSECURITY_DESCRIPTOR::default();
    unsafe {
        GetSecurityInfo(
            handle,
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&mut owner),
            None,
            None,
            None,
            Some(&mut sd),
        )
    }
    .ok()
    .map_err(|e| format!("GetSecurityInfo falló: {e}"))?;
    let _sd = SecurityDescriptor(sd);
    sid_to_string(owner)
}

fn is_trusted_writer(sid: &str) -> bool {
    [SID_LOCAL_SYSTEM, SID_ADMINISTRATORS, SID_TRUSTED_INSTALLER].contains(&sid)
}

/// One allow entry of an access list.
struct AllowEntry {
    sid: String,
    mask: u32,
    flags: u8,
}

/// Owner and grants that leave only SYSTEM, Administrators and TrustedInstaller able to modify.
fn only_admins_can_modify(owner: &str, entries: &[AllowEntry]) -> bool {
    is_trusted_writer(owner)
        && entries.iter().all(|e| {
            let creator_template = e.sid == SID_CREATOR_OWNER && e.flags & INHERIT_ONLY_FLAG != 0;
            e.mask & MODIFY_RIGHTS == 0 || is_trusted_writer(&e.sid) || creator_template
        })
}

/// Fails unless `path` is a real file or folder (no reparse point) owned by SYSTEM,
/// Administrators or TrustedInstaller, and nobody else is granted modify rights.
pub fn verify_admin_only(path: &Path) -> Result<(), String> {
    let shown = path.display();
    let meta = std::fs::symlink_metadata(path).map_err(|e| format!("{shown}: {e}"))?;
    if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(format!("{shown} es un punto de reanálisis."));
    }

    let path_w = wide_path(path);
    let mut owner = PSID::default();
    let mut dacl: *mut ACL = std::ptr::null_mut();
    let mut sd = PSECURITY_DESCRIPTOR::default();
    unsafe {
        GetNamedSecurityInfoW(
            PCWSTR(path_w.as_ptr()),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            Some(&mut owner),
            None,
            Some(&mut dacl),
            None,
            &mut sd,
        )
    }
    .ok()
    .map_err(|e| format!("No se pudieron leer los permisos de {shown}: {e}"))?;
    let _sd = SecurityDescriptor(sd);

    let owner = sid_to_string(owner)?;
    if dacl.is_null() {
        return Err(format!("{shown} no tiene lista de acceso."));
    }

    let mut info = ACL_SIZE_INFORMATION::default();
    unsafe {
        GetAclInformation(
            dacl,
            (&mut info as *mut ACL_SIZE_INFORMATION).cast(),
            std::mem::size_of::<ACL_SIZE_INFORMATION>() as u32,
            AclSizeInformation,
        )
    }
    .map_err(|e| format!("GetAclInformation falló: {e}"))?;

    let mut entries = Vec::new();
    for i in 0..info.AceCount {
        let mut raw: *mut c_void = std::ptr::null_mut();
        unsafe { GetAce(dacl, i, &mut raw) }.map_err(|e| format!("GetAce falló: {e}"))?;
        let header = unsafe { &*raw.cast::<ACE_HEADER>() };
        match header.AceType {
            ACCESS_DENIED_ACE_KIND => continue,
            ACCESS_ALLOWED_ACE_KIND => {}
            other => return Err(format!("{shown}: tipo de permiso no admitido ({other}).")),
        }
        let ace = unsafe { &*raw.cast::<ACCESS_ALLOWED_ACE>() };
        let sid = sid_to_string(PSID(
            (&ace.SidStart as *const u32).cast_mut().cast::<c_void>(),
        ))?;
        entries.push(AllowEntry {
            sid,
            mask: ace.Mask,
            flags: header.AceFlags,
        });
    }
    if only_admins_can_modify(&owner, &entries) {
        Ok(())
    } else {
        Err(format!(
            "{shown}: usuarios no administradores pueden modificarlo."
        ))
    }
}

/// Creates a directory with an explicit security descriptor. Returns `false` if it existed.
pub fn create_dir_with_sddl(path: &Path, sddl: &str) -> Result<bool, String> {
    use windows::Win32::Foundation::ERROR_ALREADY_EXISTS;
    use windows::Win32::Storage::FileSystem::CreateDirectoryW;

    let sd = SecurityDescriptor::from_sddl(sddl)?;
    let sa = sd.attributes();
    let path_w = wide_path(path);
    match unsafe { CreateDirectoryW(PCWSTR(path_w.as_ptr()), Some(&sa)) } {
        Ok(()) => Ok(true),
        Err(e) if e.code() == ERROR_ALREADY_EXISTS.to_hresult() => Ok(false),
        Err(e) => Err(format!("No se pudo crear {}: {e}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admin_only_check_accepts_program_files_and_rejects_user_writable_folders() {
        let program_files = std::env::var("ProgramFiles").unwrap();
        verify_admin_only(Path::new(&program_files)).unwrap();

        let program_data = std::env::var("ProgramData").unwrap();
        assert!(verify_admin_only(Path::new(&program_data)).is_err());

        let mine = tempfile::tempdir().unwrap();
        assert!(verify_admin_only(mine.path()).is_err());
        assert!(verify_admin_only(&mine.path().join("missing")).is_err());
    }

    #[test]
    fn owner_and_every_grant_are_checked_on_their_own() {
        let entry = |sid: &str, mask: u32, flags: u8| AllowEntry {
            sid: sid.to_string(),
            mask,
            flags,
        };
        const USERS: &str = "S-1-5-32-545";
        const FULL: u32 = 0x001f_01ff;
        const READ_EXECUTE: u32 = 0x0012_00a9;
        let good = || {
            vec![
                entry(SID_LOCAL_SYSTEM, FULL, 0),
                entry(SID_ADMINISTRATORS, FULL, 0),
                entry(USERS, READ_EXECUTE, 0),
            ]
        };
        assert!(only_admins_can_modify(SID_ADMINISTRATORS, &good()));
        assert!(!only_admins_can_modify(USERS, &good()));

        // Add file, add folder, delete, change permissions, take ownership, generic write/all.
        for right in [
            0x2,
            0x4,
            0x1_0000,
            0x4_0000,
            0x8_0000,
            0x4000_0000,
            0x1000_0000,
        ] {
            let mut weak = good();
            weak.push(entry(USERS, right, 0));
            assert!(
                !only_admins_can_modify(SID_ADMINISTRATORS, &weak),
                "{right:#x}"
            );
        }

        let mut template = good();
        template.push(entry(SID_CREATOR_OWNER, FULL, INHERIT_ONLY_FLAG));
        assert!(only_admins_can_modify(SID_ADMINISTRATORS, &template));
        template.push(entry(SID_CREATOR_OWNER, FULL, 0));
        assert!(!only_admins_can_modify(SID_ADMINISTRATORS, &template));
    }

    #[test]
    fn creating_a_folder_reports_whether_it_existed() {
        let base = tempfile::tempdir().unwrap();
        let dir = base.path().join("svc");
        let sddl = "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;BU)";
        assert!(create_dir_with_sddl(&dir, sddl).unwrap());
        assert!(!create_dir_with_sddl(&dir, sddl).unwrap());
        assert!(verify_admin_only(&dir).is_err());
    }
}
