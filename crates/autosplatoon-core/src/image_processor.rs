//! Pure-Rust image composition, tone adjustment, and high-clarity 320x120 1-bit binarization.

use crate::samples;
use fast_image_resize::images::Image as FirImage;
use fast_image_resize::{FilterType, PixelType, ResizeOptions, Resizer};
use image::codecs::png::PngEncoder;
use image::{ColorType, DynamicImage, GenericImageView, ImageDecoder, ImageEncoder, ImageReader, RgbImage, RgbaImage};
use imageproc::distance_transform::Norm;
use imageproc::region_labelling::{connected_components, Connectivity};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::Path;
use thiserror::Error;

pub const CANVAS_WIDTH: usize = 320;
pub const CANVAS_HEIGHT: usize = 120;
pub const CANVAS_LEN: usize = CANVAS_WIDTH * CANVAS_HEIGHT;
pub const RENDER_SCALE: usize = 4;
const COMP_WIDTH: usize = CANVAS_WIDTH * RENDER_SCALE; // 1280
const COMP_HEIGHT: usize = CANVAS_HEIGHT * RENDER_SCALE; // 480
const MAX_IMPORT_DIMENSION: u32 = 8192;

#[derive(Debug, Error)]
pub enum ImageError {
    #[error("The image is empty")]
    EmptyImage,
    #[error("Failed to open image file: {0}")]
    Io(#[from] std::io::Error),
    #[error("Failed to decode image: {0}")]
    Decode(String),
    #[error("Failed to resize image: {0}")]
    Resize(String),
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
    /// Horizontal offset in 320x120 canvas coordinates.
    pub offset_x: f64,
    /// Vertical offset in 320x120 canvas coordinates.
    pub offset_y: f64,
    /// Scale multiplier from source image pixels to 320x120 canvas units.
    pub scale: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PixelEdit {
    pub x: u16,
    pub y: u16,
    /// `0` for black, `255` for white.
    pub value: u8,
}

#[derive(Debug, Clone)]
pub struct LoadedImage {
    pub rgba: RgbaImage,
}

#[derive(Debug, Clone)]
pub struct ProcessedResult {
    pub bitmap: Vec<u8>,
    pub otsu_threshold: u8,
}

/// Compute the centered fit-to-canvas transform matching the 320x120 drawing frame.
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

impl LoadedImage {
    pub fn from_rgb(rgb: RgbImage) -> Result<Self, ImageError> {
        if rgb.width() == 0 || rgb.height() == 0 {
            return Err(ImageError::EmptyImage);
        }
        Ok(Self {
            rgba: DynamicImage::ImageRgb8(rgb).to_rgba8(),
        })
    }

    pub fn from_rgba(rgba: RgbaImage) -> Result<Self, ImageError> {
        if rgba.width() == 0 || rgba.height() == 0 {
            return Err(ImageError::EmptyImage);
        }
        Ok(Self {
            rgba: cap_image_size(DynamicImage::ImageRgba8(rgba)).to_rgba8(),
        })
    }

    pub fn from_path(path: &Path) -> Result<Self, ImageError> {
        let bytes = std::fs::read(path)?;
        let is_svg = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("svg"))
            .unwrap_or(false);
        if is_svg {
            let rgba = samples::decode_svg_image(&bytes)
                .map_err(|e| ImageError::Decode(e.to_string()))?;
            return Self::from_rgba(rgba);
        }
        Self::from_bytes(&bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ImageError> {
        if bytes.is_empty() {
            return Err(ImageError::EmptyImage);
        }
        // Check if payload looks like SVG XML.
        let trimmed = bytes.iter().position(|b| !b.is_ascii_whitespace());
        if let Some(pos) = trimmed {
            let head = &bytes[pos..bytes.len().min(pos + 256)];
            if let Ok(text) = std::str::from_utf8(head) {
                let lower = text.to_ascii_lowercase();
                if lower.starts_with("<svg") || (lower.starts_with("<?xml") && lower.contains("<svg")) {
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
        let orientation = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
        let mut img = DynamicImage::from_decoder(decoder)
            .map_err(|e| ImageError::Decode(e.to_string()))?;
        img.apply_orientation(orientation);
        img = cap_image_size(img);
        if img.width() == 0 || img.height() == 0 {
            return Err(ImageError::EmptyImage);
        }
        Ok(Self {
            rgba: img.to_rgba8(),
        })
    }

    pub fn dimensions(&self) -> (u32, u32) {
        self.rgba.dimensions()
    }

    /// Encode a convenient preview PNG capped at 1280px wide for fast WebView rendering.
    pub fn encode_preview_png(&self) -> Result<Vec<u8>, ImageError> {
        let (w, h) = self.rgba.dimensions();
        let max_preview = 1600u32;
        if w <= max_preview && h <= max_preview {
            return encode_rgba_png(&self.rgba);
        }
        let scale = (max_preview as f64 / w as f64).min(max_preview as f64 / h as f64);
        let nw = (w as f64 * scale).round().max(1.0) as u32;
        let nh = (h as f64 * scale).round().max(1.0) as u32;
        let resized = resize_rgba(&self.rgba, nw, nh, FilterType::Bilinear)?;
        encode_rgba_png(&resized)
    }
}

fn cap_image_size(img: DynamicImage) -> DynamicImage {
    let (w, h) = img.dimensions();
    if w <= MAX_IMPORT_DIMENSION && h <= MAX_IMPORT_DIMENSION {
        return img;
    }
    img.resize(
        MAX_IMPORT_DIMENSION,
        MAX_IMPORT_DIMENSION,
        image::imageops::FilterType::Triangle,
    )
}

fn encode_rgba_png(rgba: &RgbaImage) -> Result<Vec<u8>, ImageError> {
    let mut buf = Vec::new();
    let encoder = PngEncoder::new(&mut buf);
    encoder
        .write_image(rgba.as_raw(), rgba.width(), rgba.height(), ColorType::Rgba8.into())
        .map_err(|e| ImageError::Encode(e.to_string()))?;
    Ok(buf)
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
    let encoder = PngEncoder::new(&mut buf);
    encoder
        .write_image(
            bitmap,
            CANVAS_WIDTH as u32,
            CANVAS_HEIGHT as u32,
            ColorType::L8.into(),
        )
        .map_err(|e| ImageError::Encode(e.to_string()))?;
    Ok(buf)
}

fn resize_rgba(src: &RgbaImage, dst_w: u32, dst_h: u32, filter: FilterType) -> Result<RgbaImage, ImageError> {
    let src_img = FirImage::from_vec_u8(src.width(), src.height(), src.as_raw().clone(), PixelType::U8x4)
        .map_err(|e| ImageError::Resize(e.to_string()))?;
    let mut dst_img = FirImage::new(dst_w, dst_h, PixelType::U8x4);
    let mut resizer = Resizer::new();
    let opts = ResizeOptions::new().resize_alg(fast_image_resize::ResizeAlg::Convolution(filter));
    resizer
        .resize(&src_img, &mut dst_img, &opts)
        .map_err(|e| ImageError::Resize(e.to_string()))?;
    RgbaImage::from_raw(dst_w, dst_h, dst_img.into_vec())
        .ok_or_else(|| ImageError::Resize("Failed to construct resized RGBA image".into()))
}

fn resize_rgb_area(src: &RgbImage, dst_w: u32, dst_h: u32) -> Result<RgbImage, ImageError> {
    let src_img = FirImage::from_vec_u8(src.width(), src.height(), src.as_raw().clone(), PixelType::U8x3)
        .map_err(|e| ImageError::Resize(e.to_string()))?;
    let mut dst_img = FirImage::new(dst_w, dst_h, PixelType::U8x3);
    let mut resizer = Resizer::new();
    let opts = ResizeOptions::new().resize_alg(fast_image_resize::ResizeAlg::Convolution(FilterType::Box));
    resizer
        .resize(&src_img, &mut dst_img, &opts)
        .map_err(|e| ImageError::Resize(e.to_string()))?;
    RgbImage::from_raw(dst_w, dst_h, dst_img.into_vec())
        .ok_or_else(|| ImageError::Resize("Failed to construct resized RGB image".into()))
}

/// Composite `src` onto a white `1280 x 480` RGB canvas using bilinear sampling.
fn composite_onto_canvas(src: &RgbaImage, transform: CompositionTransform) -> RgbImage {
    let mut out = RgbImage::from_pixel(COMP_WIDTH as u32, COMP_HEIGHT as u32, image::Rgb([255, 255, 255]));
    let scale = transform.scale.clamp(0.001, 1000.0) * RENDER_SCALE as f64;
    let ox = transform.offset_x * RENDER_SCALE as f64;
    let oy = transform.offset_y * RENDER_SCALE as f64;
    let sw = src.width() as i32;
    let sh = src.height() as i32;
    let raw = src.as_raw();
    let stride = src.width() as usize * 4;

    let inv_scale = 1.0 / scale;

    for y in 0..COMP_HEIGHT {
        let sy = (y as f64 + 0.5 - oy) * inv_scale - 0.5;
        if sy < -0.5 || sy > sh as f64 - 0.5 {
            continue;
        }
        let row_out = y * COMP_WIDTH * 3;

        for x in 0..COMP_WIDTH {
            let sx = (x as f64 + 0.5 - ox) * inv_scale - 0.5;
            if sx < -0.5 || sx > sw as f64 - 0.5 || sy < -0.5 || sy > sh as f64 - 0.5 {
                continue;
            }
            let csx = sx.clamp(0.0, (sw - 1) as f64);
            let csy = sy.clamp(0.0, (sh - 1) as f64);
            let x0 = csx.floor() as i32;
            let y0 = csy.floor() as i32;
            let fx = (csx - x0 as f64) as f32;
            let fy = (csy - y0 as f64) as f32;

            // Clamp-to-edge bilinear sample inside image bounds to avoid white halo fringes on 1px/full-bleed images.
            let mut r_acc = 0.0f32;
            let mut g_acc = 0.0f32;
            let mut b_acc = 0.0f32;
            let mut a_acc = 0.0f32;

            for (dy, wy) in [(0, 1.0 - fy), (1, fy)] {
                let py = (y0 + dy).clamp(0, sh - 1) as usize;
                let py_off = py * stride;
                for (dx, wx) in [(0, 1.0 - fx), (1, fx)] {
                    let px = (x0 + dx).clamp(0, sw - 1) as usize;
                    let w = wx * wy;
                    let idx = py_off + px * 4;
                    let a = raw[idx + 3] as f32 / 255.0;
                    // Premultiply RGB by alpha during bilinear filtering to avoid dark fringes.
                    r_acc += raw[idx] as f32 * a * w;
                    g_acc += raw[idx + 1] as f32 * a * w;
                    b_acc += raw[idx + 2] as f32 * a * w;
                    a_acc += a * w;
                }
            }

            if a_acc <= 0.0 {
                continue;
            }
            let inv_a = 1.0 - a_acc.clamp(0.0, 1.0);
            let out_r = (r_acc + 255.0 * inv_a).round().clamp(0.0, 255.0) as u8;
            let out_g = (g_acc + 255.0 * inv_a).round().clamp(0.0, 255.0) as u8;
            let out_b = (b_acc + 255.0 * inv_a).round().clamp(0.0, 255.0) as u8;
            let out_buf = out.as_mut();
            let oidx = row_out + x * 3;
            out_buf[oidx] = out_r;
            out_buf[oidx + 1] = out_g;
            out_buf[oidx + 2] = out_b;
        }
    }

    out
}

/// Process a loaded image with a composition transform and filter options into a strict 320x120 {0, 255} bitmap.
pub fn process_image(
    source: &LoadedImage,
    transform: CompositionTransform,
    options: &ProcessOptions,
) -> Result<ProcessedResult, ImageError> {
    let composited = composite_onto_canvas(&source.rgba, transform);
    let downsampled = resize_rgb_area(&composited, CANVAS_WIDTH as u32, CANVAS_HEIGHT as u32)?;

    let mut gray = vec![0.0f32; CANVAS_LEN];
    for (i, p) in downsampled.pixels().enumerate() {
        // Rec.601 luminance matching classic grayscale conversion.
        gray[i] = 0.299 * f32::from(p[0]) + 0.587 * f32::from(p[1]) + 0.114 * f32::from(p[2]);
    }

    // Tone pre-processing: brightness, contrast, sharpen.
    if options.brightness != 0 || options.contrast != 0 {
        let b = f32::from(options.brightness.clamp(-100, 100)) * 1.28;
        let c_val = f32::from(options.contrast.clamp(-100, 100));
        let factor = (259.0 * (c_val + 255.0)) / (255.0 * (259.0 - c_val));
        for v in &mut gray {
            let shifted = (*v - 128.0) * factor + 128.0 + b;
            *v = shifted.clamp(0.0, 255.0);
        }
    }

    if options.sharpen > 0 {
        let amount = f32::from(options.sharpen.min(100)) / 100.0 * 1.6;
        let blurred = gaussian_blur_f32(&gray, CANVAS_WIDTH, CANVAS_HEIGHT, 1.0);
        for (v, bl) in gray.iter_mut().zip(blurred.iter()) {
            *v = (*v + amount * (*v - *bl)).clamp(0.0, 255.0);
        }
    }

    let otsu_threshold = compute_otsu_threshold(&gray);

    let denoise = options.denoise.min(3);
    let detail = options.detail.min(100);
    let thickness = options.thickness.clamp(1, 3);

    let mut binary = match options.preset {
        Preset::LineArt => {
            let work = if denoise > 0 {
                bilateral_filter_f32(&gray, CANVAS_WIDTH, CANVAS_HEIGHT, 2, 15.0 * f32::from(denoise), 3.0)
            } else {
                gray.clone()
            };
            let local_mean = gaussian_blur_f32(&work, CANVAS_WIDTH, CANVAS_HEIGHT, 2.6);
            let c_offset = 2.0 + f32::from(100 - detail) / 10.0;
            let mut out = vec![255u8; CANVAS_LEN];
            for i in 0..CANVAS_LEN {
                if work[i] < 32.0 || work[i] < local_mean[i] - c_offset {
                    out[i] = 0;
                }
            }
            if denoise > 0 {
                remove_small_components(&mut out, CANVAS_WIDTH, CANVAS_HEIGHT, usize::from(denoise));
            }
            if thickness > 1 {
                out = erode_ellipse(&out, CANVAS_WIDTH, CANVAS_HEIGHT, thickness);
            }
            out
        }
        Preset::InkXDog => {
            let work = if denoise > 0 {
                bilateral_filter_f32(&gray, CANVAS_WIDTH, CANVAS_HEIGHT, 2, 14.0 * f32::from(denoise), 3.0)
            } else {
                gray.clone()
            };
            // Higher detail -> tighter sigma for finer strokes.
            let sigma = 0.65 + f32::from(100 - detail) / 100.0 * 0.95;
            let g1 = gaussian_blur_f32(&work, CANVAS_WIDTH, CANVAS_HEIGHT, sigma);
            let g2 = gaussian_blur_f32(&work, CANVAS_WIDTH, CANVAS_HEIGHT, sigma * 1.6);
            // XDoG sharpness and sensitivity derived cleanly from detail & threshold.
            let p = 18.0 + f32::from(detail) * 0.14;
            let phi = 0.018;
            let eps = (f32::from(options.threshold) / 255.0) * 0.92;
            let mut out = vec![255u8; CANVAS_LEN];
            for i in 0..CANVAS_LEN {
                let d = ((1.0 + p) * g1[i] - p * g2[i]) / 255.0;
                let resp = if d >= eps {
                    1.0
                } else {
                    1.0 + (phi * (d - eps)).tanh()
                };
                if work[i] < 28.0 || resp < 0.985 {
                    out[i] = 0;
                }
            }
            if denoise > 0 {
                remove_small_components(&mut out, CANVAS_WIDTH, CANVAS_HEIGHT, usize::from(denoise));
            }
            if thickness > 1 {
                out = erode_ellipse(&out, CANVAS_WIDTH, CANVAS_HEIGHT, thickness);
            }
            out
        }
        Preset::Threshold => {
            let work = if denoise > 0 {
                bilateral_filter_f32(&gray, CANVAS_WIDTH, CANVAS_HEIGHT, 2, 15.0 * f32::from(denoise), 3.0)
            } else {
                gray.clone()
            };
            let t = f32::from(options.threshold);
            let mut out = vec![255u8; CANVAS_LEN];
            for i in 0..CANVAS_LEN {
                if work[i] <= t {
                    out[i] = 0;
                }
            }
            if thickness > 1 {
                out = erode_ellipse(&out, CANVAS_WIDTH, CANVAS_HEIGHT, thickness);
            }
            out
        }
        Preset::Atkinson => atkinson_dither(&gray, CANVAS_WIDTH, CANVAS_HEIGHT),
        Preset::Halftone => bayer_halftone(&gray, CANVAS_WIDTH, CANVAS_HEIGHT, options.halftone_size),
    };

    if options.invert {
        for px in &mut binary {
            *px = 255 - *px;
        }
    }

    Ok(ProcessedResult {
        bitmap: binary,
        otsu_threshold,
    })
}

/// Apply sparse 1px manual touch-up edits on top of a processed 320x120 bitmap.
pub fn apply_pixel_edits(base: &[u8], edits: &[PixelEdit]) -> Vec<u8> {
    let mut out = base.to_vec();
    for edit in edits {
        let x = usize::from(edit.x);
        let y = usize::from(edit.y);
        if x < CANVAS_WIDTH && y < CANVAS_HEIGHT {
            out[y * CANVAS_WIDTH + x] = if edit.value < 128 { 0 } else { 255 };
        }
    }
    out
}

/// Compute Otsu's global optimal threshold on a `[0.0, 255.0]` grayscale slice.
pub fn compute_otsu_threshold(gray: &[f32]) -> u8 {
    if gray.is_empty() {
        return 128;
    }
    let mut hist = [0u32; 256];
    for &v in gray {
        let bin = v.round().clamp(0.0, 255.0) as usize;
        hist[bin] += 1;
    }
    let total = gray.len() as f64;
    let mut sum_all = 0.0f64;
    for (i, &count) in hist.iter().enumerate() {
        sum_all += (i as f64) * f64::from(count);
    }

    let mut sum_bg = 0.0f64;
    let mut weight_bg = 0.0f64;
    let mut max_var = -1.0f64;
    let mut best = 128u8;

    for (t, &count) in hist.iter().enumerate() {
        weight_bg += f64::from(count);
        if weight_bg == 0.0 {
            continue;
        }
        let weight_fg = total - weight_bg;
        if weight_fg == 0.0 {
            break;
        }
        sum_bg += (t as f64) * f64::from(count);
        let mean_bg = sum_bg / weight_bg;
        let mean_fg = (sum_all - sum_bg) / weight_fg;
        let diff = mean_bg - mean_fg;
        let between = weight_bg * weight_fg * diff * diff;
        if between > max_var {
            max_var = between;
            best = t as u8;
        }
    }
    best
}

/// Separable Gaussian blur with replicate border padding.
fn gaussian_blur_f32(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    if sigma <= 0.05 {
        return src.to_vec();
    }
    let radius = (sigma * 3.0).ceil().clamp(1.0, 12.0) as isize;
    let mut kernel = Vec::with_capacity((radius * 2 + 1) as usize);
    let denom = 2.0 * sigma * sigma;
    let mut sum = 0.0f32;
    for i in -radius..=radius {
        let g = (-((i * i) as f32) / denom).exp();
        kernel.push(g);
        sum += g;
    }
    for k in &mut kernel {
        *k /= sum;
    }

    let mut tmp = vec![0.0f32; w * h];
    let wi = w as isize;
    let hi = h as isize;

    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut acc = 0.0f32;
            for (ki, &kv) in kernel.iter().enumerate() {
                let dx = ki as isize - radius;
                let sx = (x as isize + dx).clamp(0, wi - 1) as usize;
                acc += src[row + sx] * kv;
            }
            tmp[row + x] = acc;
        }
    }

    let mut out = vec![0.0f32; w * h];
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let mut acc = 0.0f32;
            for (ki, &kv) in kernel.iter().enumerate() {
                let dy = ki as isize - radius;
                let sy = (y as isize + dy).clamp(0, hi - 1) as usize;
                acc += tmp[sy * w + x] * kv;
            }
            out[row + x] = acc;
        }
    }
    out
}

/// Edge-preserving bilateral filter (fast 5x5 window matching OpenCV's d=5 default).
fn bilateral_filter_f32(
    src: &[f32],
    w: usize,
    h: usize,
    radius: isize,
    sigma_color: f32,
    sigma_space: f32,
) -> Vec<f32> {
    let sc2 = (2.0 * sigma_color * sigma_color).max(1e-3);
    let ss2 = (2.0 * sigma_space * sigma_space).max(1e-3);
    let wi = w as isize;
    let hi = h as isize;
    let mut out = vec![0.0f32; w * h];

    let side = (radius * 2 + 1) as usize;
    let mut spatial = vec![0.0f32; side * side];
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let idx = (dy + radius) as usize * side + (dx + radius) as usize;
            spatial[idx] = (-((dx * dx + dy * dy) as f32) / ss2).exp();
        }
    }

