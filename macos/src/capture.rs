#![allow(deprecated)]

use anyhow::{Context, Result, bail};
use image::RgbaImage;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGDataProvider, CGImage, CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess,
    CGWindowImageOption, CGWindowListCreateImage, CGWindowListOption,
};

pub fn ensure_screen_capture_permission() -> Result<()> {
    if CGPreflightScreenCaptureAccess() {
        return Ok(());
    }

    let _ = CGRequestScreenCaptureAccess();
    bail!(
        "screen recording permission is required; enable this binary in \
         System Settings > Privacy & Security > Screen & System Audio Recording, then run it again"
    )
}

pub fn capture_region(x: i32, y: i32, width: u32, height: u32) -> Result<RgbaImage> {
    if width == 0 || height == 0 {
        bail!("capture width and height must be positive");
    }

    let rect = CGRect {
        origin: CGPoint {
            x: f64::from(x),
            y: f64::from(y),
        },
        size: CGSize {
            width: f64::from(width),
            height: f64::from(height),
        },
    };
    let cg_image = CGWindowListCreateImage(
        rect,
        CGWindowListOption::OptionOnScreenOnly,
        0,
        CGWindowImageOption::BestResolution,
    )
    .context("CoreGraphics returned no image for the requested region")?;

    let pixel_width = CGImage::width(Some(&cg_image));
    let pixel_height = CGImage::height(Some(&cg_image));
    let bytes_per_row = CGImage::bytes_per_row(Some(&cg_image));
    let provider =
        CGImage::data_provider(Some(&cg_image)).context("captured CGImage has no data provider")?;
    let data = CGDataProvider::data(Some(provider.as_ref()))
        .context("captured CGImage data provider has no bytes")?;
    let source = data.to_vec();

    let required_row_bytes = pixel_width
        .checked_mul(4)
        .context("captured image row is too large")?;
    if bytes_per_row < required_row_bytes {
        bail!("unexpected CoreGraphics row stride: {bytes_per_row} < {required_row_bytes}");
    }
    if source.len() < bytes_per_row.saturating_mul(pixel_height) {
        bail!("CoreGraphics returned a truncated pixel buffer");
    }

    let mut rgba = Vec::with_capacity(required_row_bytes.saturating_mul(pixel_height));
    for row in source.chunks_exact(bytes_per_row).take(pixel_height) {
        rgba.extend_from_slice(&row[..required_row_bytes]);
    }
    for pixel in rgba.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }

    RgbaImage::from_raw(pixel_width as u32, pixel_height as u32, rgba)
        .context("failed to construct RGBA image from CoreGraphics pixels")
}
