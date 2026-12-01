//! Space used and limit of the shadow copies per volume (`Win32_ShadowStorage`). Read only, and
//! only as administrator: without it nothing is asked and nothing is shown.

use serde::{Deserialize, Serialize};
use windows::core::{IUnknown, Param, BSTR, PCWSTR, VARIANT};
use windows::Win32::Storage::FileSystem::GetVolumeNameForVolumeMountPointW;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY,
    WBEM_FLAG_RETURN_IMMEDIATELY,
};

use super::ReadStatus;

const RPC_C_AUTHN_WINNT: u32 = 10;
const RPC_C_AUTHZ_NONE: u32 = 0;
const TIMEOUT_MS: i32 = 5_000;
const ROWS_MAX: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShadowStorageEntry {
    /// `C:\`, or `None` when the volume has no drive letter.
    pub drive: Option<String>,
    pub used_bytes: u64,
    pub allocated_bytes: u64,
    /// `None`: the maximum is not limited.
    pub max_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShadowStorageStatus {
    pub status: ReadStatus,
    pub entries: Vec<ShadowStorageEntry>,
}

struct Row {
    volume: String,
    used: String,
    allocated: String,
    max: String,
}

/// A `uint64` of WMI comes as text. The unlimited maximum is `0xFFFF...` or `-1`: `None`.
pub fn parse_max(raw: &str) -> Result<Option<u64>, ()> {
    let raw = raw.trim();
    if raw == "-1" {
        return Ok(None);
    }
    match raw.parse::<u64>() {
        Ok(u64::MAX) => Ok(None),
        Ok(v) => Ok(Some(v)),
        Err(_) => Err(()),
    }
}

/// The `{guid}` of a volume path (`\\?\Volume{guid}\` or a WMI reference to it), in lowercase.
pub fn volume_guid(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let start = lower.find("volume{")? + "volume".len();
    let end = lower[start..].find('}')? + start;
    Some(lower[start..=end].to_string())
}

fn drive_guids() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for letter in 'A'..='Z' {
        let root = format!(r"{letter}:\");
        let wide: Vec<u16> = root.encode_utf16().chain(Some(0)).collect();
        let mut buf = [0u16; 64];
        if unsafe { GetVolumeNameForVolumeMountPointW(PCWSTR(wide.as_ptr()), &mut buf) }.is_ok() {
            let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            if let Some(guid) = volume_guid(&String::from_utf16_lossy(&buf[..len])) {
                out.push((guid, root));
            }
        }
    }
    out
}

fn to_entries(rows: Vec<Row>, drives: &[(String, String)]) -> Result<Vec<ShadowStorageEntry>, ()> {
    rows.into_iter()
        .map(|r| {
            let drive = volume_guid(&r.volume)
                .and_then(|g| drives.iter().find(|(d, _)| *d == g))
                .map(|(_, root)| root.clone());
            Ok(ShadowStorageEntry {
                drive,
                used_bytes: r.used.trim().parse().map_err(|_| ())?,
                allocated_bytes: r.allocated.trim().parse().map_err(|_| ())?,
                max_bytes: parse_max(&r.max)?,
            })
        })
        .collect()
}

/// Without administrator it does not ask: Windows answers with an error or with nothing, and
/// nothing is not the same as "there are no shadow copies".
pub fn read(elevated: bool) -> ShadowStorageStatus {
    let none = |status| ShadowStorageStatus {
        status,
        entries: Vec::new(),
    };
    if !elevated {
        return none(ReadStatus::NeedsAdmin);
    }
    let rows = std::thread::spawn(|| unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
        let rows = query_rows();
        CoUninitialize();
        rows
    })
    .join()
    .ok()
    .flatten();
    match rows.and_then(|r| to_entries(r, &drive_guids()).ok()) {
        Some(entries) => ShadowStorageStatus {
            status: ReadStatus::Ok,
            entries,
        },
        None => none(ReadStatus::Unavailable),
    }
}

