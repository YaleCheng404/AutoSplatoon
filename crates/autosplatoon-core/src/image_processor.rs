//! Image composition, tone adjustment, and 320x120 1-bit binarization powered by `image` and `imageproc`.

use crate::samples;
use image::codecs::png::PngEncoder;
use image::imageops::{self, colorops, FilterType};
use image::{
    ColorType, DynamicImage, GenericImageView, GrayImage, ImageDecoder, ImageEncoder, ImageReader,
    Luma, Rgb, RgbImage, RgbaImage,
};
use imageproc::contrast::otsu_level;
use imageproc::distance_transform::Norm;
use imageproc::filter::bilateral::{bilateral_filter, GaussianEuclideanColorDistance};
use imageproc::filter::gaussian_blur_f32;
use imageproc::geometric_transformations::{warp_into, Border, Interpolation, Projection};
use imageproc::morphology::erode;
use imageproc::region_labelling::{connected_components, Connectivity};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::Path;
use thiserror::Error;

pub const CANVAS_WIDTH: usize = 320;
pub const CANVAS_HEIGHT: usize = 120;
pub const CANVAS_LEN: usize = CANVAS_WIDTH * CANVAS_HEIGHT;
const RENDER_SCALE: usize = 4;
const COMP_WIDTH: u32 = (CANVAS_WIDTH * RENDER_SCALE) as u32;
const COMP_HEIGHT: u32 = (CANVAS_HEIGHT * RENDER_SCALE) as u32;
const MAX_IMPORT_DIMENSION: u32 = 8192;

