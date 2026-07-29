use anyhow::{Context, Result, bail};
use image::{GenericImageView, RgbaImage};
use std::time::{Duration, Instant};

const MIN_OVERLAP_ROWS: u32 = 24;
const MIN_MOVEMENT_ROWS: u32 = 8;
const MAX_MATCH_SCORE: f64 = 0.055;
const DUPLICATE_SCORE: f64 = 0.012;
const MAX_SAMPLE_COLUMNS: u32 = 64;
const MAX_SAMPLE_ROWS: u32 = 48;
const COARSE_SEARCH_STEPS: u32 = 96;

#[derive(Debug, Clone, Copy)]
struct Match {
    overlap: u32,
    score: f64,
}

#[derive(Debug)]
struct AcceptedFrame {
    image: RgbaImage,
    crop_top: u32,
}

#[derive(Debug)]
pub struct CaptureSummary {
    pub accepted: usize,
    pub rejected: usize,
    pub width: u32,
    pub height: u32,
}

pub fn capture_scrolling<F>(
    mut capture: F,
    duration: Duration,
    interval: Duration,
    fixed_top: u32,
) -> Result<(RgbaImage, CaptureSummary)>
where
    F: FnMut() -> Result<RgbaImage>,
{
    let first = capture().context("failed to capture the first scrolling frame")?;
    validate_fixed_top(&first, fixed_top)?;

    let mut accepted = vec![AcceptedFrame {
        image: first,
        crop_top: 0,
    }];
    let mut rejected = 0usize;
    let started = Instant::now();

    while started.elapsed() < duration {
        std::thread::sleep(interval);
        let next = capture().context("failed to capture a scrolling frame")?;
        let previous = &accepted.last().expect("first frame exists").image;

        if previous.dimensions() != next.dimensions() {
            bail!(
                "capture size changed from {:?} to {:?}",
                previous.dimensions(),
                next.dimensions()
            );
        }

        let duplicate = same_position_score(previous, &next, fixed_top) <= DUPLICATE_SCORE;
        if duplicate {
            rejected += 1;
            println!("ignored frame: no visible movement");
            continue;
        }

        let Some(frame_match) = find_downward_overlap(previous, &next, fixed_top) else {
            rejected += 1;
            println!("ignored frame: no trustworthy downward overlap");
            continue;
        };

        let crop_top = fixed_top + frame_match.overlap;
        println!(
            "accepted frame {}: overlap={}px, appended={}px, score={:.4}",
            accepted.len() + 1,
            frame_match.overlap,
            next.height() - crop_top,
            frame_match.score
        );
        accepted.push(AcceptedFrame {
            image: next,
            crop_top,
        });
    }

    let stitched = stitch_frames(&accepted)?;
    let summary = CaptureSummary {
        accepted: accepted.len(),
        rejected,
        width: stitched.width(),
        height: stitched.height(),
    };
    Ok((stitched, summary))
}

fn validate_fixed_top(image: &RgbaImage, fixed_top: u32) -> Result<()> {
    if fixed_top + MIN_OVERLAP_ROWS + MIN_MOVEMENT_ROWS >= image.height() {
        bail!(
            "fixed-top is too large for a {}px-high capture; leave at least {}px for matching",
            image.height(),
            MIN_OVERLAP_ROWS + MIN_MOVEMENT_ROWS
        );
    }
    Ok(())
}

fn same_position_score(previous: &RgbaImage, next: &RgbaImage, fixed_top: u32) -> f64 {
    let height = previous.height() - fixed_top;
    sampled_score(previous, fixed_top, next, fixed_top, height)
}

