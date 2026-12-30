//! Geometric operations: free rotation, skew, tiling, frames, rounded corners, shape masks and
//! drop shadows. Pure functions on [`RgbaImage`]; resampling is bilinear.

use crate::filters::{banded, blur};
use crate::model::Crop;
use image::{Rgba, RgbaImage};

/// The colour at the real position (x, y) by bilinear interpolation, or `None` outside the image.
fn sample(image: &RgbaImage, x: f32, y: f32, smooth: bool) -> Option<[u8; 4]> {
    let (w, h) = (image.width() as f32, image.height() as f32);
    if x < -0.5 || y < -0.5 || x > w - 0.5 || y > h - 0.5 {
        return None;
    }
    if !smooth {
        let (px, py) = (x.round().clamp(0.0, w - 1.0) as u32, y.round().clamp(0.0, h - 1.0) as u32);
        return Some(image.get_pixel(px, py).0);
    }
    let (x, y) = (x.clamp(0.0, w - 1.0), y.clamp(0.0, h - 1.0));
    let (x0, y0) = (x.floor() as u32, y.floor() as u32);
    let (x1, y1) = ((x0 + 1).min(image.width() - 1), (y0 + 1).min(image.height() - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let p = |px, py| image.get_pixel(px, py).0.map(f32::from);
    let (a, b, c, d) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
    Some(std::array::from_fn(|i| {
        let top = a[i] + (b[i] - a[i]) * fx;
        let bottom = c[i] + (d[i] - c[i]) * fx;
        (top + (bottom - top) * fy).round().clamp(0.0, 255.0) as u8
    }))
}

/// How a free rotation treats the corners.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rotation {
    /// Clockwise angle in degrees.
    pub degrees: f32,
    /// Keep the original size (corners are cut) instead of growing the canvas.
    pub keep_size: bool,
    /// Bilinear resampling; without it, nearest neighbour.
    pub smooth: bool,
    pub background: [u8; 4],
}

/// The image rotated clockwise by `rotation.degrees`, uncovered areas in its background colour.
pub fn rotate(image: &RgbaImage, rotation: Rotation) -> RgbaImage {
    let (w, h) = (image.width() as f32, image.height() as f32);
    let radians = rotation.degrees.to_radians();
    let (sin, cos) = radians.sin_cos();
    let (out_w, out_h) = if rotation.keep_size {
        (image.width(), image.height())
    } else {
        (
            (w * cos.abs() + h * sin.abs()).round().max(1.0) as u32,
            (w * sin.abs() + h * cos.abs()).round().max(1.0) as u32,
        )
    };
    let (cx, cy) = (w / 2.0, h / 2.0);
    let (ox, oy) = (out_w as f32 / 2.0, out_h as f32 / 2.0);
    banded(out_w, out_h, |x, y| {
        let (dx, dy) = (x as f32 + 0.5 - ox, y as f32 + 0.5 - oy);
        let sx = cos * dx + sin * dy + cx - 0.5;
        let sy = -sin * dx + cos * dy + cy - 0.5;
        sample(image, sx, sy, rotation.smooth).unwrap_or(rotation.background)
    })
}

/// The clockwise rotation that makes the line from `a` to `b` horizontal or vertical, whichever
/// it is closer to.
pub fn straighten_angle(a: (f32, f32), b: (f32, f32)) -> f32 {
    let angle = (b.1 - a.1).atan2(b.0 - a.0).to_degrees();
    // The line's deviation from the nearest multiple of 90°.
    let deviation = angle - (angle / 90.0).round() * 90.0;
    -deviation
}

/// The image sheared horizontally by `x_degrees` (lower rows move right) and then vertically
/// by `y_degrees` (right columns move down); the canvas grows to hold it.
pub fn skew(image: &RgbaImage, x_degrees: f32, y_degrees: f32, background: [u8; 4]) -> RgbaImage {
    let (w, h) = (image.width() as f32, image.height() as f32);
    let (kx, ky) = (x_degrees.to_radians().tan(), y_degrees.to_radians().tan());
    let out_w = (w + (h * kx).abs()).round().max(1.0);
    let out_h = (h + (out_w * ky).abs()).round().max(1.0);
    let shift_x = if kx < 0.0 { -h * kx } else { 0.0 };
    let shift_y = if ky < 0.0 { -out_w * ky } else { 0.0 };
    banded(out_w as u32, out_h as u32, |x, y| {
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        let sheared_y = py - shift_y - ky * px;
        let sheared_x = px - shift_x - kx * sheared_y;
        sample(image, sheared_x - 0.5, sheared_y - 0.5, true).unwrap_or(background)
    })
}

/// `columns`×`rows` copies of the image with `spacing` pixels of `background` between them.
pub fn tile(image: &RgbaImage, columns: u32, rows: u32, spacing: u32, background: [u8; 4]) -> RgbaImage {
    let (w, h) = image.dimensions();
    let (columns, rows) = (columns.max(1), rows.max(1));
    let out_w = columns * w + (columns - 1) * spacing;
    let out_h = rows * h + (rows - 1) * spacing;
    let (step_x, step_y) = (w + spacing, h + spacing);
    banded(out_w, out_h, |x, y| {
        let (ix, iy) = (x % step_x, y % step_y);
        if ix < w && iy < h {
            image.get_pixel(ix, iy).0
        } else {
            background
        }
    })
}

/// The rectangles of a `columns`×`rows` split of a `w`×`h` image, row by row; each tile reaches
/// `overlap` pixels into its neighbours.
pub fn tiles(w: u32, h: u32, columns: u32, rows: u32, overlap: u32) -> Vec<Crop> {
    let (columns, rows) = (columns.clamp(1, w.max(1)), rows.clamp(1, h.max(1)));
    let edge = |i: u32, n: u32, size: u32| (u64::from(i) * u64::from(size) / u64::from(n)) as u32;
    let mut result = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            let left = edge(column, columns, w).saturating_sub(overlap);
            let top = edge(row, rows, h).saturating_sub(overlap);
            let right = (edge(column + 1, columns, w) + overlap).min(w);
            let bottom = (edge(row + 1, rows, h) + overlap).min(h);
            result.push(Crop { x: left, y: top, w: right - left, h: bottom - top });
        }
    }
    result
}

