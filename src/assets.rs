use crate::{
    studio::{Design, Face},
    theme::{Kind, Result},
};
use fontdue::Font;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use tiny_skia::Pixmap;

#[derive(Default)]
pub struct Assets {
    pub images: BTreeMap<u8, Pixmap>,
    pub font: Option<Font>,
    pub bytes: BTreeMap<u8, Vec<u8>>,
}
// Slot zero is the theme's single TrueType face. Images use slots 1..16.
pub fn slots(design: &Design) -> BTreeSet<u8> {
    design
        .layers
        .iter()
        .filter_map(|l| match l.widget.kind {
            Kind::Graphic { asset, .. } => asset,
            _ if l.font == Face::Custom => Some(0),
            _ => None,
        })
        .collect()
}
pub fn path(id: u8) -> String {
    if id == 0 {
        "assets/font.ttf".into()
    } else {
        format!("assets/{id}.png")
    }
}
pub const LIMIT: u64 = 2 * 1024 * 1024;
impl Assets {
    pub fn load(
        ids: BTreeSet<u8>,
        mut read: impl FnMut(&str) -> Result<Vec<u8>>,
    ) -> Result<Arc<Self>> {
        let mut out = Self::default();
        let mut pixels = 0u64;
        for id in ids {
            let data = read(&path(id))?;
            if id == 0 {
                let bad = "Нужен обычный шрифт TTF до 2 МиБ и 8192 глифов";
                let face = ttf_parser::Face::parse(&data, 0).map_err(|_| bad)?;
                if !data.starts_with(&[0, 1, 0, 0])
                    || face.tables().glyf.is_none()
                    || face
                        .raw_face()
                        .table(ttf_parser::Tag::from_bytes(b"fvar"))
                        .is_some()
                    || face.number_of_glyphs() > 8192
                {
                    return Err(bad.into());
                }
                let bounds = face.global_bounding_box();
                let em = face.units_per_em() as i32;
                if [bounds.x_min, bounds.x_max, bounds.y_min, bounds.y_max]
                    .into_iter()
                    .any(|v| (v as i32).abs() > 4 * em)
                {
                    return Err(bad.into());
                }
                let font = std::panic::catch_unwind(|| {
                    Font::from_bytes(
                        data.as_slice(),
                        fontdue::FontSettings {
                            load_substitutions: false,
                            ..Default::default()
                        },
                    )
                })
                .map_err(|_| bad)?
                .map_err(|_| bad)?;
                out.font = Some(font);
            } else {
                let bad = "Неверный PNG слоя или превышен лимит изображений";
                let reader = png::Decoder::new(data.as_slice())
                    .read_info()
                    .map_err(|_| bad)?;
                let info = reader.info();
                if info.width > 1024
                    || info.height > 1024
                    || info.interlaced
                    || info.bit_depth != png::BitDepth::Eight
                    || !matches!(info.color_type, png::ColorType::Rgb | png::ColorType::Rgba)
                {
                    return Err(bad.into());
                }
                pixels += info.width as u64 * info.height as u64;
                if pixels > 4 * 1024 * 1024 {
                    return Err(bad.into());
                }
                out.images
                    .insert(id, Pixmap::decode_png(&data).map_err(|_| bad)?);
            }
            out.bytes.insert(id, data);
        }
        Ok(Arc::new(out))
    }
}

#[test]
fn rejects_broken_font_and_oversized_art() {
    assert!(Assets::load([0].into(), |_| Ok(b"invalid".to_vec())).is_err());
    let img = Pixmap::new(1025, 1).unwrap().encode_png().unwrap();
    assert!(Assets::load([1].into(), |_| Ok(img.clone())).is_err());
    let img = Pixmap::new(1024, 1024).unwrap().encode_png().unwrap();
    assert!(Assets::load([1, 2, 3, 4, 5].into(), |_| Ok(img.clone())).is_err());
}
