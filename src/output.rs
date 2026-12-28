// One in-flight frame. The render worker holds the newest sample while USB is busy.
use crate::{
    codec::Encoder,
    panel::{self, Panel},
    stream::{Options, OutputMode},
};
use std::sync::{
    mpsc::{sync_channel, SyncSender},
    Arc,
};
use std::time::Instant;

pub struct Transfer {
    pub compact: bool,
    pub small: Option<Arc<crate::compact::Frame>>,
    pub open: bool,
    pub resume: bool,
    pub once: bool,
    pub close: bool,
    pub release: bool,
    pub brightness: Option<u8>,
    pub frame: Option<Arc<Vec<u8>>>,
    pub video: Options,
    pub sample: Arc<Vec<u8>>,
}
#[derive(Default, Debug, Clone, serde::Serialize)]
pub struct Status {
    pub fps: u32,
    pub encoder: String,
    pub cached: bool,
    pub depth: u8,
    pub bytes: usize,
    pub fallback: String,
    pub encode_us: u128,
}
pub type Reply = Result<(bool, u128, bool, Status), String>;

#[derive(Default)]
struct Session {
    serial: Option<crate::compact::Serial>,
    device: Option<Panel>,
    encoder: Option<Encoder>,
    previous: Option<Arc<Vec<u8>>>,
    status: Status,
}
impl Session {
    fn end(&mut self) -> Result<(), String> {
        self.encoder = None;
        self.previous = None;
        if let Some(panel) = self.device.as_mut() {
            panel.end_stream()?;
        }
        Ok(())
    }
    fn video_frame(&mut self, job: &Transfer) -> Result<(Vec<u8>, bool), String> {
        let mut fallback = String::new();
        if self.encoder.is_none() {
            if job.video.mode != OutputMode::Cpu {
                match Encoder::start(job.video.mode, job.video.fps) {
                    Ok(enc) => self.encoder = Some(enc),
                    Err(_) => {
                        let name = match job.video.mode {
                            OutputMode::Nvidia => "NVIDIA",
                            OutputMode::Amd => "AMD",
                            OutputMode::Intel => "Intel",
                            _ => "GPU",
                        };
                        fallback = format!("{name} недоступен. Вывод через CPU")
                    }
                }
            }
            if self.encoder.is_none() {
                self.encoder = Some(Encoder::start(OutputMode::Cpu, job.video.fps)?);
            }
            self.status.fallback = fallback;
        }
        let fresh = self
            .previous
            .as_ref()
            .is_none_or(|old| !Arc::ptr_eq(old, &job.sample));
        let input = if fresh {
            job.sample.as_ref().clone()
        } else {
            Vec::new()
        };
        let mut init = self.previous.is_none();
        let enc = self.encoder.as_mut().unwrap();
        let packet = match enc.frame(input) {
            Ok(bytes) => bytes,
            Err(e) if enc.hw => {
                self.end()?;
                self.status.fallback = format!("{e}. Переход на CPU");
                let mut cpu = Encoder::start(OutputMode::Cpu, job.video.fps.min(15))?;
                let packet = cpu.frame(job.sample.as_ref().clone())?;
                self.encoder = Some(cpu);
                init = true;
                packet
            }
            Err(e) => return Err(e),
        };
        let enc = self.encoder.as_ref().unwrap();
        self.status.encoder.clone_from(&enc.ready.name);
        self.status.cached = enc.ready.cached;
        self.status.fps = enc.ready.fps;
        self.status.bytes = packet.len();
        self.previous = Some(job.sample.clone());
        Ok((packet, init))
    }
    fn send(&mut self, job: &Transfer, identity: &mut Option<std::ffi::OsString>) -> Reply {
        if job.compact {
            if job.close {
                return Ok((false, 0, true, Status::default()));
            }
            if job.open {
                if !job.resume {
                    *identity = None
                }
                if panel::vendor_running() {
                    return Err("Закройте UsbMonitor".into());
                }
                self.serial = Some(crate::compact::Serial::open(identity)?);
            }
            let at = Instant::now();
            let n = self
                .serial
                .as_mut()
                .ok_or("COM-порт закрыт")?
                .send(job.brightness, job.small.clone())?;
            if n > 0 {
                self.status.bytes = n
            }
            return Ok((n > 0, at.elapsed().as_millis(), false, self.status.clone()));
        }
        if job.close {
            let was_video = self.encoder.is_some();
            self.end()?;
            if was_video {
                if let (Some(panel), Some(frame)) = (&mut self.device, &job.frame) {
                    panel.image(frame)?
                }
            }
            return Ok((false, 0, true, Status::default()));
        }
        if job.open {
            if !job.resume {
                *identity = None
            }
            if panel::vendor_running() {
                return Err("Сначала закройте TURZX".into());
            }
            self.device = Some(Panel::open(identity)?);
        }
        let panel = self.device.as_mut().ok_or("Панель не подключена")?;
        if let Some(n) = job.brightness {
            panel.brightness(n)?
        }
        let Some(frame) = &job.frame else {
            return Ok((false, 0, false, self.status.clone()));
        };
        if !job.once && job.video.mode != OutputMode::Still {
            let at = Instant::now();
            let video = self.video_frame(job).and_then(|(packet, init)| {
                self.status.encode_us = at.elapsed().as_micros();
                let panel = self.device.as_mut().unwrap();
                if init {
                    panel.begin_stream(self.status.fps)?;
                }
                let start = Instant::now();
                self.status.depth = panel.send_video(&packet)?;
                Ok(start.elapsed().as_millis())
            });
            match video {
                Ok(ms) => return Ok((true, ms, false, self.status.clone())),
                Err(e) => {
                    let ended = self.end();
                    self.status = Status {
                        fallback: format!("{} · Возврат к кадрам", ended.err().unwrap_or(e)),
                        ..Default::default()
                    };
                }
            }
        }
        let start = Instant::now();
        self.device.as_mut().unwrap().image(frame)?;
        Ok((
            true,
            start.elapsed().as_millis(),
            false,
            self.status.clone(),
        ))
    }
}

pub fn spawn(done: impl Fn(Reply) -> bool + Send + 'static) -> SyncSender<Transfer> {
    let (tx, rx) = sync_channel::<Transfer>(1);
    std::thread::spawn(move || {
        let mut session = Session::default();
        let mut identity = None;
        while let Ok(job) = rx.recv() {
            if job.open && job.resume {
                let _ = session.end();
                session = Session::default();
            }
            let result = session.send(&job, &mut identity);
            if (job.close && !job.release) || job.once {
                identity = None;
            }
            if job.once || job.close || result.is_err() {
                let _ = session.end();
                session = Session::default();
            }
            if !done(result) {
                break;
            }
        }
        let _ = session.end();
    });
    tx
}