    for y in 0..h {
        for x in 0..w {
            let center = src[y * w + x];
            let mut num = 0.0f32;
            let mut den = 0.0f32;
            for dy in -radius..=radius {
                let sy = (y as isize + dy).clamp(0, hi - 1) as usize;
                let srow = sy * w;
                let krow = (dy + radius) as usize * side;
                for dx in -radius..=radius {
                    let sx = (x as isize + dx).clamp(0, wi - 1) as usize;
                    let val = src[srow + sx];
                    let diff = val - center;
                    let weight = spatial[krow + (dx + radius) as usize] * (-(diff * diff) / sc2).exp();
                    num += val * weight;
                    den += weight;
                }
            }
            out[y * w + x] = if den > 0.0 { num / den } else { center };
        }
    }
    out
}

/// Remove 8-connected black specks whose pixel area is `<= max_area`.
fn remove_small_components(binary: &mut [u8], w: usize, h: usize, max_area: usize) {
    // Invert so black foreground (0) becomes non-zero (255) for region labeling.
    let fg = image::GrayImage::from_fn(w as u32, h as u32, |x, y| {
        if binary[y as usize * w + x as usize] < 128 {
            image::Luma([255])
        } else {
            image::Luma([0])
        }
    });
    let labeled = connected_components(&fg, Connectivity::Eight, image::Luma([0]));
    let mut max_label = 0u32;
    for p in labeled.pixels() {
        max_label = max_label.max(p[0]);
    }
    if max_label == 0 {
        return;
    }
    let mut areas = vec![0usize; max_label as usize + 1];
    for p in labeled.pixels() {
        let l = p[0] as usize;
        if l > 0 {
            areas[l] += 1;
        }
    }
    for (i, p) in labeled.pixels().enumerate() {
        let l = p[0] as usize;
        if l > 0 && areas[l] <= max_area {
            binary[i] = 255;
        }
    }
}