/// The look of one layer of a frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FrameStyle {
    Flat,
    /// Lighter on the top and left, darker on the bottom and right.
    Raised,
    /// Darker on the top and left, lighter on the bottom and right.
    Sunken,
}

/// One layer of a frame, counted from the image outwards.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FrameLayer {
    pub width: u32,
    pub color: [u8; 4],
    pub style: FrameStyle,
}

/// The image surrounded by the frame layers, the first one next to the image.
pub fn frame(image: &RgbaImage, layers: &[FrameLayer]) -> RgbaImage {
    let total: u32 = layers.iter().map(|layer| layer.width).sum();
    let (w, h) = image.dimensions();
    let (out_w, out_h) = (w + 2 * total, h + 2 * total);
    banded(out_w, out_h, |x, y| {
        let distance_left = x.min(y).min(out_w - 1 - x).min(out_h - 1 - y);
        if distance_left >= total {
            return image.get_pixel(x - total, y - total).0;
        }
        // Which layer the pixel belongs to, from the outside in.
        let mut edge = 0;
        for layer in layers.iter().rev() {
            if distance_left < edge + layer.width {
                let light_side = x.min(y) <= (out_w - 1 - x).min(out_h - 1 - y);
                let shade = match (layer.style, light_side) {
                    (FrameStyle::Flat, _) => 1.0,
                    (FrameStyle::Raised, true) | (FrameStyle::Sunken, false) => 1.35,
                    _ => 0.6,
                };
                let [r, g, b, a] = layer.color;
                let lit = |v: u8| (f32::from(v) * shade).round().clamp(0.0, 255.0) as u8;
                return [lit(r), lit(g), lit(b), a];
            }
            edge += layer.width;
        }
        [0; 4]
    })
}

/// Shapes that Shape mask cuts the image to; everything outside becomes transparent.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MaskShape {
    RoundedCorners,
    Circle,
    Ellipse,
    Hexagon,
    Star,
    Heart,
}

