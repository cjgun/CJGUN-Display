use crate::studio::{Design, Face, Plot};
use crate::{
    data,
    theme::{Kind, Result, Rgb, Theme},
};
use fontdue::{Font, Metrics};
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use tiny_skia::*;
struct Glyph {
    m: Metrics,
    alpha: Vec<u8>,
}
pub struct Engine {
    pub theme: Theme,
    pub assets: std::sync::Arc<crate::assets::Assets>,
    started: std::time::Instant,
    bg: Pixmap,
    black: bool,
    buf: Pixmap,
    portrait: Vec<u8>,
    rotated: bool,
    font: Font,
    pub design: Option<Design>,
    fonts: HashMap<Face, Font>,
    original: Vec<crate::theme::Widget>,
    cache: HashMap<(Face, u16, char), Glyph>,
    history: HashMap<String, VecDeque<u16>>,
    last: Vec<String>,
    levels: HashMap<String, (f32, f32)>,
}
fn paint(c: (Rgb, u8)) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c.0[0], c.0[1], c.0[2], c.1);
    p
}
fn rect(dst: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, c: (Rgb, u8)) {
    if let Some(r) = Rect::from_xywh(x, y, w, h) {
        dst.fill_rect(r, &paint(c), Transform::identity(), None);
    }
}
fn stroke(dst: &mut Pixmap, b: PathBuilder, c: (Rgb, u8), width: f32) {
    if let Some(path) = b.finish() {
        dst.stroke_path(
            &path,
            &paint(c),
            &Stroke {
                width,
                ..Default::default()
            },
            Transform::identity(),
            None,
        );
    }
}
fn arc(dst: &mut Pixmap, x: f32, y: f32, r: f32, th: f32, c: (Rgb, u8), start: f32, end: f32) {
    let mut b = PathBuilder::new();
    let n = (((end - start) * r * 3.).ceil() as usize).max(2);
    for j in 0..=n {
        let a = std::f32::consts::TAU * (start + (end - start) * j as f32 / n as f32);
        let (xx, yy) = (x + r * a.sin(), y - r * a.cos());
        if j == 0 {
            b.move_to(xx, yy)
        } else {
            b.line_to(xx, yy)
        }
    }
    stroke(dst, b, c, th);
}
impl Engine {
    pub fn base_png(&self) -> Result<Vec<u8>> {
        self.bg
            .encode_png()
            .map_err(|_| "Ошибка кодирования фона".into())
    }
    pub fn new(bytes: &[u8]) -> Result<Self> {
        let (theme, bg) = crate::theme::load(bytes)?;
        Ok(Self::from_parts(theme, bg))
    }
    pub fn from_parts(theme: Theme, bg: Pixmap) -> Self {
        Self {
            assets: Default::default(),
            started: std::time::Instant::now(),
            original: theme.widgets.clone(),
            design: None,
            fonts: HashMap::new(),
            theme,
            buf: bg.clone(),
            bg,
            black: false,
            portrait: Vec::new(),
            rotated: false,
            font: Font::from_bytes(
                include_bytes!("../ui/RussoOne.ttf") as &[u8],
                Default::default(),
            )
            .unwrap(),
            history: HashMap::new(),
            cache: HashMap::new(),
            last: vec![],
            levels: HashMap::new(),
        }
    }
    // Change only the base layer of our built-in designs, once per switch.
    // Keep history, sensor readings, text and accent colours intact.
    pub fn background(&mut self, scene: usize, black: bool) -> Result<()> {
        if self.black == black {
            return Ok(());
        }
        let Some(bytes) = crate::builtin(scene, self.theme.landscape()) else {
            return Ok(());
        };
        if black {
            let base: [u8; 3] = if scene == 3 {
                [5, 12, 23]
            } else {
                [11, 15, 22]
            };
            for pixel in self.bg.data_mut().chunks_exact_mut(4) {
                let distance = (0..3).map(|i| pixel[i].abs_diff(base[i])).max().unwrap();
                // Fade the correction at antialiased edges.
                let weight = distance.saturating_sub(2).min(16) as u16;
                if weight < 16 {
                    for channel in &mut pixel[..3] {
                        *channel = ((*channel as u16 * weight + 8) / 16) as u8;
                    }
                }
            }
        } else {
            self.bg = crate::theme::load(bytes)?.1;
        }
        self.black = black;
        self.last.clear();
        Ok(())
    }
    // Cache printed captions and decoration once. The rest of the theme
    // remains transparent to the moving layer.
    #[cfg(any(feature = "video-probe", test))]
    pub fn foreground(&self, scene: usize) -> Vec<(u32, [u8; 4])> {
        if scene >= crate::SCENES.len() {
            return vec![];
        }
        self.bg
            .data()
            .chunks_exact(4)
            .enumerate()
            .filter(|(_, p)| p[..3].iter().any(|&v| v > 37))
            .map(|(i, p)| (i as u32, *<&[u8; 4]>::try_from(p).unwrap()))
            .collect()
    }
    #[cfg(any(feature = "video-probe", test))]
    pub fn overlay(&mut self, ink: &[(u32, [u8; 4])]) {
        let dst = self.bg.data_mut();
        for &(i, pixel) in ink {
            let at = i as usize * 4;
            dst[at..at + 4].copy_from_slice(&pixel);
        }
    }
    // Hold a dimmed background under the text. Reuse the theme pixmap.
    #[cfg(any(feature = "video-probe", test))]
    pub fn movie(&mut self, data: &[u8], w: usize, h: usize, stride: i32) {
        let (dw, dh) = (self.bg.width() as usize, self.bg.height() as usize);
        let turn = (dw > dh) != (w > h);
        let (vw, vh) = if turn { (h, w) } else { (w, h) };
        let rows = stride.unsigned_abs() as usize;
        for (y, line) in self.bg.data_mut().chunks_exact_mut(dw * 4).enumerate() {
            let v = y * vh / dh;
            for (x, p) in line.chunks_exact_mut(4).enumerate() {
                let u = x * vw / dw;
                let (sx, sy) = if turn { (v, h - 1 - u) } else { (u, v) };
                let sy = if stride < 0 { h - 1 - sy } else { sy };
                let i = sy * rows + sx * 4;
                p.copy_from_slice(&[data[i + 2] >> 1, data[i + 1] >> 1, data[i] >> 1, 255]);
            }
        }
        self.last.clear();
    }
    #[cfg(any(feature = "video-probe", test))]
    pub fn contour(&mut self, seconds: f32) {
        // Native coordinates along the long and short edges. Only the
        // narrow borders change. Keep the centre under measurements black.
        let wide = self.theme.landscape();
        let phase = seconds.rem_euclid(20.) * std::f32::consts::TAU / 20.;
        let first = self.last.is_empty();
        if first {
            self.bg.fill(tiny_skia::Color::BLACK)
        }
        let dst = self.bg.data_mut();
        for y in 0..1920 {
            for side in 0..2 {
                let t = if side == 0 {
                    y as f32
                } else {
                    (1919 - y) as f32
                };
                let a = t * 0.0068 + phase * 2. + side as f32 * 1.94;
                let b = t * 0.011 + phase * 3. + side as f32 * 0.69;
                let c = t * 0.0038 + phase;
                let base = 23. + 12. * a.sin() + 7. * b.sin();
                let focus = 0.5 + 0.5 * (t * 0.010 + phase * 4.).sin();
                let strength = 0.32 + 0.48 * focus;
                let mut strip = [0f32; 108];
                for lane in 0..8 {
                    let k = lane as f32;
                    let centre =
                        base + 3.1 * k + 2.9 * k * (c + k * 0.13).cos() + 4. * (b + k * 0.3).sin();
                    let peak = if lane == 0 { 146. } else { 46. - k * 4. };
                    let start = (centre - 7.).max(0.) as usize;
                    for (x, p) in strip.iter_mut().enumerate().skip(start).take(16) {
                        let d = (x as f32 - centre).abs();
                        let core = (1. - d * 0.64).max(0.);
                        let halo = (1. - d / 7.).max(0.);
                        *p += peak * (core * core + 0.14 * halo * halo);
                    }
                }
                let pulse = ((t * 0.01309 + phase * 5.).cos().max(0.)).powi(12);
                let tint = 0.5 + 0.5 * (a * 2. - phase).sin();
                for (i, p) in strip.iter().enumerate() {
                    let d = 1. - i as f32 / 108.;
                    let glow = d * d * (12. + 21. * focus);
                    let v = (*p * strength + glow) * (0.86 + 0.3 * pulse);
                    let x = if side == 0 { i } else { 479 - i };
                    let offset = 4 * if wide { x * 1920 + y } else { y * 480 + x };
                    let line = if i == 5 || i == 6 { pulse * 125. } else { 0. };
                    dst[offset..offset + 4].copy_from_slice(&[
                        (v * 0.10 + line * 0.6) as u8,
                        (v * (0.62 + 0.56 * tint) + line) as u8,
                        (v * (1.15 - 0.44 * tint) + line) as u8,
                        255,
                    ]);
                }
            }
        }
        self.last.clear();
    }
    #[cfg(any(feature = "video-probe", test))]
    pub fn aurora(&mut self, seconds: f32) {
        let w = self.bg.width() as usize;
        let h = self.bg.height() as usize;
        let wide = w > h;
        for (y, line) in self.bg.data_mut().chunks_exact_mut(w * 4).enumerate() {
            let t = y as f32 / h as f32;
            let peak = 0.5
                + 0.29 * (t * 6.28 + seconds * 0.68).sin()
                + 0.12 * (t * 11. - seconds * 0.95).sin();
            let tone = (0.5 + 0.5 * (seconds * 0.59 + 4.8 * t).cos()) * 39.;
            for (x, p) in line.chunks_exact_mut(4).enumerate() {
                let d = (x as f32 / w as f32 - peak) * if wide { 4.0 } else { 2.8 };
                let a = (1. - d * d).max(0.);
                let k = a * a * a;
                p.copy_from_slice(&[
                    (4. + k * (48. - tone)) as u8,
                    (7. + k * (21. + tone)) as u8,
                    (16. + 70. * k) as u8,
                    255,
                ]);
            }
        }
        self.last.clear();
    }
    pub fn customize(&mut self, design: Option<Design>) -> Result<()> {
        if self.design == design {
            return Ok(());
        }
        if let Some(d) = &design {
            if !d.valid(&self.theme)
                || crate::assets::slots(d)
                    .iter()
                    .any(|id| !self.assets.bytes.contains_key(id))
            {
                return Err("Проверьте размер и положение слоёв".into());
            }
            self.theme.widgets = d.layers.iter().map(|l| l.widget.clone()).collect();
            for layer in &d.layers {
                let name = match layer.font {
                    Face::Russo | Face::Custom => continue,
                    Face::Segoe => "segoeui.ttf",
                    Face::Mono => "consola.ttf",
                    Face::Bold => "arialbd.ttf",
                };
                if self.fonts.contains_key(&layer.font) {
                    continue;
                }
                if let Some(dir) = std::env::var_os("WINDIR") {
                    if let Some(font) = crate::settings::read(
                        &std::path::PathBuf::from(dir).join("Fonts").join(name),
                        8 * 1024 * 1024,
                    )
                    .and_then(|b| Font::from_bytes(b, Default::default()).ok())
                    {
                        self.fonts.insert(layer.font, font);
                    }
                }
            }
        } else {
            self.theme.widgets.clone_from(&self.original)
        }
        // Forget samples for deleted plots, but preserve their history on a move or style edit.
        self.history.retain(|name, _| {
            self.theme
                .widgets
                .iter()
                .any(|w| w.sensor == *name && matches!(w.kind, Kind::Chart { .. }))
        });
        self.levels.retain(|name, _| {
            self.theme.widgets.iter().any(|w| {
                w.sensor == *name && matches!(w.kind, Kind::Bar { .. } | Kind::Ring { .. })
            })
        });
        self.design = design;
        self.last.clear();
        Ok(())
    }
    pub fn update(&mut self, d: &Value) -> bool {
        self.paint_sample(d, true, 1.)
    }
    // Text is always the measured value. Only the gauges and graph position move.
    pub fn paint_sample(&mut self, d: &Value, fresh: bool, progress: f32) -> bool {
        self.paint_at(
            d,
            fresh,
            progress,
            self.started.elapsed().as_millis() as u64,
        )
    }
    fn paint_at(&mut self, d: &Value, fresh: bool, progress: f32, ms: u64) -> bool {
        let progress = progress.clamp(0., 1.);
        let mut sig = vec![];
        let mut seen = std::collections::HashSet::new();
        let mut gauges = std::collections::HashSet::new();
        for (i, w) in self.theme.widgets.iter().enumerate() {
            let value = data::value(d, &w.sensor);
            let item = match w.kind {
                Kind::Graphic { .. } => String::new(),
                Kind::Text { unit, .. } => self
                    .design
                    .as_ref()
                    .and_then(|d| d.layers[i].caption.clone())
                    .unwrap_or_else(|| data::label(d, &w.sensor, unit)),
                Kind::Chart { .. } => {
                    let h = self.history.entry(w.sensor.clone()).or_default();
                    if fresh && seen.insert(&w.sensor) {
                        if let Some(v) = value {
                            if h.len() >= 60 {
                                h.pop_front();
                            }
                            h.push_back(v.round().clamp(0., 65535.) as u16);
                        } else {
                            h.clear()
                        }
                    }
                    format!("{h:?}/{}", if h.len() > 1 { progress } else { 1. })
                }
                _ => {
                    let v = value.unwrap_or(0.).clamp(0., 100.) as f32;
                    let level = self.levels.entry(w.sensor.clone()).or_insert((v, v));
                    if fresh && gauges.insert(&w.sensor) {
                        *level = (level.1, v);
                    }
                    let draw = level.0 + (level.1 - level.0) * progress;
                    format!("{draw:.0}")
                }
            };
            sig.push(item);
        }
        if let Some(design) = &self.design {
            for l in &design.layers {
                if let Some(a) = l.animation {
                    sig.push(((a.alpha(ms) * l.opacity as f32 * 2.55).round() as u8).to_string());
                }
            }
        }
        if sig == self.last && !self.last.is_empty() {
            return false;
        }
        if sig.is_empty() {
            sig.push("still".into());
            if sig == self.last {
                return false;
            }
        }
        self.last = sig;
        let opacity = self.design.as_ref().map_or(100, |d| d.background);
        if opacity == 100 {
            self.buf.data_mut().copy_from_slice(self.bg.data());
        } else {
            for (p, src) in self
                .buf
                .data_mut()
                .chunks_exact_mut(4)
                .zip(self.bg.data().chunks_exact(4))
            {
                for k in 0..3 {
                    p[k] = (src[k] as u16 * opacity as u16 / 100) as u8
                }
                p[3] = 255;
            }
        }
        for (i, w) in self.theme.widgets.iter().enumerate() {
            let layer = self.design.as_ref().map(|d| &d.layers[i]);
            let alpha = layer.map_or(255, |l| {
                (l.opacity as f32 * 2.55 * l.animation.map_or(1.0, |a| a.alpha(ms))).round() as u8
            });
            if alpha == 0 {
                continue;
            }
            let face = layer.map_or(Face::Russo, |l| l.font);
            let font = if face == Face::Custom {
                self.assets.font.as_ref()
            } else {
                self.fonts.get(&face)
            }
            .unwrap_or(&self.font);
            let (x, y, c) = (w.x as f32, w.y as f32, (w.color, alpha));
            let ratio = self.levels.get(&w.sensor).map_or(0., |(from, to)| {
                (from + (to - from) * progress).round() / 100.
            });
            match w.kind {
                Kind::Graphic {
                    width,
                    height,
                    shape,
                    asset,
                    gradient,
                    reverse,
                } => {
                    use crate::theme::Shape;
                    let (width, height) = (width as f32, height as f32);
                    let weight = layer.map_or(2., |l| l.weight as f32).min(width).min(height);
                    if let Some(src) = asset.and_then(|id| self.assets.images.get(&id)) {
                        let t = Transform::from_row(
                            width / src.width() as f32,
                            0.,
                            0.,
                            height / src.height() as f32,
                            x,
                            y,
                        );
                        let ink = PixmapPaint {
                            opacity: alpha as f32 / 255.,
                            quality: FilterQuality::Bilinear,
                            ..Default::default()
                        };
                        self.buf.draw_pixmap(0, 0, src.as_ref(), &ink, t, None);
                        continue;
                    }
                    let mut ink = paint(c);
                    if let Some(end) = gradient {
                        let color = |rgb: Rgb| Color::from_rgba8(rgb[0], rgb[1], rgb[2], alpha);
                        if let Some(shader) = LinearGradient::new(
                            Point::from_xy(x, y),
                            Point::from_xy(x + width, y),
                            vec![
                                GradientStop::new(0., color(w.color)),
                                GradientStop::new(1., color(end)),
                            ],
                            SpreadMode::Pad,
                            Transform::identity(),
                        ) {
                            ink.shader = shader;
                        }
                    }
                    let bounds = Rect::from_xywh(x, y, width, height).unwrap();
                    let t = Transform::identity();
                    let stroke = Stroke {
                        width: weight,
                        ..Default::default()
                    };
                    match shape {
                        Shape::Box => self.buf.fill_rect(bounds, &ink, t, None),
                        Shape::Frame => {
                            if let Some(inner) = Rect::from_xywh(
                                x + weight / 2.,
                                y + weight / 2.,
                                width - weight,
                                height - weight,
                            ) {
                                self.buf.stroke_path(
                                    &PathBuilder::from_rect(inner),
                                    &ink,
                                    &stroke,
                                    t,
                                    None,
                                )
                            } else {
                                self.buf.fill_rect(bounds, &ink, t, None)
                            }
                        }
                        Shape::Ellipse => {
                            if let Some(p) = PathBuilder::from_oval(bounds) {
                                self.buf.fill_path(&p, &ink, FillRule::Winding, t, None)
                            }
                        }
                        Shape::Line => {
                            let mut b = PathBuilder::new();
                            let (top, bot) = (y + weight / 2., y + height - weight / 2.);
                            b.move_to(x, if reverse { bot } else { top });
                            b.line_to(x + width, if reverse { top } else { bot });
                            if let Some(p) = b.finish() {
                                self.buf.stroke_path(&p, &ink, &stroke, t, None)
                            }
                        }
                        Shape::Image => {}
                    }
                }
                Kind::Text {
                    size,
                    align,
                    max_width,
                    ..
                } => {
                    let s = &self.last[i];
                    let mut size = size;
                    let width: f32 = s
                        .chars()
                        .map(|ch| font.metrics(ch, size as f32).advance_width)
                        .sum();
                    if max_width != 0 && width > max_width as f32 {
                        size = ((size as f32 * max_width as f32 / width) as u16).max(7)
                    }
                    let mut left = x - s
                        .chars()
                        .map(|ch| font.metrics(ch, size as f32).advance_width)
                        .sum::<f32>()
                        * align as f32
                        * 0.5;
                    if self.cache.len() > 768 {
                        self.cache.clear();
                    }
                    let (pw, ph) = (self.buf.width() as i32, self.buf.height() as i32);
                    let dst = self.buf.data_mut();
                    for ch in s.chars() {
                        let g = self.cache.entry((face, size, ch)).or_insert_with(|| {
                            let metrics = font.metrics(ch, size as f32);
                            let (m, alpha) = if face == Face::Custom
                                && (metrics.width > 512 || metrics.height > 512)
                            {
                                (Metrics::default(), vec![])
                            } else {
                                font.rasterize(ch, size as f32)
                            };
                            Glyph { m, alpha }
                        });
                        let m = g.m;
                        let base_x = left.round() as i32 + m.xmin;
                        let base_y = w.y as i32 - m.ymin - m.height as i32;
                        for row in 0..m.height {
                            let yy = base_y + row as i32;
                            if yy < 0 || yy >= ph {
                                continue;
                            }
                            for col in 0..m.width {
                                let xx = base_x + col as i32;
                                if xx < 0 || xx >= pw {
                                    continue;
                                }
                                let a = g.alpha[row * m.width + col] as u16 * alpha as u16 / 255;
                                if a == 0 {
                                    continue;
                                }
                                let pos = ((yy * pw + xx) * 4) as usize;
                                for k in 0..3 {
                                    dst[pos + k] =
                                        ((dst[pos + k] as u16 * (255 - a) + c.0[k] as u16 * a)
                                            / 255) as u8;
                                }
                            }
                        }
                        left += m.advance_width;
                    }
                }
                Kind::Bar {
                    width,
                    height,
                    track,
                    reverse,
                } => {
                    let len = width as f32;
                    rect(&mut self.buf, x, y, len, height as f32, (track, alpha));
                    rect(
                        &mut self.buf,
                        x + if reverse { len * (1. - ratio) } else { 0. },
                        y,
                        len * ratio,
                        height as f32,
                        c,
                    );
                }
                Kind::Ring {
                    radius,
                    thickness,
                    track,
                    segments,
                } => {
                    let th = thickness as f32;
                    let r = radius as f32 - th / 2.;
                    if segments > 0 {
                        let count = segments as f32;
                        for j in 0..segments {
                            let col = if (j as f32) < (count * ratio).round() {
                                c
                            } else {
                                (track, alpha)
                            };
                            arc(
                                &mut self.buf,
                                x,
                                y,
                                r,
                                th,
                                col,
                                (j as f32 + 0.1) / count,
                                (j as f32 + 0.9) / count,
                            )
                        }
                    } else {
                        arc(&mut self.buf, x, y, r, th, (track, alpha), 0., 1.);
                        if ratio > 0. {
                            arc(&mut self.buf, x, y, r, th, c, 0., ratio)
                        }
                    }
                }
                Kind::Chart { width, height } => {
                    let history = &self.history[&w.sensor];
                    let span = layer.map_or(60, |l| l.span as usize);
                    let weight = layer.map_or(3., |l| l.weight as f32);
                    let plot = layer.map_or(Plot::Line, |l| l.plot);
                    let h: Vec<_> = history
                        .iter()
                        .skip(history.len().saturating_sub(span))
                        .copied()
                        .collect();
                    let mut right = x;
                    let max = (*h.iter().max().unwrap_or(&0)).max(100) as f32;
                    let mut b = PathBuilder::new();
                    for (n, v) in h.iter().enumerate() {
                        let mut pos = n as f32;
                        let mut reading = *v as f32;
                        if h.len() > 1 {
                            let t = 1. - progress;
                            if n + 1 == h.len() {
                                reading += (h[n - 1] as f32 - reading) * t;
                                if h.len() < span {
                                    pos -= t;
                                }
                            } else if h.len() == span {
                                pos += t;
                            }
                        }
                        let xx = x + width as f32 * pos / (span - 1) as f32;
                        let yy = y + height as f32 * (1. - reading / max);
                        right = xx;
                        if plot == Plot::Bars {
                            let bw = weight.min(width as f32 / span as f32);
                            rect(
                                &mut self.buf,
                                xx.min(x + width as f32 - bw),
                                yy,
                                bw,
                                (y + height as f32 - yy).max(0.),
                                c,
                            );
                            continue;
                        }
                        if n == 0 {
                            b.move_to(xx, yy)
                        } else {
                            b.line_to(xx, yy)
                        }
                    }
                    if h.len() > 1 && plot != Plot::Bars {
                        if plot == Plot::Area {
                            let mut area = b.clone();
                            area.line_to(right, y + height as f32);
                            area.line_to(x, y + height as f32);
                            area.close();
                            if let Some(path) = area.finish() {
                                self.buf.fill_path(
                                    &path,
                                    &paint((w.color, alpha / 3)),
                                    FillRule::Winding,
                                    Transform::identity(),
                                    None,
                                );
                            }
                        }
                        stroke(&mut self.buf, b, c, weight)
                    }
                }
            }
        }
        true
    }
    pub fn png(&self) -> Vec<u8> {
        self.buf.encode_png().unwrap()
    }
    pub fn prepare(&mut self, flip: bool) {
        let src = self.buf.data();
        self.rotated = self.theme.landscape() || flip;
        if self.rotated {
            self.portrait.resize(src.len(), 0);
            rotate(src, &mut self.portrait, self.theme.landscape(), flip);
        }
    }
    /// One packet per frame. Stick to JPEG once a detailed theme exceeds
    /// the conservative PNG limit, to avoid repeated double encoding.
    pub fn packet(&mut self, prefer_jpeg: &mut bool) -> Result<Vec<u8>> {
        if !*prefer_jpeg {
            let png = self.packet_png();
            if png.len() <= crate::panel::PNG_LIMIT {
                return Ok(png);
            }
            *prefer_jpeg = true;
        }
        self.jpeg()
    }
    pub fn screen_rgba(&self) -> &[u8] {
        if self.rotated {
            &self.portrait
        } else {
            self.buf.data()
        }
    }
    pub fn packet_png(&mut self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(500000);
        {
            let mut p = png::Encoder::new(&mut bytes, 480, 1920);

            p.set_color(png::ColorType::Rgba);
            p.set_filter(if self.theme.landscape() {
                png::FilterType::Up
            } else {
                png::FilterType::Sub
            });
            p.set_compression(png::Compression::Fast);
            p.write_header()
                .unwrap()
                .write_image_data(self.screen_rgba())
                .unwrap();
        }
        bytes
    }
    pub fn thumbnail(&self) -> Result<Vec<u8>> {
        Self::half_size(self.screen_rgba(), 480, 1920)
    }
    #[cfg(any(test, windows))]
    pub fn cover(&self) -> Result<Vec<u8>> {
        Self::half_size(
            self.buf.data(),
            self.buf.width() as usize,
            self.buf.height() as usize,
        )
    }
    fn half_size(data: &[u8], width: usize, height: usize) -> Result<Vec<u8>> {
        let mut pixels = Vec::with_capacity(width * height * 3 / 4);
        for rows in data.chunks_exact(width * 8) {
            let (top, bottom) = rows.split_at(width * 4);
            for (a, b) in top.chunks_exact(8).zip(bottom.chunks_exact(8)) {
                for c in 0..3 {
                    pixels.push(
                        ((a[c] as u16 + a[c + 4] as u16 + b[c] as u16 + b[c + 4] as u16 + 2) >> 2)
                            as u8,
                    );
                }
            }
        }
        let mut jpeg = Vec::with_capacity(64000);
        jpeg_encoder::Encoder::new(&mut jpeg, 88)
            .encode(
                &pixels,
                (width / 2) as u16,
                (height / 2) as u16,
                jpeg_encoder::ColorType::Rgb,
            )
            .map_err(|e| e.to_string())?;
        Ok(jpeg)
    }
    pub fn jpeg(&self) -> Result<Vec<u8>> {
        let data = self.screen_rgba();
        for quality in [90, 78, 62] {
            let mut bytes = Vec::with_capacity(150000);
            jpeg_encoder::Encoder::new(&mut bytes, quality)
                .encode(data, 480, 1920, jpeg_encoder::ColorType::Rgba)
                .map_err(|e| e.to_string())?;
            if bytes.len() <= crate::panel::JPEG_LIMIT {
                return Ok(bytes);
            }
        }
        Err("Кадр больше 1 МиБ".into())
    }
}
fn rotate(src: &[u8], dest: &mut [u8], landscape: bool, flip: bool) {
    let n = 480 * 1920;
    for tile in (0..1920).step_by(32) {
        for row in 0..480 {
            for col in tile..tile + 32 {
                let a = if landscape {
                    row * 1920 + col
                } else {
                    col * 480 + row
                };
                let b = col * 480 + if landscape { 479 - row } else { row };
                let b = if flip { n - 1 - b } else { b };
                dest[b * 4..b * 4 + 4].copy_from_slice(&src[a * 4..a * 4 + 4])
            }
        }
    }
}
#[test]
fn orientation() {
    let mut src = vec![0; 480 * 1920 * 4];
    src[0] = 42;
    src[1919 * 4] = 77;
    let mut out = src.clone();
    rotate(&src, &mut out, true, false);
    assert_eq!(out[479 * 4], 42);
    assert_eq!(out[out.len() - 4], 77);
    rotate(&src, &mut out, true, true);
    assert_eq!(out[0], 77);
    rotate(&src, &mut out, false, false);
    assert_eq!(src, out);
    rotate(&src, &mut out, false, true);
    assert_eq!(out[out.len() - 4], 42);
    assert_eq!(out[out.len() - 1920 * 4], 77);
}

