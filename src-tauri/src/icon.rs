//! Renders a macOS-style folder icon with artwork on the front panel.
//!
//! All geometry is defined on a 1024×1024 canvas (Apple's icon grid) and
//! scaled to the requested output size.

use image::{imageops::FilterType, DynamicImage, GenericImageView, RgbaImage};
use std::path::Path;
use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, IntSize, LinearGradient, Paint, Path as SkPath,
    PathBuilder, Pattern, Pixmap, Point, SpreadMode, Stroke, Transform,
};

// Front panel (where the artwork goes): left, top, right, bottom.
const FRONT: (f32, f32, f32, f32) = (64.0, 268.0, 960.0, 868.0);
const BACK_TOP: f32 = 204.0; // top edge of the back panel
const TAB_TOP: f32 = 152.0; // top edge of the tab
const TAB_RIGHT: f32 = 360.0; // where the tab starts sloping down
const TAB_SLOPE: f32 = 52.0; // horizontal run of the slope
const RADIUS: f32 = 46.0;

/// Open an image from disk. On macOS, formats the `image` crate can't decode
/// (HEIC from iPhones, for example) are converted with the built-in `sips` tool.
pub fn load(path: &Path) -> Result<DynamicImage, String> {
    match image::open(path) {
        Ok(img) => Ok(img),
        Err(err) => {
            #[cfg(target_os = "macos")]
            if let Some(img) = sips_convert(path) {
                return Ok(img);
            }
            Err(format!("Couldn't read {}: {err}", path.display()))
        }
    }
}

#[cfg(target_os = "macos")]
fn sips_convert(path: &Path) -> Option<DynamicImage> {
    let out = std::env::temp_dir().join(format!(
        "protoart-fold-{}-{}.png",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos()
    ));
    let status = std::process::Command::new("/usr/bin/sips")
        .args(["-s", "format", "png"])
        .arg(path)
        .arg("--out")
        .arg(&out)
        .output()
        .ok()?;
    let img = if status.status.success() {
        image::open(&out).ok()
    } else {
        None
    };
    let _ = std::fs::remove_file(&out);
    img
}

/// Built-in artwork, drawn from two colours. `kind`: gradient, sunset, dots, stripes, waves or rings.
#[allow(dead_code)] // used by the icon and test tools
pub fn preset_art(kind: &str, a: [u8; 3], b: [u8; 3]) -> DynamicImage {
    preset_art_sized(kind, a, b, 600)
}

/// Draws the artwork `width` pixels wide (3:2), only as big as the icon being made needs.
pub fn preset_art_sized(kind: &str, a: [u8; 3], b: [u8; 3], width: u32) -> DynamicImage {
    let (out_w, out_h) = (width.max(60), (width.max(60) * 2) / 3);
    let k = 600.0 / out_w as f32; // pattern coordinates stay on the 600×400 design canvas
    let (w, h) = (600u32, 400u32);
    let base = gradient_art_sized(a, b, out_w, out_h).to_rgba8();
    let mix = |p: [u8; 4], c: [u8; 3], t: f32| {
        let t = t.clamp(0.0, 1.0);
        let m = |i: usize| (p[i] as f32 * (1.0 - t) + c[i] as f32 * t) as u8;
        image::Rgba([m(0), m(1), m(2), 255])
    };
    let light = [0, 1, 2].map(|i| (a[i] as u16 + (255 - a[i] as u16) * 3 / 4) as u8);
    let dark = [0, 1, 2].map(|i| (a[i] as u16 * 2 / 5) as u8);
    let mut img = RgbaImage::new(out_w, out_h);
    let aa = |d: f32| (0.5 - d / k).clamp(0.0, 1.0); // anti-aliased edge, one output pixel wide
    for (x, y, px) in img.enumerate_pixels_mut() {
        let p = base.get_pixel(x, y).0;
        let (fx, fy) = (x as f32 * k, y as f32 * k);
        let y = fy as u32;
        *px = match kind {
            "sunset" => {
                let (sx, sy, r) = (w as f32 * 0.5, h as f32 * 0.6, 70.0);
                let sun = aa(((fx - sx).powi(2) + (fy - sy).powi(2)).sqrt() - r);
                let hill1 = h as f32 * (0.68 + 0.06 * (fx / 90.0).sin() + 0.03 * (fx / 37.0).cos());
                let hill2 = h as f32 * (0.80 + 0.04 * (fx / 120.0 + 1.0).sin());
                let mut c = mix(p, light, sun * 0.95);
                c = mix(c.0, dark, aa(hill1 - fy) * 0.85);
                mix(c.0, [dark[0] / 2, dark[1] / 2, dark[2] / 2], aa(hill2 - fy))
            }
            "dots" => {
                let (gx, gy) = ((fx + if (y / 50) % 2 == 0 { 0.0 } else { 25.0 }) % 50.0 - 25.0, fy % 50.0 - 25.0);
                mix(p, light, aa((gx * gx + gy * gy).sqrt() - 9.0) * 0.8)
            }
            "stripes" => {
                let v = ((fx + fy) / 46.0).fract();
                mix(p, light, if v < 0.5 { 0.0 } else { 0.5 })
            }
            "waves" => {
                let band = (fy + 22.0 * (fx / 70.0).sin()) / 55.0;
                let t = band.floor() / (h as f32 / 55.0);
                mix(p, if (band.floor() as i32) % 2 == 0 { light } else { dark }, 0.18 + 0.25 * t)
            }
            "rings" => {
                let d = ((fx - w as f32 * 0.2).powi(2) + (fy - h as f32 * 1.05).powi(2)).sqrt();
                let ring = (d / 38.0).fract();
                mix(p, light, if ring < 0.45 { 0.5 } else { 0.0 })
            }
            _ => image::Rgba(p),
        };
    }
    DynamicImage::ImageRgba8(img)
}

