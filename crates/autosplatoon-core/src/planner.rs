//! Alternating row (snake/boustrophedon) drawing planner.

use crate::image_processor::{CANVAS_HEIGHT, CANVAS_LEN, CANVAS_WIDTH};
use crate::input;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PlanError {
    #[error("Invalid drawing dimensions ({width}x{height}), expected non-empty image")]
    EmptyImage { width: usize, height: usize },
    #[error("Invalid start cursor ({row}, {column}) for canvas ({width}x{height})")]
    InvalidCursor {
        row: usize,
        column: usize,
        width: usize,
        height: usize,
    },
    #[error("Invalid timing interval ({interval_ms} ms); must be >= 1")]
    InvalidInterval { interval_ms: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionFrame {
    pub action: u64,
    pub duration_ms: u32,
    pub row: u16,
    pub column: u16,
}

#[derive(Debug, Clone, Default)]
pub struct DrawPlan {
    pub frames: Vec<ActionFrame>,
    pub duration_ms: u64,
    pub black_pixels: u32,
    pub skipped_pixels: u32,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlanSummary {
    pub black_pixels: u32,
    pub skipped_pixels: u32,
    pub duration_ms: u64,
    pub frame_count: usize,
}

impl DrawPlan {
    pub fn summary(&self) -> PlanSummary {
        PlanSummary {
            black_pixels: self.black_pixels,
            skipped_pixels: self.skipped_pixels,
            duration_ms: self.duration_ms,
            frame_count: self.frames.len(),
        }
    }
}

/// Validate planner inputs once at outer entry.
fn validate_plan_inputs(
    pixels: &[u8],
    width: usize,
    height: usize,
    start_row: usize,
    start_col: usize,
    interval_ms: u32,
) -> Result<(), PlanError> {
    let expected_len = width.checked_mul(height);
    if width == 0 || height == 0 || expected_len != Some(pixels.len()) {
        return Err(PlanError::EmptyImage { width, height });
    }
    validate_cursor_and_interval(width, height, start_row, start_col, interval_ms)
}

fn validate_cursor_and_interval(
    width: usize,
    height: usize,
    start_row: usize,
    start_col: usize,
    interval_ms: u32,
) -> Result<(), PlanError> {
    if start_row >= height || start_col >= width {
        return Err(PlanError::InvalidCursor {
            row: start_row,
            column: start_col,
            width,
            height,
        });
    }
    if interval_ms < 1 {
        return Err(PlanError::InvalidInterval { interval_ms });
    }
    Ok(())
}

/// Count `(black_pixels, skipped_pixels)` on already-validated inputs with zero per-pixel direction branches.
fn count_pixels_validated(
    pixels: &[u8],
    width: usize,
    start_row: usize,
    start_col: usize,
) -> (u32, u32) {
    let row_start = start_row * width;
    let row_end = row_start + width;
    let before = &pixels[..row_start];
    let current = &pixels[row_start..row_end];
    let after = &pixels[row_end..];

    let before_black = before.iter().filter(|&&v| v < 128).count();
    let (cur_skipped, cur_active) = if start_row % 2 == 0 {
        (&current[..start_col], &current[start_col..])
    } else {
        (&current[start_col + 1..], &current[..=start_col])
    };
    let cur_skipped_black = cur_skipped.iter().filter(|&&v| v < 128).count();
    let cur_active_black = cur_active.iter().filter(|&&v| v < 128).count();
    let after_black = after.iter().filter(|&&v| v < 128).count();

    let skipped = before_black + cur_skipped_black;
    let black = skipped + cur_active_black + after_black;
    (black as u32, skipped as u32)
}

/// Compute exact frame count and duration in O(1) without allocating `Vec<ActionFrame>`.
fn summary_from_counts(
    width: usize,
    height: usize,
    start_row: usize,
    start_col: usize,
    interval_ms: u32,
    save_when_finished: bool,
    (black_pixels, skipped_pixels): (u32, u32),
) -> PlanSummary {
    let remaining_black = black_pixels - skipped_pixels;
    let mut taps = 0usize;

    if remaining_black > 0 {
        taps += remaining_black as usize;
        let first_row_moves = if start_row % 2 == 0 {
            width - 1 - start_col
        } else {
            start_col
        };
        let remaining_rows = height - 1 - start_row;
        taps += first_row_moves + remaining_rows * (width - 1) + remaining_rows;
    }

    if save_when_finished {
        taps += 1;
    }

    let frame_count = taps * 2;
    let duration_ms = frame_count as u64 * u64::from(interval_ms);
    PlanSummary {
        black_pixels,
        skipped_pixels,
        duration_ms,
        frame_count,
    }
}

/// Summarize a full 320x120 drawing plan without allocating action frames.
pub fn summarize_draw_plan(
    bitmap: &[u8],
    start_row: usize,
    start_col: usize,
    interval_ms: u32,
    save_when_finished: bool,
) -> Result<PlanSummary, PlanError> {
    summarize_draw_plan_with_size(
        bitmap,
        CANVAS_WIDTH,
        CANVAS_HEIGHT,
        start_row,
        start_col,
        interval_ms,
        save_when_finished,
    )
}

/// Summarize a fixed-size 320x120 canvas bitmap without checking slice length.
pub fn summarize_draw_plan_canvas(
    bitmap: &[u8; CANVAS_LEN],
    start_row: usize,
    start_col: usize,
    interval_ms: u32,
    save_when_finished: bool,
) -> Result<PlanSummary, PlanError> {
    validate_cursor_and_interval(CANVAS_WIDTH, CANVAS_HEIGHT, start_row, start_col, interval_ms)?;
    let counts = count_pixels_validated(bitmap, CANVAS_WIDTH, start_row, start_col);
    Ok(summary_from_counts(
        CANVAS_WIDTH,
        CANVAS_HEIGHT,
        start_row,
        start_col,
        interval_ms,
        save_when_finished,
        counts,
    ))
}

/// Summarize an arbitrary `width x height` drawing without allocating action frames.
pub fn summarize_draw_plan_with_size(
    pixels: &[u8],
    width: usize,
    height: usize,
    start_row: usize,
    start_col: usize,
    interval_ms: u32,
    save_when_finished: bool,
) -> Result<PlanSummary, PlanError> {
    validate_plan_inputs(pixels, width, height, start_row, start_col, interval_ms)?;
    let counts = count_pixels_validated(pixels, width, start_row, start_col);
    Ok(summary_from_counts(
        width,
        height,
        start_row,
        start_col,
        interval_ms,
        save_when_finished,
        counts,
    ))
}

/// Plan a full 320x120 drawing from the given grayscale pixel slice (`< 128` is black).
pub fn make_draw_plan(
    bitmap: &[u8],
    start_row: usize,
    start_col: usize,
    interval_ms: u32,
    save_when_finished: bool,
) -> Result<DrawPlan, PlanError> {
    make_draw_plan_with_size(
        bitmap,
        CANVAS_WIDTH,
        CANVAS_HEIGHT,
        start_row,
        start_col,
        interval_ms,
        save_when_finished,
    )
}

/// Plan a full 320x120 drawing from a fixed-size canvas bitmap without checking slice length.
pub fn make_draw_plan_canvas(
    bitmap: &[u8; CANVAS_LEN],
    start_row: usize,
    start_col: usize,
    interval_ms: u32,
    save_when_finished: bool,
) -> Result<DrawPlan, PlanError> {
    validate_cursor_and_interval(CANVAS_WIDTH, CANVAS_HEIGHT, start_row, start_col, interval_ms)?;
    Ok(build_plan_validated(
        bitmap,
        CANVAS_WIDTH,
        CANVAS_HEIGHT,
        start_row,
        start_col,
        interval_ms,
        save_when_finished,
    ))
}

/// Plan an arbitrary `width x height` drawing. Useful for unit testing compact grids.
pub fn make_draw_plan_with_size(
    pixels: &[u8],
    width: usize,
    height: usize,
    start_row: usize,
    start_col: usize,
    interval_ms: u32,
    save_when_finished: bool,
) -> Result<DrawPlan, PlanError> {
    validate_plan_inputs(pixels, width, height, start_row, start_col, interval_ms)?;
    Ok(build_plan_validated(
        pixels,
        width,
        height,
        start_row,
        start_col,
        interval_ms,
        save_when_finished,
    ))
}

/// Build the full action queue on pre-validated inputs with a single pre-allocation and no inner direction/edge branches.
fn build_plan_validated(
    pixels: &[u8],
    width: usize,
    height: usize,
    start_row: usize,
    mut column: usize,
    interval_ms: u32,
    save_when_finished: bool,
) -> DrawPlan {
    let (black_pixels, skipped_pixels) =
        count_pixels_validated(pixels, width, start_row, column);
    let summary = summary_from_counts(
        width,
        height,
        start_row,
        column,
        interval_ms,
        save_when_finished,
        (black_pixels, skipped_pixels),
    );

    let mut frames = Vec::with_capacity(summary.frame_count);
    let mut push_tap = |action: u64, y: usize, x: usize| {
        frames.push(ActionFrame {
            action,
            duration_ms: interval_ms,
            row: y as u16,
            column: x as u16,
        });
        frames.push(ActionFrame {
            action: input::NO_INPUT,
            duration_ms: interval_ms,
            row: y as u16,
            column: x as u16,
        });
    };

    if black_pixels > skipped_pixels {
        let last_col = width - 1;
        let last_row = height - 1;
        for y in start_row..height {
            let row = &pixels[y * width..(y + 1) * width];
            if y % 2 == 0 {
                for (x, &px) in row[column..last_col].iter().enumerate() {
                    let cx = column + x;
                    if px < 128 {
                        push_tap(input::BTN_A, y, cx);
                    }
                    push_tap(input::DPAD_R, y, cx);
                }
                if row[last_col] < 128 {
                    push_tap(input::BTN_A, y, last_col);
                }
                column = last_col;
            } else {
                for (cx, &px) in row[1..=column].iter().enumerate().rev() {
                    let x = cx + 1;
                    if px < 128 {
                        push_tap(input::BTN_A, y, x);
                    }
                    push_tap(input::DPAD_L, y, x);
                }
                if row[0] < 128 {
                    push_tap(input::BTN_A, y, 0);
                }
                column = 0;
            }
            if y < last_row {
                push_tap(input::DPAD_D, y, column);
            }
        }
    }

    if save_when_finished {
        let final_row = if black_pixels > skipped_pixels {
            height - 1
        } else {
            start_row
        };
        push_tap(input::BTN_MINUS, final_row, column);
    }

    debug_assert_eq!(frames.len(), summary.frame_count);
    debug_assert_eq!(
        frames.len() as u64 * u64::from(interval_ms),
        summary.duration_ms
    );

    DrawPlan {
        frames,
        duration_ms: summary.duration_ms,
        black_pixels,
        skipped_pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn replay_cases() -> Vec<(usize, usize)> {
        vec![(0, 0), (0, 3), (1, 4), (4, 6)]
    }

    #[test]
    fn planner_replay_matches_expected_snake_scan() {
        let (w, h) = (7, 5);
        let mut img = vec![255u8; w * h];
        let points = [(0, 0), (6, 0), (0, 1), (6, 1), (3, 2), (0, 4), (6, 4)];
        for &(x, y) in &points {
            img[y * w + x] = 0;
        }

        for (start_row, start_col) in replay_cases() {
            let plan = make_draw_plan_with_size(&img, w, h, start_row, start_col, 70, true).unwrap();
            let mut x = start_col;
            let mut y = start_row;
            let mut saves = 0usize;
            let mut painted = HashSet::new();
            let mut elapsed = 0u64;

            for frame in &plan.frames {
                assert!(x < w && y < h);
                elapsed += u64::from(frame.duration_ms);
                match frame.action {
                    input::BTN_A => {
                        painted.insert((x, y));
                    }
                    input::DPAD_R => x += 1,
                    input::DPAD_L => x -= 1,
                    input::DPAD_D => y += 1,
                    input::BTN_MINUS => saves += 1,
                    _ => {}
                }
            }

            let expected: HashSet<(usize, usize)> = points
                .iter()
                .copied()
                .filter(|&(px, py)| {
                    py > start_row
                        || (py == start_row
                            && if start_row % 2 == 0 {
                                px >= start_col
                            } else {
                                px <= start_col
                            })
                })
                .collect();

            assert_eq!(painted, expected, "start=({start_row},{start_col})");
            assert_eq!(elapsed, plan.duration_ms);
            assert_eq!(saves, 1);
            assert_eq!(plan.skipped_pixels, (points.len() - expected.len()) as u32);
        }
    }

    #[test]
    fn planner_handles_single_pixel_empty_and_invalid() {
        let black = vec![0u8; 1];
        let plan = make_draw_plan_with_size(&black, 1, 1, 0, 0, 70, false).unwrap();
        assert_eq!(plan.frames.len(), 2);
        assert_eq!(plan.frames[0].action, input::BTN_A);

        let white = vec![255u8; 1];
        let empty = make_draw_plan_with_size(&white, 1, 1, 0, 0, 70, false).unwrap();
        assert!(empty.frames.is_empty());

        let saved_empty = make_draw_plan_with_size(&white, 1, 1, 0, 0, 70, true).unwrap();
        assert_eq!(saved_empty.frames.len(), 2);
        assert_eq!(saved_empty.frames[0].action, input::BTN_MINUS);

        assert!(make_draw_plan_with_size(&black, 1, 1, 1, 0, 70, false).is_err());
        assert!(make_draw_plan_with_size(&black, 1, 1, 0, 0, 0, false).is_err());
    }

    #[test]
    fn summarize_draw_plan_matches_full_plan_across_cases() {
        let cases = [
            (1usize, 1usize, vec![0u8], 0usize, 0usize, false),
            (1, 1, vec![255u8], 0, 0, true),
            (
                7,
                5,
                {
                    let mut v = vec![255u8; 35];
                    for &(x, y) in &[(0, 0), (6, 0), (3, 1), (0, 2), (6, 4)] {
                        v[y * 7 + x] = 0;
                    }
                    v
                },
                0,
                0,
                true,
            ),
            (
                7,
                5,
                {
                    let mut v = vec![255u8; 35];
                    for &(x, y) in &[(0, 0), (6, 0), (3, 1), (0, 2), (6, 4)] {
                        v[y * 7 + x] = 0;
                    }
                    v
                },
                1,
                4,
                false,
            ),
            (
                7,
                5,
                {
                    let mut v = vec![255u8; 35];
                    v[0] = 0;
                    v
                },
                2,
                0,
                true,
            ),
        ];
        for (w, h, pixels, sr, sc, save) in cases {
            let full = make_draw_plan_with_size(&pixels, w, h, sr, sc, 40, save).unwrap();
            let sum = summarize_draw_plan_with_size(&pixels, w, h, sr, sc, 40, save).unwrap();
            assert_eq!(sum, full.summary());
        }

        let mut canvas = [255u8; CANVAS_LEN];
        for i in (0..CANVAS_LEN).step_by(7) {
            canvas[i] = 0;
        }
        for (sr, sc, save) in [(0, 0, true), (1, 123, false), (119, 319, true)] {
            let full = make_draw_plan_canvas(&canvas, sr, sc, 40, save).unwrap();
            let sum = summarize_draw_plan_canvas(&canvas, sr, sc, 40, save).unwrap();
            assert_eq!(sum, full.summary());
        }
    }
}
