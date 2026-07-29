mod capture;
mod stitch;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Parser)]
#[command(about = "Minimal macOS region and scrolling screenshot demo")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Capture one rectangular screen region.
    Shot {
        #[arg(long)]
        x: i32,
        #[arg(long)]
        y: i32,
        #[arg(long)]
        width: u32,
        #[arg(long)]
        height: u32,
        #[arg(short, long, default_value = "shot.png")]
        output: PathBuf,
    },
    /// Capture a region repeatedly while the user scrolls downward.
    Scroll {
        #[arg(long)]
        x: i32,
        #[arg(long)]
        y: i32,
        #[arg(long)]
        width: u32,
        #[arg(long)]
        height: u32,
        #[arg(long, default_value_t = 15)]
        seconds: u64,
        #[arg(long, default_value_t = 250)]
        interval_ms: u64,
        /// Sticky header height in captured image pixels.
        #[arg(long, default_value_t = 0)]
        fixed_top: u32,
        #[arg(short, long, default_value = "scroll.png")]
        output: PathBuf,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    capture::ensure_screen_capture_permission()?;

    match cli.command {
        Command::Shot {
            x,
            y,
            width,
            height,
            output,
        } => {
            let image = capture::capture_region(x, y, width, height)?;
            image
                .save(&output)
                .with_context(|| format!("failed to save {}", output.display()))?;
            println!(
                "saved {} ({}x{} pixels)",
                output.display(),
                image.width(),
                image.height()
            );
        }
        Command::Scroll {
            x,
            y,
            width,
            height,
            seconds,
            interval_ms,
            fixed_top,
            output,
        } => {
            println!("Place the pointer over the target and scroll downward after the countdown.");
            for remaining in (1..=3).rev() {
                println!("starting in {remaining}...");
                std::thread::sleep(Duration::from_secs(1));
            }

            let (image, summary) = stitch::capture_scrolling(
                || capture::capture_region(x, y, width, height),
                Duration::from_secs(seconds),
                Duration::from_millis(interval_ms.max(16)),
                fixed_top,
            )?;
            image
                .save(&output)
                .with_context(|| format!("failed to save {}", output.display()))?;
            println!(
                "saved {}: accepted={}, rejected={}, size={}x{}",
                output.display(),
                summary.accepted,
                summary.rejected,
                summary.width,
                summary.height
            );
        }
    }

    Ok(())
}
