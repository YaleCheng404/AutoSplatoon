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
    #[error("Invalid composition transform: offset and scale must be finite")]
    InvalidTransform,
    #[error("Expected {expected} bytes for 320x120 bitmap, got {actual}")]
    InvalidBitmapLength { expected: usize, actual: usize },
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

/// Pre-validated 1px canvas edit guaranteeing `idx < CANVAS_LEN` and `value ∈ {0, 255}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidatedPixelEdit {
    idx: usize,
    value: u8,
}

impl ValidatedPixelEdit {
    pub const fn idx(self) -> usize {
        self.idx
    }

    pub const fn value(self) -> u8 {
        self.value
    }
}

/// Validate and normalize raw pixel edits once at outer entry.
pub fn normalize_pixel_edits(edits: &[PixelEdit]) -> Vec<ValidatedPixelEdit> {
    edits
        .iter()
        .filter_map(|edit| {
            let (x, y) = (usize::from(edit.x), usize::from(edit.y));
            if x < CANVAS_WIDTH && y < CANVAS_HEIGHT {
                Some(ValidatedPixelEdit {
                    idx: y * CANVAS_WIDTH + x,
                    value: if edit.value < 128 { 0 } else { 255 },
                })
            } else {
                None
            }
        })
        .collect()
}

#[derive(Debug, Clone, Copy)]
struct NormalizedTransform {
    offset_x: f32,
    offset_y: f32,
    scale: f32,
}

impl NormalizedTransform {
    fn try_from_raw(tf: CompositionTransform) -> Result<Self, ImageError> {
        if !tf.offset_x.is_finite() || !tf.offset_y.is_finite() || !tf.scale.is_finite() {
            return Err(ImageError::InvalidTransform);
        }
        Ok(Self {
            offset_x: (tf.offset_x * RENDER_SCALE as f64) as f32,
            offset_y: (tf.offset_y * RENDER_SCALE as f64) as f32,
            scale: (tf.scale.clamp(0.001, 1000.0) * RENDER_SCALE as f64) as f32,
        })
    }
}

#[derive(Debug, Clone, Copy)]
struct NormalizedOptions {
    preset: Preset,
    detail: u8,
    denoise: u8,
    thickness: u8,
    threshold: u8,
    halftone_size: HalftoneSize,
    brightness: i32,
    contrast: f32,
    sharpen: f32,
    invert: bool,
}

