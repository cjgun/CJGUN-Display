//! Desktop owns all paths. The webview can request a picker or send crop numbers only.
use crate::{
    clip::{Edit, Info},
    package, settings,
    stream::Background,
    studio::Studio,
};
use std::{
    fs,
    io::{BufRead, BufReader},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, String>;
fn helper() -> Result<Command> {
    let exe = std::env::current_exe()
        .map_err(|_| "Нет папки Display")?
        .with_file_name("CJGUN-Video.exe");
    let mut c = Command::new(exe);
    c.creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    Ok(c)
}
pub fn probe(source: &Path) -> Result<Info> {
    let mut child = helper()?
        .arg("--clip-info")
        .arg(source)
        .spawn()
        .map_err(|_| "Не найден CJGUN-Video.exe")?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => {
                return Err("Не удалось прочитать видео. Нужен MP4 с кодеком H.264.".into())
            }
            Ok(None) if start.elapsed() < Duration::from_secs(12) => {
                std::thread::sleep(Duration::from_millis(20))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Не удалось прочитать видео за 12 секунд".into());
            }
        }
    }
    serde_json::from_reader(child.stdout.take().unwrap()).map_err(|_| "Нет данных о ролике".into())
}
#[derive(Debug, Clone, Copy, serde::Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Apply,
    Theme,
    Mp4,
}
pub struct Job {
    pub action: Action,
    pub key: String,
    pub studio: Studio,
    child: Child,
    started: Instant,
    progress: Arc<AtomicU8>,
    temp: PathBuf,
    target: Option<PathBuf>,
}
impl Job {
    pub fn start(
        action: Action,
        owner: isize,
        key: String,
        studio: Studio,
        source: &Path,
        edit: Edit,
        wide: bool,
        fps: u32,
    ) -> Result<Option<Self>> {
        let target = match action {
            Action::Apply => None,
            _ => match settings::choose_file(owner, action == Action::Theme, true)? {
                None => return Ok(None),
                Some(path) => {
                    if path.exists() && path.canonicalize().ok() == source.canonicalize().ok() {
                        return Err("Укажите другой файл, чтобы сохранить исходник".into());
                    }
                    Some(path)
                }
            },
        };
        let dir = settings::directory().ok_or("Нет папки профиля")?;
        fs::create_dir_all(&dir).map_err(|_| "Не удалось создать папку профиля")?;
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let temp = dir.join(format!("clip-{}-{nonce}.mp4", std::process::id()));
        let mut child = helper()?
            .arg("--clip-render")
            .arg(source)
            .arg(&temp)
            .arg(serde_json::to_string(&edit).unwrap())
            .arg(if wide { "wide" } else { "vertical" })
            .arg(fps.to_string())
            .spawn()
            .map_err(|_| "Не удалось запустить обработку")?;
        let pipe = child.stdout.take().unwrap();
        let progress = Arc::new(AtomicU8::new(0));
        let p = progress.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(pipe).lines().map_while(|r| r.ok()) {
                if let Ok(value) = line.parse::<u8>() {
                    p.store(value.min(99), Ordering::Relaxed)
                }
            }
        });
        Ok(Some(Self {
            action,
            child,
            progress,
            temp,
            target,
            key,
            studio,
            started: Instant::now(),
        }))
    }
    pub fn percent(&self) -> u8 {
        self.progress.load(Ordering::Relaxed)
    }
    pub fn ready(&mut self) -> Result<bool> {
        match self.child.try_wait() {
            Ok(Some(s)) if s.success() => Ok(true),
            Ok(None) if self.started.elapsed() < Duration::from_secs(900) => Ok(false),
            _ => Err("Не удалось обработать MP4. Проверьте исходник и свободное место.".into()),
        }
    }
    pub fn finish(
        &self,
        slot: Option<crate::package::Slot>,
        scene: usize,
        wide: bool,
        black: bool,
    ) -> Result<Option<PathBuf>> {
        let dir = settings::directory().ok_or("Нет папки профиля")?;
        if fs::metadata(&self.temp)
            .map_err(|_| "Нет результата")?
            .len()
            > 128 * 1024 * 1024
        {
            return Err("Ролик больше 128 МиБ. Сократите длительность".into());
        }
        package::video_check(&self.temp)?;
        if self.action == Action::Mp4 {
            let path = self.target.as_ref().unwrap();
            let tmp = path.with_extension(format!("mp4.{}.tmp", std::process::id()));
            let mut out = fs::File::create_new(&tmp).map_err(|_| "Не удалось создать файл MP4")?;
            let save = || -> std::io::Result<()> {
                std::io::copy(&mut fs::File::open(&self.temp)?, &mut out)?;
                out.sync_all()?;
                drop(out);
                fs::rename(&tmp, path)
            };
            if save().is_err() {
                let _ = fs::remove_file(tmp);
                return Err("Не удалось сохранить MP4".into());
            }
            return Ok(None);
        }
        let path = self
            .target
            .clone()
            .unwrap_or_else(|| self.temp.with_extension("cjtheme"));
        package::active(&dir, slot, scene, wide, black)?.export_edit(
            &path,
            &dir,
            slot,
            scene,
            wide,
            &self.studio,
            Background::Movie,
            Some(&self.temp),
        )?;
        Ok((self.action == Action::Apply).then_some(path))
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_file(&self.temp);
        let _ = fs::remove_file(self.temp.with_extension("cjtheme"));
    }
}

