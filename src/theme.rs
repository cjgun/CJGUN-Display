use serde::{Deserialize, Serialize};
use std::io::{Cursor, Read};
use tiny_skia::Pixmap;

pub type Result<T> = std::result::Result<T, String>;
pub type Rgb = [u8; 3];
#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub version: u8,
    pub name: String,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub seconds: bool,
    pub widgets: Vec<Widget>,
}
#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Widget {
    pub sensor: String,
    pub x: u16,
    pub y: u16,
    pub color: Rgb,
    pub kind: Kind,
}
#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Box,
    Frame,
    Ellipse,
    Line,
    Image,
}

#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum Kind {
    Graphic {
        width: u16,
        height: u16,
        shape: Shape,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gradient: Option<Rgb>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        asset: Option<u8>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        reverse: bool,
    },
    Text {
        size: u16,
        align: u8,
        unit: bool,
        #[serde(default)]
        max_width: u16,
    },
    Bar {
        width: u16,
        height: u16,
        track: Rgb,
        reverse: bool,
    },
    Ring {
        radius: u16,
        thickness: u16,
        track: Rgb,
        segments: u8,
    },
    Chart {
        width: u16,
        height: u16,
    },
}

fn check(cond: bool) -> Result<()> {
    cond.then_some(())
        .ok_or("Недопустимый формат темы CJGUN Display v1".into())
}
impl Theme {
    pub fn landscape(&self) -> bool {
        self.width > self.height
    }
    pub fn validate(&self) -> Result<()> {
        check(
            self.version == 1
                && matches!((self.width, self.height), (480, 1920) | (1920, 480))
                && !self.name.trim().is_empty()
                && self.name.chars().count() <= 64
                && !self.name.chars().any(char::is_control)
                && self.widgets.len() <= 100,
        )?;
        for w in &self.widgets {
            let (x, y) = (w.x as u32, w.y as u32);
            check(
                x <= self.width
                    && y <= self.height
                    && !w.sensor.is_empty()
                    && w.sensor.len() <= 32
                    && w.sensor
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'_'),
            )?;
            check(match w.kind {
                Kind::Text {
                    size,
                    align,
                    max_width,
                    ..
                } => (6..=180).contains(&size) && align <= 2 && max_width <= 1920,
                Kind::Graphic {
                    width,
                    height,
                    shape,
                    asset,
                    gradient,
                    ..
                } => {
                    width > 0
                        && height > 0
                        && x + width as u32 <= self.width
                        && y + height as u32 <= self.height
                        && if shape == Shape::Image {
                            matches!(asset, Some(1..=16)) && gradient.is_none()
                        } else {
                            asset.is_none()
                        }
                }
                Kind::Bar { width, height, .. } | Kind::Chart { width, height } => {
                    width > 0
                        && height > 0
                        && x + width as u32 <= self.width
                        && y + height as u32 <= self.height
                }
                Kind::Ring {
                    radius,
                    thickness,
                    segments,
                    ..
                } => {
                    let r = radius as u32;
                    thickness > 0
                        && thickness < radius
                        && r <= 240
                        && segments <= 96
                        && x >= r
                        && y >= r
                        && x + r <= self.width
                        && y + r <= self.height
                }
            })?
        }
        Ok(())
    }
}
pub fn load(bytes: &[u8]) -> Result<(Theme, Pixmap)> {
    check(bytes.len() <= 6 * 1024 * 1024)?;
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "Ожидается архив .cjtheme")?;
    check(z.len() == 2)?;
    let mut read = |name: &str, limit: u64| -> Result<Vec<u8>> {
        let f = z.by_name(name).map_err(|_| format!("Нет файла {name}"))?;
        check(f.size() <= limit)?;
        let mut data = vec![];
        f.take(limit + 1)
            .read_to_end(&mut data)
            .map_err(|_| "Ошибка чтения темы")?;
        check(data.len() as u64 <= limit)?;
        Ok(data)
    };
    let t: Theme =
        serde_json::from_slice(&read("theme.json", 65536)?).map_err(|_| "Ошибка в theme.json")?;
    t.validate()?;
    check(
        !t.widgets
            .iter()
            .any(|w| matches!(w.kind, Kind::Graphic { .. })),
    )?;
    let png = read("background.png", 5 * 1024 * 1024)?;
    let bg = decode_png(&t, &png)?;
    Ok((t, bg))
}
pub fn decode_png(t: &Theme, png: &[u8]) -> Result<Pixmap> {
    let dec = png::Decoder::new(Cursor::new(&png));
    let reader = dec.read_info().map_err(|_| "Ошибка заголовка PNG")?;
    let info = reader.info();
    check(
        info.width == t.width
            && info.height == t.height
            && info.bit_depth == png::BitDepth::Eight
            && matches!(info.color_type, png::ColorType::Rgb | png::ColorType::Rgba)
            && !info.interlaced,
    )?;
    Pixmap::decode_png(png).map_err(|_| "Ошибка фона PNG".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_invalid_geometry() {
        let (mut t, _) = load(crate::SCENES[1]).unwrap();
        t.widgets[0].x = 65535;
        assert!(t.validate().is_err());
        t.widgets[0].x = 40;
        t.version = 2;
        assert!(t.validate().is_err());
    }
    #[test]
    fn reject_unknown_paths() {
        let mut bytes = Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut bytes);
            for name in ["theme.json", "../background.png", "tools.exe"] {
                z.start_file(name, zip::write::SimpleFileOptions::default())
                    .unwrap();
            }
            z.finish().unwrap();
        }
        assert!(load(bytes.get_ref()).is_err())
    }
    #[test]
    fn enforce_file_limit() {
        assert!(load(&vec![0; 6 * 1024 * 1024 + 1]).is_err());
    }
}
