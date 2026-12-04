//! The halftone dot screen.

use super::{draw_circle, luma, Rgb};
use image::RgbImage;

/// Render a halftone dot screen.
///
/// In colour mode every dot is drawn three times, once per channel, slightly
/// offset from each other — that gives the characteristic CMYK-ish fringe.
pub fn halftone(image: &RgbImage, dot_size: u32, angle_deg: f64, grayscale: bool) -> RgbImage {
    let dot_size = dot_size.max(2);
    let (width, height) = image.dimensions();
    let angle = angle_deg.rem_euclid(360.0).to_radians();
    let (sin_a, cos_a) = (angle.sin() as f32, angle.cos() as f32);

    let mut out = RgbImage::new(width, height);
    out.as_mut().chunks_mut(3).for_each(|pixel| {
        if grayscale {
            pixel[0] = 255;
            pixel[1] = 255;
            pixel[2] = 255;
        } else {
            pixel[0] = 255;
            pixel[1] = 255;
            pixel[2] = 255;
        }
    });

    let width_f = width as f32;
    let height_f = height as f32;
    let source = image.as_raw();
    let width_usize = width as usize;

    // The sample grid is rotated by the requested angle.
    let cell = dot_size as f32;
    let diagonal = (width_f * width_f + height_f * height_f).sqrt();
    let steps = (diagonal / cell).ceil() as i32 + 2;
    let center_x = width_f / 2.0;
    let center_y = height_f / 2.0;

    for row in -steps..=steps {
        for column in -steps..=steps {
            let gx = column as f32 * cell;
            let gy = row as f32 * cell;
            let x = center_x + gx * cos_a - gy * sin_a;
            let y = center_y + gx * sin_a + gy * cos_a;
            if x < -cell || y < -cell || x > width_f + cell || y > height_f + cell {
                continue;
            }
            let sample_x = (x.round() as i64).clamp(0, width as i64 - 1) as usize;
            let sample_y = (y.round() as i64).clamp(0, height as i64 - 1) as usize;
            let index = sample_y * width_usize + sample_x;
            let color = [source[index * 3], source[index * 3 + 1], source[index * 3 + 2]];
            let brightness = if grayscale {
                luma(color)
            } else {
                (color[0] as f32 + color[1] as f32 + color[2] as f32) / 3.0
            };
            let radius = (1.0 - brightness / 255.0) * (cell * 0.45);
            if radius <= 0.5 {
                continue;
            }
            if grayscale {
                draw_circle(&mut out, x, y, radius, [0, 0, 0]);
            } else {
                let offset = (radius * 0.3) as i32;
                draw_circle(
                    &mut out,
                    x - offset as f32,
                    y - offset as f32,
                    radius,
                    [color[0], 0, 0],
                );
                draw_circle(&mut out, x + offset as f32, y, radius, [0, color[1], 0]);
                draw_circle(
                    &mut out,
                    x,
                    y + offset as f32,
                    radius,
                    [0, 0, color[2]],
                );
            }
        }
    }
    out
}

/// A neutral colour used by the tests.
pub const WHITE: Rgb = [255, 255, 255];
