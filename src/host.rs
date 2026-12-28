use serde_json::{json, Value};
use std::{mem::size_of, ptr, time::Instant};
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
fn memory() -> Option<(f64, f64)> {
    let mut m = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return None;
    }
    Some((
        (m.ullTotalPhys - m.ullAvailPhys) as f64 / 1073741824.,
        m.ullTotalPhys as f64 / 1073741824.,
    ))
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
#[derive(Default)]
pub struct Host {
    previous: Option<(Instant, Vec<Link>)>,
    cpu: Option<(u64, u64)>,
}
impl Host {
    pub fn read(&mut self) -> Value {
        let now = Instant::now();
        let times = times();
        let cpu = times.zip(self.cpu).and_then(|((i, t), (oi, ot))| {
            let dt = t.checked_sub(ot)?;
            let idle = i.checked_sub(oi)?;
            (dt > 0).then(|| 100. * dt.saturating_sub(idle) as f64 / dt as f64)
        });
        self.cpu = times;
        let mem = memory();
        let cur = links();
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
               "processor":processor()})
    }
}
