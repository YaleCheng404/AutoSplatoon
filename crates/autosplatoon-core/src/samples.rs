//! Built-in SVG-composed samples and safe SVG rasterizer via resvg.

use image::{Rgb, RgbImage, RgbaImage};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Resolvers, Tree};
use serde::{Deserialize, Serialize};
use thiserror::Error;

const SAMPLE_WIDTH: u32 = 1280;
const SAMPLE_HEIGHT: u32 = 480;
const MAX_SVG_DIMENSION: f32 = 4096.0;

const SQUID_YELLOW: &[u8] = include_bytes!("../../../public/art/squid-yellow.svg");
const SQUID_PURPLE: &[u8] = include_bytes!("../../../public/art/squid-purple.svg");
const SQUID_BLUE: &[u8] = include_bytes!("../../../public/art/squid-blue.svg");
const SPLATTER_PURPLE: &[u8] = include_bytes!("../../../public/art/splatter-purple.svg");
const INK_SPLASH: &[u8] = include_bytes!("../../../public/art/ink-splash.svg");
const PAD_OUTLINE: &[u8] = include_bytes!("../../../public/art/pad-outline.svg");
const PAD_DPAD: &[u8] = include_bytes!("../../../public/art/pad-dpad.svg");
const PAD_X: &[u8] = include_bytes!("../../../public/art/pad-x.svg");
const PAD_Y: &[u8] = include_bytes!("../../../public/art/pad-y.svg");
const PAD_A: &[u8] = include_bytes!("../../../public/art/pad-a.svg");
const PAD_B: &[u8] = include_bytes!("../../../public/art/pad-b.svg");

