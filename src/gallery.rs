// Only the native file chooser and the local themes directory can create entries.
// The webview gets opaque numeric ids and JPEGs, never a filesystem path.
use crate::{package::Package, theme::Result, SCENES};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};
const LIMIT: usize = 40;
const STALE: &str = "Файл изменился. Откройте галерею заново.";
#[derive(PartialEq)]
struct Source {
    path: PathBuf,
    modified: SystemTime,
    size: u64,
}
impl Source {
    fn from(path: &Path) -> Result<Self> {
        let meta = path.metadata().map_err(|_| STALE)?;
        if !meta.is_file() || meta.len() > 304 * 1024 * 1024 {
            return Err("Проверьте размер файла темы".into());
        }
        Ok(Self {
            path: path.to_owned(),
            modified: meta.modified().map_err(|_| STALE)?,
            size: meta.len(),
        })
    }
}
struct Card {
    source: Option<Source>,
    info: Value,
    images: [Option<Vec<u8>>; 2],
}
impl Card {
    fn render(p: &Package, id: usize, source: Option<Source>) -> Result<Self> {
        let mut images = [None, None];
        let mut urls = serde_json::Map::new();
        let mut name = String::new();
        for wide in [false, true] {
            if !p.paired() && wide != p.first() {
                continue;
            }
            let mut engine = p.engine(wide)?;
            name = engine.theme.name.clone();
            for n in 0..10 {
                let mut d = crate::data::sample(n * 4);
                crate::data::clock(&mut d, engine.theme.seconds);
                engine.update(&d);
            }
            let side = if wide { "landscape" } else { "portrait" };
            images[wide as usize] = Some(engine.cover()?);
            urls.insert(side.into(), json!(format!("/cover/{id}/{}", wide as u8)));
        }
        let file = source
            .as_ref()
            .and_then(|s| s.path.file_name())
            .map(|s| s.to_string_lossy().to_string());
        let info = json!({"id":id,"name":name,"images":urls,"video":p.has_video(),"file":file,"first":if p.first(){"landscape"}else{"portrait"}});
        Ok(Self {
            source,
            info,
            images,
        })
    }
}
#[derive(Default)]
pub struct Gallery {
    cards: BTreeMap<usize, Card>,
    next: usize,
    skipped: usize,
    covers: BTreeMap<usize, Card>,
}
impl Gallery {
    fn init(&mut self) -> Result<()> {
        if self.next == 0 {
            for id in 0..SCENES.len() {
                let p = Package::builtins(id, false, false)?;
                self.cards.insert(id, Card::render(&p, id, None)?);
            }
            self.next = SCENES.len()
        }
        Ok(())
    }
    pub fn list(&mut self, folder: Option<&Path>) -> Result<Value> {
        self.init()?;
        if let Some(folder) = folder {
            let mut paths: Vec<_> = fs::read_dir(folder)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|f| f.file_type().is_ok_and(|t| t.is_file()))
                .map(|f| f.path())
                .filter(|p| {
                    p.extension()
                        .is_some_and(|s| s.eq_ignore_ascii_case("cjtheme"))
                })
                .collect();
            paths.sort();
            self.skipped = paths.len().saturating_sub(LIMIT);
            self.cards.retain(|_, c| {
                c.source
                    .as_ref()
                    .is_none_or(|s| s.path.parent() != Some(folder) || paths.contains(&s.path))
            });
            for p in paths.into_iter().take(LIMIT) {
                if self.add(&p).is_err() {
                    self.skipped += 1
                }
            }
        }
        Ok(
            json!({"cards":self.cards.values().map(|c|&c.info).collect::<Vec<_>>(),"skipped":self.skipped}),
        )
    }
    pub fn add(&mut self, path: &Path) -> Result<usize> {
        self.init()?;
        let src = Source::from(path)?;
        if let Some((&id, c)) = self
            .cards
            .iter()
            .find(|(_, c)| c.source.as_ref().is_some_and(|s| s.path == path))
        {
            if c.source.as_ref() == Some(&src) {
                return Ok(id);
            }
            self.cards.remove(&id);
        }
        let p = Package::read(path, None)?;
        if let Some(id) = p.builtin {
            return Ok(id);
        }
        let id = self.next;
        let card = Card::render(&p, id, Some(src))?;
        if self.cards.len() >= SCENES.len() + LIMIT + 8 {
            if let Some((&old, _)) = self.cards.range(SCENES.len()..).next() {
                self.cards.remove(&old);
            }
        }
        self.next += 1;
        self.cards.insert(id, card);
        Ok(id)
    }
    pub fn source(&self, id: usize) -> Result<PathBuf> {
        let c = self.cards.get(&id).ok_or(STALE)?;
        self.path(id, c.images[0].is_none())
    }
    pub fn set_cover(&mut self, id: usize, p: &Package) -> Result<()> {
        let mut c = Card::render(p, id, None)?;
        if let Some(images) = c.info["images"].as_object_mut() {
            for url in images.values_mut() {
                *url = json!(url.as_str().unwrap().replace("/cover/", "/cover/pin-"));
            }
        }
        self.covers.insert(id, c);
        Ok(())
    }
    pub fn cover(&mut self, id: usize, root: &Path) -> Result<Value> {
        if !self.covers.contains_key(&id) {
            let p = Package::installed(root, Some(crate::favorites::cache(id)))?;
            self.set_cover(id, &p)?;
        }
        Ok(self.covers[&id].info.clone())
    }
    pub fn image(&self, key: &str) -> Option<Vec<u8>> {
        let (id, side) = key.split_once('/')?;
        let (cards, id) = match id.strip_prefix("pin-") {
            Some(i) => (&self.covers, i),
            None => (&self.cards, id),
        };
        cards
            .get(&id.parse().ok()?)?
            .images
            .get(side.parse::<usize>().ok()?)?
            .clone()
    }
    pub fn path(&self, id: usize, wide: bool) -> Result<PathBuf> {
        let c = self.cards.get(&id).ok_or(STALE)?;
        let s = c.source.as_ref().ok_or(STALE)?;
        if c.images[wide as usize].is_none() || Source::from(&s.path)? != *s {
            return Err(STALE.into());
        }
        Ok(s.path.clone())
    }
}
#[test]
fn gallery_renders_real_layouts_without_installing_files() {
    let mut g = Gallery::default();
    let dir = std::env::temp_dir().join(format!("cjgun-gallery-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let p = dir.join("local.cjtheme");
    fs::write(&p, SCENES[0]).unwrap();
    fs::write(dir.join("bad.cjtheme"), b"invalid").unwrap();
    let meta = g.list(Some(&dir)).unwrap();
    assert_eq!(meta["cards"].as_array().unwrap().len(), 4);
    assert_eq!(meta["skipped"], 1);
    assert_eq!(g.add(&p).unwrap(), 0);
    assert!(g.image("0/2").is_none());
    assert!(g.path(70, false).is_err());
    for card in 0..4 {
        for side in 0..=1 {
            let jpeg = g.image(&format!("{card}/{side}")).unwrap();
            assert!(jpeg.starts_with(&[255, 216]));
            let i = jpeg.windows(2).position(|w| w == [255, 192]).unwrap();
            let dims = (
                u16::from_be_bytes([jpeg[i + 7], jpeg[i + 8]]),
                u16::from_be_bytes([jpeg[i + 5], jpeg[i + 6]]),
            );
            assert_eq!(dims, if side == 0 { (240, 960) } else { (960, 240) });
        }
    }
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    let custom = dir.join("paired.cjtheme");
    let pair = Package::builtins(1, true, false).unwrap();
    pair.export(
        &custom,
        &dir,
        None,
        1,
        true,
        &crate::studio::Studio::default(),
        crate::stream::Background::Theme,
    )
    .unwrap();
    let data = g.list(Some(&dir)).unwrap();
    assert_eq!(data["cards"].as_array().unwrap().len(), 5);
    let id = g.add(&custom).unwrap();
    assert_eq!(g.path(id, true).unwrap(), custom);
    assert_eq!(g.path(id, false).unwrap(), custom);
    assert_eq!(g.add(&custom).unwrap(), id);
    fs::write(&custom, b"changed").unwrap();
    assert!(g.path(id, true).is_err());
    assert_eq!(
        g.list(Some(&dir)).unwrap()["cards"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
    assert!(g.image(&format!("{id}/1")).is_none());
    fs::remove_dir_all(dir).unwrap();
}
