//! Pixel sorting: reorder pixels along an axis by their luminance.

use image::RgbImage;
use rayon::prelude::*;

/// Which pixels take part in the sorting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortMask {
    Bright,
    Dark,
    All,
}

impl SortMask {
    pub fn parse(value: &str) -> SortMask {
        match value {
            "dark" => SortMask::Dark,
            "all" => SortMask::All,
            _ => SortMask::Bright,
        }
    }
}

/// The axis the pixels are sorted along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortDirection {
    Vertical,
    Horizontal,
}

impl SortDirection {
    pub fn parse(value: &str) -> SortDirection {
        match value {
            "horizontal" => SortDirection::Horizontal,
            _ => SortDirection::Vertical,
        }
    }
}

/// The mean of the three channels - the brightness the sort uses.
#[inline]
fn brightness(color: [u8; 3]) -> f32 {
    (color[0] as f32 + color[1] as f32 + color[2] as f32) / 3.0
}

/// Whether a pixel takes part in the sorting.
#[inline]
fn selected(mask: SortMask, value: f32, threshold: f32) -> bool {
    match mask {
        SortMask::Bright => value >= threshold,
        SortMask::Dark => value < threshold,
        SortMask::All => true,
    }
}

/// Sort the pixels of every column (vertical) or row (horizontal).
///
/// Only the pixels selected by the mask are reordered; they keep their
/// positions but receive the brightness values of the sorted set.
pub fn pixel_sort(
    image: &RgbImage,
    direction: SortDirection,
    threshold: u8,
    mask: SortMask,
) -> RgbImage {
    let (width, height) = image.dimensions();
    let width_usize = width as usize;
    let height_usize = height as usize;
    let threshold = threshold as f32;

    match direction {
        SortDirection::Horizontal => {
            let mut out = image.clone();
            let source = image.as_raw();
            let target = out.as_mut();
            target
                .par_chunks_mut(width_usize * 3)
                .enumerate()
                .for_each(|(y, row)| {
                    let src = &source[y * width_usize * 3..(y + 1) * width_usize * 3];
                    let mut positions: Vec<usize> = Vec::new();
                    let mut colors: Vec<[u8; 3]> = Vec::new();
                    for x in 0..width_usize {
                        let color = [src[x * 3], src[x * 3 + 1], src[x * 3 + 2]];
                        if selected(mask, brightness(color), threshold) {
                            positions.push(x);
                            colors.push(color);
                        }
                    }
                    if positions.len() < 2 {
                        return;
                    }
                    let mut order: Vec<usize> = (0..colors.len()).collect();
                    order.sort_by(|&a, &b| {
                        brightness(colors[a])
                            .partial_cmp(&brightness(colors[b]))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    for (slot, &index) in positions.iter().zip(order.iter()) {
                        let color = colors[index];
                        row[slot * 3] = color[0];
                        row[slot * 3 + 1] = color[1];
                        row[slot * 3 + 2] = color[2];
                    }
                });
            out
        }
        SortDirection::Vertical => {
            let mut out = image.clone();
            let source = image.as_raw();
            let target = out.as_mut();
            for x in 0..width_usize {
                let mut positions: Vec<usize> = Vec::new();
                let mut colors: Vec<[u8; 3]> = Vec::new();
                for y in 0..height_usize {
                    let index = (y * width_usize + x) * 3;
                    let color = [source[index], source[index + 1], source[index + 2]];
                    if selected(mask, brightness(color), threshold) {
                        positions.push(y);
                        colors.push(color);
                    }
                }
                if positions.len() < 2 {
                    continue;
                }
                let mut order: Vec<usize> = (0..colors.len()).collect();
                order.sort_by(|&a, &b| {
                    brightness(colors[a])
                        .partial_cmp(&brightness(colors[b]))
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                for (slot, &index) in positions.iter().zip(order.iter()) {
                    let color = colors[index];
                    let offset = (slot * width_usize + x) * 3;
                    target[offset] = color[0];
                    target[offset + 1] = color[1];
                    target[offset + 2] = color[2];
                }
            }
            out
        }
    }
}