/// Thicken black strokes via morphological erosion on white-background binary bitmap.
fn erode_ellipse(binary: &[u8], w: usize, h: usize, thickness: u8) -> Vec<u8> {
    if thickness <= 1 {
        return binary.to_vec();
    }
    let img = image::GrayImage::from_fn(w as u32, h as u32, |x, y| {
        image::Luma([binary[y as usize * w + x as usize]])
    });
    // Radius k=1 thickens 1px strokes nicely while keeping features legible.
    let k = u8::from(thickness - 1);
    let norm = if thickness == 2 { Norm::L1 } else { Norm::L2 };
    let eroded = imageproc::morphology::erode(&img, norm, k);
    eroded.into_raw()
}

/// Classic Atkinson error diffusion (6 neighbors * 1/8) for ultra-clean 1-bit pixel art.
fn atkinson_dither(gray: &[f32], w: usize, h: usize) -> Vec<u8> {
    let mut buf = gray.to_vec();
    let mut out = vec![255u8; w * h];
    let offsets: [(isize, isize); 6] = [(1, 0), (2, 0), (-1, 1), (0, 1), (1, 1), (0, 2)];

    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let old = buf[idx];
            let new = if old < 128.0 { 0.0 } else { 255.0 };
            out[idx] = new as u8;
            let err = (old - new) / 8.0;
            for &(dx, dy) in &offsets {
                let nx = x as isize + dx;
                let ny = y as isize + dy;
                if nx >= 0 && nx < w as isize && ny >= 0 && ny < h as isize {
                    let nidx = ny as usize * w + nx as usize;
                    buf[nidx] = (buf[nidx] + err).clamp(0.0, 255.0);
                }
            }
        }
    }
    out
}