#[test]
#[ignore = "isolated Windows lab with 640x360 test video and both binaries"]
fn windows_edit_clip() {
    use crate::{
        clip::{Fit, Preview},
        codec::Encoder,
    };
    let root = settings::directory().unwrap();
    assert!(root.join("test-only").is_file());
    let source = std::env::current_exe()
        .unwrap()
        .with_file_name("source.mp4");
    let original = fs::read(&source).unwrap();
    let info = probe(&source).unwrap();
    assert_eq!((info.width, info.height), (640, 360));
    let edit = Edit {
        fit: Fit::Cover,
        start: 550,
        end: 2550,
        turn: 1,
        x: -0.4,
        y: 0.,
        zoom: 1.1,
        speed: 1.5,
        brightness: 100,
    };
    assert!(edit.valid(info.duration));
    let mut preview = Encoder::preview().unwrap();
    let mut d = crate::data::sample(1);
    d["_clip"] = serde_json::to_value(Preview {
        source: source.clone(),
        edit,
    })
    .unwrap();
    let mut req = vec![1];
    serde_json::to_writer(
        &mut req,
        &(2, false, false, 250, d, false, Background::Movie),
    )
    .unwrap();
    let frame = preview.frame(req).unwrap();
    std::thread::sleep(Duration::from_millis(180));
    let moved = preview.frame(vec![1]).unwrap();
    assert_ne!(frame, moved);
    fs::write(root.join("clip.jpg"), moved).unwrap();
    drop(preview);
    let key = crate::studio::key(2, false);
    let mut studio = Studio::default();
    let mut design = crate::studio::Design::from_theme(
        &crate::Engine::new(crate::builtin(2, false).unwrap())
            .unwrap()
            .theme,
    );
    design.background = 89;
    studio.designs.insert(key.clone(), design);
    let mut job = Job::start(Action::Apply, 0, key, studio, &source, edit, false, 30)
        .unwrap()
        .unwrap();
    while !job.ready().unwrap() {
        std::thread::sleep(Duration::from_millis(40))
    }
    let path = job.finish(None, 2, false, false).unwrap().unwrap();
    let b = package::Package::stage(&root, false, &path, package::video_check).unwrap();
    assert!(b.paired() && b.has_video() && !b.first());
    assert_eq!(b.engine(false).unwrap().design.unwrap().background, 89);
    let mp4 = b.movie_path(&root, false, false).unwrap();
    let result = probe(&mp4).unwrap();
    assert_eq!((result.width, result.height), (480, 1920));
    assert!((1300..1370).contains(&result.duration));
    let orig = package::Package::stage(
        &root,
        true,
        &root.join("sample.cjtheme"),
        package::video_check,
    )
    .unwrap();
    let alt = orig.movie_path(&root, true, true).unwrap();
    let next = root.join("replaced.cjtheme");
    orig.export_edit(
        &next,
        &root,
        Some(true.into()),
        4,
        false,
        &Studio::default(),
        Background::Movie,
        Some(&mp4),
    )
    .unwrap();
    let before = fs::read(&mp4).unwrap();
    let both = package::Package::stage(&root, false, &next, package::video_check).unwrap();
    assert_eq!(
        fs::read(both.movie_path(&root, false, false).unwrap()).unwrap(),
        before
    );
    assert_eq!(
        fs::read(both.movie_path(&root, false, true).unwrap()).unwrap(),
        fs::read(alt).unwrap()
    );
    drop(job);
    assert!(!path.exists());
    assert_eq!(fs::read(&source).unwrap(), original);
}
