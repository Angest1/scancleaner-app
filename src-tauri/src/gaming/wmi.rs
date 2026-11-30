//! The few WMI reads of the settings cards. Queries only, on their own COM thread.

use windows::core::{IUnknown, Param, BSTR, PCWSTR, VARIANT};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Variant::{
    VariantGetElementCount, VariantGetInt32Elem, VariantToUInt32,
};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY,
    WBEM_FLAG_RETURN_IMMEDIATELY,
};

const RPC_C_AUTHN_WINNT: u32 = 10;
const RPC_C_AUTHZ_NONE: u32 = 0;
/// A provider that does not answer leaves the state as unknown.
const TIMEOUT_MS: i32 = 5_000;

/// Is memory integrity running? `SecurityServicesRunning` of `Win32_DeviceGuard` contains 2.
pub fn memory_integrity_running() -> Result<bool, String> {
    let running = query(
        r"ROOT\Microsoft\Windows\DeviceGuard",
        "SELECT SecurityServicesRunning FROM Win32_DeviceGuard",
        "SecurityServicesRunning",
        array_value,
    )?;
    Ok(running.contains(&2))
}

/// `InstallState` of the Virtual Machine Platform: 1 enabled, 2 disabled, 3 absent, 4 unknown.
pub fn vmp_install_state() -> Result<u32, String> {
    query(
        r"ROOT\CIMV2",
        "SELECT InstallState FROM Win32_OptionalFeature WHERE Name='VirtualMachinePlatform'",
        "InstallState",
        number_value,
    )
}

fn text(e: windows::core::Error) -> String {
    format!("WMI {:#010x} {}", e.code().0, e.message())
}

fn number_value(value: &VARIANT) -> Result<u32, String> {
    unsafe { VariantToUInt32(value) }.map_err(text)
}

fn array_value(value: &VARIANT) -> Result<Vec<u32>, String> {
    // WMI hands out `uint32[]` as an array of VT_I4.
    unsafe {
        let mut out = Vec::new();
        for index in 0..VariantGetElementCount(value) {
            out.push(VariantGetInt32Elem(value, index).map_err(text)? as u32);
        }
        // "Nothing running" is `{0}`; no elements means no answer.
        if out.is_empty() {
            return Err("respuesta vacía".into());
        }
        Ok(out)
    }
}

fn query<T: Send + 'static>(
    namespace: &'static str,
    wql: &'static str,
    property: &'static str,
    read: fn(&VARIANT) -> Result<T, String>,
) -> Result<T, String> {
    std::thread::spawn(move || unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(text)?;
        let result = first_value(namespace, wql, property, read);
        CoUninitialize();
        result
    })
    .join()
    .map_err(|_| "La consulta WMI falló.".to_string())?
}

unsafe fn first_value<T>(
    namespace: &str,
    wql: &str,
    property: &str,
    read: fn(&VARIANT) -> Result<T, String>,
) -> Result<T, String> {
    let object = first_object(namespace, wql).map_err(text)?;
    let object = object.ok_or_else(|| "sin resultados".to_string())?;
    let name: Vec<u16> = property.encode_utf16().chain(Some(0)).collect();
    let mut value = VARIANT::default();
    object
        .Get(PCWSTR(name.as_ptr()), 0, &mut value, None, None)
        .map_err(text)?;
    read(&value)
}

unsafe fn first_object(
    namespace: &str,
    wql: &str,
) -> windows::core::Result<Option<IWbemClassObject>> {
    let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
    let services: IWbemServices = locator.ConnectServer(
        &BSTR::from(namespace),
        &BSTR::new(),
        &BSTR::new(),
        &BSTR::new(),
        0,
        &BSTR::new(),
        None,
    )?;
    impersonate(&services)?;
    let rows = services.ExecQuery(
        &BSTR::from("WQL"),
        &BSTR::from(wql),
        WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
        None,
    )?;
    // Each proxy has its own security: without this the rows are denied.
    impersonate(&rows)?;
    let mut row = [None];
    let mut returned = 0u32;
    rows.Next(TIMEOUT_MS, &mut row, &mut returned).ok()?;
    Ok(row[0].take().filter(|_| returned == 1))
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