/// Whether the point (u, v), both in −1..1 across the image, lies inside `shape`.
fn inside_shape(shape: MaskShape, u: f32, v: f32, aspect: f32, radius: f32) -> bool {
    match shape {
        MaskShape::RoundedCorners => {
            // `radius` is a fraction of the shorter side; (u, v) are scaled per axis.
            let (rx, ry) = if aspect >= 1.0 { (radius / aspect, radius) } else { (radius, radius * aspect) };
            let qx = (u.abs() - (1.0 - 2.0 * rx)).max(0.0) / (2.0 * rx).max(1e-6);
            let qy = (v.abs() - (1.0 - 2.0 * ry)).max(0.0) / (2.0 * ry).max(1e-6);
            qx * qx + qy * qy <= 1.0
        }
        MaskShape::Ellipse => u * u + v * v <= 1.0,
        MaskShape::Circle => {
            let (u, v) = if aspect >= 1.0 { (u * aspect, v) } else { (u, v / aspect) };
            u * u + v * v <= 1.0
        }
        MaskShape::Hexagon => {
            let (u, v) = (u.abs(), v.abs());
            v <= 0.866 && 0.866 * u + 0.5 * v <= 0.866
        }
        MaskShape::Star => {
            let angle = v.atan2(u) + std::f32::consts::FRAC_PI_2;
            let r = (u * u + v * v).sqrt();
            let sector = (angle.rem_euclid(std::f32::consts::TAU / 5.0)) / (std::f32::consts::TAU / 5.0);
            // Radius of the star's edge along this direction: 1 at the tips, 0.42 between them.
            let t = (sector - 0.5).abs() * 2.0;
            r <= 0.42 + (1.0 - 0.42) * t.powf(1.6)
        }
        MaskShape::Heart => {
            let (x, y) = (u * 1.2, -v * 1.2 + 0.25);
            let a = x * x + y * y - 1.0;
            a * a * a - x * x * y * y * y <= 0.0
        }
    }
}

/// The image cut to `shape`, outside transparent; `radius` (0–0.5 of the shorter side) applies
/// to rounded corners.
#[cfg(test)]
pub fn mask(image: &RgbaImage, shape: MaskShape, radius: f32) -> RgbaImage {
    mask_soft(image, shape, radius, 0.0)
}

/// The image cut to `shape`, outside transparent, with soft feathered edges controlled by
/// `softness` (`0.0` = sharp cutout, `1.0` = wide fade toward the center).
pub fn mask_soft(image: &RgbaImage, shape: MaskShape, radius: f32, softness: f32) -> RgbaImage {
    let (w, h) = image.dimensions();
    let aspect = w as f32 / h.max(1) as f32;
    let radius = radius.clamp(0.0, 0.5);
    let softness = softness.clamp(0.0, 1.0);
    if softness <= 0.0 {
        return banded(w, h, |x, y| {
            let u = (x as f32 + 0.5) / w as f32 * 2.0 - 1.0;
            let v = (y as f32 + 0.5) / h as f32 * 2.0 - 1.0;
            let mut p = image.get_pixel(x, y).0;
            if !inside_shape(shape, u, v, aspect, radius) {
                p[3] = 0;
            }
            p
        });
    }
    let min_side = w.min(h).max(1) as f32;
    let feather_px = (softness * min_side * 0.3).max(1.0);
    let smoothstep = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    match shape {
        MaskShape::RoundedCorners => {
            let (hx, hy) = (w as f32 * 0.5, h as f32 * 0.5);
            let (ihx, ihy) = ((hx - 0.5).max(0.5), (hy - 0.5).max(0.5));
            let cr = (radius * min_side).min(ihx).min(ihy);
            banded(w, h, |x, y| {
                let px = (x as f32 + 0.5 - hx).abs();
                let py = (y as f32 + 0.5 - hy).abs();
                let qx = px - (ihx - cr);
                let qy = py - (ihy - cr);
                let dist_out = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - cr;
                let alpha = smoothstep((-dist_out) / feather_px);
                let mut p = image.get_pixel(x, y).0;
                p[3] = (p[3] as f32 * alpha).round() as u8;
                p
            })
        }
        MaskShape::Circle | MaskShape::Ellipse => {
            let (hx, hy) = (w as f32 * 0.5, h as f32 * 0.5);
            let (rx, ry) = if shape == MaskShape::Circle {
                let r = hx.min(hy);
                (r, r)
            } else {
                (hx, hy)
            };
            let fade = (feather_px / rx.min(ry).max(1.0)).clamp(1e-4, 1.0);
            banded(w, h, |x, y| {
                let nx = (x as f32 + 0.5 - hx) / rx.max(1e-6);
                let ny = (y as f32 + 0.5 - hy) / ry.max(1e-6);
                let dist = nx.hypot(ny);
                let alpha = smoothstep((1.0 - dist) / fade);
                let mut p = image.get_pixel(x, y).0;
                p[3] = (p[3] as f32 * alpha).round() as u8;
                p
            })
        }
        MaskShape::Hexagon | MaskShape::Star | MaskShape::Heart => {
            let mut alpha_map = RgbaImage::new(w, h);
            for y in 0..h {
                for x in 0..w {
                    let u = (x as f32 + 0.5) / w as f32 * 2.0 - 1.0;
                    let v = (y as f32 + 0.5) / h as f32 * 2.0 - 1.0;
                    if inside_shape(shape, u, v, aspect, radius) {
                        alpha_map.put_pixel(x, y, Rgba([255, 255, 255, 255]));
                    }
                }
            }
            let soft = blur(&alpha_map, (feather_px * 0.5).max(1.0));
            banded(w, h, |x, y| {
                let mut p = image.get_pixel(x, y).0;
                let a = soft.get_pixel(x, y)[3] as f32 / 255.0;
                p[3] = (p[3] as f32 * a).round() as u8;
                p
            })
        }
    }
}