#[test]
fn busy_background_selects_jpeg() {
    let mut scene = Engine::new(crate::SCENES[1]).unwrap();
    scene.prepare(false);
    let mut n: u32 = 17;
    for px in scene.portrait.chunks_exact_mut(4) {
        n = n.wrapping_mul(1664525).wrapping_add(1013904223);
        px[..3].copy_from_slice(&n.to_le_bytes()[1..]);
        px[3] = 255;
    }
    let mut jpeg = false;
    let packet = scene.packet(&mut jpeg).unwrap();
    assert!(jpeg && packet.starts_with(&[255, 216]) && packet.len() <= crate::panel::JPEG_LIMIT);
}

// Offline-only experiment. Exercise the same native portrait buffer as USB.
#[cfg(all(test, not(windows)))]
#[test]
#[ignore = "requires ffmpeg with libx264 and ffprobe"]
fn video_probe() {
    use std::{
        io::Write,
        process::{Command, Stdio},
        time::Instant,
    };
    let path = std::env::temp_dir().join(format!("cjgun-probe-{}.mp4", std::process::id()));
    let mut engine = Engine::new(crate::SCENES[3]).unwrap();
    let mut png_bytes = 0;
    for i in 0..120 {
        engine.update(&data::sample(i));
        engine.prepare(false);
        png_bytes += engine.packet_png().len();
    }
    let mut engine = Engine::new(crate::SCENES[3]).unwrap();
    let start = Instant::now();
    let mut ff = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-n",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-video_size",
            "480x1920",
            "-framerate",
            "30",
            "-i",
            "pipe:0",
            "-an",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-tune",
            "zerolatency",
            "-crf",
            "20",
            "-pix_fmt",
            "yuv420p",
            "-bf",
            "0",
            "-g",
            "30",
            "-movflags",
            "+faststart",
        ])
        .arg(&path)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = ff.stdin.take().unwrap();
    for i in 0..120 {
        engine.update(&data::sample(i));
        engine.prepare(false);
        input.write_all(engine.screen_rgba()).unwrap();
    }
    drop(input);
    assert!(ff.wait().unwrap().success());
    let elapsed = start.elapsed();
    let annex = path.with_extension("h264");
    let status = Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-n", "-i"])
        .arg(&path)
        .args(["-c:v", "copy", "-bsf:v", "h264_mp4toannexb", "-f", "h264"])
        .arg(&annex)
        .status()
        .unwrap();
    assert!(status.success());
    for video in [&path, &annex] {
        let verify = Command::new("ffprobe")
            .args([
                "-v",
                "error",
                "-count_frames",
                "-select_streams",
                "v:0",
                "-show_entries",
                "stream=codec_name,width,height,nb_read_frames",
                "-of",
                "csv=p=0",
            ])
            .arg(video)
            .output()
            .unwrap();
        assert!(verify.status.success() && verify.stderr.is_empty());
        assert_eq!(
            String::from_utf8_lossy(&verify.stdout).trim(),
            "h264,480,1920,120"
        );
    }
    if let Some(output) = std::env::var_os("DISPLAY_PROBE_MP4") {
        let mut dest = std::fs::File::create_new(output).unwrap();
        std::io::copy(&mut std::fs::File::open(&path).unwrap(), &mut dest).unwrap();
    }
    println!(
        "120 frames, PNG {} bytes, MP4 {} bytes, Annex B {} bytes, render and encode {:?}",
        png_bytes,
        path.metadata().unwrap().len(),
        annex.metadata().unwrap().len(),
        elapsed
    );
    std::fs::remove_file(annex).unwrap();
    std::fs::remove_file(path).unwrap();
}

