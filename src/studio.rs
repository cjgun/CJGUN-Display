use crate::theme::{Theme, Widget};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Face {
    #[default]
    Russo,
    Segoe,
    Mono,
    Bold,
    Custom,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Plot {
    #[default]
    Line,
    Area,
    Bars,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    Pulse,
    Blink,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Animation {
    pub mode: Motion,
    pub period: u16,
}
impl Animation {
    pub fn alpha(self, ms: u64) -> f32 {
        let t = (ms % self.period as u64) as f32 / self.period as f32;
        match self.mode {
            Motion::Pulse => 0.65 + 0.35 * (t * std::f32::consts::TAU).cos(),
            Motion::Blink => {
                if t < 0.5 {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub widget: Widget,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u16>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<Animation>,
    pub opacity: u8,
    pub font: Face,
    pub plot: Plot,
    pub weight: u8,
    pub span: u8,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Design {
    pub background: u8,
    pub layers: Vec<Layer>,
}
impl Design {
    pub fn from_theme(t: &Theme) -> Self {
        Self {
            background: 100,
            layers: t
                .widgets
                .iter()
                .map(|w| Layer {
                    widget: w.clone(),
                    caption: None,
                    group: None,
                    locked: false,
                    animation: None,
                    opacity: 100,
                    font: Face::Russo,
                    plot: Plot::Line,
                    weight: 3,
                    span: 60,
                })
                .collect(),
        }
    }
    pub fn valid(&self, theme: &Theme) -> bool {
        if self.background > 100
            || self.layers.len() > 100
            || self.layers.iter().any(|l| {
                l.caption.as_ref().is_some_and(|s| {
                    !matches!(l.widget.kind, crate::theme::Kind::Text { .. })
                        || s.chars().count() > 128
                        || s.chars().any(char::is_control)
                }) || l.group == Some(0)
                    || l.animation
                        .is_some_and(|a| !(500..=10000).contains(&a.period))
                    || (l.font == Face::Custom
                        && !matches!(l.widget.kind, crate::theme::Kind::Text { .. }))
                    || l.opacity > 100
                    || !(1..=12).contains(&l.weight)
                    || !matches!(l.span, 15 | 30 | 60)
            })
        {
            return false;
        }
        let mut t = theme.clone();
        t.widgets = self.layers.iter().map(|l| l.widget.clone()).collect();
        t.validate().is_ok()
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cycle {
    pub enabled: bool,
    pub seconds: u64,
    pub scenes: Vec<usize>,
}
impl Default for Cycle {
    fn default() -> Self {
        Self {
            enabled: false,
            seconds: 60,
            scenes: vec![0, 1, 2, 3],
        }
    }
}
impl Cycle {
    pub fn valid(&self) -> bool {
        (5..=3600).contains(&self.seconds)
            && (2..=4).contains(&self.scenes.len())
            && self
                .scenes
                .iter()
                .enumerate()
                .all(|(i, id)| *id < crate::SCENES.len() && !self.scenes[..i].contains(id))
    }
    pub fn following(&self, current: Option<usize>) -> Option<usize> {
        if !self.enabled || !self.valid() {
            return None;
        }
        let pos = self
            .scenes
            .iter()
            .position(|v| Some(*v) == current)
            .map_or(0, |i| (i + 1) % self.scenes.len());
        self.scenes.get(pos).copied()
    }
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Studio {
    pub designs: BTreeMap<String, Design>,
    pub cycle: Cycle,
    #[cfg(any(test, windows))]
    pub favorites: crate::favorites::Favorites,
}
impl Studio {
    pub fn load() -> Self {
        let mut s = crate::settings::directory()
            .and_then(|d| crate::settings::read(&d.join("studio.json"), 1024 * 1024))
            .and_then(|b| serde_json::from_slice::<Self>(&b).ok())
            .unwrap_or_default();
        #[cfg(any(test, windows))]
        if !s.favorites.valid() {
            s.favorites = Default::default()
        }
        if !s.cycle.valid() {
            s.cycle = Cycle::default()
        }
        s
    }
    pub fn save(&self) -> std::io::Result<()> {
        crate::settings::save("studio.json", &serde_json::to_vec(self)?)
    }
}
pub fn design_key(scene: usize, slot: Option<crate::package::Slot>, wide: bool) -> String {
    if scene == crate::SCENES.len() {
        if let Some(crate::package::Slot::Favorite(n)) = slot {
            return format!("pin-{n}-{}", key(scene, wide));
        }
    }
    key(scene, wide)
}
pub fn key(id: usize, wide: bool) -> String {
    format!("{id}-{}", if wide { "wide" } else { "vertical" })
}

#[test]
fn cycle_is_bounded_and_rejoins_from_an_unpinned_theme() {
    let mut c = Cycle::default();
    assert_eq!(c.following(Some(0)), None);
    c.enabled = true;
    c.scenes = vec![2, 0, 3];
    assert_eq!(c.following(Some(2)), Some(0));
    assert_eq!(c.following(Some(3)), Some(2));
    assert_eq!(c.following(Some(1)), Some(2));
    assert_eq!(c.following(None), Some(2));
    for ids in [vec![], vec![3], vec![2, 2], vec![2, 4]] {
        c.scenes = ids;
        assert!(!c.valid());
        assert_eq!(c.following(Some(0)), None);
    }
}
#[test]
fn design_bounds_and_layouts() {
    for id in 0..4 {
        for wide in [false, true] {
            let t = crate::theme::load(crate::builtin(id, wide).unwrap())
                .unwrap()
                .0;
            let mut d = Design::from_theme(&t);
            assert!(d.valid(&t));
            d.layers[0].opacity = 101;
            assert!(!d.valid(&t));
            d.layers[0].opacity = 100;
            d.layers[0].widget.x = 65535;
            assert!(!d.valid(&t));
        }
    }
}
