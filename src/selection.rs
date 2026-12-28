use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub struct Id {
    pub adapter: u64,
    pub vendor: u32,
    pub device: u32,
    pub label: String,
    pub encoder: String,
}
impl Id {
    pub fn matches(&self, kind: &str) -> bool {
        match kind {
            "gpu" | "cpu" => true,
            "nvidia" => self.vendor == 0x10de,
            "intel" => self.vendor == 0x8086,
            "amd" => self.vendor == 0x1002,
            _ => false,
        }
    }
    pub fn title(&self) -> String {
        if self.label.is_empty() {
            self.encoder.clone()
        } else {
            format!("{} / {}", self.label, self.encoder)
        }
    }
}
// Keep separate adapters with the same marketing name. Sort for stable child indices.
pub fn unique<T>(items: &mut Vec<(Id, T)>) {
    let mut keys = BTreeSet::new();
    items.retain(|(id, _)| keys.insert(id.clone()));
    items.sort_by(|a, b| a.0.cmp(&b.0));
}
#[derive(Serialize, Deserialize)]
pub struct Selection {
    pub version: String,
    pub saved: u64,
    pub available: Vec<Id>,
    pub selected: usize,
    pub fps: u32,
}
impl Selection {
    pub fn valid(&self, now: u64, list: &[Id], kind: &str) -> bool {
        self.version == env!("CARGO_PKG_VERSION")
            && self.available == list
            && now.checked_sub(self.saved).is_some_and(|age| age < 86400)
            && matches!(self.fps, 10 | 15 | 20 | 30)
            && list.get(self.selected).is_some_and(|id| id.matches(kind))
    }
}
#[cfg(test)]
fn amd(n: u64) -> Id {
    Id {
        adapter: n,
        vendor: 0x1002,
        device: 1,
        label: "Radeon".into(),
        encoder: "AMDh264Encoder".into(),
    }
}
#[test]
fn keep_distinct_boards() {
    let mut list = vec![(amd(2), 3), (amd(1), 5), (amd(1), 7)];
    unique(&mut list);
    assert_eq!(list, vec![(amd(1), 5), (amd(2), 3)]);
    assert_eq!(amd(1).title(), "Radeon / AMDh264Encoder");
    assert!(amd(1).matches("amd"));
    assert!(!amd(1).matches("intel"));
    assert!(!amd(1).matches("nvidia"));
    for (vendor, name) in [(0x8086, "intel"), (0x10de, "nvidia")] {
        let id = Id { vendor, ..amd(9) };
        assert!(id.matches(name) && id.matches("gpu") && !id.matches("amd"));
    }
}
#[test]
fn invalidate_stale_selection() {
    let mut entry = Selection {
        version: env!("CARGO_PKG_VERSION").into(),
        saved: 100,
        available: vec![amd(4)],
        selected: 0,
        fps: 30,
    };
    let list = entry.available.clone();
    assert!(entry.valid(100, &list, "gpu"));
    assert!(!entry.valid(99, &list, "gpu"));
    assert!(!entry.valid(86500, &list, "gpu"));
    assert!(!entry.valid(101, &[amd(3)], "gpu"));
    assert!(!entry.valid(101, &list, "intel"));
    entry.selected = 1;
    assert!(!entry.valid(101, &list, "gpu"));
    entry.selected = 0;
    entry.fps = 0;
    assert!(!entry.valid(101, &list, "gpu"));
    entry.fps = 15;
    entry.version = "old".into();
    assert!(!entry.valid(101, &list, "gpu"));
}
