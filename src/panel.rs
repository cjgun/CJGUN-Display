//! Wire format compatible with Turing USB v1, 8.8-inch only.
//! Protocol reference and provenance of turing-v1.bin in CREDITS.md.
use crate::theme::Result;
use cbc::cipher::{block_padding::NoPadding, BlockEncryptMut, KeyIvInit};
use chrono::{Local, Timelike};
use nusb::{
    transfer::{Buffer, Bulk, In, Out, TransferError},
    Endpoint, MaybeFuture,
};
use std::time::{Duration, Instant};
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
    streaming: bool,
    out: Endpoint<Bulk, Out>,
    input: Endpoint<Bulk, In>,
}
fn ok(a: &[u8], op: u8) -> bool {
    a.len() == 512 && a[0] == op && a[1] == 200
}
// The panel terminates each full 512-byte acknowledgement with a zero-length
// USB packet. WinUSB may deliver it as a separate read, even after reopening.
type ReadResult = std::result::Result<Buffer, TransferError>;
const MAX_READS: usize = 32;

fn drain_pending(mut read: impl FnMut(Duration) -> ReadResult) -> Result<()> {
    for _ in 0..MAX_READS {
        match read(Duration::from_millis(80)) {
            Ok(_) => continue,
            // nusb cancels the submitted transfer when its blocking timeout expires.
            Err(TransferError::Cancelled) => return Ok(()),
            Err(e) => return Err(format!("Ошибка чтения USB перед подключением ({e})")),
        }
    }
    Err("Панель продолжает отправлять данные. Проверьте другие программы.".into())
}

fn await_reply(op: u8, mut read: impl FnMut(Duration) -> ReadResult) -> Result<u8> {
    let deadline = Instant::now() + TIMEOUT;
    let mut previous = None;
    for _ in 0..MAX_READS {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        let reply = match read(remaining) {
            Ok(b) => b,
            Err(TransferError::Cancelled) => break,
            Err(e) => return Err(format!("Ошибка чтения USB для команды {op} ({e})")),
        };
        if reply.is_empty() {
            continue;
        }
        if reply.len() != 512 {
            return Err(format!(
                "Команда {op}. Неполный ответ USB ({} байт)",
                reply.len()
            ));
        }
        if reply[0] != op {
            previous = Some(reply[0]);
            continue;
        }
        if !ok(&reply, op) {
            return Err(format!("Панель отклонила команду {op}. Код {}", reply[1]));
        }
        return Ok(reply[8]);
    }
    Err(match previous {
        Some(id) => format!("Нет ответа на команду {op}. Получен ответ на команду {id}"),
        None => format!("Нет ответа USB на команду {op}"),
    })
}