unsafe fn query_rows() -> Option<Vec<Row>> {
    let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
    let services: IWbemServices = locator
        .ConnectServer(
            &BSTR::from(r"ROOT\CIMV2"),
            &BSTR::new(),
            &BSTR::new(),
            &BSTR::new(),
            0,
            &BSTR::new(),
            None,
        )
        .ok()?;
    impersonate(&services).ok()?;
    let rows = services
        .ExecQuery(
            &BSTR::from("WQL"),
            &BSTR::from(
                "SELECT Volume, UsedSpace, AllocatedSpace, MaxSpace FROM Win32_ShadowStorage",
            ),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )
        .ok()?;
    impersonate(&rows).ok()?;
    let mut out = Vec::new();
    while out.len() < ROWS_MAX {
        let mut row = [None];
        let mut returned = 0u32;
        rows.Next(TIMEOUT_MS, &mut row, &mut returned).ok().ok()?;
        let Some(object) = row[0].take().filter(|_| returned == 1) else {
            break;
        };
        out.push(Row {
            volume: property(&object, "Volume")?,
            used: property(&object, "UsedSpace")?,
            allocated: property(&object, "AllocatedSpace")?,
            max: property(&object, "MaxSpace")?,
        });
    }
    Some(out)
}

unsafe fn property(object: &IWbemClassObject, name: &str) -> Option<String> {
    let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let mut value = VARIANT::default();
    object
        .Get(PCWSTR(wide.as_ptr()), 0, &mut value, None, None)
        .ok()?;
    BSTR::try_from(&value).ok().map(|b| b.to_string())
}

unsafe fn impersonate(proxy: impl Param<IUnknown>) -> windows::core::Result<()> {
    CoSetProxyBlanket(
        proxy,
        RPC_C_AUTHN_WINNT,
        RPC_C_AUTHZ_NONE,
        PCWSTR::null(),
        RPC_C_AUTHN_LEVEL_CALL,
        RPC_C_IMP_LEVEL_IMPERSONATE,
        None,
        EOAC_NONE,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_admin_it_asks_for_permissions_and_shows_no_data() {
        let s = read(false);
        assert_eq!(s.status, ReadStatus::NeedsAdmin);
        assert!(s.entries.is_empty());
    }

    #[test]
    fn the_unlimited_maximum_is_none_and_garbage_is_an_error() {
        assert_eq!(parse_max("18446744073709551615"), Ok(None));
        assert_eq!(parse_max("-1"), Ok(None));
        assert_eq!(parse_max(" 1073741824 "), Ok(Some(1_073_741_824)));
        assert_eq!(parse_max("unlimited"), Err(()));
    }

    #[test]
    fn a_wmi_reference_matches_the_volume_of_a_drive() {
        let reference = r#"\\PC\ROOT\CIMV2:Win32_Volume.DeviceID="\\\\?\\Volume{ABCD-1}\\""#;
        assert_eq!(volume_guid(reference).as_deref(), Some("{abcd-1}"));
        assert_eq!(
            volume_guid(r"\\?\Volume{abcd-1}\").as_deref(),
            Some("{abcd-1}")
        );
        let drives = vec![("{abcd-1}".to_string(), r"D:\".to_string())];
        let rows = vec![
            Row {
                volume: reference.into(),
                used: "10".into(),
                allocated: "20".into(),
                max: "-1".into(),
            },
            Row {
                volume: r"\\?\Volume{other}\".into(),
                used: "1".into(),
                allocated: "2".into(),
                max: "3".into(),
            },
        ];
        let entries = to_entries(rows, &drives).unwrap();
        assert_eq!(entries[0].drive.as_deref(), Some(r"D:\"));
        assert_eq!(entries[0].max_bytes, None);
        assert_eq!(entries[1].drive, None);
        assert_eq!(entries[1].max_bytes, Some(3));
    }

    #[test]
    fn a_row_that_does_not_parse_makes_the_reading_unavailable_not_zero() {
        let rows = vec![Row {
            volume: String::new(),
            used: "x".into(),
            allocated: "2".into(),
            max: "3".into(),
        }];
        assert!(to_entries(rows, &[]).is_err());
    }
}