/// A drop shadow behind the image: the canvas grows by the offset plus the blur, the shadow is
/// the image's silhouette in `color`, softened by `blur` and moved by `offset`.
pub fn drop_shadow(
    image: &RgbaImage,
    offset: (i32, i32),
    softness: f32,
    color: [u8; 4],
    background: [u8; 4],
) -> RgbaImage {
    let margin = (softness * 2.0).ceil() as i32;
    let (w, h) = (image.width() as i32, image.height() as i32);
    let left = margin + (-offset.0).max(0);
    let top = margin + (-offset.1).max(0);
    let out_w = (w + 2 * margin + offset.0.abs()) as u32;
    let out_h = (h + 2 * margin + offset.1.abs()) as u32;
    let mut silhouette = RgbaImage::new(out_w, out_h);
    for (x, y, p) in image.enumerate_pixels() {
        let (sx, sy) = (x as i32 + left + offset.0, y as i32 + top + offset.1);
        let alpha = (u32::from(p[3]) * u32::from(color[3]) / 255) as u8;
        silhouette.put_pixel(sx as u32, sy as u32, Rgba([color[0], color[1], color[2], alpha]));
    }
    let shadow = blur(&silhouette, softness);
    let over = |under: [u8; 4], top: [u8; 4]| -> [u8; 4] {
        let ta = f32::from(top[3]) / 255.0;
        let ua = f32::from(under[3]) / 255.0;
        let a = ta + ua * (1.0 - ta);
        if a <= 0.0 {
            return [0; 4];
        }
        let mix = |t: u8, u: u8| ((f32::from(t) * ta + f32::from(u) * ua * (1.0 - ta)) / a).round() as u8;
        [mix(top[0], under[0]), mix(top[1], under[1]), mix(top[2], under[2]), (a * 255.0).round() as u8]
    };
    banded(out_w, out_h, |x, y| {
        let mut p = over(background, shadow.get_pixel(x, y).0);
        let (ix, iy) = (x as i32 - left, y as i32 - top);
        if (0..w).contains(&ix) && (0..h).contains(&iy) {
            p = over(p, image.get_pixel(ix as u32, iy as u32).0);
        }
        p
    })
}

