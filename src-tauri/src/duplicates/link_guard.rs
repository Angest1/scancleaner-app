//! Two names of one file share one owner, one access list and one set of streams. A copy is only
//! replaced by a link to another one when they already agree on those, or the replaced name would
//! silently get other permissions or lose (or gain) the mark of a downloaded file.

use std::path::Path;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW, GetNamedSecurityInfoW, SDDL_REVISION_1,
    SE_FILE_OBJECT,
};
use windows::Win32::Security::{
    DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR,
};

use super::files::long;

const OTHER_SECURITY: &str = "[[errors.duplicates.otherSecurity]]";
const OTHER_ZONE: &str = "[[errors.duplicates.otherZone]]";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Owner and access list of `path` as SDDL text, read without opening its data.
fn security_of(path: &Path) -> Result<String, String> {
    let name = wide(&long(path).to_string_lossy());
    let info = OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION;
    let mut sd = PSECURITY_DESCRIPTOR::default();
    // SAFETY: a NUL-terminated name; the descriptor is freed below with `LocalFree`.
    let err = unsafe {
        GetNamedSecurityInfoW(
            PCWSTR(name.as_ptr()),
            SE_FILE_OBJECT,
            info,
            None,
            None,
            None,
            None,
            &mut sd,
        )
    };
    if err.is_err() {
        return Err(OTHER_SECURITY.to_string());
    }
    let mut text = PWSTR::null();
    // SAFETY: `sd` comes from the call above; `text` is freed with `LocalFree`.
    let res = unsafe {
        let res = ConvertSecurityDescriptorToStringSecurityDescriptorW(
            sd,
            SDDL_REVISION_1,
            info,
            &mut text,
            None,
        );
        let out = res.ok().and_then(|()| text.to_string().ok());
        if !text.is_null() {
            let _ = LocalFree(HLOCAL(text.0.cast()));
        }
        let _ = LocalFree(HLOCAL(sd.0));
        out
    };
    res.ok_or_else(|| OTHER_SECURITY.to_string())
}

/// The `Zone.Identifier` stream of `path`, if it has one.
fn zone_of(path: &Path) -> Result<Option<Vec<u8>>, String> {
    let stream = format!("{}:Zone.Identifier", long(path).to_string_lossy());
    match std::fs::read(stream) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(OTHER_ZONE.to_string()),
    }
}

/// `Ok` when `copy` and `keep` have the same owner, the same access list and the same
/// `Zone.Identifier` (or neither has one). Anything that cannot be read is a refusal.
pub fn same_guard(copy: &Path, keep: &Path) -> Result<(), String> {
    if security_of(copy)? != security_of(keep)? {
        return Err(OTHER_SECURITY.to_string());
    }
    if zone_of(copy)? != zone_of(keep)? {
        return Err(OTHER_ZONE.to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn icacls(path: &Path, args: &[&str]) {
        let ok = std::process::Command::new("icacls")
            .arg(path)
            .args(args)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "icacls {args:?}");
    }

    #[test]
    fn files_made_alike_agree_and_a_different_access_list_or_mark_does_not() {
        let dir = tempfile::TempDir::new().unwrap();
        let (a, b) = (dir.path().join("a.bin"), dir.path().join("b.bin"));
        fs::write(&a, b"same").unwrap();
        fs::write(&b, b"same").unwrap();
        assert_eq!(same_guard(&b, &a), Ok(()));

        fs::write(
            format!("{}:Zone.Identifier", b.display()),
            b"[ZoneTransfer]\r\nZoneId=3\r\n",
        )
        .unwrap();
        assert_eq!(same_guard(&b, &a), Err(OTHER_ZONE.to_string()));
        fs::write(
            format!("{}:Zone.Identifier", a.display()),
            b"[ZoneTransfer]\r\nZoneId=3\r\n",
        )
        .unwrap();
        assert_eq!(same_guard(&b, &a), Ok(()));

        // Everyone may read `b`: one more entry in its list.
        icacls(&b, &["/grant", "*S-1-1-0:(R)"]);
        assert_eq!(same_guard(&b, &a), Err(OTHER_SECURITY.to_string()));
    }
}
