use crate::{
    gallery::Gallery,
    package::{self, Package, Slot},
    studio::Studio,
    theme::Result,
    Engine, SCENES,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

const FIRST: usize = SCENES.len();
// 4 pins, the current and last saved package, and one spare for transactional swaps.
const END: usize = FIRST + 7;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Favorites(pub [usize; 4]);
impl Default for Favorites {
    fn default() -> Self {
        Self([0, 1, 2, 3])
    }
}
pub fn cache(id: usize) -> Slot {
    Slot::Favorite((id - FIRST) as u8)
}
impl Favorites {
    pub fn valid(&self) -> bool {
        self.0
            .iter()
            .enumerate()
            .all(|(i, id)| *id < END && !self.0[..i].contains(id))
    }
    pub fn position(&self, scene: usize, slot: Option<Slot>) -> Option<usize> {
        let id = if scene < FIRST {
            scene
        } else if let Some(Slot::Favorite(n)) = slot {
            FIRST + n as usize
        } else {
            return None;
        };
        self.0.iter().position(|v| *v == id)
    }
    fn place(&mut self, position: usize, id: usize) {
        if let Some(prev) = self.0.iter().position(|v| *v == id) {
            self.0.swap(position, prev)
        } else {
            self.0[position] = id
        }
    }
    pub fn cards(&self, root: Option<&Path>, gallery: &mut Gallery) -> Value {
        Value::Array(
            self.0
                .map(|id| {
                    if id < FIRST {
                        return json!({"builtin":id});
                    }
                    root.and_then(|r| gallery.cover(id, r).ok())
                        .unwrap_or_else(|| json!({"missing":true,"name":"Замените тему"}))
                })
                .to_vec(),
        )
    }
    pub fn open(
        &self,
        root: Option<&Path>,
        position: usize,
        wide: bool,
        compact: bool,
    ) -> Result<(usize, Engine, Option<(Slot, Package)>)> {
        let id = *self.0.get(position).ok_or("Нет такой позиции")?;
        if let Some(b) = crate::builtin(id, wide) {
            return Ok((id, Engine::new(b)?, None));
        }
        if compact {
            return Err("На компактной панели доступны встроенные темы".into());
        }
        let slot = cache(id);
        let dir = root.ok_or("Нет папки профиля")?;
        let p = Package::installed(dir, Some(slot))?;
        let side = if p.paired() { wide } else { p.first() };
        if p.has_video() && !p.movie_path(dir, slot, side)?.is_file() {
            return Err("Нет видео избранной темы".into());
        }
        let e = p.engine(side)?;
        Ok((FIRST, e, Some((slot, p))))
    }
}
impl Studio {
    pub fn pin(
        &mut self,
        root: &Path,
        gallery: &mut Gallery,
        position: usize,
        card: usize,
        active: Option<Slot>,
        validate: impl Fn(&Path) -> Result<()>,
    ) -> Result<()> {
        if position >= 4 {
            return Err("Нет такой позиции".into());
        }
        if card < FIRST {
            self.favorites.place(position, card);
            return Ok(());
        }
        let path = gallery.source(card)?;
        let saved = crate::settings::Settings::load(root).package;
        let id = (FIRST..END)
            .find(|&id| {
                !self.favorites.0.contains(&id) && ![active, saved].contains(&Some(cache(id)))
            })
            .ok_or("Нет места в избранном")?;
        let p = Package::stage(root, cache(id), &path, validate)?;
        // Never identify themes by their display names. An identical package can be moved.
        for prev in self.favorites.0 {
            if prev >= FIRST && package::same_import(root, Some(cache(prev)), cache(id)) {
                self.favorites.place(position, prev);
                return Ok(());
            }
        }
        gallery.set_cover(id, &p)?;
        for wide in [false, true] {
            self.designs
                .remove(&crate::studio::design_key(FIRST, Some(cache(id)), wide));
        }
        self.favorites.place(position, id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::Background;
    #[cfg(windows)]
    use crate::{stream::Options, studio::Cycle};
    use std::fs;

    #[test]
    fn legacy_and_four_positions() {
        let mut studio: Studio =
            serde_json::from_str(r#"{"cycle":{"seconds":15,"enabled":true,"scenes":[0,1,2,3]}}"#)
                .unwrap();
        assert_eq!(studio.favorites.0, [0, 1, 2, 3]);
        assert_eq!(
            serde_json::from_str::<Slot>("false").unwrap(),
            Slot::Import(false)
        );
        assert_eq!(
            serde_json::from_str::<Slot>("0").unwrap(),
            Slot::Favorite(0)
        );
        assert!(!Favorites([0, 1, 2, 2]).valid());
        assert!(!Favorites([0, 1, 2, END]).valid());
        studio.favorites.place(0, 3);
        assert_eq!(studio.favorites.0, [3, 1, 2, 0]);
        let mut current = None;
        for id in [3, 1, 2, 0, 3, 1, 2, 0] {
            let pos = studio.cycle.following(current).unwrap();
            assert_eq!(studio.favorites.0[pos], id);
            current = studio.favorites.position(id, None)
        }
    }

    #[test]
    fn pin_rotate_swap_and_restore() {
        let root = std::env::temp_dir().join(format!("display-favorites-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let mut g = Gallery::default();
        let mut studio = Studio::default();
        studio.cycle.enabled = true;
        let mut ids = Vec::new();
        for i in 0..4 {
            let file = root.join(format!("{i}.cjtheme"));
            Package::builtins(i, false, false)
                .unwrap()
                .export(&file, &root, None, i, false, &studio, Background::Theme)
                .unwrap();
            let id = g.add(&file).unwrap();
            ids.push(id);
            studio
                .pin(&root, &mut g, i, id, None, |_| panic!())
                .unwrap();
        }
        let initial = studio.favorites.clone();
        assert!(initial.valid());
        assert!(initial.0.iter().all(|i| *i >= FIRST));
        studio
            .pin(&root, &mut g, 1, ids[0], None, |_| panic!())
            .unwrap();
        assert_eq!(studio.favorites.0[1], initial.0[0]);
        assert_eq!(studio.favorites.0[0], initial.0[1]);
        assert!(studio.pin(&root, &mut g, 4, 0, None, |_| panic!()).is_err());
        for i in 0..4 {
            fs::remove_file(root.join(format!("{i}.cjtheme"))).unwrap()
        }
        assert!(studio
            .pin(&root, &mut g, 1, ids[0], None, |_| panic!())
            .is_err());
        let reloaded: Studio =
            serde_json::from_slice(&serde_json::to_vec(&studio).unwrap()).unwrap();
        assert_eq!(studio.favorites, reloaded.favorites);
        let mut fresh = Gallery::default();
        let cards = reloaded.favorites.cards(Some(&root), &mut fresh);
        let mut current = None;
        for pos in [0, 1, 2, 3, 0] {
            let fav = &reloaded.favorites;
            assert_eq!(reloaded.cycle.following(current), Some(pos));
            let uri = cards[pos]["images"]["landscape"].as_str().unwrap();
            assert!(fresh
                .image(uri.strip_prefix("/cover/").unwrap())
                .unwrap()
                .starts_with(&[255, 216]));
            let (scene, engine, loaded) = fav.open(Some(&root), pos, true, false).unwrap();
            let (slot, _) = loaded.unwrap();
            assert_eq!(scene, FIRST);
            assert!(engine.theme.landscape());
            assert_eq!(cards[pos]["name"], engine.theme.name);
            current = fav.position(scene, Some(slot));
            assert_eq!(current, Some(pos));
            assert!(fav.open(Some(&root), pos, true, true).is_err());
        }
        fs::remove_file(cache(studio.favorites.0[0]).path(&root)).unwrap();
        assert!(studio.favorites.open(Some(&root), 0, false, false).is_err());
        assert!(studio.favorites.open(Some(&root), 1, false, false).is_ok());
        fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires isolated LOCALAPPDATA, video helper and sample files"]
    fn windows_rotation() {
        let root = crate::settings::directory().unwrap();
        assert!(root.join("test-only").is_file());
        let mut gallery = Gallery::default();
        let mut studio = Studio::default();
        studio.cycle = Cycle {
            enabled: true,
            seconds: 5,
            scenes: vec![0, 1, 2, 3],
        };
        for (pos, name) in ["City-Live", "Orbit", "Prism-Live", "Summit-Live"]
            .iter()
            .enumerate()
        {
            let card = gallery.add(&root.join(format!("{name}.cjtheme"))).unwrap();
            studio
                .pin(&root, &mut gallery, pos, card, None, package::video_check)
                .unwrap()
        }
        studio.save().unwrap();
        let saved = Studio::load();
        assert_eq!(saved.cycle, studio.cycle);
        assert_eq!(saved.favorites, studio.favorites);
        let mut preview = crate::codec::Encoder::preview().unwrap();
        let mut stream = crate::codec::Encoder::start(crate::stream::OutputMode::Cpu, 15).unwrap();
        let mut current = None;
        let mut previous = Vec::new();
        for i in 0..9 {
            let pos = saved.cycle.following(current).unwrap();
            assert_eq!(pos, i % 4);
            let wide = (4..8).contains(&i);
            let (scene, engine, loaded) =
                saved.favorites.open(Some(&root), pos, wide, false).unwrap();
            let (slot, p) = loaded.unwrap();
            let bg = p.options(Options::default()).background;
            assert_eq!(bg == Background::Bundle, pos != 1);
            let mut d = crate::data::sample(1);
            crate::data::clock(&mut d, true);
            d["_package"] = json!(slot);
            d["_generation"] = json!(i + 1);
            d["_design"] = json!(engine.design);
            let data = serde_json::to_vec(&(scene, wide, false, 250, d, false, bg)).unwrap();
            let mut req = vec![1];
            req.extend_from_slice(&data);
            let frame = preview.frame(req).unwrap();
            assert!(frame.starts_with(&[255, 216]));
            assert_ne!(frame, previous);
            previous = frame;
            assert!(!stream.frame(data).unwrap().is_empty());
            current = saved.favorites.position(scene, Some(slot));
            assert_eq!(current, Some(pos));
        }
    }
}