/// `base` with `mark` scaled to `scale` percent drawn over it at `opacity` percent, in the
/// corner, edge or centre that `anchor` (column and row, 0–2) names, `offset` pixels inwards.
pub fn watermark(
    base: &RgbaImage,
    mark: &RgbaImage,
    anchor: [u32; 2],
    offset: (u32, u32),
    scale: f32,
    opacity: f32,
) -> RgbaImage {
    let (w, h) = (
        ((mark.width() as f32 * scale / 100.0).round() as u32).max(1),
        ((mark.height() as f32 * scale / 100.0).round() as u32).max(1),
    );
    let mut mark = if (w, h) == mark.dimensions() {
        mark.clone()
    } else {
        image::imageops::resize(mark, w, h, image::imageops::FilterType::Lanczos3)
    };
    for p in mark.pixels_mut() {
        p[3] = (f32::from(p[3]) * opacity.clamp(0.0, 100.0) / 100.0).round() as u8;
    }
    let place = |anchor: u32, space: u32, size: u32, inset: u32| -> i64 {
        match anchor {
            0 => i64::from(inset),
            1 => (i64::from(space) - i64::from(size)) / 2,
            _ => i64::from(space) - i64::from(size) - i64::from(inset),
        }
    };
    let mut result = base.clone();
    let x = place(anchor[0], base.width(), w, offset.0);
    let y = place(anchor[1], base.height(), h, offset.1);
    image::imageops::overlay(&mut result, &mark, x, y);
    result
}

/// Solves an 8×8 linear system `A x = b` using Gaussian elimination with partial pivoting.
fn solve_8x8(mut a: [[f64; 8]; 8], mut b: [f64; 8]) -> Option<[f64; 8]> {
    for col in 0..8 {
        let mut pivot_row = col;
        let mut best = a[col][col].abs();
        for (r, row) in a.iter().enumerate().skip(col + 1) {
            let v = row[col].abs();
            if v > best {
                best = v;
                pivot_row = r;
            }
        }
        if best < 1e-12 {
            return None;
        }
        a.swap(col, pivot_row);
        b.swap(col, pivot_row);
        let pivot = a[col][col];
        for r in (col + 1)..8 {
            let factor = a[r][col] / pivot;
            for c in col..8 {
                a[r][c] -= factor * a[col][c];
            }
            b[r] -= factor * b[col];
        }
    }
    let mut x = [0.0f64; 8];
    for r in (0..8).rev() {
        let mut sum = b[r];
        for c in (r + 1)..8 {
            sum -= a[r][c] * x[c];
        }
        x[r] = sum / a[r][r];
    }
    Some(x)
}

