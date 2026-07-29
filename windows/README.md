# Windows screenshot demo

This directory is a standalone Rust program. It does not import code from the
macOS or Linux directories.

## Requirements

- Windows 10 or later
- Rust MSVC or GNU toolchain

## Run

Coordinates are physical pixels in the Windows virtual desktop. Negative `x`
or `y` values are valid when another monitor is placed left of or above the
primary monitor.

Capture one region:

```powershell
cargo run --release -- shot `
  --x 100 --y 100 --width 1200 --height 700 `
  --output shot.png
```

Capture for 15 seconds while manually scrolling downward:

```powershell
cargo run --release -- scroll `
  --x 100 --y 100 --width 1200 --height 700 `
  --seconds 15 --interval-ms 120 `
  --output scroll.png
```

For a 72-pixel sticky header:

```powershell
cargo run --release -- scroll `
  --x 100 --y 100 --width 1200 --height 700 `
  --fixed-top 72 --output scroll.png
```

The program waits three seconds before the first scrolling frame. Keep the
PowerShell window outside the captured region and scroll the target at a
moderate speed.
