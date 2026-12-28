// Keep drivers outside the process that owns the USB handle.
use crate::stream::{read_message, valid_frame, write_message, OutputMode, Ready};
use std::{
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::mpsc::{sync_channel, Receiver, SyncSender},
    time::Duration,
};

pub struct Encoder {
    child: Child,
    tx: SyncSender<Vec<u8>>,
    rx: Receiver<Vec<u8>>,
    pub ready: Ready,
    pub hw: bool,
    first: bool,
}
impl Drop for Encoder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Encoder {
    pub fn start(mode: OutputMode, fps: u32) -> Result<Self, String> {
        let kind = match mode {
            OutputMode::Still => return Err("Режим без кодировщика".into()),
            OutputMode::Auto => "gpu",
            OutputMode::Nvidia => "nvidia",
            OutputMode::Amd => "amd",
            OutputMode::Intel => "intel",
            OutputMode::Cpu => "cpu",
        };
        let hw = mode != OutputMode::Cpu;
        let path = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("CJGUN-Video.exe");
        let result = Self::launch(&path, kind, fps, hw);
        if result.is_ok() || !matches!(mode, OutputMode::Amd | OutputMode::Intel | OutputMode::Auto)
        {
            return result;
        }
        let Some(_hint) = crate::shell::GpuHint::integrated(&path) else {
            return result;
        };
        Self::launch(&path, kind, fps, hw)
    }
    fn launch(path: &std::path::Path, kind: &str, fps: u32, hw: bool) -> Result<Self, String> {
        let mut command = Command::new(path);
        if kind == "preview" {
            command.arg("--preview");
        } else {
            command.args(["--stream", kind, &fps.to_string()]);
        }
        let mut child = command
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Не запустился CJGUN-Video.exe")?;
        let mut sender = child.stdin.take().unwrap();
        let mut reader = child.stdout.take().unwrap();
        let (tx, requests) = sync_channel::<Vec<u8>>(1);
        let (answers, rx) = sync_channel(1);
        let mut session = Self {
            child,
            tx,
            rx,
            ready: Ready {
                name: String::new(),
                cached: false,
                fps,
            },
            hw,
            first: true,
        };
        std::thread::spawn(move || {
            while let Ok(msg) = read_message(&mut reader) {
                if answers.send(msg).is_err() {
                    break;
                }
                let Ok(frame) = requests.recv() else { break };
                if write_message(&mut sender, &frame).is_err() {
                    break;
                }
            }
        });
        let info = session
            .rx
            .recv_timeout(Duration::from_secs(6))
            .map_err(|_| "Кодировщик недоступен")?;
        session.ready =
            serde_json::from_slice(&info).map_err(|_| "Версия CJGUN-Video не подходит")?;
        if !matches!(session.ready.fps, 10 | 15 | 20 | 30) || session.ready.fps > fps {
            return Err("Неожиданная частота видео".into());
        }
        Ok(session)
    }
    pub fn preview() -> Result<Self, String> {
        let file = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("CJGUN-Video.exe");
        let s = Self::launch(&file, "preview", 30, false)?;
        if s.ready.name != "preview" {
            return Err("Проверьте версию CJGUN-Video".into());
        }
        Ok(s)
    }
    pub fn frame(&mut self, data: Vec<u8>) -> Result<Vec<u8>, String> {
        self.tx
            .try_send(data)
            .map_err(|_| "Ошибка передачи данных кодировщику")?;
        let result = self
            .rx
            .recv_timeout(Duration::from_millis(1800))
            .map_err(|_| "Нет ответа от кодировщика")?;
        if self.ready.name == "preview" {
            if !result.starts_with(&[255, 216]) || !result.ends_with(&[255, 217]) {
                return Err("Ошибка кадра просмотра".into());
            }
        } else if !valid_frame(&result, self.first) {
            return Err("Ошибочный пакет H.264".into());
        }
        self.first = false;
        Ok(result)
    }
}

#[test]
#[ignore = "explicit hardware test with a connected panel"]
fn panel_test() {
    use crate::{data, panel, settings, Engine};
    use std::time::{Duration, Instant};
    assert_eq!(std::env::var("DISPLAY_PANEL_TEST").as_deref(), Ok("8.8"));
    let cfg = settings::Settings::load(&settings::directory().unwrap());
    assert!(!cfg.compact);
    assert_eq!(cfg.scene, 1);
    let mut enc = Encoder::start(OutputMode::Cpu, 15).unwrap();
    let mut readings = data::System::default();

    let mut current = readings.capture(true, true, true, false, false, false);
    data::clock(&mut current, true);
    let message = |d: &serde_json::Value| {
        serde_json::to_vec(&(
            cfg.scene,
            cfg.landscape,
            cfg.flip,
            cfg.interval,
            d,
            cfg.black,
            cfg.video.background,
        ))
        .unwrap()
    };
    let mut frame = enc.frame(message(&current)).unwrap();
    println!("video ready {} bytes", frame.len());
    assert!(!panel::vendor_running());
    let mut dev = panel::Panel::open(&mut None).unwrap();
    dev.brightness(cfg.brightness).unwrap();
    let test = (|| -> Result<(), String> {
        dev.begin_stream(enc.ready.fps)?;
        let start = Instant::now();
        for n in 0..75 {
            let at = Instant::now();
            let depth = dev.send_video(&frame)?;
            if n % 15 == 0 {
                println!(
                    "n {n}, queue {depth}, USB {}ms, {} bytes",
                    at.elapsed().as_millis(),
                    frame.len()
                );
            }
            let next = start + Duration::from_secs_f64((n + 1) as f64 / 15.);
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
            frame = if n % 4 == 3 {
                current = readings.capture(true, true, true, false, false, false);
                data::clock(&mut current, true);
                enc.frame(message(&current))?
            } else {
                enc.frame(Vec::new())?
            };
        }
        println!("75 frames acknowledged in {:?}", start.elapsed());
        Ok(())
    })();
    let stop = dev.end_stream();
    let mut preview = Engine::new(crate::builtin(cfg.scene, cfg.landscape).unwrap()).unwrap();
    preview.background(cfg.scene, cfg.black).unwrap();
    preview.update(&current);
    preview.prepare(cfg.flip);
    let png = preview.packet(&mut false).unwrap();
    let restored = dev.image(&png);
    println!("video {test:?}, stop {stop:?}, restored {restored:?}");
    restored.unwrap();
    test.unwrap();
    stop.unwrap();
}