/// Warps the quadrilateral given by normalized `corners` (`[TL, TR, BR, BL]` in `0.0..=1.0`) to
/// fill the output image. Returns a copy of `image` if the quadrilateral is degenerate.
pub fn perspective(image: &RgbaImage, corners: [(f32, f32); 4], background: [u8; 4]) -> RgbaImage {
    let (w, h) = image.dimensions();
    if w == 0 || h == 0 {
        return image.clone();
    }
    let wf = w as f64;
    let hf = h as f64;
    let src: [(f64, f64); 4] = corners.map(|(x, y)| (f64::from(x) * wf, f64::from(y) * hf));
    let dst: [(f64, f64); 4] = [(0.0, 0.0), (wf, 0.0), (wf, hf), (0.0, hf)];
    let mut a = [[0.0f64; 8]; 8];
    let mut b = [0.0f64; 8];
    for i in 0..4 {
        let (dx, dy) = dst[i];
        let (sx, sy) = src[i];
        a[2 * i] = [dx, dy, 1.0, 0.0, 0.0, 0.0, -dx * sx, -dy * sx];
        b[2 * i] = sx;
        a[2 * i + 1] = [0.0, 0.0, 0.0, dx, dy, 1.0, -dx * sy, -dy * sy];
        b[2 * i + 1] = sy;
    }
    let Some(h_mat) = solve_8x8(a, b) else {
        return image.clone();
    };
    banded(w, h, |x, y| {
        let (dx, dy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
        let denom = h_mat[6] * dx + h_mat[7] * dy + 1.0;
        if denom.abs() < 1e-8 {
            return background;
        }
        let sx = (h_mat[0] * dx + h_mat[1] * dy + h_mat[2]) / denom - 0.5;
        let sy = (h_mat[3] * dx + h_mat[4] * dy + h_mat[5]) / denom - 0.5;
        sample(image, sx as f32, sy as f32, true).unwrap_or(background)
    })
}

/// Estimates the clockwise rotation angle (in `[-15°, 15°]`) needed to straighten horizontal
/// text or lines by maximizing horizontal projection variance on a downscaled binary mask.
pub fn deskew_angle(image: &RgbaImage) -> f32 {
    let small = crate::pixels::fit_within(image, 360, 360);
    let (w, h) = small.dimensions();
    if w < 8 || h < 8 {
        return 0.0;
    }
    let luma: Vec<f32> = small
        .pixels()
        .map(|p| 0.299 * f32::from(p[0]) + 0.587 * f32::from(p[1]) + 0.114 * f32::from(p[2]))
        .collect();
    let mean = luma.iter().copied().sum::<f32>() / luma.len() as f32;
    let dark: Vec<bool> = luma.iter().map(|&v| v < mean * 0.9).collect();
    let score = |degrees: f32| -> f64 {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
        let bins = (h as usize) * 2;
        let offset = bins as f32 / 2.0;
        let mut hist = vec![0u32; bins];
        for y in 0..h {
            let dy = y as f32 - cy;
            for x in 0..w {
                if !dark[(y * w + x) as usize] {
                    continue;
                }
                let dx = x as f32 - cx;
                let ry = (sin * dx + cos * dy + offset).round() as isize;
                if ry >= 0 && (ry as usize) < bins {
                    hist[ry as usize] += 1;
                }
            }
        }
        let n = hist.len() as f64;
        let avg = hist.iter().map(|&v| f64::from(v)).sum::<f64>() / n;
        hist.iter().map(|&v| (f64::from(v) - avg).powi(2)).sum::<f64>() / n
    };
    let mut best_angle = 0.0f32;
    let mut best_score = score(0.0);
    let mut deg = -15.0f32;
    while deg <= 15.0 {
        let s = score(deg);
        if s > best_score {
            best_score = s;
            best_angle = deg;
        }
        deg += 0.5;
    }
    let start = (best_angle - 0.5).max(-15.0);
    let end = (best_angle + 0.5).min(15.0);
    let mut fine = start;
    while fine <= end {
        let s = score(fine);
        if s > best_score {
            best_score = s;
            best_angle = fine;
        }
        fine += 0.1;
    }
    (best_angle * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbered(w: u32, h: u32) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| Rgba([(x * 10) as u8, (y * 10) as u8, 7, 255]))
    }

    #[test]
    fn watermark_goes_to_its_corner_with_opacity() {
        let base = RgbaImage::from_pixel(20, 10, Rgba([0, 0, 0, 255]));
        let mark = RgbaImage::from_pixel(4, 2, Rgba([255, 255, 255, 255]));
        let marked = watermark(&base, &mark, [2, 2], (1, 1), 100.0, 50.0);
        assert_eq!(marked.get_pixel(18, 8).0[..3], [128, 128, 128]);
        assert_eq!(marked.get_pixel(15, 7).0[..3], [128, 128, 128]);
        assert_eq!(marked.get_pixel(14, 7).0, [0, 0, 0, 255]);
        assert_eq!(marked.get_pixel(19, 9).0, [0, 0, 0, 255]);
        let centred = watermark(&base, &mark, [1, 1], (0, 0), 200.0, 100.0);
        assert_eq!(centred.get_pixel(6, 3).0, [255, 255, 255, 255]);
        assert_eq!(centred.get_pixel(5, 3).0, [0, 0, 0, 255]);
    }

    #[test]
    fn quarter_turns_move_pixels_exactly() {
        let image = numbered(4, 2);
        let turned =
            rotate(&image, Rotation { degrees: 90.0, keep_size: false, smooth: false, background: [0; 4] });
        assert_eq!(turned.dimensions(), (2, 4));
        assert_eq!(turned.get_pixel(1, 0), image.get_pixel(0, 0));
        assert_eq!(turned.get_pixel(0, 3), image.get_pixel(3, 1));
        let same =
            rotate(&image, Rotation { degrees: 0.0, keep_size: true, smooth: true, background: [0; 4] });
        assert_eq!(same, image);
    }

    #[test]
    fn free_rotation_grows_the_canvas_and_fills_corners() {
        let image = RgbaImage::from_pixel(100, 50, Rgba([200, 100, 50, 255]));
        let rotation = Rotation { degrees: 30.0, keep_size: false, smooth: true, background: [1, 2, 3, 4] };
        let turned = rotate(&image, rotation);
        assert_eq!(turned.dimensions(), (112, 93));
        assert_eq!(turned.get_pixel(0, 0).0, [1, 2, 3, 4]);
        assert_eq!(turned.get_pixel(56, 46).0, [200, 100, 50, 255]);
        let kept = rotate(&image, Rotation { keep_size: true, ..rotation });
        assert_eq!(kept.dimensions(), (100, 50));
    }

    #[test]
    fn straighten_levels_the_nearest_axis() {
        assert!((straighten_angle((0.0, 0.0), (100.0, 5.0)) + 2.862).abs() < 0.01);
        assert!((straighten_angle((0.0, 0.0), (-100.0, 5.0)) - 2.862).abs() < 0.01);
        assert!((straighten_angle((0.0, 0.0), (3.0, 100.0)) - 1.718).abs() < 0.01);
        assert_eq!(straighten_angle((0.0, 0.0), (10.0, 0.0)), 0.0);
    }

    #[test]
    fn skew_grows_by_the_shear() {
        let image = RgbaImage::from_pixel(10, 10, Rgba([9, 9, 9, 255]));
        let sheared = skew(&image, 45.0, 0.0, [0; 4]);
        assert_eq!(sheared.dimensions(), (20, 10));
        assert_eq!(sheared.get_pixel(0, 0).0, [9, 9, 9, 255]);
        assert_eq!(sheared.get_pixel(0, 9).0, [0; 4]);
        assert_eq!(sheared.get_pixel(19, 9).0, [9, 9, 9, 255]);
        assert_eq!(sheared.get_pixel(19, 0).0, [0; 4]);
        assert_eq!(skew(&image, 0.0, 0.0, [0; 4]), image);
    }

    #[test]
    fn tile_repeats_with_spacing() {
        let image = numbered(2, 2);
        let tiled = tile(&image, 3, 2, 1, [5, 5, 5, 255]);
        assert_eq!(tiled.dimensions(), (8, 5));
        assert_eq!(tiled.get_pixel(3, 0), image.get_pixel(0, 0));
        assert_eq!(tiled.get_pixel(2, 0).0, [5, 5, 5, 255]);
        assert_eq!(tiled.get_pixel(7, 4), image.get_pixel(1, 1));
    }

    #[test]
    fn tiles_cover_the_image_with_overlap() {
        let split = tiles(10, 6, 3, 2, 0);
        assert_eq!(split.len(), 6);
        assert_eq!(split[0], Crop { x: 0, y: 0, w: 3, h: 3 });
        assert_eq!(split[5], Crop { x: 6, y: 3, w: 4, h: 3 });
        assert_eq!(split.iter().map(|c| u64::from(c.w * c.h)).sum::<u64>(), 60);
        let overlapping = tiles(10, 6, 2, 1, 2);
        assert_eq!(overlapping[0], Crop { x: 0, y: 0, w: 7, h: 6 });
        assert_eq!(overlapping[1], Crop { x: 3, y: 0, w: 7, h: 6 });
    }

    #[test]
    fn frame_layers_surround_the_image() {
        let image = numbered(3, 3);
        let layers = [
            FrameLayer { width: 1, color: [100, 100, 100, 255], style: FrameStyle::Flat },
            FrameLayer { width: 2, color: [100, 0, 0, 255], style: FrameStyle::Raised },
        ];
        let framed = frame(&image, &layers);
        assert_eq!(framed.dimensions(), (9, 9));
        assert_eq!(framed.get_pixel(3, 3), image.get_pixel(0, 0));
        assert_eq!(framed.get_pixel(2, 4).0, [100, 100, 100, 255]);
        assert_eq!(framed.get_pixel(0, 4).0, [135, 0, 0, 255]);
        assert_eq!(framed.get_pixel(8, 4).0, [60, 0, 0, 255]);
    }

    #[test]
    fn masks_clear_the_outside() {
        let image = RgbaImage::from_pixel(40, 40, Rgba([10, 20, 30, 255]));
        for shape in
            [MaskShape::Circle, MaskShape::Ellipse, MaskShape::Hexagon, MaskShape::Star, MaskShape::Heart]
        {
            let cut = mask(&image, shape, 0.2);
            assert_eq!(cut.get_pixel(0, 0)[3], 0, "{shape:?} corner");
            assert_eq!(cut.get_pixel(20, 22)[3], 255, "{shape:?} centre");
        }
        let rounded = mask(&image, MaskShape::RoundedCorners, 0.25);
        assert_eq!(rounded.get_pixel(0, 0)[3], 0);
        assert_eq!(rounded.get_pixel(20, 0)[3], 255);
        assert_eq!(rounded.get_pixel(0, 20)[3], 255);
    }

    #[test]
    fn mask_soft_feathers_edges_to_transparent() {
        let image = RgbaImage::from_pixel(100, 80, Rgba([120, 180, 90, 255]));
        // Straight rectangular feather: edge fades to transparent while center stays opaque.
        let rect = mask_soft(&image, MaskShape::RoundedCorners, 0.0, 0.5);
        assert_eq!(rect.get_pixel(0, 40)[3], 0);
        assert_eq!(rect.get_pixel(99, 40)[3], 0);
        assert_eq!(rect.get_pixel(50, 0)[3], 0);
        let mid = rect.get_pixel(2, 40)[3];
        assert!(mid > 0 && mid < 255, "expected feathered alpha, got {mid}");
        assert_eq!(rect.get_pixel(50, 40)[3], 255);

        // Even at 100% softness, the center stays fully opaque and the fade stays on the borders.
        let full = mask_soft(&image, MaskShape::RoundedCorners, 0.0, 1.0);
        assert_eq!(full.get_pixel(0, 40)[3], 0);
        assert_eq!(full.get_pixel(25, 40)[3], 255);
        assert_eq!(full.get_pixel(50, 25)[3], 255);
        assert_eq!(full.get_pixel(50, 40)[3], 255);

        // Radial feather on ellipse and blurred feather on star keep center opaque and corners clear.
        let ellipse = mask_soft(&image, MaskShape::Ellipse, 0.0, 0.4);
        assert_eq!(ellipse.get_pixel(0, 0)[3], 0);
        assert_eq!(ellipse.get_pixel(50, 40)[3], 255);
        let star = mask_soft(&image, MaskShape::Star, 0.0, 0.3);
        assert_eq!(star.get_pixel(0, 0)[3], 0);
        assert_eq!(star.get_pixel(50, 40)[3], 255);

        // Existing transparency inside the image is preserved.
        let mut partial = image;
        partial.put_pixel(50, 40, Rgba([120, 180, 90, 100]));
        assert_eq!(mask_soft(&partial, MaskShape::RoundedCorners, 0.0, 0.5).get_pixel(50, 40)[3], 100);
    }

    #[test]
    fn shadow_grows_the_canvas_and_keeps_the_image_on_top() {
        let image = RgbaImage::from_pixel(10, 10, Rgba([200, 0, 0, 255]));
        let shadowed = drop_shadow(&image, (4, 4), 2.0, [0, 0, 0, 255], [255, 255, 255, 255]);
        assert_eq!(shadowed.dimensions(), (22, 22));
        assert_eq!(shadowed.get_pixel(4, 4).0, [200, 0, 0, 255]);
        assert!(shadowed.get_pixel(15, 15)[0] < 128, "shadow below and right");
        assert_eq!(shadowed.get_pixel(0, 21).0, [255, 255, 255, 255]);
    }

    #[test]
    fn perspective_identity_matches_input() {
        let image = numbered(16, 12);
        let identity = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        assert_eq!(perspective(&image, identity, [0; 4]), image);
    }

    #[test]
    fn deskew_detects_tilted_horizontal_lines() {
        let mut base = RgbaImage::from_pixel(120, 80, Rgba([255, 255, 255, 255]));
        for y in (10..70).step_by(12) {
            for x in 10..110 {
                base.put_pixel(x, y, Rgba([0, 0, 0, 255]));
                base.put_pixel(x, y + 1, Rgba([0, 0, 0, 255]));
            }
        }
        let tilted = rotate(
            &base,
            Rotation { degrees: -5.0, keep_size: false, smooth: true, background: [255, 255, 255, 255] },
        );
        let correction = deskew_angle(&tilted);
        assert!((correction - 5.0).abs() <= 1.0, "expected ~5.0°, got {correction}°");
    }
}