#[test]
fn borrow_upright_pixels_and_reuse_rotation_buffer() {
    let mut e = Engine::new(crate::SCENES[3]).unwrap();
    e.update(&data::sample(3));
    e.prepare(false);
    assert_eq!(e.portrait.capacity(), 0);
    assert_eq!(e.screen_rgba().as_ptr(), e.buf.data().as_ptr());
    let original = e.packet_png();
    e.prepare(true);
    let allocation = e.screen_rgba().as_ptr();
    assert_ne!(original, e.packet_png());
    e.prepare(false);
    assert_eq!(original, e.packet_png());
    e.prepare(true);
    assert_eq!(allocation, e.screen_rgba().as_ptr());
}

#[test]
fn animation_does_not_invent_sensor_samples() {
    let mut scene = Engine::new(crate::SCENES[3]).unwrap();
    let first = crate::data::sample(1);
    let next = crate::data::sample(18);
    scene.paint_sample(&first, true, 1.);
    scene.paint_sample(&next, true, 0.);
    for i in 1..=15 {
        scene.paint_sample(&next, false, i as f32 / 15.);
    }
    assert_eq!(scene.history["SLOT_0"].len(), 2);
    let mut normal = Engine::new(crate::SCENES[3]).unwrap();
    normal.update(&first);
    normal.update(&next);
    assert_eq!(scene.buf.data(), normal.buf.data());
}

