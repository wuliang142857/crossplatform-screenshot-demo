# macOS screenshot demo

This directory is a standalone Rust program. It does not import code from the
Linux or Windows directories.

## Requirements

- macOS 12 or later
- Rust toolchain
- Screen Recording permission for the built executable or the terminal that
  launches it

## Run

Capture one region. Coordinates are global Quartz coordinates in logical
points; on Retina displays the output PNG can contain more pixels than the
requested width and height.

```bash
cargo run --release -- shot \
  --x 100 --y 100 --width 1200 --height 700 \
  --output shot.png
```

Capture for 15 seconds while manually scrolling downward:

```bash
cargo run --release -- scroll \
  --x 100 --y 100 --width 1200 --height 700 \
  --seconds 15 --interval-ms 250 \
  --output scroll.png
```

If the captured area contains a 96-pixel sticky header, exclude it from overlap
matching:

```bash
cargo run --release -- scroll \
  --x 100 --y 100 --width 1200 --height 700 \
  --fixed-top 96 --output scroll.png
```

The program waits three seconds before the first scrolling frame. Keep this
terminal and its text outside the captured region, then scroll the target
application at a moderate speed.
