# Linux screenshot demo

This directory is a standalone Rust program. It does not import code from the
macOS or Windows directories.

The program uses direct monitor-region capture on X11. On GNOME Wayland it
uses the desktop screenshot service and falls back to the standard screenshot
portal. Scrolling capture simply repeats the same region capture, so the core
stitching algorithm stays identical on Ubuntu 22.04.

## Requirements

Ubuntu/Debian build dependencies:

```bash
sudo apt-get install \
  build-essential pkg-config libxcb1-dev
```

The D-Bus client is built from vendored source, so Ubuntu 22.04 does not need
`libdbus-1-dev`. A one-shot Wayland capture can use the standard screenshot
portal. Repeated scrolling capture expects GNOME Shell's screenshot service;
a portal that asks for permission on every frame is intentionally unsuitable
for scrolling.

## Run

List monitor indexes:

```bash
cargo run --release -- list
```

Coordinates are pixels relative to the selected monitor.

Capture one region:

```bash
cargo run --release -- shot \
  --monitor 0 --x 100 --y 100 --width 1200 --height 700 \
  --output shot.png
```

Capture for 15 seconds while manually scrolling downward:

```bash
cargo run --release -- scroll \
  --monitor 0 --x 100 --y 100 --width 1200 --height 700 \
  --seconds 15 --interval-ms 600 \
  --output scroll.png
```

For a 64-pixel sticky header:

```bash
cargo run --release -- scroll \
  --monitor 0 --x 100 --y 100 --width 1200 --height 700 \
  --fixed-top 64 --output scroll.png
```

If a Wayland permission dialog appears when the first frame is requested,
approve it and then start scrolling. Keep this terminal outside the captured
region and scroll at a moderate speed.