#[test]
fn black_background_is_reversible_and_builtin_only() {
    for scene in 0..crate::SCENES.len() {
        for wide in [false, true] {
            let mut e = Engine::new(crate::builtin(scene, wide).unwrap()).unwrap();
            let original = e.bg.clone();
            e.background(crate::SCENES.len(), true).unwrap();
            assert_eq!(e.bg.data(), original.data());
            e.background(scene, true).unwrap();
            assert!(
                e.bg.data()
                    .chunks_exact(4)
                    .filter(|p| p[..] == [0, 0, 0, 255])
                    .count()
                    > 700_000
            );
            for (p, q) in original
                .data()
                .chunks_exact(4)
                .zip(e.bg.data().chunks_exact(4))
            {
                if p[..3].iter().any(|&v| v > 48) {
                    assert_eq!(p, q);
                }
            }
            e.background(scene, false).unwrap();
            assert_eq!(e.bg.data(), original.data());
        }
    }
}

#[test]
fn moving_layers_preserve_labels_and_rotate() {
    let mut e = Engine::new(crate::builtin(1, false).unwrap()).unwrap();
    let ink = e.foreground(1);
    assert!(!ink.is_empty());
    let rgb = [0, 0, 254, 0, 252, 0, 0, 0];
    e.movie(&rgb, 1, 2, 4);
    assert_eq!(&e.bg.data()[..4], &[127, 0, 0, 255]);
    e.movie(&rgb, 1, 2, -4);
    assert_eq!(&e.bg.data()[..4], &[0, 0, 126, 255]);
    e.movie(&rgb, 2, 1, 8);
    assert_eq!(&e.bg.data()[..4], &[127, 0, 0, 255]);
    e.aurora(0.);
    let a = e.bg.clone();
    e.aurora(2.);
    assert!(a.data() != e.bg.data());
    e.overlay(&ink);
    for (i, p) in ink {
        let j = 4 * i as usize;
        assert_eq!(&e.bg.data()[j..j + 4], &p)
    }
}