const BAYER_4X4: [[u8; 4]; 4] = [
    [0, 8, 2, 10],
    [12, 4, 14, 6],
    [3, 11, 1, 9],
    [15, 7, 13, 5],
];

const BAYER_8X8: [[u8; 8]; 8] = [
    [0, 32, 8, 40, 2, 34, 10, 42],
    [48, 16, 56, 24, 50, 18, 58, 26],
    [12, 44, 4, 36, 14, 46, 6, 38],
    [60, 28, 52, 20, 62, 30, 54, 22],
    [3, 35, 11, 43, 1, 33, 9, 41],
    [51, 19, 59, 27, 49, 17, 57, 25],
    [15, 47, 7, 39, 13, 45, 5, 37],
    [63, 31, 55, 23, 61, 29, 53, 21],
];

/// Ordered Bayer halftone dithering (crisp comic screen-tone dot patterns).
fn bayer_halftone(gray: &[f32], w: usize, h: usize, size: HalftoneSize) -> Vec<u8> {
    let mut out = vec![255u8; w * h];
    match size {
        HalftoneSize::Matrix4 => {
            for y in 0..h {
                for x in 0..w {
                    let threshold = ((f32::from(BAYER_4X4[y & 3][x & 3]) + 0.5) / 16.0) * 255.0;
                    out[y * w + x] = if gray[y * w + x] < threshold { 0 } else { 255 };
                }
            }
        }
        HalftoneSize::Matrix8 => {
            for y in 0..h {
                for x in 0..w {
                    let threshold = ((f32::from(BAYER_8X8[y & 7][x & 7]) + 0.5) / 64.0) * 255.0;
                    out[y * w + x] = if gray[y * w + x] < threshold { 0 } else { 255 };
                }
            }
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
                let is_circle = ((x as i32 - 160).pow(2) + (y as i32 - 120).pow(2)) <= 65i32.pow(2);
                let is_ring = is_circle && ((x as i32 - 160).pow(2) + (y as i32 - 120).pow(2)) >= 52i32.pow(2);
                if x >= 340 && x < 610 && y >= 40 && y < 200 {
                    let g = (((x - 340) * 255) / 270) as u8;
                    rgba.put_pixel(x, y, image::Rgba([g, g, g, 255]));
                } else if is_ring {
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
            let mut opts = ProcessOptions {
                preset,
                ..Default::default()
            };
            let res = process_image(&src, tf, &opts).unwrap();
            assert_eq!(res.bitmap.len(), CANVAS_LEN);
            assert!(res.bitmap.iter().all(|&v| v == 0 || v == 255));

            let res2 = process_image(&src, tf, &opts).unwrap();
            assert_eq!(res.bitmap, res2.bitmap);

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
            let img = LoadedImage::from_rgb(RgbImage::from_pixel(1, 1, image::Rgb([shade, shade, shade]))).unwrap();
            let tf = CompositionTransform {
                offset_x: 0.0,
                offset_y: 0.0,
                scale: 320.0,
            };
            for preset in all_presets() {
                let opts = ProcessOptions {
                    preset,
                    ..Default::default()
                };
                let res = process_image(&img, tf, &opts).unwrap();
                assert_eq!(res.bitmap.len(), CANVAS_LEN);
                // Uniform pure black or pure white must stay uniform on every preset.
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
            let opts = ProcessOptions {
                preset,
                ..Default::default()
            };
            let res = process_image(&img, tf, &opts).unwrap();
            assert_eq!(res.bitmap.len(), CANVAS_LEN);
            let black = res.bitmap.iter().filter(|&&v| v == 0).count();
            assert!(
                black > 200 && black < CANVAS_LEN - 200,
                "preset {preset:?} produced degenerate black pixel count: {black}"
            );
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
                PixelEdit { x: 500, y: 500, value: 0 }, // ignored out-of-bounds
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
        let mut rgb = RgbImage::from_pixel(320, 120, image::Rgb([128, 128, 128]));
        rgb.put_pixel(10, 10, image::Rgb([120, 120, 120]));
        let img = LoadedImage::from_rgb(rgb).unwrap();
        let tf = fit_to_canvas(320, 120);

        let dark_opts = ProcessOptions {
            preset: Preset::Threshold,
            denoise: 0,
            threshold: 128,
            brightness: -40,
            ..Default::default()
        };
        let bright_opts = ProcessOptions {
            brightness: 40,
            ..dark_opts
        };
        let d = process_image(&img, tf, &dark_opts).unwrap();
        let b = process_image(&img, tf, &bright_opts).unwrap();
        assert!(d.bitmap.iter().all(|&v| v == 0));
        assert!(b.bitmap.iter().all(|&v| v == 255));
    }
}