#[derive(Debug, Error)]
pub enum ImageError {
    #[error("The image is empty")]
    EmptyImage,
    #[error("Failed to open image file: {0}")]
    Io(#[from] std::io::Error),
    #[error("Failed to decode image: {0}")]
    Decode(String),
    #[error("Failed to encode PNG: {0}")]
    Encode(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Preset {
    #[default]
    LineArt,
    InkXDog,
    Threshold,
    Atkinson,
    Halftone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum HalftoneSize {
    #[default]
    #[serde(rename = "4")]
    Matrix4 = 4,
    #[serde(rename = "8")]
    Matrix8 = 8,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProcessOptions {
    pub preset: Preset,
    pub detail: u8,
    pub denoise: u8,
    pub thickness: u8,
    pub threshold: u8,
    pub halftone_size: HalftoneSize,
    pub brightness: i16,
    pub contrast: i16,
    pub sharpen: u8,
    pub invert: bool,
}

impl Default for ProcessOptions {
    fn default() -> Self {
        Self {
            preset: Preset::LineArt,
            detail: 50,
            denoise: 1,
            thickness: 1,
            threshold: 160,
            halftone_size: HalftoneSize::Matrix4,
            brightness: 0,
            contrast: 0,
            sharpen: 0,
            invert: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompositionTransform {
    pub offset_x: f64,
    pub offset_y: f64,
    pub scale: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PixelEdit {
    pub x: u16,
    pub y: u16,
    pub value: u8,
}

#[derive(Debug, Clone)]
pub struct LoadedImage {
    pub rgb: RgbImage,
}

#[derive(Debug, Clone)]
pub struct ProcessedResult {
    pub bitmap: Vec<u8>,
    pub otsu_threshold: u8,
}

/// Compute the centered fit-to-canvas transform for the 320x120 drawing frame.
pub fn fit_to_canvas(src_w: u32, src_h: u32) -> CompositionTransform {
    let w = src_w.max(1) as f64;
    let h = src_h.max(1) as f64;
    let cw = CANVAS_WIDTH as f64;
    let ch = CANVAS_HEIGHT as f64;
    let scale = (cw / w).min(ch / h);
    CompositionTransform {
        offset_x: (cw - w * scale) * 0.5,
        offset_y: (ch - h * scale) * 0.5,
        scale,
    }
}

fn flatten_rgba_to_white(rgba: &RgbaImage) -> RgbImage {
    RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let alpha = f32::from(a) / 255.0;
        let inv = 1.0 - alpha;
        Rgb([
            (f32::from(r) * alpha + 255.0 * inv).round().clamp(0.0, 255.0) as u8,
            (f32::from(g) * alpha + 255.0 * inv).round().clamp(0.0, 255.0) as u8,
            (f32::from(b) * alpha + 255.0 * inv).round().clamp(0.0, 255.0) as u8,
        ])
    })
}

fn cap_image_size(img: DynamicImage) -> DynamicImage {
    let (w, h) = img.dimensions();
    if w <= MAX_IMPORT_DIMENSION && h <= MAX_IMPORT_DIMENSION {
        img
    } else {
        img.resize(MAX_IMPORT_DIMENSION, MAX_IMPORT_DIMENSION, FilterType::Triangle)
    }
}

impl LoadedImage {
    pub fn from_rgb(rgb: RgbImage) -> Result<Self, ImageError> {
        if rgb.width() == 0 || rgb.height() == 0 {
            return Err(ImageError::EmptyImage);
        }
        Ok(Self { rgb })
    }

    pub fn from_rgba(rgba: RgbaImage) -> Result<Self, ImageError> {
        if rgba.width() == 0 || rgba.height() == 0 {
            return Err(ImageError::EmptyImage);
        }
        let capped = cap_image_size(DynamicImage::ImageRgba8(rgba)).to_rgba8();
        Ok(Self {
            rgb: flatten_rgba_to_white(&capped),
        })
    }

    pub fn from_path(path: &Path) -> Result<Self, ImageError> {
        let bytes = std::fs::read(path)?;
        let is_svg = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("svg"));
        if is_svg {
            let rgba =
                samples::decode_svg_image(&bytes).map_err(|e| ImageError::Decode(e.to_string()))?;
            return Self::from_rgba(rgba);
        }
        Self::from_bytes(&bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ImageError> {
        if bytes.is_empty() {
            return Err(ImageError::EmptyImage);
        }
        if let Some(pos) = bytes.iter().position(|b| !b.is_ascii_whitespace()) {
            let head = &bytes[pos..bytes.len().min(pos + 256)];
            if let Ok(text) = std::str::from_utf8(head) {
                let lower = text.to_ascii_lowercase();
                if lower.starts_with("<svg")
                    || (lower.starts_with("<?xml") && lower.contains("<svg"))
                {
                    let rgba = samples::decode_svg_image(bytes)
                        .map_err(|e| ImageError::Decode(e.to_string()))?;
                    return Self::from_rgba(rgba);
                }
            }
        }

        let reader = ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|e| ImageError::Decode(e.to_string()))?;
        let mut decoder = reader
            .into_decoder()
            .map_err(|e| ImageError::Decode(e.to_string()))?;
        let orientation = decoder
            .orientation()
            .unwrap_or(image::metadata::Orientation::NoTransforms);
        let mut img =
            DynamicImage::from_decoder(decoder).map_err(|e| ImageError::Decode(e.to_string()))?;
        img.apply_orientation(orientation);
        img = cap_image_size(img);
        if img.width() == 0 || img.height() == 0 {
            return Err(ImageError::EmptyImage);
        }
        Ok(Self {
            rgb: flatten_rgba_to_white(&img.to_rgba8()),
        })
    }

    pub fn dimensions(&self) -> (u32, u32) {
        self.rgb.dimensions()
    }

    /// Encode a preview PNG capped at 1600px on the longer side.
    pub fn encode_preview_png(&self) -> Result<Vec<u8>, ImageError> {
        let max_preview = 1600u32;
        let (w, h) = self.rgb.dimensions();
        let preview = if w <= max_preview && h <= max_preview {
            self.rgb.clone()
        } else {
            let s = (max_preview as f64 / w as f64).min(max_preview as f64 / h as f64);
            let nw = (w as f64 * s).round().max(1.0) as u32;
            let nh = (h as f64 * s).round().max(1.0) as u32;
            imageops::resize(&self.rgb, nw, nh, FilterType::Triangle)
        };
        let mut buf = Vec::new();
        PngEncoder::new(&mut buf)
            .write_image(preview.as_raw(), preview.width(), preview.height(), ColorType::Rgb8.into())
            .map_err(|e| ImageError::Encode(e.to_string()))?;
        Ok(buf)
    }
}

/// Encode a 320x120 grayscale slice (0/255) into a standard PNG byte vector.
pub fn encode_png(bitmap: &[u8]) -> Result<Vec<u8>, ImageError> {
    if bitmap.len() != CANVAS_LEN {
        return Err(ImageError::Encode(format!(
            "Expected {CANVAS_LEN} bytes for 320x120 PNG, got {}",
            bitmap.len()
        )));
    }
    let mut buf = Vec::new();
    PngEncoder::new(&mut buf)
        .write_image(bitmap, CANVAS_WIDTH as u32, CANVAS_HEIGHT as u32, ColorType::L8.into())
        .map_err(|e| ImageError::Encode(e.to_string()))?;
    Ok(buf)
}

fn composite_onto_canvas(src: &RgbImage, transform: CompositionTransform) -> RgbImage {
    let mut canvas = RgbImage::from_pixel(COMP_WIDTH, COMP_HEIGHT, Rgb([255, 255, 255]));
    let s = (transform.scale.clamp(0.001, 1000.0) * RENDER_SCALE as f64) as f32;
    let ox = (transform.offset_x * RENDER_SCALE as f64) as f32;
    let oy = (transform.offset_y * RENDER_SCALE as f64) as f32;
    let projection = Projection::translate(ox, oy) * Projection::scale(s, s);
    warp_into(src, projection, Interpolation::Bilinear, Border::Replicate, &mut canvas);
    let x0 = ox.floor().max(0.0) as u32;
    let y0 = oy.floor().max(0.0) as u32;
    let x1 = (ox + src.width() as f32 * s).ceil().min(COMP_WIDTH as f32).max(0.0) as u32;
    let y1 = (oy + src.height() as f32 * s).ceil().min(COMP_HEIGHT as f32).max(0.0) as u32;
    for (x, y, px) in canvas.enumerate_pixels_mut() {
        if x < x0 || x >= x1 || y < y0 || y >= y1 {
            *px = Rgb([255, 255, 255]);
        }
    }
    canvas
}

fn denoise_gray(gray: &GrayImage, denoise: u8, scale: f32) -> GrayImage {
    if denoise == 0 {
        gray.clone()
    } else {
        let color_dist = GaussianEuclideanColorDistance::new(scale * f32::from(denoise));
        bilateral_filter(gray, 2, 3.0, color_dist)
    }
}

fn remove_small_components(binary: &mut GrayImage, max_area: usize) {
    let fg = GrayImage::from_fn(binary.width(), binary.height(), |x, y| {
        Luma([if binary.get_pixel(x, y)[0] < 128 { 255 } else { 0 }])
    });
    let labeled = connected_components(&fg, Connectivity::Eight, Luma([0]));
    let max_label = labeled.pixels().map(|p| p[0]).max().unwrap_or(0);
    if max_label == 0 {
        return;
    }
    let mut areas = vec![0usize; max_label as usize + 1];
    for p in labeled.pixels() {
        if p[0] > 0 {
            areas[p[0] as usize] += 1;
        }
    }
    for (dst, lbl) in binary.pixels_mut().zip(labeled.pixels()) {
        if lbl[0] > 0 && areas[lbl[0] as usize] <= max_area {
            dst[0] = 255;
        }
    }
}

fn thicken(binary: GrayImage, thickness: u8) -> GrayImage {
    if thickness <= 1 {
        return binary;
    }
    let norm = if thickness == 2 { Norm::L1 } else { Norm::L2 };
    erode(&binary, norm, thickness - 1)
}

fn atkinson_dither(gray: &GrayImage) -> Vec<u8> {
    let (w, h) = (gray.width() as usize, gray.height() as usize);
    let mut buf: Vec<f32> = gray.as_raw().iter().map(|&v| f32::from(v)).collect();
    let mut out = vec![255u8; w * h];
    let offsets = [(1isize, 0isize), (2, 0), (-1, 1), (0, 1), (1, 1), (0, 2)];

    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let old = buf[idx];
            let new = if old < 128.0 { 0.0 } else { 255.0 };
            out[idx] = new as u8;
            let err = (old - new) / 8.0;
            for (dx, dy) in offsets {
                let (nx, ny) = (x as isize + dx, y as isize + dy);
                if nx >= 0 && nx < w as isize && ny >= 0 && ny < h as isize {
                    let nidx = ny as usize * w + nx as usize;
                    buf[nidx] = (buf[nidx] + err).clamp(0.0, 255.0);
                }
            }
        }
    }
    out
}

const BAYER_4X4: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
const BAYER_8X8: [u8; 64] = [
    0, 32, 8, 40, 2, 34, 10, 42, 48, 16, 56, 24, 50, 18, 58, 26, 12, 44, 4, 36, 14, 46, 6, 38, 60,
    28, 52, 20, 62, 30, 54, 22, 3, 35, 11, 43, 1, 33, 9, 41, 51, 19, 59, 27, 49, 17, 57, 25, 15,
    47, 7, 39, 13, 45, 5, 37, 63, 31, 55, 23, 61, 29, 53, 21,
];

fn bayer_halftone(gray: &GrayImage, size: HalftoneSize) -> Vec<u8> {
    let (matrix, n): (&[u8], usize) = match size {
        HalftoneSize::Matrix4 => (&BAYER_4X4, 4),
        HalftoneSize::Matrix8 => (&BAYER_8X8, 8),
    };
    let mask = n - 1;
    let denom = (n * n) as f32;
    gray.enumerate_pixels()
        .map(|(x, y, p)| {
            let t = ((f32::from(matrix[(y as usize & mask) * n + (x as usize & mask)]) + 0.5) / denom)
                * 255.0;
            if f32::from(p[0]) < t { 0 } else { 255 }
        })
        .collect()
}

/// Process a loaded image with a composition transform and filter options into a strict 320x120 {0, 255} bitmap.
pub fn process_image(
    source: &LoadedImage,
    transform: CompositionTransform,
    options: &ProcessOptions,
) -> Result<ProcessedResult, ImageError> {
    let composited = composite_onto_canvas(&source.rgb, transform);
    let downsampled = imageops::resize(
        &composited,
        CANVAS_WIDTH as u32,
        CANVAS_HEIGHT as u32,
        FilterType::Triangle,
    );
    let mut gray = DynamicImage::ImageRgb8(downsampled).to_luma8();

    if options.brightness != 0 {
        colorops::brighten_in_place(&mut gray, i32::from(options.brightness.clamp(-100, 100)));
    }
    if options.contrast != 0 {
        colorops::contrast_in_place(&mut gray, f32::from(options.contrast.clamp(-100, 100)));
    }
    if options.sharpen > 0 {
        let amount = f32::from(options.sharpen.min(100)) / 100.0 * 1.6;
        let blurred = gaussian_blur_f32(&gray, 1.0);
        for (p, b) in gray.pixels_mut().zip(blurred.pixels()) {
            let v = f32::from(p[0]);
            p[0] = (v + amount * (v - f32::from(b[0]))).round().clamp(0.0, 255.0) as u8;
        }
    }

    let otsu_threshold = otsu_level(&gray);
    let denoise = options.denoise.min(3);
    let detail = options.detail.min(100);
    let thickness = options.thickness.clamp(1, 3);

    let mut bitmap = match options.preset {
        Preset::LineArt => {
            let work = denoise_gray(&gray, denoise, 15.0);
            let local_mean = gaussian_blur_f32(&work, 2.6);
            let c_offset = 2.0 + f32::from(100 - detail) / 10.0;
            let mut out = GrayImage::from_fn(work.width(), work.height(), |x, y| {
                let v = f32::from(work.get_pixel(x, y)[0]);
                let m = f32::from(local_mean.get_pixel(x, y)[0]);
                Luma([if v < 32.0 || v < m - c_offset { 0 } else { 255 }])
            });
            if denoise > 0 {
                remove_small_components(&mut out, usize::from(denoise));
            }
            thicken(out, thickness).into_raw()
        }
        Preset::InkXDog => {
            let work = denoise_gray(&gray, denoise, 14.0);
            let sigma = 0.65 + f32::from(100 - detail) / 100.0 * 0.95;
            let g1 = gaussian_blur_f32(&work, sigma);
            let g2 = gaussian_blur_f32(&work, sigma * 1.6);
            let p = 18.0 + f32::from(detail) * 0.14;
            let phi = 0.018;
            let eps = (f32::from(options.threshold) / 255.0) * 0.92;
            let mut out = GrayImage::from_fn(work.width(), work.height(), |x, y| {
                let w = f32::from(work.get_pixel(x, y)[0]);
                let d = ((1.0 + p) * f32::from(g1.get_pixel(x, y)[0])
                    - p * f32::from(g2.get_pixel(x, y)[0]))
                    / 255.0;
                let resp = if d >= eps { 1.0 } else { 1.0 + (phi * (d - eps)).tanh() };
                Luma([if w < 28.0 || resp < 0.985 { 0 } else { 255 }])
            });
            if denoise > 0 {
                remove_small_components(&mut out, usize::from(denoise));
            }
            thicken(out, thickness).into_raw()
        }
        Preset::Threshold => {
            let work = denoise_gray(&gray, denoise, 15.0);
            let t = options.threshold;
            let out = GrayImage::from_fn(work.width(), work.height(), |x, y| {
                Luma([if work.get_pixel(x, y)[0] <= t { 0 } else { 255 }])
            });
            thicken(out, thickness).into_raw()
        }
        Preset::Atkinson => atkinson_dither(&gray),
        Preset::Halftone => bayer_halftone(&gray, options.halftone_size),
    };

    if options.invert {
        for px in &mut bitmap {
            *px = 255 - *px;
        }
    }

    Ok(ProcessedResult {
        bitmap,
        otsu_threshold,
    })
}

/// Apply sparse 1px manual touch-up edits on top of a processed 320x120 bitmap.
pub fn apply_pixel_edits(base: &[u8], edits: &[PixelEdit]) -> Vec<u8> {
    let mut out = base.to_vec();
    for edit in edits {
        let (x, y) = (usize::from(edit.x), usize::from(edit.y));
        if x < CANVAS_WIDTH && y < CANVAS_HEIGHT {
            out[y * CANVAS_WIDTH + x] = if edit.value < 128 { 0 } else { 255 };
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn all_presets() -> [Preset; 5] {
        [
            Preset::LineArt,
            Preset::InkXDog,
            Preset::Threshold,
            Preset::Atkinson,
            Preset::Halftone,
        ]
    }

    fn make_odd_synthetic_image() -> LoadedImage {
        let mut rgba = RgbaImage::from_pixel(641, 241, image::Rgba([0, 0, 0, 0]));
        for y in 0..240 {
            for x in 0..640 {
                let d2 = (x as i32 - 160).pow(2) + (y as i32 - 120).pow(2);
                if (340..610).contains(&x) && (40..200).contains(&y) {
                    let g = (((x - 340) * 255) / 270) as u8;
                    rgba.put_pixel(x, y, image::Rgba([g, g, g, 255]));
                } else if (52i32.pow(2)..=65i32.pow(2)).contains(&d2) {
                    rgba.put_pixel(x, y, image::Rgba([0, 0, 0, 255]));
                } else {
                    rgba.put_pixel(x, y, image::Rgba([255, 255, 255, 255]));
                }
            }
        }
        LoadedImage::from_rgba(rgba).unwrap()
    }

    #[test]
    fn all_presets_produce_deterministic_strict_binary_output_and_invert() {
        let src = make_odd_synthetic_image();
        let tf = fit_to_canvas(src.dimensions().0, src.dimensions().1);

        for preset in all_presets() {
            let mut opts = ProcessOptions { preset, ..Default::default() };
            let res = process_image(&src, tf, &opts).unwrap();
            assert_eq!(res.bitmap.len(), CANVAS_LEN);
            assert!(res.bitmap.iter().all(|&v| v == 0 || v == 255));
            assert_eq!(res.bitmap, process_image(&src, tf, &opts).unwrap().bitmap);

            opts.invert = true;
            let inv = process_image(&src, tf, &opts).unwrap();
            for (&a, &b) in res.bitmap.iter().zip(inv.bitmap.iter()) {
                assert_eq!(u16::from(a) + u16::from(b), 255);
            }
        }
    }

    #[test]
    fn tiny_uniform_images_preserve_tone() {
        for shade in [0u8, 255u8] {
            let img = LoadedImage::from_rgb(RgbImage::from_pixel(1, 1, Rgb([shade, shade, shade]))).unwrap();
            let tf = CompositionTransform { offset_x: 0.0, offset_y: 0.0, scale: 320.0 };
            for preset in all_presets() {
                let res = process_image(&img, tf, &ProcessOptions { preset, ..Default::default() }).unwrap();
                assert_eq!(res.bitmap.len(), CANVAS_LEN);
                assert!(
                    res.bitmap.iter().all(|&v| v == shade),
                    "preset {preset:?} altered uniform shade {shade}"
                );
            }
        }
    }

    #[test]
    fn real_photo_processes_cleanly_across_all_presets() {
        let photo_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/fruits.jpg");
        let img = LoadedImage::from_path(&photo_path).expect("fruits.jpg should load");
        let tf = fit_to_canvas(img.dimensions().0, img.dimensions().1);

        for preset in all_presets() {
            let res = process_image(&img, tf, &ProcessOptions { preset, ..Default::default() }).unwrap();
            assert_eq!(res.bitmap.len(), CANVAS_LEN);
            let black = res.bitmap.iter().filter(|&&v| v == 0).count();
            assert!(black > 200 && black < CANVAS_LEN - 200, "preset {preset:?}: black={black}");
            assert!(res.otsu_threshold > 10 && res.otsu_threshold < 245);
        }
    }

    #[test]
    fn pixel_edits_and_png_roundtrip_work() {
        let base = vec![255u8; CANVAS_LEN];
        let edited = apply_pixel_edits(
            &base,
            &[
                PixelEdit { x: 10, y: 20, value: 0 },
                PixelEdit { x: 319, y: 119, value: 0 },
                PixelEdit { x: 500, y: 500, value: 0 },
            ],
        );
        assert_eq!(edited[20 * CANVAS_WIDTH + 10], 0);
        assert_eq!(edited[119 * CANVAS_WIDTH + 319], 0);
        assert_eq!(edited[0], 255);

        let png = encode_png(&edited).unwrap();
        let decoded = image::load_from_memory(&png).unwrap().to_luma8();
        assert_eq!(decoded.dimensions(), (CANVAS_WIDTH as u32, CANVAS_HEIGHT as u32));
        assert_eq!(decoded.get_pixel(10, 20)[0], 0);
        assert_eq!(decoded.get_pixel(319, 119)[0], 0);
        assert_eq!(decoded.get_pixel(0, 0)[0], 255);
    }

    #[test]
    fn tone_adjustments_shift_threshold_output() {
        let mut rgb = RgbImage::from_pixel(320, 120, Rgb([128, 128, 128]));
        rgb.put_pixel(10, 10, Rgb([120, 120, 120]));
        let img = LoadedImage::from_rgb(rgb).unwrap();
        let tf = fit_to_canvas(320, 120);

        let dark = process_image(
            &img,
            tf,
            &ProcessOptions {
                preset: Preset::Threshold,
                denoise: 0,
                threshold: 128,
                brightness: -40,
                ..Default::default()
            },
        )
        .unwrap();
        let bright = process_image(
            &img,
            tf,
            &ProcessOptions {
                preset: Preset::Threshold,
                denoise: 0,
                threshold: 128,
                brightness: 40,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(dark.bitmap.iter().all(|&v| v == 0));
        assert!(bright.bitmap.iter().all(|&v| v == 255));
    }
}