/// Built-in artwork: a diagonal two-colour gradient with a soft glow.
#[allow(dead_code)]
pub fn gradient_art(a: [u8; 3], b: [u8; 3]) -> DynamicImage {
    gradient_art_sized(a, b, 600, 400)
}

pub fn gradient_art_sized(a: [u8; 3], b: [u8; 3], w: u32, h: u32) -> DynamicImage {
    let mut img = RgbaImage::new(w, h);
    let (gx, gy, gr) = (w as f32 * 0.72, h as f32 * 0.3, h as f32 * 0.75);
    for (x, y, px) in img.enumerate_pixels_mut() {
        let t = ((x as f32 / w as f32) * 0.55 + (y as f32 / h as f32) * 0.45).clamp(0.0, 1.0);
        let d = ((x as f32 - gx).powi(2) + (y as f32 - gy).powi(2)).sqrt() / gr;
        let glow = (1.0 - d).max(0.0).powi(2) * 0.35;
        let mut c = [0u8; 4];
        for i in 0..3 {
            let v = a[i] as f32 * (1.0 - t) + b[i] as f32 * t;
            c[i] = (v + (255.0 - v) * glow).round() as u8;
        }
        c[3] = 255;
        *px = image::Rgba(c);
    }
    DynamicImage::ImageRgba8(img)
}

/// What kind of icon to draw.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// A Finder folder with the artwork on its front panel.
    Folder,
    /// A macOS app icon: the rounded square from Apple's icon grid.
    App,
}

impl Shape {
    pub fn parse(s: &str) -> Shape {
        if s == "app" { Shape::App } else { Shape::Folder }
    }
}

/// How a picture sits on the icon: zoom (1 = fills the panel), the point of the picture at the panel's centre
/// (`x`, `y` from 0 to 1), and `fit`: show the whole picture, with a soft blurred copy of it filling the gaps.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Framing {
    #[serde(default = "one")]
    pub zoom: f32,
    #[serde(default = "half")]
    pub x: f32,
    #[serde(default = "half")]
    pub y: f32,
    #[serde(default)]
    pub fit: bool,
}
fn one() -> f32 { 1.0 }
fn half() -> f32 { 0.5 }

impl Default for Framing {
    fn default() -> Self {
        Framing { zoom: 1.0, x: 0.5, y: 0.5, fit: false }
    }
}

impl Framing {
    pub fn clean(self) -> Framing {
        Framing {
            zoom: if self.zoom.is_finite() { self.zoom.clamp(0.5, 6.0) } else { 1.0 },
            x: if self.x.is_finite() { self.x.clamp(0.0, 1.0) } else { 0.5 },
            y: if self.y.is_finite() { self.y.clamp(0.0, 1.0) } else { 0.5 },
            fit: self.fit,
        }
    }
    pub fn is_default(&self) -> bool {
        !self.fit && (self.zoom - 1.0).abs() < 1e-3 && (self.x - 0.5).abs() < 1e-3 && (self.y - 0.5).abs() < 1e-3
    }
    /// Short text for cache keys.
    pub fn key(&self) -> String {
        format!("{:.3},{:.3},{:.3},{}", self.zoom, self.x, self.y, self.fit as u8)
    }
}