#[test]
fn preview_keeps_full_native_frame() {
    let mut e = Engine::new(crate::builtin(1, true).unwrap()).unwrap();
    e.update(&crate::data::sample(0));
    e.prepare(true);
    let old = e.packet_png();
    let thumb = e.thumbnail().unwrap();
    assert_eq!(&thumb[..2], &[255, 216]);
    assert!(thumb.len() < old.len());
    assert_eq!(old, e.packet_png());
}

#[test]
fn contour_loops_without_covering_the_center() {
    for wide in [false, true] {
        let mut e = Engine::new(crate::builtin(3, wide).unwrap()).unwrap();
        let ink = e.foreground(3);
        e.contour(0.);
        let a = e.bg.clone();
        assert_eq!(a.pixel(a.width() / 2, a.height() / 2).unwrap().alpha(), 255);
        let at = (a.width() * (a.height() / 2) + a.width() / 2) as usize * 4;
        assert_eq!(&a.data()[at..at + 4], &[0, 0, 0, 255]);
        e.contour(4.);
        assert!(a.data() != e.bg.data());
        e.contour(20.);
        assert!(a.data() == e.bg.data());
        if let Some(dir) = std::env::var_os("DISPLAY_LAYOUT_CHECK") {
            let mut d = crate::data::sample(3);
            d["time"] = serde_json::json!("12:42");
            d["date"] = serde_json::json!("28.12.2026");
            e.overlay(&ink);
            e.update(&d);
            std::fs::write(
                std::path::Path::new(&dir).join(if wide {
                    "contour-wide.png"
                } else {
                    "contour.png"
                }),
                e.png(),
            )
            .unwrap();
        }
    }
}

