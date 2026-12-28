use serde_json::{json, Value};
use std::{mem::size_of, ptr, time::Instant};
use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives,
};
use windows_sys::Win32::{
    Foundation::FILETIME,
    NetworkManagement::IpHelper::*,
    System::{
        SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::GetSystemTimes,
    },
};

fn ticks(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
fn times() -> Option<(u64, u64)> {
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        return None;
    }
    Some((ticks(idle), ticks(kernel) + ticks(user)))
}
fn memory() -> Option<[f64; 4]> {
    let mut m = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return None;
    }
    Some([
        (m.ullTotalPhys - m.ullAvailPhys) as f64 / 1073741824.,
        m.ullTotalPhys as f64 / 1073741824.,
        (m.ullTotalPageFile - m.ullAvailPageFile) as f64 / 1073741824.,
        m.ullTotalPageFile as f64 / 1073741824.,
    ])
}
fn utf16(raw: &[u16]) -> String {
    String::from_utf16_lossy(&raw[..raw.iter().position(|&x| x == 0).unwrap_or(raw.len())])
}
struct Link {
    id: u32,
    rx: u64,
    tx: u64,
    name: String,
    hardware: bool,
    packets: u64,
    errors: u64,
    drops: u64,
    speed: u64,
}
fn links() -> Vec<Link> {
    let mut p = ptr::null_mut();
    let mut values = Vec::new();
    unsafe {
        if GetIfTable2(&mut p) != 0 || p.is_null() {
            return values;
        }
        let rows = std::slice::from_raw_parts(
            ptr::addr_of!((*p).Table).cast::<MIB_IF_ROW2>(),
            (*p).NumEntries as usize,
        );
        for r in rows {
            if r.OperStatus != 1 || !matches!(r.Type, 6 | 71) {
                continue;
            }
            values.push(Link {
                id: r.InterfaceIndex,
                packets: r.InUcastPkts + r.InNUcastPkts + r.OutUcastPkts + r.OutNUcastPkts,
                errors: r.InErrors.saturating_add(r.OutErrors),
                drops: r.InDiscards.saturating_add(r.OutDiscards),
                speed: r.ReceiveLinkSpeed,
                rx: r.InOctets,
                tx: r.OutOctets,
                name: utf16(&r.Alias),
                hardware: r.InterfaceAndOperStatusFlags._bitfield & 1 != 0,
            });
        }
        FreeMibTable(p.cast())
    }
    values
}
fn processor() -> &'static str {
    static BRAND: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    BRAND.get_or_init(|| {
        use std::arch::x86_64::__cpuid;
        let mut bytes = Vec::new();
        #[allow(unused_unsafe)]
        unsafe {
            if __cpuid(0x80000000).eax < 0x80000004 {
                return String::new();
            }
            for i in 0x80000002..=0x80000004 {
                let r = __cpuid(i);
                for n in [r.eax, r.ebx, r.ecx, r.edx] {
                    bytes.extend(n.to_le_bytes())
                }
            }
        }
        String::from_utf8_lossy(&bytes)
            .trim_matches(char::from(0))
            .trim()
            .to_string()
    })
}
#[link(name = "ntdll")]
extern "system" {
    fn NtQuerySystemInformation(
        class: u32,
        buffer: *mut std::ffi::c_void,
        len: u32,
        ret: *mut u32,
    ) -> i32;
}
fn per_thread() -> Vec<(u64, u64)> {
    // SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION on Win64, 5 times and one padded ULONG.
    let mut rows = [[0u64; 6]; 256];
    let mut len = 0u32;
    if unsafe {
        NtQuerySystemInformation(
            8,
            rows.as_mut_ptr().cast(),
            std::mem::size_of_val(&rows) as u32,
            &mut len,
        )
    } != 0
    {
        return vec![];
    }
    rows.iter()
        .take(len as usize / 48)
        .map(|r| (r[0], r[1] + r[2]))
        .collect()
}
pub fn disks() -> Value {
    let mask = unsafe { GetLogicalDrives() };
    let mut v = vec![];
    for i in 0..26 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = b'A' + i;
        let path = [letter as u16, 58, 92, 0];
        let (mut total, mut free) = (0, 0);
        unsafe {
            if GetDriveTypeW(path.as_ptr()) != 3 {
                continue;
            }
            if GetDiskFreeSpaceExW(path.as_ptr(), ptr::null_mut(), &mut total, &mut free) != 0
                && total > 0
            {
                v.push(json!({"drive":format!("{}:",letter as char),"total":total,"free":free}));
            }
        }
    }
    Value::Array(v)
}

