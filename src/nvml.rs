use serde_json::{json, Value};
use std::{ffi::c_void, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{FreeLibrary, HMODULE},
    System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
};

#[repr(C)]
#[derive(Default)]
struct Util {
    gpu: u32,
    memory: u32,
}
#[repr(C)]
#[derive(Default)]
struct Memory {
    total: u64,
    free: u64,
    used: u64,
}
type Device = *mut c_void;
pub struct Gpu {
    module: HMODULE,
    device: Device,
    name: String,
    initialized: bool,
}
// Only load the Windows system copy. Each NVML call has its own optional result.
macro_rules! symbol {
    ($s:expr,$name:literal,$t:ty) => {{
        let ptr = GetProcAddress($s.module, concat!($name, "\0").as_ptr())?;
        std::mem::transmute::<unsafe extern "system" fn() -> isize, $t>(ptr)
    }};
}
impl Gpu {
    pub fn open() -> Option<Self> {
        unsafe {
            let filename: Vec<u16> = "nvml.dll\0".encode_utf16().collect();
            let module =
                LoadLibraryExW(filename.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if module.is_null() {
                return None;
            }
            let mut g = Gpu {
                module,
                device: null_mut(),
                name: "NVIDIA".into(),
                initialized: false,
            };
            if symbol!(g, "nvmlInit_v2", unsafe extern "C" fn() -> i32)() != 0 {
                return None;
            }
            g.initialized = true;
            if symbol!(
                g,
                "nvmlDeviceGetHandleByIndex_v2",
                unsafe extern "C" fn(u32, *mut Device) -> i32
            )(0, &mut g.device)
                != 0
            {
                return None;
            }
            let mut name = [0u8; 128];
            if symbol!(
                g,
                "nvmlDeviceGetName",
                unsafe extern "C" fn(Device, *mut u8, u32) -> i32
            )(g.device, name.as_mut_ptr(), 128)
                == 0
            {
                g.name = String::from_utf8_lossy(&name)
                    .trim_end_matches('\0')
                    .to_string()
            }
            Some(g)
        }
    }
    // Slow blocking counters on some drivers. This method only runs on the
    // low-rate worker, which owns its own NVML initialization and handle.
    pub fn pcie(&self) -> Value {
        let rates = [0, 1].map(|kind| unsafe {
            let mut n = 0;
            let f = symbol!(
                self,
                "nvmlDeviceGetPcieThroughput",
                unsafe extern "C" fn(Device, u32, *mut u32) -> i32
            );
            (f(self.device, kind, &mut n) == 0).then_some(n as f64 / 1024.)
        });
        json!(rates)
    }
    pub fn read(&self, detail: bool) -> Value {
        unsafe {
            macro_rules! field {
                ($name:literal,$t:ty) => {
                    (|| -> Option<$t> {
                        let mut v = <$t>::default();
                        (symbol!(self, $name, unsafe extern "C" fn(Device, *mut $t) -> i32)(
                            self.device,
                            &mut v,
                        ) == 0)
                            .then_some(v)
                    })()
                };
            }
            let usage = field!("nvmlDeviceGetUtilizationRates", Util);
            let load = usage.as_ref().map(|v| v.gpu);
            let memory = field!("nvmlDeviceGetMemoryInfo", Memory)
                .map(|v| [v.used as f64 / 1073741824., v.total as f64 / 1073741824.]);
            let watts = field!("nvmlDeviceGetPowerUsage", u32).map(|v| v as f64 / 1000.);
            // Missing optional counters must not invalidate the other sensors.
            macro_rules! counter {
                ($name:literal,$kind:expr) => {
                    (|| -> Option<u32> {
                        let mut n = 0;
                        (symbol!(
                            self,
                            $name,
                            unsafe extern "C" fn(Device, u32, *mut u32) -> i32
                        )(self.device, $kind, &mut n)
                            == 0)
                            .then_some(n)
                    })()
                };
            }
            let temp = counter!("nvmlDeviceGetTemperature", 0);
            let fan = field!("nvmlDeviceGetFanSpeed", u32);
            // NVML_CLOCK_GRAPHICS and NVML_CLOCK_MEM, both in MHz.
            let clocks = [0, 2].map(|kind| {
                json!({
                    "mhz": counter!("nvmlDeviceGetClockInfo", kind),
                    "max": counter!("nvmlDeviceGetMaxClockInfo", kind)
                })
            });
            macro_rules! engine {
                ($name:literal) => {
                    (|| -> Option<u32> {
                        let (mut value, mut period) = (0, 0);
                        (symbol!(
                            self,
                            $name,
                            unsafe extern "C" fn(Device, *mut u32, *mut u32) -> i32
                        )(self.device, &mut value, &mut period)
                            == 0)
                            .then_some(value)
                    })()
                };
            }
            let more = detail.then(|| {
                json!({
                 "enc":engine!("nvmlDeviceGetEncoderUtilization"),
                 "dec":engine!("nvmlDeviceGetDecoderUtilization"),
                 "limit":field!("nvmlDeviceGetPowerManagementLimit",u32).map(|x|x as f64/1000.),
                 "sm":counter!("nvmlDeviceGetClockInfo",1),
                 "state":field!("nvmlDeviceGetPerformanceState",u32),
                 "pcie":field!("nvmlDeviceGetCurrPcieLinkGeneration",u32),
                 "lanes":field!("nvmlDeviceGetCurrPcieLinkWidth",u32)
                })
            });
            json!({"more":more,"bus":usage.map(|u|u.memory),"name":self.name,"load":load,"memory":memory,"watts":watts,"temp":temp,
                "fan":fan,"graphics":clocks[0],"vram":clocks[1]})
        }
    }
}
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            if self.initialized {
                if let Some(f) = GetProcAddress(self.module, c"nvmlShutdown".as_ptr().cast()) {
                    let shutdown = std::mem::transmute::<
                        unsafe extern "system" fn() -> isize,
                        unsafe extern "C" fn() -> i32,
                    >(f);
                    shutdown();
                }
            }
            FreeLibrary(self.module);
        }
    }
}
