use anyhow::{Context, Result, bail};
use image::RgbaImage;
use scopeguard::guard;
use std::{ffi::c_void, mem, ptr};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HGDIOBJ, ReleaseDC, SRCCOPY, SelectObject,
};

pub fn capture_region(x: i32, y: i32, width: u32, height: u32) -> Result<RgbaImage> {
    if width == 0 || height == 0 {
        bail!("capture width and height must be positive");
    }

    let width_i32 = i32::try_from(width).context("capture width is too large")?;
    let height_i32 = i32::try_from(height).context("capture height is too large")?;
    let rgba_len = usize::try_from(width)
        .ok()
        .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
        .and_then(|pixels| pixels.checked_mul(4))
        .context("capture region is too large")?;

    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            bail!("GetDC failed");
        }
        let screen_dc = guard(screen_dc, |dc| {
            let _ = ReleaseDC(None, dc);
        });

        let memory_dc = CreateCompatibleDC(Some(*screen_dc));
        if memory_dc.is_invalid() {
            bail!("CreateCompatibleDC failed");
        }
        let memory_dc = guard(memory_dc, |dc| {
            let _ = DeleteDC(dc);
        });

        let bitmap_info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width_i32,
                // A negative height creates a top-down DIB.
                biHeight: -height_i32,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                biSizeImage: u32::try_from(rgba_len).unwrap_or(u32::MAX),
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = ptr::null_mut();
        let bitmap = CreateDIBSection(
            Some(*screen_dc),
            &bitmap_info,
            DIB_RGB_COLORS,
            &mut bits,
            None,
            0,
        )
        .context("CreateDIBSection failed")?;
        let bitmap = guard(bitmap, |handle| {
            let _ = DeleteObject(HGDIOBJ::from(handle));
        });
        if bits.is_null() {
            bail!("CreateDIBSection returned no pixel memory");
        }

        let previous = SelectObject(*memory_dc, HGDIOBJ::from(*bitmap));
        if previous.is_invalid() {
            bail!("SelectObject failed");
        }
        let previous = guard(previous, |object| {
            let _ = SelectObject(*memory_dc, object);
        });

        if BitBlt(
            *memory_dc,
            0,
            0,
            width_i32,
            height_i32,
            Some(*screen_dc),
            x,
            y,
            SRCCOPY | CAPTUREBLT,
        )
        .is_err()
        {
            BitBlt(
                *memory_dc,
                0,
                0,
                width_i32,
                height_i32,
                Some(*screen_dc),
                x,
                y,
                SRCCOPY,
            )
            .context("BitBlt failed with and without CAPTUREBLT")?;
        }

        let bgra = std::slice::from_raw_parts(bits.cast::<u8>(), rgba_len);
        let mut rgba = Vec::with_capacity(rgba_len);
        for pixel in bgra.chunks_exact(4) {
            rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
        }

        drop(previous);
        RgbaImage::from_raw(width, height, rgba)
            .context("failed to construct RGBA image from GDI pixels")
    }
}
