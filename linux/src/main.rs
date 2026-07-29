mod capture;
mod stitch;

use anyhow::{Context, Result};
use capture::Region;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Parser)]
#[command(about = "Minimal Linux region and scrolling screenshot demo")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// List monitor indexes and dimensions.
    List,
    /// Capture one rectangular monitor region.
    Shot {
        #[arg(long, default_value_t = 0)]
        monitor: usize,
        #[arg(long)]
        x: u32,
        #[arg(long)]
        y: u32,
        #[arg(long)]
        width: u32,
        #[arg(long)]
        height: u32,
        #[arg(short, long, default_value = "shot.png")]
        output: PathBuf,
    },
    /// Capture a region repeatedly while the user scrolls downward.
    Scroll {
        #[arg(long, default_value_t = 0)]
        monitor: usize,
        #[arg(long)]
        x: u32,
        #[arg(long)]
        y: u32,
        #[arg(long)]
        width: u32,
        #[arg(long)]
        height: u32,
        #[arg(long, default_value_t = 15)]
        seconds: u64,
        #[arg(long, default_value_t = 600)]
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

    match cli.command {
        Command::List => capture::print_monitors()?,
        Command::Shot {
            monitor,
            x,
            y,
            width,
            height,
            output,
        } => {
            let image = capture::capture_region(Region {
                monitor,
                x,
                y,
                width,
                height,
            })?;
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
            monitor,
            x,
            y,
            width,
            height,
            seconds,
            interval_ms,
            fixed_top,
            output,
        } => {
            let region = Region {
                monitor,
                x,
                y,
                width,
                height,
            };
            let mut source = capture::ScrollSource::new(region)?;
            println!("Place the pointer over the target and scroll downward after the countdown.");
            for remaining in (1..=3).rev() {
                println!("starting in {remaining}...");
                std::thread::sleep(Duration::from_secs(1));
            }

            let (image, summary) = stitch::capture_scrolling(
                || source.capture(),
                Duration::from_secs(seconds),
                Duration::from_millis(interval_ms.max(50)),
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