impl NormalizedOptions {
    fn from_raw(opts: &ProcessOptions) -> Self {
        Self {
            preset: opts.preset,
            detail: opts.detail.min(100),
            denoise: opts.denoise.min(3),
            thickness: opts.thickness.clamp(1, 3),
            threshold: opts.threshold,
            halftone_size: opts.halftone_size,
            brightness: i32::from(opts.brightness.clamp(-100, 100)),
            contrast: f32::from(opts.contrast.clamp(-100, 100)),
            sharpen: f32::from(opts.sharpen.min(100)) / 100.0 * 1.6,
            invert: opts.invert,
        }
    }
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
    let (w, h) = rgba.dimensions();
    let mut rgb = vec![0u8; w as usize * h as usize * 3];
    for (src, dst) in rgba
        .as_raw()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(rgb.as_chunks_mut::<3>().0.iter_mut())
    {
        let alpha = f32::from(src[3]) / 255.0;
        let inv = 1.0 - alpha;
        dst[0] = (f32::from(src[0]) * alpha + 255.0 * inv).round() as u8;
        dst[1] = (f32::from(src[1]) * alpha + 255.0 * inv).round() as u8;
        dst[2] = (f32::from(src[2]) * alpha + 255.0 * inv).round() as u8;
    }
    RgbImage::from_raw(w, h, rgb).expect("buffer matches dimensions")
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

/// Encode a validated fixed-size 320x120 grayscale bitmap into a PNG byte vector.
pub fn encode_png_canvas(bitmap: &[u8; CANVAS_LEN]) -> Result<Vec<u8>, ImageError> {
    let mut buf = Vec::new();
    PngEncoder::new(&mut buf)
        .write_image(bitmap, CANVAS_WIDTH as u32, CANVAS_HEIGHT as u32, ColorType::L8.into())
        .map_err(|e| ImageError::Encode(e.to_string()))?;
    Ok(buf)
}

/// Encode a 320x120 grayscale slice (0/255) into a standard PNG byte vector.
pub fn encode_png(bitmap: &[u8]) -> Result<Vec<u8>, ImageError> {
    let fixed: &[u8; CANVAS_LEN] = bitmap.try_into().map_err(|_| {
        ImageError::InvalidBitmapLength {
            expected: CANVAS_LEN,
            actual: bitmap.len(),
        }
    })?;
    encode_png_canvas(fixed)
}

fn composite_onto_canvas(src: &RgbImage, tf: NormalizedTransform) -> RgbImage {
    let mut canvas = RgbImage::from_pixel(COMP_WIDTH, COMP_HEIGHT, Rgb([255, 255, 255]));
    let cw = COMP_WIDTH as f32;
    let ch = COMP_HEIGHT as f32;
    let x0 = tf.offset_x.floor().clamp(0.0, cw) as usize;
    let y0 = tf.offset_y.floor().clamp(0.0, ch) as usize;
    let x1 = (tf.offset_x + src.width() as f32 * tf.scale)
        .ceil()
        .clamp(0.0, cw) as usize;
    let y1 = (tf.offset_y + src.height() as f32 * tf.scale)
        .ceil()
        .clamp(0.0, ch) as usize;

    if x0 >= x1 || y0 >= y1 {
        return canvas;
    }

    let projection = Projection::translate(tf.offset_x, tf.offset_y)
        * Projection::scale(tf.scale, tf.scale);
    warp_into(src, projection, Interpolation::Bilinear, Border::Replicate, &mut canvas);

    let comp_w = COMP_WIDTH as usize;
    let stride = comp_w * 3;
    let raw = canvas.as_mut();
    raw[..y0 * stride].fill(255);
    raw[y1 * stride..].fill(255);
    if x0 > 0 || x1 < comp_w {
        let left_end = x0 * 3;
        let right_start = x1 * 3;
        for row in raw[y0 * stride..y1 * stride].chunks_exact_mut(stride) {
            row[..left_end].fill(255);
            row[right_start..].fill(255);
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
    let raw_bin = binary.as_raw();
    let fg_raw: Vec<u8> = raw_bin
        .iter()
        .map(|&v| if v < 128 { 255 } else { 0 })
        .collect();
    let fg = GrayImage::from_raw(binary.width(), binary.height(), fg_raw)
        .expect("foreground buffer matches binary dimensions");
    let labeled = connected_components(&fg, Connectivity::Eight, Luma([0]));
    let raw_lbl = labeled.as_raw();
    let max_label = raw_lbl.iter().copied().max().unwrap_or(0);
    if max_label == 0 {
        return;
    }
    let mut areas = vec![0usize; max_label as usize + 1];
    for &lbl in raw_lbl {
        areas[lbl as usize] += 1;
    }
    // Keep background label 0 untouched without a per-pixel `lbl > 0` branch.
    areas[0] = usize::MAX;
    for (dst, &lbl) in binary.as_mut().iter_mut().zip(raw_lbl) {
        if areas[lbl as usize] <= max_area {
            *dst = 255;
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
    const PAD_LEFT: usize = 1;
    const PAD_RIGHT: usize = 2;
    const PAD_BOTTOM: usize = 2;
    const STRIDE: usize = CANVAS_WIDTH + PAD_LEFT + PAD_RIGHT;
    const ROWS: usize = CANVAS_HEIGHT + PAD_BOTTOM;

    let mut buf = vec![0.0f32; STRIDE * ROWS];
    for (y, row) in gray.as_raw().as_chunks::<CANVAS_WIDTH>().0.iter().enumerate() {
        let dst = &mut buf[y * STRIDE + PAD_LEFT..y * STRIDE + PAD_LEFT + CANVAS_WIDTH];
        for (d, &v) in dst.iter_mut().zip(row) {
            *d = f32::from(v);
        }
    }

    let mut out = vec![255u8; CANVAS_LEN];
    for (y, out_row) in out.as_chunks_mut::<CANVAS_WIDTH>().0.iter_mut().enumerate() {
        let (r0, rest) = buf[y * STRIDE..].split_at_mut(STRIDE);
        let (r1, rest2) = rest.split_at_mut(STRIDE);
        let r2 = &mut rest2[..STRIDE];

        for (x, dst) in out_row.iter_mut().enumerate() {
            let cx = x + PAD_LEFT;
            let old = r0[cx];
            let new = if old < 128.0 { 0.0 } else { 255.0 };
            *dst = new as u8;
            let err = (old - new) * 0.125;
            r0[cx + 1] = (r0[cx + 1] + err).clamp(0.0, 255.0);
            r0[cx + 2] = (r0[cx + 2] + err).clamp(0.0, 255.0);
            r1[cx - 1] = (r1[cx - 1] + err).clamp(0.0, 255.0);
            r1[cx] = (r1[cx] + err).clamp(0.0, 255.0);
            r1[cx + 1] = (r1[cx + 1] + err).clamp(0.0, 255.0);
            r2[cx] = (r2[cx] + err).clamp(0.0, 255.0);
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

const fn build_bayer_cutoffs<const K: usize>(matrix: [u8; K], denom: u32) -> [u8; K] {
    let mut out = [0u8; K];
    let mut i = 0;
    while i < K {
        let num = (2 * matrix[i] as u32 + 1) * 255;
        let threshold_floor = num / (2 * denom);
        out[i] = (threshold_floor + 1) as u8;
        i += 1;
    }
    out
}

const BAYER_4X4_CUTOFF: [u8; 16] = build_bayer_cutoffs(BAYER_4X4, 16);
const BAYER_8X8_CUTOFF: [u8; 64] = build_bayer_cutoffs(BAYER_8X8, 64);

fn bayer_halftone(gray: &GrayImage, size: HalftoneSize) -> Vec<u8> {
    let mut out = vec![255u8; CANVAS_LEN];
    let raw = gray.as_raw();
    match size {
        HalftoneSize::Matrix4 => {
            for (y, (src_row, dst_row)) in raw
                .as_chunks::<CANVAS_WIDTH>()
                .0
                .iter()
                .zip(out.as_chunks_mut::<CANVAS_WIDTH>().0.iter_mut())
                .enumerate()
            {
                let row_off = (y & 3) * 4;
                let lut = &BAYER_4X4_CUTOFF[row_off..row_off + 4];
                for (src_blk, dst_blk) in src_row
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(dst_row.as_chunks_mut::<4>().0.iter_mut())
                {
                    for i in 0..4 {
                        dst_blk[i] = if src_blk[i] < lut[i] { 0 } else { 255 };
                    }
                }
            }
        }
        HalftoneSize::Matrix8 => {
            for (y, (src_row, dst_row)) in raw
                .as_chunks::<CANVAS_WIDTH>()
                .0
                .iter()
                .zip(out.as_chunks_mut::<CANVAS_WIDTH>().0.iter_mut())
                .enumerate()
            {
                let row_off = (y & 7) * 8;
                let lut = &BAYER_8X8_CUTOFF[row_off..row_off + 8];
                for (src_blk, dst_blk) in src_row
                    .as_chunks::<8>()
                    .0
                    .iter()
                    .zip(dst_row.as_chunks_mut::<8>().0.iter_mut())
                {
                    for i in 0..8 {
                        dst_blk[i] = if src_blk[i] < lut[i] { 0 } else { 255 };
                    }
                }
            }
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
    if source.rgb.width() == 0 || source.rgb.height() == 0 {
        return Err(ImageError::EmptyImage);
    }
    let tf = NormalizedTransform::try_from_raw(transform)?;
    let opts = NormalizedOptions::from_raw(options);

    let composited = composite_onto_canvas(&source.rgb, tf);
    let downsampled = imageops::resize(
        &composited,
        CANVAS_WIDTH as u32,
        CANVAS_HEIGHT as u32,
        FilterType::Triangle,
    );
    let mut gray = DynamicImage::ImageRgb8(downsampled).to_luma8();

    if opts.brightness != 0 {
        colorops::brighten_in_place(&mut gray, opts.brightness);
    }
    if opts.contrast != 0.0 {
        colorops::contrast_in_place(&mut gray, opts.contrast);
    }
    if opts.sharpen > 0.0 {
        let blurred = gaussian_blur_f32(&gray, 1.0);
        for (p, &b) in gray.as_mut().iter_mut().zip(blurred.as_raw()) {
            let v = f32::from(*p);
            *p = (v + opts.sharpen * (v - f32::from(b))).round() as u8;
        }
    }

    let otsu_threshold = otsu_level(&gray);

    let mut bitmap = match opts.preset {
        Preset::LineArt => {
            let work = denoise_gray(&gray, opts.denoise, 15.0);
            let local_mean = gaussian_blur_f32(&work, 2.6);
            let c_offset = 2.0 + f32::from(100 - opts.detail) / 10.0;
            let raw_out: Vec<u8> = work
                .as_raw()
                .iter()
                .zip(local_mean.as_raw())
                .map(|(&w, &m)| {
                    let v = f32::from(w);
                    if v < 32.0 || v < f32::from(m) - c_offset { 0 } else { 255 }
                })
                .collect();
            let mut out = GrayImage::from_raw(CANVAS_WIDTH as u32, CANVAS_HEIGHT as u32, raw_out)
                .expect("line art buffer matches canvas");
            if opts.denoise > 0 {
                remove_small_components(&mut out, usize::from(opts.denoise));
            }
            thicken(out, opts.thickness).into_raw()
        }
        Preset::InkXDog => {
            let work = denoise_gray(&gray, opts.denoise, 14.0);
            let sigma = 0.65 + f32::from(100 - opts.detail) / 100.0 * 0.95;
            let g1 = gaussian_blur_f32(&work, sigma);
            let g2 = gaussian_blur_f32(&work, sigma * 1.6);
            let p = 18.0 + f32::from(opts.detail) * 0.14;
            let phi = 0.018;
            let eps = (f32::from(opts.threshold) / 255.0) * 0.92;
            let raw_out: Vec<u8> = work
                .as_raw()
                .iter()
                .zip(g1.as_raw().iter().zip(g2.as_raw()))
                .map(|(&w_px, (&g1_px, &g2_px))| {
                    let w = f32::from(w_px);
                    let d = ((1.0 + p) * f32::from(g1_px) - p * f32::from(g2_px)) / 255.0;
                    let resp = if d >= eps { 1.0 } else { 1.0 + (phi * (d - eps)).tanh() };
                    if w < 28.0 || resp < 0.985 { 0 } else { 255 }
                })
                .collect();
            let mut out = GrayImage::from_raw(CANVAS_WIDTH as u32, CANVAS_HEIGHT as u32, raw_out)
                .expect("xdog buffer matches canvas");
            if opts.denoise > 0 {
                remove_small_components(&mut out, usize::from(opts.denoise));
            }
            thicken(out, opts.thickness).into_raw()
        }
        Preset::Threshold => {
            let work = denoise_gray(&gray, opts.denoise, 15.0);
            let t = opts.threshold;
            let raw_out: Vec<u8> = work
                .as_raw()
                .iter()
                .map(|&v| if v <= t { 0 } else { 255 })
                .collect();
            if opts.thickness <= 1 {
                raw_out
            } else {
                let out = GrayImage::from_raw(CANVAS_WIDTH as u32, CANVAS_HEIGHT as u32, raw_out)
                    .expect("threshold buffer matches canvas");
                thicken(out, opts.thickness).into_raw()
            }
        }
        Preset::Atkinson => atkinson_dither(&gray),
        Preset::Halftone => bayer_halftone(&gray, opts.halftone_size),
    };

    if opts.invert {
        for px in &mut bitmap {
            *px = 255 - *px;
        }
    }

    Ok(ProcessedResult {
        bitmap,
        otsu_threshold,
    })
}

/// Apply pre-validated edits to a fixed-size 320x120 bitmap with zero bounds or value branches.
pub fn apply_validated_edits(
    base: &[u8; CANVAS_LEN],
    edits: &[ValidatedPixelEdit],
) -> Box<[u8; CANVAS_LEN]> {
    let mut out = Box::new(*base);
    for &edit in edits {
        out[edit.idx] = edit.value;
    }
    out
}

/// Apply sparse 1px manual touch-up edits on top of a processed 320x120 bitmap.
pub fn apply_pixel_edits(base: &[u8], edits: &[PixelEdit]) -> Vec<u8> {
    if let Ok(fixed) = <&[u8; CANVAS_LEN]>::try_from(base) {
        let normalized = normalize_pixel_edits(edits);
        return apply_validated_edits(fixed, &normalized).to_vec();
    }
    let mut out = base.to_vec();
    for edit in normalize_pixel_edits(edits) {
        if edit.idx < out.len() {
            out[edit.idx] = edit.value;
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

    #[test]
    fn bayer_cutoff_tables_match_float_formula_exhaustively() {
        for (idx, &m) in BAYER_4X4.iter().enumerate() {
            let t = ((f32::from(m) + 0.5) / 16.0) * 255.0;
            for p in 0u8..=255 {
                let expected = if f32::from(p) < t { 0 } else { 255 };
                let actual = if p < BAYER_4X4_CUTOFF[idx] { 0 } else { 255 };
                assert_eq!(actual, expected, "4x4 idx={idx} p={p} t={t}");
            }
        }
        for (idx, &m) in BAYER_8X8.iter().enumerate() {
            let t = ((f32::from(m) + 0.5) / 64.0) * 255.0;
            for p in 0u8..=255 {
                let expected = if f32::from(p) < t { 0 } else { 255 };
                let actual = if p < BAYER_8X8_CUTOFF[idx] { 0 } else { 255 };
                assert_eq!(actual, expected, "8x8 idx={idx} p={p} t={t}");
            }
        }
    }

    #[test]
    fn process_image_rejects_non_finite_transform() {
        let img = LoadedImage::from_rgb(RgbImage::from_pixel(10, 10, Rgb([128, 128, 128]))).unwrap();
        let bad_transforms = [
            CompositionTransform { offset_x: f64::NAN, offset_y: 0.0, scale: 1.0 },
            CompositionTransform { offset_x: 0.0, offset_y: f64::INFINITY, scale: 1.0 },
            CompositionTransform { offset_x: 0.0, offset_y: 0.0, scale: f64::NEG_INFINITY },
        ];
        for tf in bad_transforms {
            assert!(matches!(
                process_image(&img, tf, &ProcessOptions::default()),
                Err(ImageError::InvalidTransform)
            ));
        }
    }

    #[test]
    fn normalize_pixel_edits_filters_oob_and_normalizes_values() {
        let edits = [
            PixelEdit { x: 0, y: 0, value: 10 },
            PixelEdit { x: 319, y: 119, value: 200 },
            PixelEdit { x: 320, y: 0, value: 0 },
            PixelEdit { x: 0, y: 120, value: 255 },
        ];
        let normalized = normalize_pixel_edits(&edits);
        assert_eq!(normalized.len(), 2);
        assert_eq!(normalized[0].idx(), 0);
        assert_eq!(normalized[0].value(), 0);
        assert_eq!(normalized[1].idx(), CANVAS_LEN - 1);
        assert_eq!(normalized[1].value(), 255);
    }
}