#[test]
fn layer_opacity_order_and_restore() {
    use crate::studio::Design;
    let mut scene = Engine::new(crate::builtin(0, false).unwrap()).unwrap();
    let sample = crate::data::sample(1);
    scene.update(&sample);
    let initial = scene.screen_rgba().to_vec();
    let mut d = Design::from_theme(&scene.theme);
    d.background = 0;
    let mut l = d.layers[0].clone();
    l.widget.sensor = "CPULOAD".into();
    l.widget.x = 10;
    l.widget.y = 10;
    l.widget.kind = Kind::Bar {
        width: 200,
        height: 28,
        track: [0, 0, 0],
        reverse: false,
    };
    l.widget.color = [255, 0, 0];
    l.opacity = 50;
    d.layers = vec![l.clone()];
    let at = (480 * 18 + 16) * 4;
    let pixel = |scene: &Engine| scene.screen_rgba()[at..at + 3].to_vec();
    scene.customize(Some(d.clone())).unwrap();
    scene.update(&sample);
    assert!((125..=129).contains(&pixel(&scene)[0]));
    l.widget.color = [0, 255, 0];
    l.opacity = 100;
    d.layers.push(l);
    scene.customize(Some(d.clone())).unwrap();
    scene.update(&sample);
    assert_eq!(pixel(&scene), vec![0, 255, 0]);
    d.layers.reverse();
    scene.customize(Some(d.clone())).unwrap();
    scene.update(&sample);
    assert!(pixel(&scene)[1] < 200);
    for l in &mut d.layers {
        l.opacity = 0
    }
    scene.customize(Some(d)).unwrap();
    scene.update(&sample);
    assert_eq!(pixel(&scene), vec![0, 0, 0]);
    scene.customize(None).unwrap();
    scene.update(&sample);
    assert!(scene.screen_rgba() == initial);
}
#[test]
fn chart_modes_are_distinct() {
    let mut e = Engine::new(crate::builtin(2, false).unwrap()).unwrap();
    let mut d = Design::from_theme(&e.theme);
    d.layers.truncate(1);
    let layer = &mut d.layers[0];
    layer.widget.kind = Kind::Chart {
        width: 320,
        height: 140,
    };
    layer.widget.sensor = "CPULOAD".into();
    layer.widget.x = 12;
    layer.widget.y = 300;
    let mut prev = Vec::new();
    for plot in [Plot::Line, Plot::Area, Plot::Bars] {
        d.layers[0].plot = plot;
        e.customize(Some(d.clone())).unwrap();
        for n in 0..60 {
            e.update(&crate::data::sample(n));
        }
        assert!(prev
            .iter()
            .all(|other: &Vec<u8>| other.as_slice() != e.screen_rgba()));
        prev.push(e.screen_rgba().to_vec());
    }
}

