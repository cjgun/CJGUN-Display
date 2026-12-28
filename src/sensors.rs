// Local, read-only WMI. All performance queries run on a throttled worker.
use serde_json::{json, Value};
use std::collections::BTreeMap;
use windows::{
    core::{BSTR, HSTRING, VARIANT},
    Win32::{
        Graphics::Dxgi::*,
        System::{Com::*, Wmi::*},
    },
};
type Result<T> = windows::core::Result<T>;
struct Apartment;
impl Apartment {
    fn enter() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
unsafe fn connect(name: &str) -> Result<IWbemServices> {
    let loc: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
    let empty = BSTR::new();
    let svc = loc.ConnectServer(&BSTR::from(name), &empty, &empty, &empty, 0, &empty, None)?;
    // Local COM, RPC_C_AUTHN_WINNT and RPC_C_AUTHZ_NONE.
    CoSetProxyBlanket(
        &svc,
        10,
        0,
        None,
        RPC_C_AUTHN_LEVEL_CALL,
        RPC_C_IMP_LEVEL_IMPERSONATE,
        None,
        EOAC_NONE,
    )?;
    Ok(svc)
}
unsafe fn rows(
    service: &IWbemServices,
    query: &str,
    mut visit: impl FnMut(&IWbemClassObject),
) -> Result<()> {
    let cursor = service.ExecQuery(
        &BSTR::from("WQL"),
        &BSTR::from(query),
        WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
        None,
    )?;
    for _ in 0..256 {
        let mut batch: [Option<IWbemClassObject>; 16] = Default::default();
        let mut n = 0;
        let status = cursor.Next(600, &mut batch, &mut n);
        status.ok()?;
        for row in batch[..n as usize].iter().flatten() {
            visit(row)
        }
        if n == 0 || status.0 == 1 {
            break;
        }
    }
    Ok(())
}
fn prop(row: &IWbemClassObject, name: &str) -> Option<VARIANT> {
    let mut v = VARIANT::default();
    unsafe { row.Get(&HSTRING::from(name), 0, &mut v, None, None).ok()? };
    Some(v)
}
fn text(row: &IWbemClassObject, name: &str) -> String {
    prop(row, name)
        .and_then(|v| BSTR::try_from(&v).ok())
        .map(|b| b.to_string())
        .unwrap_or_default()
}
fn num(row: &IWbemClassObject, name: &str) -> Option<f64> {
    let v = prop(row, name)?;
    if v.is_empty() {
        return None;
    }
    f64::try_from(&v)
        .ok()
        .or_else(|| BSTR::try_from(&v).ok()?.to_string().parse().ok())
        .filter(|v| v.is_finite())
}
pub fn ports() -> std::result::Result<Vec<String>, String> {
    let scan = || unsafe {
        let _com = Apartment::enter()?;
        let sys = connect(r"ROOT\CIMV2")?;
        let mut ports = vec![];
        rows(
            &sys,
            "SELECT DeviceID,PNPDeviceID FROM Win32_SerialPort",
            |r| {
                let device = text(r, "PNPDeviceID").to_ascii_uppercase();
                let port = text(r, "DeviceID").to_ascii_uppercase();
                if device == r"USB\VID_1A86&PID_5722\USB35INCHIPSV2"
                    && port
                        .strip_prefix("COM")
                        .is_some_and(|p| p.parse::<u16>().is_ok_and(|n| n > 0))
                {
                    ports.push(port)
                }
            },
        )?;
        Ok::<_, windows::core::Error>(ports)
    };
    scan().map_err(|e| format!("Не удалось проверить COM-порты ({:X})", e.code().0))
}
struct Card {
    key: String,
    name: String,
    tag: String,
    total: f64,
}
unsafe fn cards() -> Result<Vec<Card>> {
    let factory = CreateDXGIFactory1::<IDXGIFactory1>()?;
    let mut cards = Vec::new();
    for index in 0..16 {
        let Ok(dev) = factory.EnumAdapters1(index) else {
            break;
        };
        let Ok(d) = dev.GetDesc1() else { continue };
        let vendor = match d.VendorId {
            0x1002 => "AMD",
            0x8086 => "INTEL",
            _ => continue,
        };
        let n = cards
            .iter()
            .filter(|c: &&Card| c.tag.starts_with(vendor))
            .count();
        let id = d.AdapterLuid;
        let key = format!("luid_0x{:08x}_0x{:08x}_phys_0", id.HighPart, id.LowPart);
        let name = String::from_utf16_lossy(
            &d.Description[..d
                .Description
                .iter()
                .position(|&n| n == 0)
                .unwrap_or(d.Description.len())],
        );
        cards.push(Card {
            key,
            name,
            tag: format!("{vendor}{}", n + 1),
            total: d.DedicatedVideoMemory as f64 / 1073741824.,
        });
    }
    Ok(cards)
}
fn add(list: &mut Vec<Value>, id: String, name: String, unit: &str, v: f64, group: &str) {
    if v.is_finite() {
        list.push(json!([id, name, unit, v, group]));
    }
}
fn sensor(list: &mut Vec<Value>, id: &str, kind: &str, name: &str, v: f64) {
    let group = if id.starts_with("/gpu-amd/") || id.starts_with("/gpu-intel/") {
        "GPU"
    } else if id.starts_with("/amdcpu/") || id.starts_with("/intelcpu/") {
        "CPU"
    } else if [
        "/lpc/",
        "/motherboard/",
        "/superio/",
        "/asus",
        "/ec/",
        "/embeddedcontroller/",
        "/gigabyte/",
    ]
    .iter()
    .any(|p| id.starts_with(p))
    {
        "Плата"
    } else {
        return;
    };
    let unit = match kind {
        "Fan" => "об/мин",
        "Temperature" => "°C",
        "Power" => "Вт",
        "Voltage" => "В",
        "Clock" => "МГц",
        "Load" | "Control" => "%",
        _ => return,
    };
    // WMI identifiers remain stable if the user renames a sensor.
    let key = id
        .bytes()
        .fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
    let prefix = id.split('/').nth(1).unwrap_or("").to_ascii_uppercase();
    add(
        list,
        format!("HW_{key:08X}"),
        format!("{prefix} · {}", name.chars().take(56).collect::<String>()),
        unit,
        v,
        group,
    )
}
unsafe fn read(sys: &IWbemServices, adapters: &[Card]) -> Value {
    let mut list = vec![];
    let mut primary = Value::Null;
    let mut engines: BTreeMap<String, f64> = BTreeMap::new();
    let mut memory = BTreeMap::new();
    if !adapters.is_empty() {
        let _=rows(sys,"SELECT Name,DedicatedUsage,SharedUsage FROM Win32_PerfFormattedData_GPUPerformanceCounters_GPUAdapterMemory",|r|{
    memory.insert(text(r,"Name").to_ascii_lowercase(),(num(r,"DedicatedUsage"),num(r,"SharedUsage")));
  });
        let _=rows(sys,"SELECT Name,UtilizationPercentage FROM Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine",|r|{
    let n=text(r,"Name").to_ascii_lowercase();
    if let(Some(i),Some(v))=(n.find("luid_"),num(r,"UtilizationPercentage")){
     *engines.entry(n[i..].to_string()).or_default()+=v;
    }
  });
    }
    for card in adapters {
        let busy = |kind: &str| {
            engines
                .iter()
                .filter(|(k, _)| k.starts_with(&card.key) && k.contains(kind))
                .map(|(_, v)| v.min(100.))
                .reduce(f64::max)
        };
        let load = busy("");
        let (local, shared) = memory.get(&card.key).copied().unwrap_or_default();
        let used = local.map(|v| v / 1073741824.);
        if primary.is_null() {
            primary = json!({"name":card.name,"load":load,"memory":[used,card.total],"more":{"enc":busy("videoencode"),"dec":busy("videodecode")}})
        }
        for (code, title, value, unit) in [
            ("LOAD", "Загрузка", load, "%"),
            ("3D", "3D", busy("engtype_3d"), "%"),
            ("ENC", "Кодирование", busy("videoencode"), "%"),
            ("DEC", "Декодирование", busy("videodecode"), "%"),
            ("MEM", "Выделено", used, "ГиБ"),
            (
                "SHARED",
                "Общая память",
                shared.map(|v| v / 1073741824.),
                "ГиБ",
            ),
            ("TOTAL", "Объём VRAM", Some(card.total), "ГиБ"),
        ] {
            if let Some(v) = value {
                add(
                    &mut list,
                    format!("{}_{code}", card.tag),
                    format!("{title} · {}", card.name),
                    unit,
                    v,
                    "GPU",
                )
            }
        }
    }
    if let Ok(lhm) = connect(r"ROOT\LibreHardwareMonitor") {
        let _ = rows(
            &lhm,
            "SELECT Identifier,SensorType,Name,Value FROM Sensor",
            |r| {
                if let Some(value) = num(r, "Value") {
                    sensor(
                        &mut list,
                        &text(r, "Identifier"),
                        &text(r, "SensorType"),
                        &text(r, "Name"),
                        value,
                    )
                }
            },
        );
    }
    json!({"gpu":primary,"list":list})
}
pub fn worker() -> Box<dyn Fn() -> Value> {
    let Ok(com) = Apartment::enter() else {
        return Box::new(|| Value::Null);
    };
    let adapters = unsafe { cards() }.unwrap_or_default();
    Box::new(move || {
        let _keep = &com;
        unsafe {
            connect(r"ROOT\CIMV2")
                .map(|sys| read(&sys, &adapters))
                .unwrap_or(Value::Null)
        }
    })
}
#[test]
fn inventory() {
    let read = worker();
    let s = read();
    assert!(s["list"].is_array());
    println!(
        "GPU {:?}, readings {}",
        s["gpu"],
        s["list"].as_array().unwrap().len()
    );
    let mut board = vec![];
    sensor(&mut board, "/lpc/nct6798d/0/fan/2", "Fan", "Fan 2", 1240.);
    sensor(
        &mut board,
        "/gpu-intel/0/temperature/0",
        "Temperature",
        "Core",
        40.,
    );
    assert_eq!(board[0][4], "Плата");
    assert_eq!(board[1][4], "GPU");
    println!("compact ports {:?}", ports().map(|p| p.len()));
    assert!(ports().is_ok());
}
