// USB35INCHIPSV2 (rev A) only. No WinUSB calls, no firmware/reset commands.
use crate::{
    theme::{Kind, Theme, Widget},
    Engine,
};
use std::io::{self, Write};
use tiny_skia::Pixmap;

pub fn layout(scene: usize, wide: bool, black: bool) -> Engine {
    let (width, height) = if wide { (480, 320) } else { (320, 480) };
    let accent = [
        [255, 126, 60],
        [55, 223, 246],
        [183, 142, 255],
        [84, 234, 157],
    ][scene.min(3)];
    let mut bg = Pixmap::new(width, height).unwrap();
    bg.fill(if black {
        tiny_skia::Color::BLACK
    } else {
        tiny_skia::Color::from_rgba8(8, 15, 24, 255)
    });
    let mut widgets = vec![];
    let mut text = |sensor: String, x, y, size, color, align, max_width| {
        widgets.push(Widget {
            sensor,
            x,
            y,
            color,
            kind: Kind::Text {
                size,
                align,
                unit: true,
                max_width,
            },
        })
    };
    text("TIME".into(), 14, 40, 32, accent, 0, 150);
    text(
        "DATE".into(),
        width as u16 - 14,
        38,
        18,
        [200, 218, 237],
        2,
        132,
    );
    for i in 0..8u16 {
        let x = if wide { 14 + i % 2 * 238 } else { 14 };
        let y = if wide { 76 + i / 2 * 64 } else { 81 + i * 51 };
        let span = if wide { 212 } else { 292 };
        text(
            format!("CAP_{i}"),
            x,
            y,
            if wide { 14 } else { 16 },
            [166, 194, 217],
            0,
            if wide { span } else { 152 },
        );
        text(
            format!("SLOT_{i}"),
            x + span,
            if wide { y + 27 } else { y + 16 },
            22,
            [242, 249, 255],
            2,
            if wide { span } else { 140 },
        );
    }
    for i in 0..8u16 {
        widgets.push(Widget {
            sensor: format!("SLOT_{i}"),
            x: if wide { 14 + i % 2 * 238 } else { 14 },
            y: if wide { 109 + i / 2 * 64 } else { 104 + i * 51 },
            color: accent,
            kind: Kind::Chart {
                width: if wide { 212 } else { 292 },
                height: 7,
            },
        });
    }
    Engine::from_parts(
        Theme {
            width,
            height,
            widgets,
            version: 1,
            seconds: false,
            name: "Компакт".into(),
        },
        bg,
    )
}
#[derive(Clone)]
pub struct Frame {
    wide: bool,
    flip: bool,
    pixels: Vec<u8>,
}
impl Frame {
    pub fn new(wide: bool, flip: bool, rgba: &[u8]) -> Self {
        let mut pixels = Vec::with_capacity(320 * 480 * 2);
        for p in rgba.chunks_exact(4) {
            let word = ((p[0] as u16 >> 3) << 11) | ((p[1] as u16 >> 2) << 5) | (p[2] as u16 >> 3);
            pixels.extend_from_slice(&word.to_le_bytes());
        }
        Self { wide, flip, pixels }
    }
    fn size(&self) -> (usize, usize) {
        if self.wide {
            (480, 320)
        } else {
            (320, 480)
        }
    }
    fn orientation(&self) -> [u8; 16] {
        let (w, h) = self.size();
        let mut msg = [0u8; 16];
        msg[5] = 121;
        msg[6] = 100 + 2 * self.wide as u8 + self.flip as u8;
        msg[7..9].copy_from_slice(&(w as u16).to_be_bytes());
        msg[9..11].copy_from_slice(&(h as u16).to_be_bytes());
        msg
    }
    fn send(&self, old: Option<&Self>, out: &mut impl Write) -> io::Result<usize> {
        let (w, h) = self.size();
        if self.pixels.len() != 2 * w * h {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let old = old.filter(|p| p.wide == self.wide && p.flip == self.flip);
        let mut bytes = 0;
        if old.is_none() {
            out.write_all(&self.orientation())?;
            bytes += 16;
        }
        // Transmit only changed rectangles. Four scanlines per serial write.
        let mut y = 0;
        while y < h {
            let bottom = if old.is_some() { (y + 32).min(h) } else { h };
            let (mut left, mut right) = (0, w);
            if let Some(prev) = old {
                left = w;
                right = 0;
                for row in y..bottom {
                    let start = 2 * w * row;
                    let a = &self.pixels[start..start + 2 * w];
                    let b = &prev.pixels[start..start + 2 * w];
                    if a != b {
                        left = left.min(a.iter().zip(b).position(|(u, v)| u != v).unwrap() / 2);
                        right =
                            right.max(a.iter().zip(b).rposition(|(u, v)| u != v).unwrap() / 2 + 1);
                    }
                }
            }
            if left < right {
                out.write_all(&command(197, left, y, right - 1, bottom - 1))?;
                let mut buffer = Vec::with_capacity((right - left) * 8);
                for row in y..bottom {
                    buffer.extend_from_slice(
                        &self.pixels[2 * (row * w + left)..2 * (row * w + right)],
                    );
                    if (row + 1) % 4 == 0 {
                        out.write_all(&buffer)?;
                        buffer.clear();
                    }
                }
                bytes += 6 + 2 * (right - left) * (bottom - y);
            }
            y = bottom;
        }
        Ok(bytes)
    }
}
fn command(code: u8, x: usize, y: usize, x2: usize, y2: usize) -> [u8; 6] {
    let bits = ((x as u64) << 30) | ((y as u64) << 20) | ((x2 as u64) << 10) | y2 as u64;
    let mut cmd = [0; 6];
    cmd[..5].copy_from_slice(&bits.to_be_bytes()[3..]);
    cmd[5] = code;
    cmd
}
#[cfg(windows)]
pub struct Serial {
    file: std::fs::File,
    last: Option<std::sync::Arc<Frame>>,
}
#[cfg(windows)]
impl Serial {
    pub fn open(identity: &mut Option<std::ffi::OsString>) -> crate::theme::Result<Self> {
        use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
        use windows_sys::Win32::Devices::Communication::*;
        let ports = crate::sensors::ports()?;
        if ports.len() != 1 {
            return Err("Подключите одну 3,5″ USB35INCHIPSV2".into());
        }
        let port = &ports[0];
        if identity
            .as_ref()
            .is_some_and(|s| s != std::ffi::OsStr::new(port))
        {
            return Err("Порт панели изменился".into());
        }
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(format!(r"\\.\{port}"))
            .map_err(|_| "COM-порт занят")?;
        unsafe {
            let h = file.as_raw_handle();
            let mut cfg: DCB = std::mem::zeroed();
            cfg.DCBlength = std::mem::size_of::<DCB>() as u32;
            if GetCommState(h, &mut cfg) == 0 {
                return Err("Ошибка чтения параметров COM".into());
            }
            cfg.BaudRate = 115200;
            cfg.ByteSize = 8;
            cfg.Parity = NOPARITY;
            cfg.StopBits = ONESTOPBIT;
            cfg._bitfield = 1 | 4 | (1 << 4) | (2 << 12); // binary, CTS, DTR enabled, RTS handshake
            let timeouts = COMMTIMEOUTS {
                WriteTotalTimeoutConstant: 1800,
                ..Default::default()
            };
            if SetCommState(h, &cfg) == 0 || SetCommTimeouts(h, &timeouts) == 0 {
                return Err("Ошибка настройки COM".into());
            }
        }
        *identity = Some(port.into());
        Ok(Self { file, last: None })
    }
    pub fn send(
        &mut self,
        brightness: Option<u8>,
        frame: Option<std::sync::Arc<Frame>>,
    ) -> crate::theme::Result<usize> {
        if let Some(v) = brightness {
            let value = (100 - v.clamp(1, 100)) as usize * 255 / 100;
            self.file
                .write_all(&command(110, value, 0, 0, 0))
                .map_err(|_| "Ошибка яркости COM")?;
        }
        let Some(f) = frame else { return Ok(0) };
        let n = f
            .send(self.last.as_deref(), &mut self.file)
            .map_err(|_| "Не удалось записать кадр на 3,5″")?;
        self.last = Some(f);
        Ok(n)
    }
}
#[test]
fn compact_protocol() {
    let mut a = Frame::new(false, false, &[255, 0, 0, 255].repeat(320 * 480));
    let mut out = vec![];
    assert_eq!(a.send(None, &mut out).unwrap(), 307222);
    assert_eq!(&out[5..11], &[121, 100, 1, 64, 1, 224]);
    assert_eq!(&out[16..24], &[0, 0, 4, 253, 223, 197, 0, 248]);
    out.clear();
    assert_eq!(a.send(Some(&a), &mut out).unwrap(), 0);
    let old = a.clone();
    a.pixels[1234] = 1;
    assert_eq!(a.send(Some(&old), &mut out).unwrap(), 70);
    a.flip = true;
    out.clear();
    assert_eq!(a.send(Some(&old), &mut out).unwrap(), 307222);
    assert_eq!(out[6], 101);
    for wide in [false, true] {
        let mut engine = layout(2, wide, true);
        let mut d = crate::data::sample(0);
        crate::data::clock(&mut d, false);
        engine.update(&d);
        assert_eq!(engine.screen_rgba().len(), 320 * 480 * 4);
        if let Some(dir) = std::env::var_os("DISPLAY_LAYOUT_CHECK") {
            std::fs::write(
                std::path::Path::new(&dir).join(if wide { "small-wide.png" } else { "small.png" }),
                engine.png(),
            )
            .unwrap();
        }
    }
}