#[test]
fn literal_caption_paints_without_sensor_data() {
    let mut e = Engine::new(crate::builtin(2, false).unwrap()).unwrap();
    let mut d = Design::from_theme(&e.theme);
    d.layers
        .retain(|l| matches!(l.widget.kind, Kind::Text { .. }));
    d.layers.truncate(1);
    d.layers[0].caption = Some("Загрузка ЦП".into());
    d.layers[0].widget.sensor = "TEXT".into();
    d.layers[0].locked = true;
    d.layers[0].group = Some(1);
    e.customize(Some(d.clone())).unwrap();
    e.update(&serde_json::json!({}));
    assert_eq!(e.last[0], "Загрузка ЦП");
    let frame = e.png();
    d.layers[0].caption = Some("Сеть".into());
    e.customize(Some(d.clone())).unwrap();
    e.update(&serde_json::json!({}));
    assert_ne!(frame, e.png());
    d.layers[0].caption = Some("X".repeat(129));
    assert!(e.customize(Some(d.clone())).is_err());
    d.layers[0].caption = Some("X".into());
    d.layers[0].widget.kind = Kind::Chart {
        width: 3,
        height: 3,
    };
    assert!(e.customize(Some(d)).is_err());
}

#[test]
fn graphic_motion_uses_elapsed_time_without_sensor_samples() {
    use crate::{
        studio::{Animation, Motion},
        theme::Shape,
    };
    let mut e = Engine::new(crate::builtin(2, false).unwrap()).unwrap();
    let mut d = Design::from_theme(&e.theme);
    d.layers.truncate(1);
    let l = &mut d.layers[0];
    l.widget.x = 10;
    l.widget.y = 10;
    l.widget.color = [255, 0, 0];
    l.widget.kind = Kind::Graphic {
        shape: Shape::Box,
        width: 200,
        height: 100,
        asset: None,
        gradient: Some([0, 0, 255]),
        reverse: false,
    };
    l.animation = Some(Animation {
        mode: Motion::Blink,
        period: 1000,
    });
    e.customize(Some(d.clone())).unwrap();
    let v = serde_json::json!({});
    assert!(e.paint_at(&v, false, 1., 0));
    let px = |e: &Engine, x: usize| e.buf.pixels()[480 * 20 + x];
    assert!(px(&e, 15).red() > 230 && px(&e, 204).blue() > 230);
    assert!(!e.paint_at(&v, false, 1., 400));
    assert!(e.paint_at(&v, false, 1., 500));
    assert_eq!(e.bg.data(), e.buf.data());
    assert!(e.paint_at(&v, false, 1., 1000));
    d.layers[0].animation.as_mut().unwrap().mode = Motion::Pulse;
    e.customize(Some(d.clone())).unwrap();
    e.paint_at(&v, false, 1., 500);
    assert!(px(&e, 15).red() > 55 && px(&e, 15).red() < 140);
    d.layers[0].animation.as_mut().unwrap().period = 0;
    assert!(e.customize(Some(d)).is_err());
}