/// Render an icon of `size`×`size` pixels and return it as PNG bytes.
#[allow(dead_code)] // used by the icon and test tools
pub fn render_png(src: &DynamicImage, shape: Shape, size: u32) -> Result<Vec<u8>, String> {
    render_png_framed(src, shape, size, &Framing::default())
}

pub fn render_png_framed(src: &DynamicImage, shape: Shape, size: u32, fr: &Framing) -> Result<Vec<u8>, String> {
    let pm = match shape {
        Shape::Folder => render_folder(src, size, fr)?,
        Shape::App => render_app(src, size, fr)?,
    };
    pm.encode_png().map_err(|e| format!("PNG encoding failed: {e}"))
}

/// App icon: artwork clipped to an 824×824 rounded square centred on the
/// 1024 grid, with the soft shadow and rim light Big Sur-style icons use.
pub fn render_app(src: &DynamicImage, size: u32, fr: &Framing) -> Result<Pixmap, String> {
    let s = size as f32 / 1024.0;
    let scale = Transform::from_scale(s, s);
    let (l, t, r, b) = (100.0, 100.0, 924.0, 924.0);
    let shape = squircle(l, t, r, b, 150.0).transform(scale).ok_or("path error")?;
    let mut canvas = Pixmap::new(size, size).ok_or("invalid icon size")?;

    let mut shadow = Pixmap::new(size, size).ok_or("invalid icon size")?;
    let mut sp = Paint::default();
    sp.anti_alias = true;
    sp.set_color(Color::from_rgba8(0, 0, 0, 80));
    shadow.fill_path(&shape, &sp, FillRule::Winding, Transform::from_translate(0.0, 12.0 * s), None);
    blur_alpha(&mut shadow, (14.0 * s).max(1.0) as usize);
    canvas.draw_pixmap(0, 0, shadow.as_ref(), &Default::default(), Transform::identity(), None);

    let w = ((r - l) * s).round().max(1.0) as u32;
    let art = to_pixmap(&frame(src, w, w, fr))?;
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = Pattern::new(
        art.as_ref(),
        SpreadMode::Pad,
        FilterQuality::Bilinear,
        1.0,
        Transform::from_translate((l * s).round(), (t * s).round()),
    );
    canvas.fill_path(&shape, &paint, FillRule::Winding, Transform::identity(), None);

    paint.shader = LinearGradient::new(
        Point::from_xy(0.0, t * s),
        Point::from_xy(0.0, b * s),
        vec![
            GradientStop::new(0.0, Color::from_rgba8(255, 255, 255, 26)),
            GradientStop::new(0.4, Color::from_rgba8(255, 255, 255, 0)),
            GradientStop::new(1.0, Color::from_rgba8(0, 0, 0, 26)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .ok_or("gradient error")?;
    canvas.fill_path(&shape, &paint, FillRule::Winding, Transform::identity(), None);

    let mut rim = Paint::default();
    rim.anti_alias = true;
    rim.set_color(Color::from_rgba8(255, 255, 255, 40));
    let stroke = Stroke { width: (2.0 * s).max(0.75), ..Default::default() };
    canvas.stroke_path(&shape, &rim, &stroke, Transform::identity(), None);
    Ok(canvas)
}

/// Rounded square with smooth ("continuous") corners, approximated with
/// cubic curves whose handles extend past a plain circular arc.
fn squircle(l: f32, t: f32, r: f32, b: f32, rad: f32) -> SkPath {
    let e = rad * 1.28; // where the curve meets the straight edge
    let k = rad * 0.64; // handle length
    let mut pb = PathBuilder::new();
    pb.move_to(l + e, t);
    pb.line_to(r - e, t);
    pb.cubic_to(r - e + k, t, r, t + e - k, r, t + e);
    pb.line_to(r, b - e);
    pb.cubic_to(r, b - e + k, r - e + k, b, r - e, b);
    pb.line_to(l + e, b);
    pb.cubic_to(l + e - k, b, l, b - e + k, l, b - e);
    pb.line_to(l, t + e);
    pb.cubic_to(l, t + e - k, l + e - k, t, l + e, t);
    pb.close();
    pb.finish().expect("squircle path")
}

pub fn render_folder(src: &DynamicImage, size: u32, fr: &Framing) -> Result<Pixmap, String> {
    let s = size as f32 / 1024.0;
    let scale = Transform::from_scale(s, s);
    let mut canvas = Pixmap::new(size, size).ok_or("invalid icon size")?;

    let (l, t, r, b) = FRONT;
    let back = back_path().transform(scale).ok_or("path error")?;
    let front = rounded_rect(l, t, r, b, RADIUS).transform(scale).ok_or("path error")?;
    let paper = rounded_rect(l + 28.0, BACK_TOP + 18.0, r - 28.0, t + 40.0, 20.0)
        .transform(scale)
        .ok_or("path error")?;

    // Artwork cropped to fill the front panel.
    let fw = ((r - l) * s).round().max(1.0) as u32;
    let fh = ((b - t) * s).round().max(1.0) as u32;
    let art = frame(src, fw, fh, fr);
    let tint = back_tint(&art);

    // 1. Soft drop shadow under the whole folder.
    let mut shadow = Pixmap::new(size, size).ok_or("invalid icon size")?;
    let mut shadow_paint = Paint::default();
    shadow_paint.set_color(Color::from_rgba8(0, 0, 0, 90));
    shadow_paint.anti_alias = true;
    let drop = Transform::from_translate(0.0, 14.0 * s);
    shadow.fill_path(&back, &shadow_paint, FillRule::Winding, drop, None);
    shadow.fill_path(&front, &shadow_paint, FillRule::Winding, drop, None);
    blur_alpha(&mut shadow, (16.0 * s).max(1.0) as usize);
    canvas.draw_pixmap(0, 0, shadow.as_ref(), &Default::default(), Transform::identity(), None);

    // 2. Back panel + tab, in a darker shade of the artwork.
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = LinearGradient::new(
        Point::from_xy(0.0, TAB_TOP * s),
        Point::from_xy(0.0, b * s),
        vec![
            GradientStop::new(0.0, shade(tint, 0.62)),
            GradientStop::new(1.0, shade(tint, 0.40)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .ok_or("gradient error")?;
    canvas.fill_path(&back, &paint, FillRule::Winding, Transform::identity(), None);

    // 3. The sheet of paper peeking out.
    paint.shader = LinearGradient::new(
        Point::from_xy(0.0, (BACK_TOP + 18.0) * s),
        Point::from_xy(0.0, (t + 40.0) * s),
        vec![
            GradientStop::new(0.0, Color::from_rgba8(255, 255, 255, 255)),
            GradientStop::new(1.0, Color::from_rgba8(228, 228, 226, 255)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .ok_or("gradient error")?;
    canvas.fill_path(&paper, &paint, FillRule::Winding, Transform::identity(), None);

    // 4. Front panel filled with the artwork.
    let art_pm = to_pixmap(&art)?;
    paint.shader = Pattern::new(
        art_pm.as_ref(),
        SpreadMode::Pad,
        FilterQuality::Bilinear,
        1.0,
        Transform::from_translate((l * s).round(), (t * s).round()),
    );
    canvas.fill_path(&front, &paint, FillRule::Winding, Transform::identity(), None);

    // 5. Gentle shading so the panel reads as a physical surface.
    paint.shader = LinearGradient::new(
        Point::from_xy(0.0, t * s),
        Point::from_xy(0.0, b * s),
        vec![
            GradientStop::new(0.0, Color::from_rgba8(255, 255, 255, 22)),
            GradientStop::new(0.35, Color::from_rgba8(255, 255, 255, 0)),
            GradientStop::new(1.0, Color::from_rgba8(0, 0, 0, 30)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .ok_or("gradient error")?;
    canvas.fill_path(&front, &paint, FillRule::Winding, Transform::identity(), None);

    // 6. Thin highlight along the top edge of the front panel.
    let mut pb = PathBuilder::new();
    pb.move_to((l + RADIUS) * s, (t + 1.5) * s);
    pb.line_to((r - RADIUS) * s, (t + 1.5) * s);
    if let Some(line) = pb.finish() {
        let mut hl = Paint::default();
        hl.anti_alias = true;
        hl.set_color(Color::from_rgba8(255, 255, 255, 110));
        let stroke = Stroke { width: (3.0 * s).max(1.0), ..Default::default() };
        canvas.stroke_path(&line, &hl, &stroke, Transform::identity(), None);
    }

    Ok(canvas)
}

fn back_path() -> SkPath {
    let (l, _, r, b) = FRONT;
    let rad = RADIUS;
    let mut pb = PathBuilder::new();
    pb.move_to(l, TAB_TOP + rad);
    pb.quad_to(l, TAB_TOP, l + rad, TAB_TOP);
    pb.line_to(TAB_RIGHT - 24.0, TAB_TOP);
    // Smooth S-curve down from the tab to the back panel.
    pb.cubic_to(
        TAB_RIGHT + 6.0,
        TAB_TOP,
        TAB_RIGHT + TAB_SLOPE - 6.0,
        BACK_TOP,
        TAB_RIGHT + TAB_SLOPE + 24.0,
        BACK_TOP,
    );
    pb.line_to(r - rad, BACK_TOP);
    pb.quad_to(r, BACK_TOP, r, BACK_TOP + rad);
    pb.line_to(r, b - rad);
    pb.quad_to(r, b, r - rad, b);
    pb.line_to(l + rad, b);
    pb.quad_to(l, b, l, b - rad);
    pb.close();
    pb.finish().expect("folder back path")
}

fn rounded_rect(l: f32, t: f32, r: f32, b: f32, rad: f32) -> SkPath {
    let mut pb = PathBuilder::new();
    pb.move_to(l + rad, t);
    pb.line_to(r - rad, t);
    pb.quad_to(r, t, r, t + rad);
    pb.line_to(r, b - rad);
    pb.quad_to(r, b, r - rad, b);
    pb.line_to(l + rad, b);
    pb.quad_to(l, b, l, b - rad);
    pb.line_to(l, t + rad);
    pb.quad_to(l, t, l + rad, t);
    pb.close();
    pb.finish().expect("rounded rect path")
}

/// Place `src` in a `w`×`h` panel as `fr` says: zoomed, moved, or shown whole over a blurred copy of itself.
pub fn frame(src: &DynamicImage, w: u32, h: u32, fr: &Framing) -> RgbaImage {
    let fr = fr.clean();
    if fr.is_default() {
        return cover(src, w, h);
    }
    let (sw, sh) = (src.width().max(1) as f32, src.height().max(1) as f32);
    let (wf, hf) = (w as f32, h as f32);
    let base = if fr.fit { (wf / sw).min(hf / sh) } else { (wf / sw).max(hf / sh) };
    let s = base * fr.zoom;
    let (big_w, big_h) = (sw * s, sh * s);
    // left/top of the panel's window over the scaled picture (negative = the picture is smaller than the panel)
    let place = |c: f32, big: f32, win: f32| if big <= win { (big - win) / 2.0 } else { (c * big - win / 2.0).clamp(0.0, big - win) };
    let (left, top) = (place(fr.x, big_w, wf), place(fr.y, big_h, hf));

    let mut canvas = if big_w < wf - 0.5 || big_h < hf - 0.5 { backdrop(src, w, h) } else { RgbaImage::new(w, h) };
    // the part of the source that shows, in source pixels
    let (x0, y0) = (left.max(0.0) / s, top.max(0.0) / s);
    let (x1, y1) = ((left + wf).min(big_w) / s, (top + hf).min(big_h) / s);
    let (cx, cy) = (x0.floor() as u32, y0.floor() as u32);
    let cw = ((x1.ceil() as u32).min(src.width()).saturating_sub(cx)).max(1);
    let ch = ((y1.ceil() as u32).min(src.height()).saturating_sub(cy)).max(1);
    let (out_w, out_h) = ((cw as f32 * s).round().max(1.0) as u32, (ch as f32 * s).round().max(1.0) as u32);
    let mut part = src.crop_imm(cx, cy, cw, ch);
    if (out_w as f32) < cw as f32 / 2.0 {
        part = part.thumbnail_exact((out_w * 2).max(1), (out_h * 2).max(1)); // cheap pre-shrink for big photos
    }
    let filter = if (out_w as u64) * (out_h as u64) > 250_000 { FilterType::Lanczos3 } else { FilterType::CatmullRom };
    let part = part.resize_exact(out_w, out_h, filter).to_rgba8();
    let dx = (-left).max(0.0).round() as i64 - ((x0 - cx as f32) * s).round() as i64;
    let dy = (-top).max(0.0).round() as i64 - ((y0 - cy as f32) * s).round() as i64;
    image::imageops::overlay(&mut canvas, &part, dx, dy);
    canvas
}

/// A soft, slightly darkened, blurred copy of the picture that fills the whole panel.
fn backdrop(src: &DynamicImage, w: u32, h: u32) -> RgbaImage {
    let small = cover(src, (w / 8).max(8), (h / 8).max(8));
    let soft = image::imageops::blur(&small, 3.0); // blurred while small: cheap and smooth
    let mut big = image::imageops::resize(&soft, w, h, FilterType::CatmullRom);
    for px in big.pixels_mut() {
        for c in &mut px.0[..3] {
            *c = (*c as f32 * 0.78) as u8;
        }
        px.0[3] = 255;
    }
    big
}

/// Scale and centre-crop `src` so it exactly covers `w`×`h`.
fn cover(src: &DynamicImage, w: u32, h: u32) -> RgbaImage {
    let (sw, sh) = src.dimensions();
    // Cheap pre-shrink for very large photos before the high-quality pass.
    let f = (w as f32 / sw as f32).max(h as f32 / sh as f32) * 2.0;
    let src = if f < 1.0 {
        src.thumbnail_exact(((sw as f32 * f) as u32).max(w), ((sh as f32 * f) as u32).max(h))
    } else {
        src.clone()
    };
    src.resize_to_fill(w, h, FilterType::Lanczos3).to_rgba8()
}

/// Average colour of the artwork's top band, used for the back panel.
fn back_tint(art: &RgbaImage) -> [f32; 3] {
    let band = (art.height() / 4).max(1);
    let (mut sum, mut n) = ([0f64; 3], 0f64);
    for y in 0..band {
        for x in (0..art.width()).step_by(2) {
            let p = art.get_pixel(x, y);
            for i in 0..3 {
                sum[i] += p[i] as f64;
            }
            n += 1.0;
        }
    }
    let n = n.max(1.0);
    [(sum[0] / n) as f32, (sum[1] / n) as f32, (sum[2] / n) as f32]
}

fn shade(c: [f32; 3], k: f32) -> Color {
    let ch = |v: f32| (v * k).clamp(0.0, 255.0) as u8;
    Color::from_rgba8(ch(c[0]), ch(c[1]), ch(c[2]), 255)
}

fn to_pixmap(img: &RgbaImage) -> Result<Pixmap, String> {
    let mut data = img.as_raw().clone();
    for px in data.chunks_exact_mut(4) {
        let a = px[3] as u32;
        for c in &mut px[..3] {
            *c = ((*c as u32 * a + 127) / 255) as u8;
        }
    }
    let size = IntSize::from_wh(img.width(), img.height()).ok_or("empty image")?;
    Pixmap::from_vec(data, size).ok_or_else(|| "couldn't build pixmap".into())
}

/// Three-pass box blur on a black-only shadow layer (approximates a Gaussian).
fn blur_alpha(pm: &mut Pixmap, radius: usize) {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let mut a: Vec<u8> = pm.data().chunks_exact(4).map(|p| p[3]).collect();
    let mut tmp = vec![0u8; w * h];
    for _ in 0..3 {
        box_pass(&a, &mut tmp, w, h, radius, true);
        box_pass(&tmp, &mut a, w, h, radius, false);
    }
    for (px, v) in pm.data_mut().chunks_exact_mut(4).zip(a) {
        px[0] = 0;
        px[1] = 0;
        px[2] = 0;
        px[3] = v;
    }
}

fn box_pass(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize, horizontal: bool) {
    let (lines, len) = if horizontal { (h, w) } else { (w, h) };
    let idx = |line: usize, i: usize| if horizontal { line * w + i } else { i * w + line };
    let win = (2 * r + 1) as u32;
    for line in 0..lines {
        let mut sum: u32 = 0;
        for i in 0..=r.min(len - 1) {
            sum += src[idx(line, i)] as u32;
        }
        for i in 0..len {
            dst[idx(line, i)] = (sum / win) as u8;
            let add = i + r + 1;
            if add < len {
                sum += src[idx(line, add)] as u32;
            }
            if i >= r {
                sum -= src[idx(line, i - r)] as u32;
            }
        }
    }
}
