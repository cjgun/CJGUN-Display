//! Edits are expressed in fractions of the output, independent of preview size.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    Cover,
    Contain,
    Blur,
    Stretch,
}
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
pub struct Edit {
    pub fit: Fit,
    pub turn: u8,
    pub zoom: f32,
    pub x: f32,
    pub y: f32,
    pub start: u64,
    pub end: u64,
    pub speed: f64,
    pub brightness: u16,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Info {
    pub width: usize,
    pub height: usize,
    pub duration: u64,
    pub turn: u8,
}
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Preview {
    pub source: std::path::PathBuf,
    pub edit: Edit,
}
impl Edit {
    pub fn valid(&self, duration: u64) -> bool {
        self.turn < 4
            && (1.0..=4.0).contains(&self.zoom)
            && self.x.abs() <= 1.
            && self.y.abs() <= 1.
            && (0.25..=4.).contains(&self.speed)
            && self.brightness <= 200
            && self.end <= duration
            && self.start < self.end
            && self.end - self.start >= 100
            && self.seconds() <= 180.
    }
    pub fn seconds(&self) -> f64 {
        (self.end - self.start) as f64 / 1000. / self.speed
    }
    #[cfg(any(feature = "video-probe", test))]
    pub fn time(&self, t: f64) -> i64 {
        self.start as i64 * 10000 + (t * self.speed * 10000000.) as i64
    }
}
#[cfg(any(feature = "video-probe", test))]
mod raster {
    use super::*;
    use tiny_skia::{Color, FilterQuality, Pixmap, PixmapPaint, PixmapRef, Transform};
    impl Edit {
        fn transform(&self, sw: f32, sh: f32, dw: f32, dh: f32) -> Transform {
            let (w, h) = if self.turn % 2 == 0 {
                (sw, sh)
            } else {
                (sh, sw)
            };
            let (a, b) = (dw / w, dh / h);
            let k = if self.fit == Fit::Cover {
                a.max(b)
            } else {
                a.min(b)
            };
            let (sx, sy) = if self.fit == Fit::Stretch {
                (a, b)
            } else {
                (k, k)
            };
            let (sx, sy) = (sx * self.zoom, sy * self.zoom);
            let (w, h) = (sx * w, sy * h);
            let (x, y) = (
                (dw - w) * 0.5 + (dw - w).abs() * 0.5 * self.x,
                (dh - h) * 0.5 + (dh - h).abs() * 0.5 * self.y,
            );
            match self.turn {
                0 => Transform::from_row(sx, 0., 0., sy, x, y),
                1 => Transform::from_row(0., sy, -sx, 0., x + w, y),
                2 => Transform::from_row(-sx, 0., 0., -sy, x + w, y + h),
                _ => Transform::from_row(0., -sy, sx, 0., x, y + h),
            }
        }
        // Media Foundation provides BGRX with a potentially padded, bottom-up stride.
        // Keep the channels in BGR order for the panel renderer.
        pub fn draw(&self, src: (&[u8], usize, usize, i32), input: &mut Vec<u8>, out: &mut Pixmap) {
            let (data, w, h, stride) = src;
            input.resize(w * h * 4, 0);
            for (i, line) in input.chunks_exact_mut(w * 4).enumerate() {
                let start = if stride < 0 { h - 1 - i } else { i } * stride.unsigned_abs() as usize;
                line.copy_from_slice(&data[start..start + w * 4]);
                for px in line.chunks_exact_mut(4) {
                    px[3] = 255
                }
            }
            let source = PixmapRef::from_bytes(input, w as u32, h as u32).unwrap();
            let (dw, dh) = (out.width() as f32, out.height() as f32);
            let paint = PixmapPaint {
                quality: FilterQuality::Bilinear,
                ..Default::default()
            };
            out.fill(Color::BLACK);
            if self.fit == Fit::Blur {
                let mut small = Pixmap::new(out.width() / 20, out.height() / 20).unwrap();
                let cover = Edit {
                    fit: Fit::Cover,
                    zoom: 1.,
                    x: 0.,
                    y: 0.,
                    ..*self
                };
                small.draw_pixmap(
                    0,
                    0,
                    source,
                    &paint,
                    cover.transform(w as f32, h as f32, dw / 20., dh / 20.),
                    None,
                );
                out.draw_pixmap(
                    0,
                    0,
                    small.as_ref(),
                    &PixmapPaint {
                        opacity: 0.6,
                        ..paint.clone()
                    },
                    Transform::from_scale(20., 20.),
                    None,
                );
            }
            out.draw_pixmap(
                0,
                0,
                source,
                &paint,
                self.transform(w as f32, h as f32, dw, dh),
                None,
            );
            if self.brightness != 100 {
                let lut: [u8; 256] =
                    std::array::from_fn(|i| (i * self.brightness as usize / 100).min(255) as u8);
                for p in out.data_mut().chunks_exact_mut(4) {
                    for c in &mut p[..3] {
                        *c = lut[*c as usize]
                    }
                }
            }
        }
    }
}
#[test]
fn trim_and_crop() {
    let mut e = Edit {
        fit: Fit::Cover,
        turn: 0,
        zoom: 1.,
        x: -1.,
        y: 0.,
        start: 100,
        end: 2100,
        speed: 2.,
        brightness: 100,
    };
    assert!(e.valid(2100));
    assert!(!e.valid(2000));
    assert_eq!(e.seconds(), 1.);
    assert_eq!(e.time(0.5), 11000000);
    let src = [1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0];
    let mut out = tiny_skia::Pixmap::new(1, 2).unwrap();
    let mut input = vec![];
    e.draw((&src, 2, 2, -8), &mut input, &mut out);
    assert_eq!((out.data()[0], out.data()[4]), (4, 2));
    e.turn = 1;
    e.draw((&src, 2, 2, 8), &mut input, &mut out);
    assert_eq!((out.data()[0], out.data()[4]), (1, 2));
    e.end = 999999;
    assert!(!e.valid(e.end));
    e.speed = 0.;
    assert!(!e.valid(e.end))
}