#[derive(Debug, Error)]
pub enum SampleError {
    #[error("Unknown sample id: {0}")]
    UnknownSample(String),
    #[error("Failed to parse SVG: {0}")]
    InvalidSvg(String),
    #[error("Failed to allocate pixmap for SVG rendering")]
    AllocationFailed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SampleMeta {
    pub id: &'static str,
    pub credit: &'static str,
    pub preview_layers: Vec<(&'static str, f32, f32, f32, f32)>,
}

pub struct SampleArt {
    pub meta: SampleMeta,
    pub image: RgbImage,
}

pub fn sample_metadata() -> Vec<SampleMeta> {
    vec![
        SampleMeta {
            id: "squid-party",
            credit: "Mzyy94 / Slidoon",
            preview_layers: vec![
                ("squid-yellow", 52.0, 34.0, 378.0, 412.0),
                ("squid-purple", 451.0, 34.0, 378.0, 412.0),
                ("squid-blue", 850.0, 34.0, 378.0, 412.0),
            ],
        },
        SampleMeta {
            id: "ink-party",
            credit: "Mzyy94 / Slidoon, 3070260 / oksmith",
            preview_layers: vec![
                ("splatter-purple", 75.0, 15.0, 460.0, 450.0),
                ("ink-splash", 742.0, 21.0, 460.0, 438.0),
                ("squid-yellow", 482.0, 51.0, 316.0, 375.0),
                ("squid-blue", 904.0, 175.0, 191.0, 222.0),
            ],
        },
        SampleMeta {
            id: "controller-lines",
            credit: "Zacksly",
            preview_layers: vec![
                ("pad-outline", 250.0, -104.0, 680.0, 680.0),
                ("pad-dpad", 56.0, 126.0, 194.0, 194.0),
                ("pad-x", 991.0, 62.0, 108.0, 108.0),
                ("pad-y", 894.0, 170.0, 108.0, 108.0),
                ("pad-a", 1088.0, 170.0, 108.0, 108.0),
                ("pad-b", 991.0, 278.0, 108.0, 108.0),
            ],
        },
    ]
}

fn layer_bytes(name: &str) -> &'static [u8] {
    match name {
        "squid-yellow" => SQUID_YELLOW,
        "squid-purple" => SQUID_PURPLE,
        "squid-blue" => SQUID_BLUE,
        "splatter-purple" => SPLATTER_PURPLE,
        "ink-splash" => INK_SPLASH,
        "pad-outline" => PAD_OUTLINE,
        "pad-dpad" => PAD_DPAD,
        "pad-x" => PAD_X,
        "pad-y" => PAD_Y,
        "pad-a" => PAD_A,
        "pad-b" => PAD_B,
        _ => unreachable!("unknown embedded svg layer: {name}"),
    }
}

fn place_svg(pixmap: &mut Pixmap, svg_bytes: &[u8], x: f32, y: f32, w: f32, h: f32) -> Result<(), SampleError> {
    let options = Options::default();
    let resolvers = Resolvers::default();
    let tree = Tree::from_data(svg_bytes, &options, &resolvers)
        .map_err(|e| SampleError::InvalidSvg(e.to_string()))?;
    let size = tree.size();
    let sx = w / size.width().max(1.0);
    let sy = h / size.height().max(1.0);
    let scale = sx.min(sy);
    let draw_w = size.width() * scale;
    let draw_h = size.height() * scale;
    let tx = x + (w - draw_w) * 0.5;
    let ty = y + (h - draw_h) * 0.5;
    let transform = Transform::from_row(scale, 0.0, 0.0, scale, tx, ty);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok(())
}

/// Render a built-in sample onto a white `1280 x 480` RGB buffer.
pub fn sample_art(id: &str) -> Result<SampleArt, SampleError> {
    let meta = sample_metadata()
        .into_iter()
        .find(|m| m.id == id)
        .ok_or_else(|| SampleError::UnknownSample(id.to_string()))?;

    let mut pixmap = Pixmap::new(SAMPLE_WIDTH, SAMPLE_HEIGHT).ok_or(SampleError::AllocationFailed)?;
    pixmap.fill(resvg::tiny_skia::Color::WHITE);

    for &(name, x, y, w, h) in &meta.preview_layers {
        place_svg(&mut pixmap, layer_bytes(name), x, y, w, h)?;
    }

    let mut image = RgbImage::new(SAMPLE_WIDTH, SAMPLE_HEIGHT);
    for (dst, src) in image.pixels_mut().zip(pixmap.pixels()) {
        *dst = Rgb([src.red(), src.green(), src.blue()]);
    }

    Ok(SampleArt { meta, image })
}

/// Rasterize a user-supplied SVG file into an RGBA image (capped safely to 4096px).
pub fn decode_svg_image(bytes: &[u8]) -> Result<RgbaImage, SampleError> {
    let options = Options::default();
    let resolvers = Resolvers::default();
    let tree = Tree::from_data(bytes, &options, &resolvers)
        .map_err(|e| SampleError::InvalidSvg(e.to_string()))?;
    let size = tree.size();
    let raw_w = size.width().max(1.0);
    let raw_h = size.height().max(1.0);

    // Upscale tiny SVGs slightly so 320x120 downsampling stays crisp.
    let min_target = 1280.0;
    let scale = if raw_w.max(raw_h) < min_target {
        (min_target / raw_w.max(raw_h)).min(8.0)
    } else if raw_w.max(raw_h) > MAX_SVG_DIMENSION {
        MAX_SVG_DIMENSION / raw_w.max(raw_h)
    } else {
        1.0
    };

    let width = (raw_w * scale).round().clamp(1.0, MAX_SVG_DIMENSION) as u32;
    let height = (raw_h * scale).round().clamp(1.0, MAX_SVG_DIMENSION) as u32;

    let mut pixmap = Pixmap::new(width, height).ok_or(SampleError::AllocationFailed)?;
    let transform = Transform::from_scale(width as f32 / raw_w, height as f32 / raw_h);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // tiny-skia outputs premultiplied RGBA; convert back to straight RGBA for consistent compositing.
    let mut out = RgbaImage::new(width, height);
    for (dst, src) in out.pixels_mut().zip(pixmap.pixels()) {
        let a = src.alpha();
        if a == 0 {
            *dst = image::Rgba([0, 0, 0, 0]);
        } else if a == 255 {
            *dst = image::Rgba([src.red(), src.green(), src.blue(), 255]);
        } else {
            let r = ((src.red() as u16 * 255 + (a as u16 / 2)) / a as u16).min(255) as u8;
            let g = ((src.green() as u16 * 255 + (a as u16 / 2)) / a as u16).min(255) as u8;
            let b = ((src.blue() as u16 * 255 + (a as u16 / 2)) / a as u16).min(255) as u8;
            *dst = image::Rgba([r, g, b, a]);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_three_samples_render_valid_non_blank_images() {
        for meta in sample_metadata() {
            let art = sample_art(meta.id).expect("sample should render");
            assert_eq!(art.image.dimensions(), (1280, 480));
            let non_white = art
                .image
                .pixels()
                .filter(|p| p.0[0] < 245 || p.0[1] < 245 || p.0[2] < 245)
                .count();
            assert!(
                non_white > 10_000,
                "sample {} had only {non_white} non-white pixels",
                meta.id
            );
        }
    }

    #[test]
    fn decode_app_svg_succeeds() {
        let svg = include_bytes!("../../../public/art/app.svg");
        let img = decode_svg_image(svg).expect("app.svg should decode");
        assert!(img.width() >= 128 && img.height() >= 128);
    }
}