#[test]
fn image_layer_scales_and_respects_transparency() {
    use crate::theme::Shape;
    let mut e = Engine::new(crate::builtin(2, false).unwrap()).unwrap();
    let mut d = Design::from_theme(&e.theme);
    d.layers.truncate(1);
    let l = &mut d.layers[0];
    l.widget.x = 50;
    l.widget.y = 50;
    l.widget.kind = Kind::Graphic {
        shape: Shape::Image,
        width: 100,
        height: 100,
        asset: Some(1),
        gradient: None,
        reverse: false,
    };
    assert!(e.customize(Some(d.clone())).is_err());
    let mut mark = Pixmap::new(12, 12).unwrap();
    mark.fill_rect(
        Rect::from_xywh(4., 4., 4., 4.).unwrap(),
        &paint(([0, 255, 0], 255)),
        Transform::identity(),
        None,
    );
    e.assets = crate::assets::Assets::load([1].into(), |_| Ok(mark.encode_png().unwrap())).unwrap();
    e.customize(Some(d.clone())).unwrap();
    e.update(&serde_json::json!({}));
    assert_eq!(e.buf.pixels()[480 * 100 + 100].green(), 255);
    assert_eq!(e.bg.pixels()[480 * 60 + 60], e.buf.pixels()[480 * 60 + 60]);
    if let Kind::Graphic { ref mut asset, .. } = d.layers[0].widget.kind {
        *asset = Some(17)
    }
    assert!(!d.valid(&e.theme));
}