impl Panel {
    pub fn open(identity: &mut Option<std::ffi::OsString>) -> Result<Self> {
        let mut dev = devices()?;
        if dev.len() != 1 {
            return Err("Подключите ровно одну панель TURZX 8,8 дюйма".into());
        }
        let info = dev.remove(0);
        #[cfg(windows)]
        let id = info.instance_id().to_os_string();
        #[cfg(not(windows))]
        let id = std::ffi::OsString::from(format!("{}-{:?}", info.bus_id(), info.port_chain()));
        if identity.as_ref().is_some_and(|original| original != &id) {
            return Err("Подключена другая панель. Для смены остановите вывод.".into());
        }
        *identity = Some(id);
        let d = info
            .open()
            .wait()
            .map_err(|_| "Панель занята или недоступна. Закройте TURZX и проверьте WinUSB.")?;
        let i = d
            .claim_interface(0)
            .wait()
            .map_err(|_| "Панель занята. Проверьте другие копии Display и TURZX.")?;
        let mut panel = Self {
            jpeg_layer: false,
            streaming: false,
            out: i.endpoint::<Bulk, Out>(1).map_err(|e| e.to_string())?,
            input: i.endpoint::<Bulk, In>(0x81).map_err(|e| e.to_string())?,
        };
        drain_pending(|timeout| panel.read_packet(timeout))?;
        panel.command(10, [0; 4], &[])?;
        std::thread::sleep(Duration::from_millis(200));
        Ok(panel)
    }
    fn read_packet(&mut self, timeout: Duration) -> ReadResult {
        self.input
            .transfer_blocking(Buffer::new(512), timeout)
            .into_result()
    }
    fn command(&mut self, op: u8, arg: [u8; 4], payload: &[u8]) -> Result<()> {
        self.exchange(op, arg, payload).map(|_| ())
    }
    fn exchange(&mut self, op: u8, arg: [u8; 4], payload: &[u8]) -> Result<u8> {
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
        await_reply(op, |timeout| self.read_packet(timeout))
    }
    pub fn begin_stream(&mut self, fps: u32) -> Result<()> {
        if !matches!(fps, 10 | 15 | 20 | 30) {
            return Err("Недопустимая частота".into());
        }
        self.command(111, [0; 4], &[])?;
        self.command(112, [0; 4], &[])?;
        self.clear_overlay()?;
        self.command(15, [fps as u8, 0, 0, 0], &[])?;
        self.streaming = true;
        Ok(())
    }
    pub fn send_video(&mut self, bytes: &[u8]) -> Result<u8> {
        if !self.streaming || !crate::stream::valid_frame(bytes, false) {
            return Err("Некорректный кадр H.264".into());
        }
        let mut depth = 0;
        for chunk in bytes.chunks(crate::stream::BLOCK) {
            let limit = Instant::now() + Duration::from_millis(1200);
            depth = self.exchange(122, [0; 4], &[])?;
            while depth > 2 {
                if Instant::now() >= limit {
                    return Err("Очередь видео не освобождается".into());
                }
                std::thread::sleep(Duration::from_millis(16));
                depth = self.exchange(122, [0; 4], &[])?;
            }
            self.command(121, (chunk.len() as u32).to_be_bytes(), chunk)?;
        }
        Ok(depth)
    }
    pub fn end_stream(&mut self) -> Result<()> {
        if !self.streaming {
            return Ok(());
        }
        self.streaming = false;
        let stop = self.command(123, [0; 4], &[]);
        let clear = self.command(111, [0; 4], &[]);
        stop.and(clear)
    }
    fn clear_overlay(&mut self) -> Result<()> {
        let clear = tiny_skia::Pixmap::new(480, 1920)
            .unwrap()
            .encode_png()
            .unwrap();
        self.command(102, (clear.len() as u32).to_be_bytes(), &clear)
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
            self.clear_overlay()?;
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
                || name.eq_ignore_ascii_case("UsbMonitor.exe")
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

#[cfg(test)]
mod tests {
    use super::*;
    fn packet(id: u8, status: u8) -> Buffer {
        let mut bytes = vec![0u8; 512];
        bytes[..2].copy_from_slice(&[id, status]);
        bytes.into()
    }
    #[test]
    fn replay_winusb_queue() {
        let mut previous = [
            Buffer::new(0),
            packet(10, 200),
            Buffer::new(0),
            packet(14, 200),
            Buffer::new(0),
            packet(102, 200),
            Buffer::new(0),
        ]
        .into_iter();
        drain_pending(|_| previous.next().ok_or(TransferError::Cancelled)).unwrap();
        assert_eq!(previous.len(), 0);
        let mut replies = [
            packet(10, 200),
            Buffer::new(0),
            packet(14, 200),
            Buffer::new(0),
            packet(102, 200),
            Buffer::new(0),
            packet(102, 200),
        ]
        .into_iter();
        for op in [10, 14, 102, 102] {
            await_reply(op, |_| replies.next().ok_or(TransferError::Cancelled)).unwrap();
        }
        assert_eq!(replies.len(), 0);
    }
    #[test]
    fn skip_stale_but_never_confirm_wrong_command() {
        let mut replies = [packet(10, 200), Buffer::new(0), packet(14, 200)].into_iter();
        await_reply(14, |_| replies.next().ok_or(TransferError::Cancelled)).unwrap();
        assert!(await_reply(14, |_| Ok(packet(10, 200))).is_err());
        assert!(await_reply(14, |_| Ok(packet(14, 201)))
            .unwrap_err()
            .contains("201"));
        assert!(await_reply(14, |_| Ok(vec![14u8, 200].into())).is_err());
    }
    #[test]
    fn empty_reads_are_bounded_and_disconnects_are_errors() {
        let mut count = 0;
        assert!(await_reply(14, |_| {
            count += 1;
            Ok(Buffer::new(0))
        })
        .is_err());
        assert_eq!(count, MAX_READS);
        assert!(await_reply(10, |_| Err(TransferError::Cancelled)).is_err());
        assert!(drain_pending(|_| Ok(Buffer::new(0))).is_err());
        assert!(drain_pending(|_| Err(TransferError::Disconnected)).is_err());
    }
}