#[repr(C)]
#[derive(Default)]
struct Perf {
    size: u32,
    commit: usize,
    limit: usize,
    peak: usize,
    physical: usize,
    available: usize,
    cache: usize,
    kernel: usize,
    paged: usize,
    nonpaged: usize,
    page_size: usize,
    handles: u32,
    processes: u32,
    threads: u32,
}
#[link(name = "kernel32")]
extern "system" {
    fn K32GetPerformanceInfo(p: *mut Perf, n: u32) -> i32;
}
fn performance() -> Value {
    let mut p = Perf::default();
    let size = size_of::<Perf>() as u32;
    if unsafe { K32GetPerformanceInfo(&mut p, size) } == 0 {
        return Value::Null;
    }
    let scale = p.page_size as f64 / 1073741824.;
    json!({"processes":p.processes,"threads":p.threads,"handles":p.handles,
 "cache":p.cache as f64*scale,"kernel":p.kernel as f64*scale,"peak":p.peak as f64*scale})
}
#[derive(Default)]
pub struct Host {
    threads: Vec<(u64, u64)>,

    previous: Option<(Instant, Vec<Link>)>,
    cpu: Option<(u64, u64)>,
}
impl Host {
    pub fn read(&mut self, detail: bool, network: bool) -> Value {
        let now = Instant::now();
        let times = times();
        let cpu = times.zip(self.cpu).and_then(|((i, t), (oi, ot))| {
            let dt = t.checked_sub(ot)?;
            let idle = i.checked_sub(oi)?;
            (dt > 0).then(|| 100. * dt.saturating_sub(idle) as f64 / dt as f64)
        });
        self.cpu = times;
        let mem = memory();
        let cur = if network { links() } else { vec![] };
        let active = cur.iter().filter(|l| l.hardware).collect::<Vec<_>>();
        let net = if active.is_empty() {
            Value::Null
        } else {
            json!({"rx":active.iter().map(|l|l.rx as f64).sum::<f64>()/1073741824.,
                "tx":active.iter().map(|l|l.tx as f64).sum::<f64>()/1073741824.,
                "errors":active.iter().map(|l|l.errors as f64).sum::<f64>(),
                "drops":active.iter().map(|l|l.drops as f64).sum::<f64>(),
                "speed":active.iter().filter(|l|l.speed!=u64::MAX).map(|l|l.speed).max().map(|n|n as f64/1e6),
                "count":active.len()})
        };
        let mut cores = Vec::new();
        if detail {
            let new = per_thread();
            for (i, (idle, total)) in new.iter().enumerate() {
                cores.push(self.threads.get(i).and_then(|(old_idle, old_total)| {
                    let delta = total.checked_sub(*old_total)?;
                    let rest = idle.checked_sub(*old_idle)?;
                    (delta > 0).then(|| 100. * delta.saturating_sub(rest) as f64 / delta as f64)
                }));
            }
            self.threads = new;
        } else {
            self.threads.clear()
        }
        let mut rates = Vec::new();
        if let Some((at, old)) = &self.previous {
            let seconds = now.duration_since(*at).as_secs_f64().max(0.001);
            let k = 8. / seconds / 1e6;
            for l in &cur {
                if let Some(p) = old.iter().find(|p| p.id == l.id) {
                    rates.push((
                        l.name.clone(),
                        l.rx.saturating_sub(p.rx) as f64 * k,
                        l.tx.saturating_sub(p.tx) as f64 * k,
                        l.hardware,
                        l.packets.saturating_sub(p.packets) as f64 / seconds,
                    ))
                }
            }
        }
        self.previous = Some((now, cur));
        json!({"cpu":cpu,"memory":mem,"links":rates,"uptime":unsafe{GetTickCount64()}/1000,
               "net":net,"cores":cores,"perf":detail.then(performance),
               "processor":processor()})
    }
}
