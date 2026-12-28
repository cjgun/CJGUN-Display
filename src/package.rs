// CJGUN v2. ZIP entry names come only from the fixed schema, never from user paths.
use crate::{
    stream::{Background, Options, OutputMode},
    studio::{Design, Studio},
    theme::{self, Result, Theme},
    Engine, SCENES,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, Cursor, Read, Seek, Write},
    path::{Path, PathBuf},
};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};
const MIB: u64 = 1024 * 1024;
const MAX: u64 = 304 * MIB;
const VIDEO: u64 = 128 * MIB;
const INVALID: &str = "Неверная структура .cjtheme";
const IO: &str = "Ошибка чтения или записи темы";
fn check(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(INVALID.into())
    }
}
fn ioerr<T>(_: T) -> String {
    IO.to_owned()
}
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Side {
    Portrait,
    Landscape,
}
impl Side {
    fn from_wide(w: bool) -> Self {
        if w {
            Self::Landscape
        } else {
            Self::Portrait
        }
    }
    fn key(self) -> &'static str {
        if self == Self::Landscape {
            "landscape"
        } else {
            "portrait"
        }
    }
    fn dimensions(self) -> (u32, u32) {
        if self == Self::Landscape {
            (1920, 480)
        } else {
            (480, 1920)
        }
    }
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    name: String,
    layouts: Vec<Side>,
    #[serde(default)]
    videos: Vec<Side>,
    #[serde(default)]
    background: Background,
    #[serde(default)]
    overlay: bool,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Layout {
    seconds: bool,
    design: Design,
}
struct Page {
    side: Side,
    layout: Layout,
    png: Vec<u8>,
}
pub struct Package {
    meta: Manifest,
    pages: Vec<Page>,
    assets: std::sync::Arc<crate::assets::Assets>,
    pub builtin: Option<usize>,
}
fn entry<R: Read + Seek>(z: &mut ZipArchive<R>, name: &str, limit: u64) -> Result<Vec<u8>> {
    let f = z.by_name(name).map_err(|_| format!("Нет файла {name}"))?;
    let size = f.size();
    check(size <= limit)?;
    let mut b = Vec::new();
    f.take(limit + 1).read_to_end(&mut b).map_err(ioerr)?;
    check(b.len() as u64 == size)?;
    Ok(b)
}
fn copy_video(mut src: impl Read, mut dst: impl Write, size: u64) -> Result<()> {
    check((12..=VIDEO).contains(&size))?;
    let mut head = [0; 12];
    src.read_exact(&mut head).map_err(ioerr)?;
    if &head[4..8] != b"ftyp" {
        return Err("Некорректный MP4 в теме".into());
    }
    dst.write_all(&head).map_err(ioerr)?;
    let copied = io::copy(&mut src.take(size - 11), &mut dst).map_err(ioerr)?;
    check(copied + 12 == size)?;
    dst.flush().map_err(ioerr)
}
// Keep the two legacy import slots readable. Favorites use separate immutable
// copies while pinned, so a rotation does not rewrite a video or the profile.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Slot {
    Import(bool),
    Favorite(u8),
}
impl From<bool> for Slot {
    fn from(value: bool) -> Self {
        Self::Import(value)
    }
}
impl Slot {
    pub fn path(self, root: &Path) -> PathBuf {
        folder(root, self).join("theme.cjtheme")
    }
}
fn folder(root: &Path, slot: impl Into<Slot>) -> PathBuf {
    match slot.into() {
        Slot::Import(b) => root.join(if b { "package-b" } else { "package-a" }),
        Slot::Favorite(id) => root.join(format!("favorite-{id}")),
    }
}
impl Package {
    fn legacy(bytes: &[u8]) -> Result<Self> {
        let (t, _) = theme::load(bytes)?;
        let side = Side::from_wide(t.landscape());
        let png = entry(
            &mut ZipArchive::new(Cursor::new(bytes)).map_err(ioerr)?,
            "background.png",
            5 * MIB,
        )?;
        let layout = Layout {
            seconds: t.seconds,
            design: Design::from_theme(&t),
        };
        let builtin = crate::identify(bytes);
        Ok(Self {
            meta: Manifest {
                version: 2,
                name: t.name,
                layouts: vec![side],
                videos: vec![],
                background: Background::Theme,
                overlay: builtin.is_some(),
            },
            pages: vec![Page { side, layout, png }],
            assets: Default::default(),
            builtin,
        })
    }
    pub fn first(&self) -> bool {
        self.pages[0].side == Side::Landscape
    }
    pub fn paired(&self) -> bool {
        self.pages.len() == 2
    }
    pub fn has_video(&self) -> bool {
        !self.meta.videos.is_empty()
    }
    #[cfg(all(windows, feature = "video-probe"))]
    pub fn overlay(&self) -> bool {
        self.meta.overlay
    }
    pub fn options(&self, mut opts: Options) -> Options {
        opts.background = if self.has_video() {
            Background::Bundle
        } else {
            self.meta.background
        };
        if opts.background != Background::Theme && opts.mode == OutputMode::Still {
            opts.mode = OutputMode::Auto
        }
        opts
    }
    fn page(&self, wide: bool) -> Result<&Page> {
        self.pages
            .iter()
            .find(|p| p.side == Side::from_wide(wide))
            .ok_or_else(|| "Нет макета этой ориентации".into())
    }
    fn theme(&self, page: &Page) -> Result<Theme> {
        let (width, height) = page.side.dimensions();
        let t = Theme {
            version: 1,
            width,
            height,
            name: self.meta.name.clone(),
            seconds: page.layout.seconds,
            widgets: page
                .layout
                .design
                .layers
                .iter()
                .map(|l| l.widget.clone())
                .collect(),
        };
        t.validate()?;
        check(page.layout.design.valid(&t))?;
        Ok(t)
    }
    pub fn engine(&self, wide: bool) -> Result<Engine> {
        let page = self.page(wide)?;
        let t = self.theme(page)?;
        let bg = theme::decode_png(&t, &page.png)?;
        let mut e = Engine::from_parts(t, bg);
        e.assets = self.assets.clone();
        e.customize(Some(page.layout.design.clone()))?;
        Ok(e)
    }
    pub fn read(path: &Path, extract: Option<&Path>) -> Result<Self> {
        let file = File::open(path).map_err(ioerr)?;
        let size = file.metadata().map_err(ioerr)?.len();
        check(size <= MAX)?;
        let mut z = ZipArchive::new(BufReader::new(file))
            .map_err(|_| "Ожидается архив .cjtheme".to_owned())?;
        if z.index_for_name("manifest.json").is_none() {
            check(size <= 6 * MIB)?;
            let mut data = Vec::new();
            let mut reader = z.into_inner();
            reader.rewind().map_err(ioerr)?;
            reader
                .take(6 * MIB + 1)
                .read_to_end(&mut data)
                .map_err(ioerr)?;
            return Self::legacy(&data);
        }
        let meta: Manifest = serde_json::from_slice(&entry(&mut z, "manifest.json", 4096)?)
            .map_err(|_| "Ошибка manifest.json".to_string())?;
        check(
            meta.version == 2
                && (1..=2).contains(&meta.layouts.len())
                && meta.layouts.windows(2).all(|a| a[0] != a[1])
                && meta.videos.len() <= meta.layouts.len()
                && meta.videos.windows(2).all(|a| a[0] != a[1])
                && meta.videos.iter().all(|v| meta.layouts.contains(v))
                && (meta.background == Background::Movie) == !meta.videos.is_empty()
                && meta.background != Background::Bundle
                && z.len() <= 24,
        )?;
        let mut book = Self {
            meta,
            pages: vec![],
            assets: Default::default(),
            builtin: None,
        };
        for side in book.meta.layouts.iter().copied() {
            let k = side.key();
            let layout =
                serde_json::from_slice(&entry(&mut z, &format!("layouts/{k}.json"), 256 * 1024)?)
                    .map_err(|_| format!("Ошибка макета {k}"))?;
            let png = entry(&mut z, &format!("backgrounds/{k}.png"), 5 * MIB)?;
            let page = Page { side, layout, png };
            let t = book.theme(&page)?;
            theme::decode_png(&t, &page.png)?;
            book.pages.push(page);
        }
        let slots = book.slots();
        check(z.len() == 1 + 2 * book.pages.len() + book.meta.videos.len() + slots.len())?;
        book.assets =
            crate::assets::Assets::load(slots, |name| entry(&mut z, name, crate::assets::LIMIT))?;
        for side in &book.meta.videos {
            let key = side.key();
            let mut f = z
                .by_name(&format!("backgrounds/{key}.mp4"))
                .map_err(ioerr)?;
            let size = f.size();
            check((12..=VIDEO).contains(&size))?;
            if let Some(dir) = extract {
                let dest = dir.join(format!("{key}.mp4"));
                copy_video(
                    &mut f,
                    BufWriter::new(File::create(&dest).map_err(ioerr)?),
                    size,
                )?;
            } else {
                let mut head = [0; 12];
                f.read_exact(&mut head).map_err(ioerr)?;
                check(&head[4..8] == b"ftyp")?;
            }
        }
        Ok(book)
    }
    pub fn installed(dir: &Path, slot: Option<Slot>) -> Result<Self> {
        let path = slot
            .map(|s| s.path(dir))
            .unwrap_or_else(|| dir.join("imported.cjtheme"));
        Self::read(&path, None)
    }
    pub fn movie_path(&self, dir: &Path, slot: impl Into<Slot>, wide: bool) -> Result<PathBuf> {
        let wanted = Side::from_wide(wide);
        let side = if self.meta.videos.contains(&wanted) {
            wanted
        } else {
            *self.meta.videos.first().ok_or("В теме нет видео")?
        };
        Ok(folder(dir, slot).join(format!("{}.mp4", side.key())))
    }
    // Write only to the inactive slot. The settings file is the commit point.
    pub fn stage(
        root: &Path,
        slot: impl Into<Slot>,
        src: &Path,
        validate: impl Fn(&Path) -> Result<()>,
    ) -> Result<Self> {
        let dir = folder(root, slot);
        fs::create_dir_all(&dir).map_err(ioerr)?;
        let mut input = File::open(src).map_err(ioerr)?;
        check(input.metadata().map_err(ioerr)?.len() <= MAX)?;
        let target = dir.join("theme.cjtheme");
        let temp = dir.join("incoming.tmp");
        if src
            .canonicalize()
            .ok()
            .is_some_and(|p| temp.canonicalize().as_ref().ok() == Some(&p))
        {
            return Err(INVALID.into());
        }
        let pending = (|| {
            let mut out = File::create(&temp).map_err(ioerr)?;
            let count = io::copy(&mut (&mut input).take(MAX + 1), &mut out).map_err(ioerr)?;
            drop(out);
            drop(input);
            check(count <= MAX)?;
            let p = Self::read(&temp, Some(&dir))?;
            for side in &p.meta.videos {
                validate(&dir.join(format!("{}.mp4", side.key())))?
            }
            fs::rename(&temp, &target).map_err(ioerr)?;
            Ok(p)
        })();
        if pending.is_err() {
            let _ = fs::remove_file(temp);
        }
        // Never leave an obsolete or failed video in the inactive profile slot.
        for side in [Side::Portrait, Side::Landscape] {
            if !pending
                .as_ref()
                .is_ok_and(|p| p.meta.videos.contains(&side))
            {
                let _ = fs::remove_file(dir.join(format!("{}.mp4", side.key())));
            }
        }
        pending
    }
    fn slots(&self) -> std::collections::BTreeSet<u8> {
        self.pages
            .iter()
            .flat_map(|p| crate::assets::slots(&p.layout.design))
            .collect()
    }
    fn write(&self, file: File, movies: &[PathBuf]) -> Result<()> {
        let mut z = ZipWriter::new(BufWriter::new(file));
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let mut put = |name: &str, data: &[u8]| -> Result<()> {
            z.start_file(name, opts).map_err(ioerr)?;
            z.write_all(data).map_err(ioerr)
        };
        put(
            "manifest.json",
            &serde_json::to_vec(&self.meta).map_err(ioerr)?,
        )?;
        for page in &self.pages {
            self.theme(page)?;
            let k = page.side.key();
            put(
                &format!("layouts/{k}.json"),
                &serde_json::to_vec(&page.layout).map_err(ioerr)?,
            )?;
            put(&format!("backgrounds/{k}.png"), &page.png)?;
        }
        for id in self.slots() {
            put(
                &crate::assets::path(id),
                self.assets.bytes.get(&id).ok_or(INVALID)?,
            )?;
        }
        check(self.meta.videos.len() == movies.len())?;
        for (side, path) in self.meta.videos.iter().zip(movies) {
            z.start_file(format!("backgrounds/{}.mp4", side.key()), opts)
                .map_err(ioerr)?;
            let src = File::open(path).map_err(ioerr)?;
            let size = src.metadata().map_err(ioerr)?.len();
            copy_video(BufReader::new(src), &mut z, size)?;
        }
        z.finish().map_err(ioerr)?.flush().map_err(ioerr)
    }
    pub fn export(
        &self,
        path: &Path,
        dir: &Path,
        slot: Option<Slot>,
        scene: usize,
        wide: bool,
        studio: &Studio,
        background: Background,
    ) -> Result<()> {
        self.export_edit(path, dir, slot, scene, wide, studio, background, None)
    }
    pub fn export_edit(
        &self,
        path: &Path,
        dir: &Path,
        slot: Option<Slot>,
        scene: usize,
        wide: bool,
        studio: &Studio,
        background: Background,
        clip: Option<&Path>,
    ) -> Result<()> {
        let mut meta = self.meta.clone();
        meta.layouts.sort_by_key(|s| *s != Side::from_wide(wide));
        meta.background = background;
        let mut movies = vec![];
        match background {
            Background::Bundle => {
                check(self.has_video())?;
                meta.background = Background::Movie;
                for s in &meta.videos {
                    movies.push(self.movie_path(
                        dir,
                        slot.ok_or(INVALID)?,
                        *s == Side::Landscape,
                    )?)
                }
            }
            Background::Movie => {
                meta.videos = vec![Side::from_wide(wide)];
                movies.push(
                    clip.map(Path::to_path_buf)
                        .unwrap_or_else(|| dir.join("background.mp4")),
                );
                // Keep a separately authored movie for the opposite orientation.
                let other = Side::from_wide(!wide);
                if clip.is_some() && self.meta.videos.contains(&other) {
                    meta.videos.push(other);
                    movies.push(self.movie_path(dir, slot.ok_or(INVALID)?, !wide)?);
                }
            }
            _ => meta.videos.clear(),
        }
        let mut pages = Vec::new();
        for p in &self.pages {
            let mut layout = p.layout.clone();
            if let Some(d) = studio.designs.get(&crate::studio::design_key(
                scene,
                slot,
                p.side == Side::Landscape,
            )) {
                layout.design = d.clone()
            }
            pages.push(Page {
                side: p.side,
                layout,
                png: p.png.clone(),
            });
        }
        let package = Self {
            meta,
            pages,
            assets: self.assets.clone(),
            builtin: None,
        };
        let tmp = path.with_extension(format!("cjtheme.{}.tmp", std::process::id()));
        let file = File::create_new(&tmp).map_err(ioerr)?;
        let result = package
            .write(file, &movies)
            .and_then(|_| fs::rename(&tmp, path).map_err(ioerr));
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
    pub fn builtins(id: usize, wide: bool, black: bool) -> Result<Self> {
        let mut p = Self::legacy(crate::builtin(id, wide).ok_or(INVALID)?)?;
        let alt = Self::legacy(crate::builtin(id, !wide).ok_or(INVALID)?)?;
        p.meta.layouts.push(alt.pages[0].side);
        p.pages.extend(alt.pages);
        if black {
            for page in &mut p.pages {
                let mut e =
                    Engine::new(crate::builtin(id, page.side == Side::Landscape).ok_or(INVALID)?)?;
                e.background(id, true)?;
                page.png = e.base_png()?;
            }
        }
        Ok(p)
    }
}
pub fn active(
    dir: &Path,
    slot: Option<Slot>,
    scene: usize,
    wide: bool,
    black: bool,
) -> Result<Package> {
    if scene == SCENES.len() {
        Package::installed(dir, slot)
    } else {
        Package::builtins(scene, wide, black)
    }
}

pub fn same_import(root: &Path, old: Option<Slot>, new: impl Into<Slot>) -> bool {
    fn compare(a: &Path, b: &Path) -> io::Result<bool> {
        let mut a = File::open(a)?;
        let mut b = File::open(b)?;
        let mut n = a.metadata()?.len();
        if n != b.metadata()?.len() || n > MAX {
            return Ok(false);
        }
        let (mut l, mut r) = ([0u8; 16384], [0u8; 16384]);
        while n != 0 {
            let k = n.min(l.len() as u64) as usize;
            a.read_exact(&mut l[..k])?;
            b.read_exact(&mut r[..k])?;
            if l[..k] != r[..k] {
                return Ok(false);
            }
            n -= k as u64;
        }
        Ok(true)
    }
    let old = old
        .map(|s| folder(root, s).join("theme.cjtheme"))
        .unwrap_or_else(|| root.join("imported.cjtheme"));
    compare(&old, &folder(root, new).join("theme.cjtheme")).unwrap_or(false)
}
#[cfg(windows)]
pub fn video_check(path: &Path) -> Result<()> {
    use std::{
        os::windows::process::CommandExt,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    let exe = std::env::current_exe()
        .map_err(ioerr)?
        .with_file_name("CJGUN-Video.exe");
    let mut child = Command::new(exe)
        .arg("--check-movie")
        .arg(path)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Не удалось запустить CJGUN-Video.exe")?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => return Ok(()),
            Ok(Some(_)) => {
                return Err("Проверьте MP4 в теме. Нужен H.264, 480×1920 или 1920×480.".into())
            }
            Ok(None) if start.elapsed() < Duration::from_secs(8) => {
                std::thread::sleep(Duration::from_millis(20))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Проверка MP4 не завершилась".into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        settings::Settings,
        studio::{self, Face, Plot},
    };
    fn temp(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("display-v2-{label}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        dir
    }
    #[test]
    fn legacy_and_paired_static() {
        let d = temp("static");
        let v1 = d.join("old.cjtheme");
        fs::write(&v1, crate::builtin(2, false).unwrap()).unwrap();
        let old = Package::read(&v1, None).unwrap();
        assert_eq!(old.builtin, Some(2));
        assert!(!old.paired());
        assert!(!old.has_video());
        let mut options = Options::default();
        options.background = Background::Contour;
        assert_eq!(old.options(options).background, Background::Theme);
        let p = Package::builtins(2, false, true).unwrap();
        let mut studio = Studio::default();
        let mut design = p.page(false).unwrap().layout.design.clone();
        design.layers[0].opacity = 41;
        design.layers[0].font = Face::Bold;
        design.layers[0].plot = Plot::Area;
        design.background = 81;
        studio.designs.insert(studio::key(2, false), design.clone());
        let target = d.join("paired.cjtheme");
        p.export(&target, &d, None, 2, true, &studio, Background::Theme)
            .unwrap();
        let r = Package::stage(&d, false, &target, |_| panic!()).unwrap();
        assert!(r.first() && r.paired() && !r.has_video());
        assert_eq!(r.engine(false).unwrap().design.unwrap(), design);
        assert_eq!(
            r.engine(true).unwrap().design,
            p.engine(true).unwrap().design
        );
        assert!(r.meta.overlay);
        Package::stage(&d, true, &target, |_| panic!()).unwrap();
        assert!(same_import(&d, Some(false.into()), true));
        fs::remove_dir_all(d).unwrap()
    }
    #[test]
    fn video_export_and_rollback() {
        let d = temp("movie");
        let p = Package::builtins(0, true, false).unwrap();
        let export = d.join("ok.cjtheme");
        let data = b"\0\0\0\x14ftypisom12345678";
        fs::write(d.join("background.mp4"), data).unwrap();
        p.export(
            &export,
            &d,
            None,
            0,
            true,
            &Studio::default(),
            Background::Movie,
        )
        .unwrap();
        let video = Package::stage(&d, true, &export, |p| {
            assert_eq!(fs::read(p).unwrap(), data);
            Ok(())
        })
        .unwrap();
        assert!(video.has_video());
        assert_eq!(video.options(Options::default()).mode, OutputMode::Auto);
        assert_eq!(
            video.options(Options::default()).background,
            Background::Bundle
        );
        let path = video.movie_path(&d, true, false).unwrap();
        assert_eq!(fs::read(&path).unwrap(), data);
        let next = d.join("again.cjtheme");
        video
            .export(
                &next,
                &d,
                Some(true.into()),
                4,
                false,
                &Studio::default(),
                Background::Bundle,
            )
            .unwrap();
        assert!(Package::stage(&d, false, &next, |_| Err("decode".into())).is_err());
        assert_eq!(
            Package::installed(&d, Some(true.into())).unwrap().first(),
            true
        );
        assert_eq!(fs::read(&path).unwrap(), data);
        let again = Package::stage(&d, false, &next, |_| Ok(())).unwrap();
        assert!(!again.first());
        assert_eq!(
            fs::read(again.movie_path(&d, false, true).unwrap()).unwrap(),
            data
        );
        fs::write(d.join("background.mp4"), b"not a movie").unwrap();
        let prior = fs::read(&export).unwrap();
        assert!(p
            .export(
                &export,
                &d,
                None,
                0,
                true,
                &Studio::default(),
                Background::Movie
            )
            .is_err());
        assert_eq!(prior, fs::read(export).unwrap());
        fs::remove_dir_all(d).unwrap()
    }
    #[test]
    fn rejects_unsafe_or_incomplete_packages() {
        let d = temp("bad");
        let path = d.join("demo.cjtheme");
        let mut p = Package::builtins(1, false, false).unwrap();
        p.meta.layouts[0] = p.meta.layouts[1];
        p.write(File::create(&path).unwrap(), &[]).unwrap();
        assert!(Package::read(&path, None).is_err());
        p.meta.layouts[0] = Side::Portrait;
        p.meta.background = Background::Movie;
        p.write(File::create(&path).unwrap(), &[]).unwrap();
        assert!(Package::read(&path, None).is_err());
        p.meta.background = Background::Theme;
        p.meta.version = 3;
        p.write(File::create(&path).unwrap(), &[]).unwrap();
        assert!(Package::read(&path, None).is_err());
        let mut z = ZipWriter::new(File::create(&path).unwrap());
        p.meta.version = 2;
        for name in [
            "manifest.json",
            "layouts/portrait.json",
            "layouts/landscape.json",
            "backgrounds/portrait.png",
            "../probe.exe",
        ] {
            z.start_file(name, SimpleFileOptions::default()).unwrap();
            z.write_all(&serde_json::to_vec(&p.meta).unwrap()).unwrap();
        }
        z.finish().unwrap();
        assert!(Package::stage(&d, false, &path, |_| Ok(())).is_err());
        assert!(!d.join("probe.exe").exists());
        assert!(copy_video(io::empty(), io::sink(), VIDEO + 1).is_err());
        assert!(copy_video(&b"abcdefghij12"[..], io::sink(), 12).is_err());
        fs::remove_dir_all(d).unwrap()
    }
    #[test]
    fn profile_remembers_selected_slot() {
        let mut s = Settings::default();
        s.scene = 4;
        s.package = Some(false.into());
        s.video.background = Background::Bundle;
        let d = temp("profile");
        fs::write(d.join("settings.json"), serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(Settings::load(&d), s);
        fs::remove_dir_all(d).unwrap();
    }
    #[cfg(windows)]
    #[test]
    #[ignore = "run with isolated LOCALAPPDATA, both executables and a paired video fixture"]
    fn windows_bundle_preview() {
        let root = crate::settings::directory().unwrap();
        assert!(root.join("test-only").is_file());
        let path = root.join("sample.cjtheme");
        let mut gallery = crate::gallery::Gallery::default();
        let card = gallery.add(&path).unwrap();
        assert_eq!(gallery.path(card, false).unwrap(), path);
        assert_eq!(gallery.path(card, true).unwrap(), path);
        for side in 0..=1 {
            let image = gallery.image(&format!("{card}/{side}")).unwrap();
            assert!(image.starts_with(&[255, 216]));
        }
        let package = Package::stage(&root, false, &path, video_check).unwrap();
        assert!(package.has_video() && package.paired() && package.meta.videos.len() == 2);
        let options = package.options(Options::default());
        let next = root.join("copy.cjtheme");
        package
            .export(
                &next,
                &root,
                Some(false.into()),
                4,
                true,
                &Studio::default(),
                options.background,
            )
            .unwrap();
        let again = Package::stage(&root, true, &next, video_check).unwrap();
        assert!(again.first());
        let mut preview = crate::codec::Encoder::preview().unwrap();
        for (i, w) in [false, true, false].iter().copied().enumerate() {
            let mut d = crate::data::sample(1);
            crate::data::clock(&mut d, true);
            d["_package"] = serde_json::json!(true);
            d["_generation"] = serde_json::json!(i);
            d["_design"] = serde_json::to_value(again.engine(w).unwrap().design).unwrap();
            let mut req = vec![1];
            serde_json::to_writer(&mut req, &(4, w, false, 250, d, false, Background::Bundle))
                .unwrap();
            let frame = preview.frame(req).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(330));
            let moved = preview.frame(vec![1]).unwrap();
            assert_ne!(frame, moved);
            fs::write(root.join(format!("frame-{i}.jpg")), moved).unwrap();
        }
        drop(preview);
        let mut encoder = crate::codec::Encoder::start(OutputMode::Cpu, 15).unwrap();
        let mut stream = File::create(root.join("bundle.h264")).unwrap();
        for i in 0..45 {
            let w = (15..30).contains(&i);
            let mut d = crate::data::sample(i);
            crate::data::clock(&mut d, true);
            d["_package"] = serde_json::json!(true);
            d["_generation"] = serde_json::json!(i / 15);
            d["_design"] = serde_json::to_value(&again.page(w).unwrap().layout.design).unwrap();
            let req =
                serde_json::to_vec(&(4, w, false, 250, d, false, Background::Bundle)).unwrap();
            let packet = encoder.frame(req).unwrap();
            stream.write_all(&packet).unwrap();
        }
        let invalid = root.join("invalid.mp4");
        fs::write(&invalid, b"\0\0\0\x14ftypisom12345678").unwrap();
        assert!(video_check(&invalid).is_err());
    }
}
