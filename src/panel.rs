//! Wire format compatible with Turing USB v1, 8.8-inch only.
//! Protocol reference and provenance of turing-v1.bin in CREDITS.md.
use crate::theme::Result;
use cbc::cipher::{block_padding::NoPadding, BlockEncryptMut, KeyIvInit};
use chrono::{Local, Timelike};
use nusb::{
    transfer::{Buffer, Bulk, In, Out},
    Endpoint, MaybeFuture,
};
use std::time::Duration;
pub const PNG_LIMIT: usize = 524288;
pub const JPEG_LIMIT: usize = 1_000_000;
const TIMEOUT: Duration = Duration::from_secs(2);

fn header(op: u8, stamp: u32, arg: [u8; 4]) -> [u8; 512] {
    let mut p = [0u8; 512];
    p[..4].copy_from_slice(&[op, 0, 0x1a, 0x6d]);
    p[500..504].fill(4);
    p[4..8].copy_from_slice(&stamp.to_le_bytes());
    p[8..12].copy_from_slice(&arg);
    let v = include_bytes!("turing-v1.bin");
    cbc::Encryptor::<des::Des>::new(v.into(), v.into())
        .encrypt_padded_mut::<NoPadding>(&mut p[..504], 504)
        .expect("fixed size");
    p[510..].copy_from_slice(&[161, 26]);
    p
}
fn devices() -> Result<Vec<nusb::DeviceInfo>> {
    Ok(nusb::list_devices()
        .wait()
        .map_err(|e| e.to_string())?
        .filter(|d| d.vendor_id() == 0x1cbe && d.product_id() == 0x0088)
        .collect())
}
pub fn count() -> Result<usize> {
    Ok(devices()?.len())
}
pub struct Panel {
    jpeg_layer: bool,
    out: Endpoint<Bulk, Out>,
    input: Endpoint<Bulk, In>,
}
fn ok(a: &[u8], op: u8) -> bool {
    a.len() == 512 && a[0] == op && a[1] == 200
}
impl Panel {
    pub fn open() -> Result<Self> {
        let mut dev = devices()?;
        if dev.len() != 1 {
            return Err("Подключите ровно одну панель TURZX 8,8 дюйма".into());
        }
        let d = dev
            .remove(0)
            .open()
            .wait()
            .map_err(|_| "Панель занята или недоступна. Закройте TURZX и проверьте WinUSB.")?;
        let i = d
            .claim_interface(0)
            .wait()
            .map_err(|_| "Интерфейс USB занят")?;
        let mut panel = Self {
            jpeg_layer: false,
            out: i.endpoint::<Bulk, Out>(1).map_err(|e| e.to_string())?,
            input: i.endpoint::<Bulk, In>(0x81).map_err(|e| e.to_string())?,
        };
        panel.command(10, [0; 4], &[])?;
        Ok(panel)
    }
    fn command(&mut self, op: u8, arg: [u8; 4], payload: &[u8]) -> Result<()> {
        let now = Local::now();
        let ms = now.num_seconds_from_midnight() * 1000 + now.nanosecond() / 1_000_000;
        let mut buf = Vec::with_capacity(512 + payload.len());
        buf.extend_from_slice(&header(op, ms, arg));
        buf.extend_from_slice(payload);
        let sent = self.out.transfer_blocking(buf.into(), TIMEOUT);
        sent.status
            .map_err(|e| format!("Ошибка записи USB ({e})"))?;
        if sent.actual_len != 512 + payload.len() {
            return Err("Кадр передан не полностью".into());
        }
        let reply = self
            .input
            .transfer_blocking(Buffer::new(512), TIMEOUT)
            .into_result()
            .map_err(|e| format!("Нет ответа USB ({e})"))?;
        if !ok(&reply, op) {
            return Err(format!("Панель не подтвердила команду {op}"));
        }
        Ok(())
    }
    pub fn brightness(&mut self, pct: u8) -> Result<()> {
        self.command(14, [pct.clamp(1, 100), 0, 0, 0], &[])
    }
    pub fn image(&mut self, b: &[u8]) -> Result<()> {
        let op = if b.starts_with(&[255, 216]) {
            101
        } else if b.starts_with(b"\x89PNG") {
            102
        } else {
            0
        };
        if op == 0 || b.len() > if op == 102 { PNG_LIMIT } else { JPEG_LIMIT } {
            return Err("Недопустимый кадр".into());
        }
        if op == 101 && !self.jpeg_layer {
            let clear = tiny_skia::Pixmap::new(480, 1920)
                .unwrap()
                .encode_png()
                .unwrap();
            self.command(102, (clear.len() as u32).to_be_bytes(), &clear)?;
        }
        self.jpeg_layer = op == 101;
        self.command(op, (b.len() as u32).to_be_bytes(), b)
    }
}
#[cfg(windows)]
pub fn vendor_running() -> bool {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::*,
    };
    unsafe {
        let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if h == INVALID_HANDLE_VALUE {
            return true;
        }
        let mut entry = PROCESSENTRY32W::default();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut next = Process32FirstW(h, &mut entry);
        let mut found = next == 0;
        while next != 0 {
            let end = entry
                .szExeFile
                .iter()
                .position(|&n| n == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
            if name.eq_ignore_ascii_case("TURZX.exe")
                || name.eq_ignore_ascii_case("UsbMonitorL.exe")
            {
                found = true;
                break;
            }
            next = Process32NextW(h, &mut entry);
        }
        CloseHandle(h);
        found
    }
}
#[test]
fn matches_reference() {
    let p = header(101, 456789, 102400u32.to_be_bytes());
    assert_eq!(&p, include_bytes!("../tests/header-v1.dat"));
    let mut a = [0u8; 512];
    a[0] = 102;
    a[1] = 200;
    assert!(ok(&a, 102));
    assert!(!ok(&a, 101));
    assert!(!ok(&[], 102));
    assert!(!ok(&a[..2], 102));
    a[1] = 0;
    assert!(!ok(&a, 102));
}
