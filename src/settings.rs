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
    pub brightness: u8,
    pub interval: u64,
    pub flip: bool,
    pub black: bool,
    pub landscape: bool,
    pub slots: metrics::Slots,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            video: Default::default(),
            scene: 2,
            brightness: 40,
            interval: 1000,
            flip: false,
            black: false,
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
fn read(path: &Path, limit: u64) -> Option<Vec<u8>> {
    use io::Read;
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= limit).then_some(bytes)
}
pub fn imported() -> Option<Vec<u8>> {
    read(&directory()?.join("imported.cjtheme"), 6 * 1024 * 1024)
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
