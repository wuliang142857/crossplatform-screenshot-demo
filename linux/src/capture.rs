use anyhow::{Context, Result, bail};
use image::{GenericImageView, RgbaImage};
use xcap::Monitor;
use xcb::{
    Connection,
    randr::GetMonitors,
    x::{Drawable, GetImage, ImageFormat, ImageOrder},
};

#[derive(Debug, Clone, Copy)]
pub struct Region {
    pub monitor: usize,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy)]
struct X11Monitor {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

pub fn print_monitors() -> Result<()> {
    if is_wayland() {
        let monitors = Monitor::all().context("failed to enumerate Wayland monitors")?;
        if monitors.is_empty() {
            bail!("no monitors were found");
        }
        for (index, monitor) in monitors.iter().enumerate() {
            println!(
                "{index}: {} at ({}, {}) {}x{} scale={:.2}",
                monitor.name().unwrap_or_else(|_| "Display".to_string()),
                monitor.x().unwrap_or(0),
                monitor.y().unwrap_or(0),
                monitor.width().unwrap_or(0),
                monitor.height().unwrap_or(0),
                monitor.scale_factor().unwrap_or(1.0)
            );
        }
        return Ok(());
    }

    for (index, monitor) in x11_monitors()?.iter().enumerate() {
        println!(
            "{index}: X11 monitor at ({}, {}) {}x{}",
            monitor.x, monitor.y, monitor.width, monitor.height
        );
    }
    Ok(())
}

pub fn capture_region(region: Region) -> Result<RgbaImage> {
    if is_wayland() {
        let monitor = selected_wayland_monitor(region.monitor)?;
        validate_region(
            monitor.width().context("failed to read monitor width")?,
            monitor.height().context("failed to read monitor height")?,
            region,
        )?;
        let full = monitor
            .capture_image()
            .context("failed to capture the Wayland monitor")?;
        return crop_wayland_image(full, region);
    }

    let monitor = selected_x11_monitor(region.monitor)?;
    validate_region(monitor.width, monitor.height, region)?;
    capture_x11_absolute(
        monitor.x + i32::try_from(region.x).context("region x is too large")?,
        monitor.y + i32::try_from(region.y).context("region y is too large")?,
        region.width,
        region.height,
    )
}

pub enum ScrollSource {
    X11 {
        absolute_x: i32,
        absolute_y: i32,
        width: u32,
        height: u32,
    },
    Wayland {
        monitor: Monitor,
        region: Region,
    },
}

impl ScrollSource {
    pub fn new(region: Region) -> Result<Self> {
        if is_wayland() {
            let monitor = selected_wayland_monitor(region.monitor)?;
            validate_region(
                monitor.width().context("failed to read monitor width")?,
                monitor.height().context("failed to read monitor height")?,
                region,
            )?;
            return Ok(Self::Wayland { monitor, region });
        }

        let monitor = selected_x11_monitor(region.monitor)?;
        validate_region(monitor.width, monitor.height, region)?;
        Ok(Self::X11 {
            absolute_x: monitor.x + i32::try_from(region.x).context("region x is too large")?,
            absolute_y: monitor.y + i32::try_from(region.y).context("region y is too large")?,
            width: region.width,
            height: region.height,
        })
    }

