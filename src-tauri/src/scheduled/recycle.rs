//! Recycle Bin items with their deletion date, read and removed only through the Shell API.
//! `$Recycle.Bin` itself stays protected: no path inside it is ever deleted directly.

use std::path::{Path, PathBuf};
use windows::core::{GUID, PCWSTR, PWSTR};
use windows::Win32::Storage::EnhancedStorage::PKEY_Size;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_RecycleBinFolder, FileOperation, IEnumShellItems, IFileOperation,
    IShellItem, IShellItem2, SHCreateItemInKnownFolder, FOF_NOCONFIRMATION, FOF_NOERRORUI,
    FOF_SILENT, KF_FLAG_DEFAULT, SIGDN, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
};

use crate::scanner::fallback_walk::filetime_to_unix_secs;

/// Property set of the Recycle Bin folder (`PSGUID_DISPLACED`).
const PSGUID_DISPLACED: GUID = GUID::from_u128(0x9b174b33_40ff_11d2_a27e_00c04fc30871);
const PKEY_DELETED_FROM: PROPERTYKEY = PROPERTYKEY {
    fmtid: PSGUID_DISPLACED,
    pid: 2,
};
const PKEY_DATE_DELETED: PROPERTYKEY = PROPERTYKEY {
    fmtid: PSGUID_DISPLACED,
    pid: 3,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecycleEntry {
    /// Identity inside the bin (`…\$Recycle.Bin\<SID>\$R…`), never deleted as a path.
    pub id: String,
    pub original_path: PathBuf,
    pub bytes: u64,
    pub deleted_ts: i64,
}

pub trait RecycleBin: Send + Sync {
    fn list(&self) -> Result<Vec<RecycleEntry>, String>;
    /// Permanently removes one item that is still in the bin with the same deletion date.
    fn remove(&self, entry: &RecycleEntry) -> Result<(), String>;
}

pub struct ShellRecycleBin;

impl RecycleBin for ShellRecycleBin {
    fn list(&self) -> Result<Vec<RecycleEntry>, String> {
        on_sta(|| Ok(enumerate()?.into_iter().map(|(_, e)| e).collect()))
    }

    fn remove(&self, entry: &RecycleEntry) -> Result<(), String> {
        let wanted = entry.clone();
        on_sta(move || {
            let (item, _) = enumerate()?
                .into_iter()
                .find(|(_, e)| *e == wanted)
                .ok_or("El elemento ya no está en la Papelera.")?;
            delete_item(&item).map_err(|e| e.message())?;
            if enumerate()?.iter().any(|(_, e)| e.id == wanted.id) {
                return Err("El elemento sigue en la Papelera.".to_string());
            }
            Ok(())
        })
    }
}

/// The Shell needs a single-threaded apartment.
fn on_sta<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    std::thread::spawn(move || {
        let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        let out = f();
        if initialized {
            unsafe { CoUninitialize() };
        }
        out
    })
    .join()
    .unwrap_or_else(|_| Err("El hilo de la Papelera falló.".to_string()))
}

fn take(raw: PWSTR) -> Option<String> {
    let text = unsafe { raw.to_string() }.ok();
    unsafe { CoTaskMemFree(Some(raw.as_ptr().cast())) };
    text
}

fn name(item: &IShellItem2, kind: SIGDN) -> Option<String> {
    unsafe { item.GetDisplayName(kind) }.ok().and_then(take)
}

fn describe(item: &IShellItem2) -> Option<RecycleEntry> {
    let id = name(item, SIGDN_FILESYSPATH)?;
    let folder = unsafe { item.GetString(&PKEY_DELETED_FROM) }
        .ok()
        .and_then(take)?;
    let mut leaf = name(item, SIGDN_NORMALDISPLAY)?;
    // Explorer hides known extensions; `$R…` keeps the real one.
    if let Some(ext) = Path::new(&id).extension().and_then(|e| e.to_str()) {
        if !leaf
            .to_lowercase()
            .ends_with(&format!(".{}", ext.to_lowercase()))
        {
            leaf = format!("{leaf}.{ext}");
        }
    }
    let deleted = unsafe { item.GetFileTime(&PKEY_DATE_DELETED) }.ok()?;
    let ticks = (u64::from(deleted.dwHighDateTime) << 32) | u64::from(deleted.dwLowDateTime);
    Some(RecycleEntry {
        id,
        original_path: Path::new(&folder).join(leaf),
        bytes: unsafe { item.GetUInt64(&PKEY_Size) }.unwrap_or(0),
        deleted_ts: filetime_to_unix_secs(i64::try_from(ticks).ok()?),
    })
}

/// Items whose date or origin cannot be read are left out, so they are never removed.
fn enumerate() -> Result<Vec<(IShellItem2, RecycleEntry)>, String> {
    unsafe {
        let bin: IShellItem =
            SHCreateItemInKnownFolder(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, PCWSTR::null())
                .map_err(|e| e.message())?;
        let items: IEnumShellItems = bin
            .BindToHandler(None, &BHID_EnumItems)
            .map_err(|e| e.message())?;
        let mut out = Vec::new();
        loop {
            let mut slot = [None];
            let mut fetched = 0u32;
            items
                .Next(&mut slot, Some(&mut fetched))
                .map_err(|e| e.message())?;
            let [Some(item)] = slot else { break };
            if let Ok(item2) = windows::core::Interface::cast::<IShellItem2>(&item) {
                if let Some(entry) = describe(&item2) {
                    out.push((item2, entry));
                }
            }
        }
        Ok(out)
    }
}

// TODO: verificar en hardware real que `IFileOperation` sobre el elemento del espacio de nombres
// de la Papelera retira también su registro `$I` en todas las compilaciones de Windows 10/11.
fn delete_item(item: &IShellItem2) -> windows::core::Result<()> {
    unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        // No `FOF_ALLOWUNDO`: the item is already in the bin.
        op.SetOperationFlags(FOF_SILENT | FOF_NOCONFIRMATION | FOF_NOERRORUI)?;
        op.DeleteItem(item, None)?;
        op.PerformOperations()?;
        if op.GetAnyOperationsAborted()?.as_bool() {
            return Err(windows::core::Error::from(
                windows::Win32::Foundation::E_ABORT,
            ));
        }
    }
    Ok(())
}
