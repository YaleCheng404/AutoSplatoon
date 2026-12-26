//! Alternating row (snake/boustrophedon) drawing planner.

use crate::image_processor::{CANVAS_HEIGHT, CANVAS_WIDTH};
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

/// Plan an arbitrary `width x height` drawing. Useful for unit testing compact grids.
pub fn make_draw_plan_with_size(
    pixels: &[u8],
    width: usize,
    height: usize,
    start_row: usize,
    mut column: usize,
    interval_ms: u32,
    save_when_finished: bool,
) -> Result<DrawPlan, PlanError> {
    if width == 0 || height == 0 || pixels.len() != width * height {
        return Err(PlanError::EmptyImage { width, height });
    }
    if start_row >= height || column >= width {
        return Err(PlanError::InvalidCursor {
            row: start_row,
            column,
            width,
            height,
        });
    }
    if interval_ms < 1 {
        return Err(PlanError::InvalidInterval { interval_ms });
    }

    let mut plan = DrawPlan::default();
    let mut tap = |action: u64, y: usize, x: usize| {
        plan.frames.push(ActionFrame {
            action,
            duration_ms: interval_ms,
            row: y as u16,
            column: x as u16,
        });
        plan.frames.push(ActionFrame {
            action: input::NO_INPUT,
            duration_ms: interval_ms,
            row: y as u16,
            column: x as u16,
        });
        plan.duration_ms += 2 * u64::from(interval_ms);
    };

    for y in 0..height {
        let row_offset = y * width;
        for x in 0..width {
            if pixels[row_offset + x] < 128 {
                plan.black_pixels += 1;
                let before_cursor = y < start_row
                    || (y == start_row
                        && ((start_row % 2 == 0 && x < column)
                            || (start_row % 2 != 0 && x > column)));
                if before_cursor {
                    plan.skipped_pixels += 1;
                }
            }
        }
    }

    if plan.black_pixels > plan.skipped_pixels {
        for y in start_row..height {
            let going_right = y % 2 == 0;
            let edge = if going_right { width - 1 } else { 0 };
            let row_offset = y * width;
            loop {
                if pixels[row_offset + column] < 128 {
                    tap(input::BTN_A, y, column);
                }
                if column == edge {
                    break;
                }
                if going_right {
                    tap(input::DPAD_R, y, column);
                    column += 1;
                } else {
                    tap(input::DPAD_L, y, column);
                    column -= 1;
                }
            }
            if y + 1 < height {
                tap(input::DPAD_D, y, column);
            }
        }
    }

    if save_when_finished {
        let final_row = if plan.black_pixels > plan.skipped_pixels {
            height - 1
        } else {
            start_row
        };
        tap(input::BTN_MINUS, final_row, column);
    }

    Ok(plan)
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
}