    pub fn capture(&mut self) -> Result<RgbaImage> {
        match self {
            Self::X11 {
                absolute_x,
                absolute_y,
                width,
                height,
            } => capture_x11_absolute(*absolute_x, *absolute_y, *width, *height),
            Self::Wayland { monitor, region } => crop_wayland_image(
                monitor
                    .capture_image()
                    .context("failed to capture the Wayland monitor")?,
                *region,
            ),
        }
    }
}

fn validate_region(monitor_width: u32, monitor_height: u32, region: Region) -> Result<()> {
    if region.width == 0 || region.height == 0 {
        bail!("capture width and height must be positive");
    }
    let right = region
        .x
        .checked_add(region.width)
        .context("capture x range overflowed")?;
    let bottom = region
        .y
        .checked_add(region.height)
        .context("capture y range overflowed")?;
    if right > monitor_width || bottom > monitor_height {
        bail!(
            "region ({}, {}, {}, {}) is outside monitor {}x{}",
            region.x,
            region.y,
            region.width,
            region.height,
            monitor_width,
            monitor_height
        );
    }
    Ok(())
}

fn x11_monitors() -> Result<Vec<X11Monitor>> {
    let (connection, screen_index) =
        Connection::connect(None).context("failed to connect to the X server")?;
    let screen = connection
        .get_setup()
        .roots()
        .nth(screen_index as usize)
        .context("X screen index does not exist")?;
    let cookie = connection.send_request(&GetMonitors {
        window: screen.root(),
        get_active: true,
    });
    let reply = connection
        .wait_for_reply(cookie)
        .context("RandR GetMonitors failed")?;
    let monitors = reply
        .monitors()
        .map(|monitor| X11Monitor {
            x: i32::from(monitor.x()),
            y: i32::from(monitor.y()),
            width: u32::from(monitor.width()),
            height: u32::from(monitor.height()),
        })
        .collect::<Vec<_>>();

    if monitors.is_empty() {
        return Ok(vec![X11Monitor {
            x: 0,
            y: 0,
            width: u32::from(screen.width_in_pixels()),
            height: u32::from(screen.height_in_pixels()),
        }]);
    }
    Ok(monitors)
}

fn selected_x11_monitor(index: usize) -> Result<X11Monitor> {
    x11_monitors()?
        .into_iter()
        .nth(index)
        .with_context(|| format!("monitor index {index} does not exist"))
}

fn capture_x11_absolute(x: i32, y: i32, width: u32, height: u32) -> Result<RgbaImage> {
    let x = i16::try_from(x).context("X11 x coordinate is outside i16 range")?;
    let y = i16::try_from(y).context("X11 y coordinate is outside i16 range")?;
    let width_u16 = u16::try_from(width).context("X11 width is outside u16 range")?;
    let height_u16 = u16::try_from(height).context("X11 height is outside u16 range")?;
    let (connection, screen_index) =
        Connection::connect(None).context("failed to connect to the X server")?;
    let setup = connection.get_setup();
    let screen = setup
        .roots()
        .nth(screen_index as usize)
        .context("X screen index does not exist")?;
    let cookie = connection.send_request(&GetImage {
        format: ImageFormat::ZPixmap,
        drawable: Drawable::Window(screen.root()),
        x,
        y,
        width: width_u16,
        height: height_u16,
        plane_mask: u32::MAX,
    });
    let reply = connection
        .wait_for_reply(cookie)
        .context("XCB GetImage failed")?;
    let bytes = reply.data();
    let depth = reply.depth();
    let pixmap = setup
        .pixmap_formats()
        .iter()
        .find(|format| format.depth() == depth)
        .with_context(|| format!("no X11 pixmap format for depth {depth}"))?;
    let bits_per_pixel = u32::from(pixmap.bits_per_pixel());
    let bytes_per_pixel = usize::try_from(bits_per_pixel / 8).unwrap_or(0);
    if !matches!(bits_per_pixel, 16 | 24 | 32) || bytes_per_pixel == 0 {
        bail!("unsupported X11 pixel depth: {depth}/{bits_per_pixel}");
    }
    let row_stride = bytes.len() / usize::try_from(height).unwrap_or(1).max(1);
    let minimum_stride = usize::try_from(width)
        .ok()
        .and_then(|value| value.checked_mul(bytes_per_pixel))
        .context("X11 row is too large")?;
    if row_stride < minimum_stride {
        bail!("X11 image row is truncated");
    }

    let lsb_first = setup.bitmap_format_bit_order() == ImageOrder::LsbFirst;
    let mut rgba = Vec::with_capacity(
        usize::try_from(width)
            .ok()
            .and_then(|value| {
                usize::try_from(height)
                    .ok()
                    .and_then(|height| value.checked_mul(height))
            })
            .and_then(|pixels| pixels.checked_mul(4))
            .context("X11 capture is too large")?,
    );

    for row in 0..usize::try_from(height).unwrap_or(0) {
        for column in 0..usize::try_from(width).unwrap_or(0) {
            let offset = row * row_stride + column * bytes_per_pixel;
            let (red, green, blue) = match bits_per_pixel {
                16 => {
                    let value = if lsb_first {
                        u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
                    } else {
                        u16::from_be_bytes([bytes[offset], bytes[offset + 1]])
                    };
                    (
                        (((value >> 11) & 0x1f) * 255 / 31) as u8,
                        (((value >> 5) & 0x3f) * 255 / 63) as u8,
                        ((value & 0x1f) * 255 / 31) as u8,
                    )
                }
                24 | 32 if lsb_first => (bytes[offset + 2], bytes[offset + 1], bytes[offset]),
                24 | 32 => (bytes[offset], bytes[offset + 1], bytes[offset + 2]),
                _ => unreachable!(),
            };
            rgba.extend_from_slice(&[red, green, blue, 255]);
        }
    }

    RgbaImage::from_raw(width, height, rgba)
        .context("failed to construct RGBA image from X11 pixels")
}

fn selected_wayland_monitor(index: usize) -> Result<Monitor> {
    let monitors = Monitor::all().context("failed to enumerate Wayland monitors")?;
    monitors
        .into_iter()
        .nth(index)
        .with_context(|| format!("monitor index {index} does not exist"))
}

fn crop_wayland_image(full: RgbaImage, region: Region) -> Result<RgbaImage> {
    let right = region
        .x
        .checked_add(region.width)
        .context("capture x range overflowed")?;
    let bottom = region
        .y
        .checked_add(region.height)
        .context("capture y range overflowed")?;
    if right > full.width() || bottom > full.height() {
        bail!(
            "region ({}, {}, {}, {}) is outside the selected PipeWire stream {}x{}",
            region.x,
            region.y,
            region.width,
            region.height,
            full.width(),
            full.height()
        );
    }

    Ok(full
        .view(region.x, region.y, region.width, region.height)
        .to_image())
}

fn is_wayland() -> bool {
    std::env::var("XDG_SESSION_TYPE")
        .map(|value| value.eq_ignore_ascii_case("wayland"))
        .unwrap_or(false)
}
