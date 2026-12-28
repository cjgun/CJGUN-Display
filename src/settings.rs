use crate::{metrics, SCENES};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    pub video: crate::stream::Options,
    pub scene: usize,
    pub package: Option<crate::package::Slot>,
    pub brightness: u8,
    pub interval: u64,
    pub flip: bool,
    pub compact: bool,
    pub black: bool,
    pub landscape: bool,
    pub slots: metrics::Slots,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            video: Default::default(),
            scene: 2,
            package: None,
            brightness: 40,
            interval: 1000,
            flip: false,
            black: false,
            compact: false,
            landscape: false,
            slots: metrics::defaults(),
        }
    }
}
pub fn valid_rate(ms: u64) -> bool {
    matches!(ms, 250 | 500 | 1000 | 2000 | 5000)
}
pub fn directory() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("CJGUN/Display"))
}
pub(crate) fn read(path: &Path, limit: u64) -> Option<Vec<u8>> {
    use io::Read;
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= limit).then_some(bytes)
}
pub fn save(name: &str, bytes: &[u8]) -> io::Result<()> {
    let dir = directory().ok_or(io::ErrorKind::NotFound)?;
    write(&dir, name, bytes)
}
fn write(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let temp = dir.join(format!("{name}.{}.tmp", std::process::id()));
    fs::write(&temp, bytes)?;
    fs::rename(temp, dir.join(name))
}
impl Settings {
    pub fn load(dir: &Path) -> Self {
        let mut s = read(&dir.join("settings.json"), 4096)
            .and_then(|b| serde_json::from_slice::<Self>(&b).ok())
            .unwrap_or_else(|| {
                let slots = read(&dir.join("layout.json"), 2048)
                    .and_then(|b| serde_json::from_slice(&b).ok())
                    .unwrap_or_else(metrics::defaults);
                Self {
                    slots,
                    ..Self::default()
                }
            });
        if !s.video.valid() {
            s.video = Default::default();
        }
        if s.scene == SCENES.len() && s.compact {
            s.compact = false;
        }
        if s.scene > SCENES.len() {
            s.scene = 2
        }
        if !(1..=100).contains(&s.brightness) {
            s.brightness = 40
        }
        if !valid_rate(s.interval) {
            s.interval = 1000
        }
        if !metrics::valid(&s.slots) {
            s.slots = metrics::defaults()
        }
        s
    }
    pub fn store(&self) -> io::Result<()> {
        save("settings.json", &serde_json::to_vec(self)?)
    }
}

#[test]
fn profile_round_trip() {
    let dir = std::env::temp_dir().join(format!("cjgun-settings-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut s = Settings::default();
    s.slots.swap(0, 1);
    write(&dir, "layout.json", &serde_json::to_vec(&s.slots).unwrap()).unwrap();
    assert_eq!(Settings::load(&dir), s);
    s.scene = 4;
    s.interval = 250;
    s.brightness = 66;
    s.flip = true;
    s.black = true;
    s.video.background = crate::stream::Background::Aurora;
    s.video.mode = crate::stream::OutputMode::Nvidia;
    s.landscape = true;
    write(&dir, "settings.json", &serde_json::to_vec(&s).unwrap()).unwrap();
    assert_eq!(Settings::load(&dir), s);
    write(
        &dir,
        "settings.json",
        br#"{"scene":68,"interval":1,"brightness":0}"#,
    )
    .unwrap();
    assert_eq!(Settings::load(&dir), Settings::default());
    write(&dir, "settings.json", b"{").unwrap();
    assert_eq!(Settings::load(&dir).slots, s.slots);
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(windows)]
pub fn choose_file(owner: isize, theme: bool, save: bool) -> Result<Option<PathBuf>, String> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut name = vec![0u16; 32768];
    let filter: Vec<_> = if theme {
        "CJGUN Display (*.cjtheme)\0*.cjtheme\0\0"
    } else {
        "MP4 (H.264)\0*.mp4\0\0"
    }
    .encode_utf16()
    .collect();
    let mut dlg: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    dlg.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    dlg.lpstrFile = name.as_mut_ptr();
    dlg.nMaxFile = name.len() as u32;
    dlg.lpstrFilter = filter.as_ptr();
    dlg.nFilterIndex = 1;
    dlg.hwndOwner = owner as _;
    let title: Vec<u16> = if save && !theme {
        "Сохранить видеофон MP4\0"
    } else if save {
        "Сохранить тему CJGUN Display v2\0"
    } else if theme {
        "Открыть тему CJGUN Display\0"
    } else {
        "Выбрать видеофон MP4\0"
    }
    .encode_utf16()
    .collect();
    dlg.lpstrTitle = title.as_ptr();
    use std::os::windows::ffi::OsStrExt;
    let initial = std::env::current_exe()
        .ok()
        .map(|p| p.with_file_name("themes"))
        .filter(|p| p.is_dir())
        .map(|p| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>());
    if let Some(path) = initial.as_ref() {
        dlg.lpstrInitialDir = path.as_ptr();
    }

    let ext: Vec<_> = if theme { "cjtheme\0" } else { "mp4\0" }
        .encode_utf16()
        .collect();
    dlg.lpstrDefExt = ext.as_ptr();
    dlg.Flags = OFN_NOCHANGEDIR
        | OFN_PATHMUSTEXIST
        | OFN_EXPLORER
        | if save {
            OFN_OVERWRITEPROMPT
        } else {
            OFN_FILEMUSTEXIST
        };
    if unsafe {
        if save {
            GetSaveFileNameW(&mut dlg)
        } else {
            GetOpenFileNameW(&mut dlg)
        }
    } == 0
    {
        return if unsafe { CommDlgExtendedError() } == 0 {
            Ok(None)
        } else {
            Err("Ошибка диалога Windows".into())
        };
    }
    let end = name.iter().position(|&n| n == 0).unwrap_or(name.len());
    let path = PathBuf::from(std::ffi::OsString::from_wide(&name[..end]));
    if theme
        && !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("cjtheme"))
    {
        return Err("Выберите файл .cjtheme".into());
    }
    if !theme
        && !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("mp4"))
    {
        return Err("Выберите файл .mp4".into());
    }
    Ok(Some(path))
}
#[cfg(windows)]
pub fn choose_movie(owner: isize) -> Result<bool, String> {
    use std::io::Read;
    let Some(path) = choose_file(owner, false, false)? else {
        return Ok(false);
    };
    let mut src = fs::File::open(&path).map_err(|_| "Не удалось открыть MP4")?;
    let mut head = [0; 12];
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("mp4"))
        || src.read_exact(&mut head).is_err()
        || &head[4..8] != b"ftyp"
    {
        return Err("Нужен файл MP4".into());
    }
    const LIMIT: u64 = 128 * 1024 * 1024;
    if src.metadata().map_err(|_| "Ошибка MP4")?.len() > LIMIT {
        return Err("MP4 больше 128 МиБ".into());
    }
    let dir = directory().ok_or("Нет папки настроек")?;
    let copy = || -> io::Result<()> {
        use std::io::Seek;
        src.rewind()?;
        fs::create_dir_all(&dir)?;
        let temp = dir.join(format!("movie-{}.tmp", std::process::id()));
        let mut dst = fs::File::create(&temp)?;
        let n = std::io::copy(&mut src.take(LIMIT + 1), &mut dst)?;
        drop(dst);
        if n > LIMIT {
            let _ = fs::remove_file(temp);
            return Err(io::ErrorKind::InvalidData.into());
        }
        fs::rename(temp, dir.join("background.mp4"))
    };
    copy().map_err(|_| "Не удалось сохранить MP4")?;
    Ok(true)
}
