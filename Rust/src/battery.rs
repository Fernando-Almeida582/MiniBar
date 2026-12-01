use crate::{
    model::{Battery, device_glyph, normalize_battery},
    winrt,
};
use std::{
    collections::{HashMap, HashSet},
    sync::atomic::AtomicBool,
    time::Duration,
};
use windows::{
    Devices::{
        Bluetooth::{BluetoothDevice, BluetoothLEDevice},
        Enumeration::{DeviceInformation, DeviceInformationCollection, DeviceInformationKind},
    },
    Foundation::IPropertyValue,
    Win32::{Devices::HumanInterfaceDevice::*, Foundation::*, Storage::FileSystem::*},
    core::{GUID, HSTRING, Interface, Result},
};
use windows_collections::IIterable;
const LEVEL: &str = "{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2";
fn property(device: &DeviceInformation, key: &str) -> Option<IPropertyValue> {
    device
        .Properties()
        .ok()?
        .Lookup(&HSTRING::from(key))
        .ok()?
        .cast()
        .ok()
}
fn container(device: &DeviceInformation, key: &str) -> Option<GUID> {
    let p = property(device, key)?;
    if let Ok(id) = p.GetGuid() {
        return (id != GUID::zeroed()).then_some(id);
    }
    let s = p.GetString().ok()?.to_string();
    GUID::try_from(s.trim_matches(['{', '}']))
        .ok()
        .filter(|id| *id != GUID::zeroed())
}
fn number(device: &DeviceInformation, key: &str) -> Option<i64> {
    let p = property(device, key)?;
    p.GetUInt8()
        .map(|x| x as i64)
        .or_else(|_| p.GetUInt16().map(|x| x as i64))
        .or_else(|_| p.GetUInt32().map(|x| x as i64))
        .or_else(|_| p.GetInt32().map(|x| x as i64))
        .ok()
}
fn level(device: &DeviceInformation) -> Option<u8> {
    number(device, LEVEL)
        .filter(|v| (0..=100).contains(v))
        .map(|v| v as u8)
}
fn enumerate(
    filter: &str,
    properties: &[&str],
    kind: DeviceInformationKind,
    stop: &AtomicBool,
) -> Result<DeviceInformationCollection> {
    let p: IIterable<HSTRING> = properties
        .iter()
        .map(|p| HSTRING::from(*p))
        .collect::<Vec<_>>()
        .into();
    winrt::wait(
        DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(
            &HSTRING::from(filter),
            &p,
            kind,
        )?,
        stop,
        Duration::from_secs(4),
    )
}
pub fn read(stop: &AtomicBool) -> Result<Vec<Battery>> {
    let nodes = enumerate(
        "",
        &["System.Devices.ContainerId", LEVEL],
        DeviceInformationKind::Device,
        stop,
    )?;
    let mut levels = HashMap::new();
    for node in &nodes {
        if let (Some(id), Some(p)) = (container(&node, "System.Devices.ContainerId"), level(&node))
        {
            levels.entry(id).or_insert(p);
        }
    }
    // Only compact GUID/percentage snapshots survive the inventory phase.
    drop(nodes);
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for selector in [
        BluetoothDevice::GetDeviceSelectorFromPairingState(true)?,
        BluetoothLEDevice::GetDeviceSelectorFromPairingState(true)?,
    ] {
        let endpoints = enumerate(
            &selector.to_string(),
            &[
                "System.Devices.Aep.ContainerId",
                "System.Devices.Aep.IsConnected",
                "System.Devices.Aep.Bluetooth.Le.Appearance",
                "System.Devices.Aep.Bluetooth.Cod.Major",
                "System.Devices.Aep.Bluetooth.Cod.Minor",
            ],
            DeviceInformationKind::AssociationEndpoint,
            stop,
        )?;
        for device in endpoints {
            if !property(&device, "System.Devices.Aep.IsConnected")
                .and_then(|p| p.GetBoolean().ok())
                .unwrap_or(false)
            {
                continue;
            }
            let Some(id) = container(&device, "System.Devices.Aep.ContainerId") else {
                continue;
            };
            if !seen.insert(id) {
                continue;
            }
            let name = device.Name()?.to_string();
            let mut glyph = device_glyph(&name);
            if glyph == '\u{e702}' {
                glyph = match number(&device, "System.Devices.Aep.Bluetooth.Le.Appearance") {
                    Some(0x03c1) => '\u{e765}',
                    Some(0x03c2) => '\u{e962}',
                    Some(0x03c3 | 0x03c4) => '\u{e7fc}',
                    _ => match number(&device, "System.Devices.Aep.Bluetooth.Cod.Major") {
                        Some(4) => '\u{e7f6}',
                        Some(5) => '\u{e765}',
                        _ => '\u{e702}',
                    },
                };
            }
            result.push(Battery {
                name,
                percent: levels.get(&id).copied(),
                glyph,
            });
        }
    }
    let devices = enumerate(
        "System.Devices.InterfaceClassGuid:=\"{4D1E55B2-F16F-11CF-88CB-001111000030}\"",
        &["System.Devices.ContainerId"],
        DeviceInformationKind::DeviceInterface,
        stop,
    )?;
    for device in devices {
        if !device.IsEnabled()? {
            continue;
        }
        let path = device.Id()?.to_string();
        if !path.to_lowercase().starts_with("\\\\?\\hid#vid_") {
            continue;
        }
        let Some(id) = container(&device, "System.Devices.ContainerId") else {
            continue;
        };
        if seen.contains(&id) {
            continue;
        }
        let mut name = device.Name()?.to_string();
        let mut glyph = device_glyph(&name);
        let (mut hid_name, mut hid_glyph, mut p) = (String::new(), None, None);
        unsafe {
            if let Ok((n, g, value)) = read_hid(&path) {
                hid_name = n;
                hid_glyph = g;
                p = value;
            }
        }
        let percent = levels.get(&id).copied().or(p);
        if percent.is_none() {
            continue;
        }
        seen.insert(id);
        if !hid_name.is_empty() {
            name = hid_name;
        }
        if let Some(g) = hid_glyph {
            glyph = g;
        }
        result.push(Battery {
            name: format!("{name} (USB)"),
            percent,
            glyph,
        });
    }
    result.sort_by(|a, b| {
        b.percent
            .is_some()
            .cmp(&a.percent.is_some())
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(result)
}
unsafe fn read_hid(path: &str) -> Result<(String, Option<char>, Option<u8>)> {
    unsafe {
        struct File(HANDLE);
        impl Drop for File {
            fn drop(&mut self) {
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
        struct Data(PHIDP_PREPARSED_DATA);
        impl Drop for Data {
            fn drop(&mut self) {
                unsafe {
                    HidD_FreePreparsedData(self.0);
                }
            }
        }
        let path = winrt::wide(path);
        let file = File(CreateFileW(
            windows::core::PCWSTR(path.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )?);
        let mut data = PHIDP_PREPARSED_DATA::default();
        if !HidD_GetPreparsedData(file.0, &mut data) {
            return Ok((String::new(), None, None));
        }
        let data = Data(data);
        let mut caps = HIDP_CAPS::default();
        if HidP_GetCaps(data.0, &mut caps).0 != 0x00110000 {
            return Ok((String::new(), None, None));
        }
        let glyph = match (caps.UsagePage, caps.Usage) {
            (1, 2) => Some('\u{e962}'),
            (1, 4 | 5) => Some('\u{e7fc}'),
            (1, 6 | 7) => Some('\u{e765}'),
            _ => None,
        };
        let mut name = String::new();
        let mut chars = [0u16; 128];
        if HidD_GetProductString(file.0, chars.as_mut_ptr().cast(), 256) {
            let len = chars.iter().position(|c| *c == 0).unwrap_or(chars.len());
            name = String::from_utf16_lossy(&chars[..len]);
        }
        if caps.FeatureReportByteLength == 0
            || caps.FeatureReportByteLength > 4096
            || caps.NumberFeatureValueCaps == 0
            || caps.NumberFeatureValueCaps > 1024
        {
            return Ok((name, glyph, None));
        }
        let mut values = vec![HIDP_VALUE_CAPS::default(); caps.NumberFeatureValueCaps as usize];
        for (page, usage) in [(6, 0x20), (0x85, 0x66)] {
            let mut count = values.len() as u16;
            if HidP_GetSpecificValueCaps(
                HidP_Feature,
                Some(page),
                Some(0),
                Some(usage),
                values.as_mut_ptr(),
                &mut count,
                data.0,
            )
            .0 != 0x00110000
            {
                continue;
            }
            for v in &values[..count.min(values.len() as u16) as usize] {
                if v.ReportCount != 1
                    || v.BitSize == 0
                    || v.BitSize > 32
                    || v.LogicalMin < 0
                    || v.LogicalMax <= v.LogicalMin
                    || (page == 0x85 && (v.LogicalMin != 0 || v.LogicalMax != 100 || v.Units != 0))
                {
                    continue;
                }
                let mut report = vec![0u8; caps.FeatureReportByteLength as usize];
                report[0] = v.ReportID;
                if !HidD_GetFeature(file.0, report.as_mut_ptr().cast(), report.len() as u32) {
                    let Ok(readable) = CreateFileW(
                        windows::core::PCWSTR(path.as_ptr()),
                        0x80000000,
                        FILE_SHARE_READ | FILE_SHARE_WRITE,
                        None,
                        OPEN_EXISTING,
                        FILE_ATTRIBUTE_NORMAL,
                        None,
                    ) else {
                        continue;
                    };
                    let readable = File(readable);
                    report.fill(0);
                    report[0] = v.ReportID;
                    if !HidD_GetFeature(readable.0, report.as_mut_ptr().cast(), report.len() as u32)
                    {
                        continue;
                    }
                }
                let mut raw = 0;
                if HidP_GetUsageValue(
                    HidP_Feature,
                    page,
                    Some(v.LinkCollection),
                    usage,
                    &mut raw,
                    data.0,
                    &report,
                )
                .0 == 0x00110000
                {
                    if let Some(p) = normalize_battery(raw, v.LogicalMin, v.LogicalMax) {
                        return Ok((name, glyph, Some(p)));
                    }
                }
            }
        }
        Ok((name, glyph, None))
    }
}