fn find_downward_overlap(previous: &RgbaImage, next: &RgbaImage, fixed_top: u32) -> Option<Match> {
    let dynamic_height = next.height().checked_sub(fixed_top)?;
    let max_overlap = dynamic_height.checked_sub(MIN_MOVEMENT_ROWS)?;
    if max_overlap < MIN_OVERLAP_ROWS {
        return None;
    }

    let range = max_overlap - MIN_OVERLAP_ROWS;
    let coarse_step = (range / COARSE_SEARCH_STEPS).max(1);
    let mut best: Option<Match> = None;
    let mut overlap = MIN_OVERLAP_ROWS;

    while overlap <= max_overlap {
        consider_overlap(previous, next, fixed_top, overlap, &mut best);
        overlap = overlap.saturating_add(coarse_step);
        if overlap == u32::MAX {
            break;
        }
    }
    consider_overlap(previous, next, fixed_top, max_overlap, &mut best);

    let coarse_best = best?;
    let refine_start = coarse_best.overlap.saturating_sub(coarse_step);
    let refine_end = (coarse_best.overlap + coarse_step).min(max_overlap);
    for candidate in refine_start.max(MIN_OVERLAP_ROWS)..=refine_end {
        consider_overlap(previous, next, fixed_top, candidate, &mut best);
    }

    best.filter(|candidate| candidate.score <= MAX_MATCH_SCORE)
}

fn consider_overlap(
    previous: &RgbaImage,
    next: &RgbaImage,
    fixed_top: u32,
    overlap: u32,
    best: &mut Option<Match>,
) {
    let previous_y = previous.height() - overlap;
    let score = sampled_score(previous, previous_y, next, fixed_top, overlap);
    let candidate = Match { overlap, score };

    let replace = best.is_none_or(|current| {
        candidate.score + 0.002 < current.score
            || ((candidate.score - current.score).abs() <= 0.002
                && candidate.overlap > current.overlap)
    });
    if replace {
        *best = Some(candidate);
    }
}

fn sampled_score(
    first: &RgbaImage,
    first_y: u32,
    second: &RgbaImage,
    second_y: u32,
    height: u32,
) -> f64 {
    let width = first.width().min(second.width());
    let step_x = (width / MAX_SAMPLE_COLUMNS).max(1);
    let step_y = (height / MAX_SAMPLE_ROWS).max(1);
    let mut total = 0u64;
    let mut channels = 0u64;

    for y in (0..height).step_by(step_y as usize) {
        for x in (0..width).step_by(step_x as usize) {
            let a = first.get_pixel(x, first_y + y).0;
            let b = second.get_pixel(x, second_y + y).0;
            total += u64::from(a[0].abs_diff(b[0]));
            total += u64::from(a[1].abs_diff(b[1]));
            total += u64::from(a[2].abs_diff(b[2]));
            channels += 3;
        }
    }

    if channels == 0 {
        return f64::INFINITY;
    }
    total as f64 / (channels as f64 * 255.0)
}

fn stitch_frames(frames: &[AcceptedFrame]) -> Result<RgbaImage> {
    let first = frames.first().context("no frames to stitch")?;
    let width = first.image.width();
    let height = frames.iter().try_fold(0u32, |total, frame| {
        total
            .checked_add(frame.image.height().saturating_sub(frame.crop_top))
            .context("stitched image is too tall")
    })?;
    let mut output = RgbaImage::new(width, height);
    let mut output_y = 0u32;

    for frame in frames {
        let visible_height = frame.image.height() - frame.crop_top;
        let visible = frame
            .image
            .view(0, frame.crop_top, frame.image.width(), visible_height)
            .to_image();
        image::imageops::replace(&mut output, &visible, 0, i64::from(output_y));
        output_y += visible_height;
    }

    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn content(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, y| {
            Rgba([
                ((x * 17 + y * 3) % 251) as u8,
                ((x * 5 + y * 11) % 253) as u8,
                ((x * 13 + y * 7) % 247) as u8,
                255,
            ])
        })
    }

    #[test]
    fn finds_downward_overlap() {
        let page = content(96, 260);
        let previous = page.view(0, 0, 96, 100).to_image();
        let next = page.view(0, 37, 96, 100).to_image();
        let found = find_downward_overlap(&previous, &next, 0).expect("match");

        assert_eq!(found.overlap, 63);
        assert!(found.score < 0.001);
    }

    #[test]
    fn ignores_a_fixed_header() {
        let page = content(96, 260);
        let header = content(96, 12);
        let mut previous = page.view(0, 0, 96, 100).to_image();
        let mut next = page.view(0, 31, 96, 100).to_image();
        image::imageops::replace(&mut previous, &header, 0, 0);
        image::imageops::replace(&mut next, &header, 0, 0);

        let found = find_downward_overlap(&previous, &next, 12).expect("match");
        assert_eq!(found.overlap, 57);
        assert!(found.score < 0.001);
    }
}
