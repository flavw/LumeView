use crate::backend::{self, Error};
use image::{Rgba, RgbaImage};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone)]
pub enum Input {
    File(PathBuf),
    Opened { pixels: Arc<RgbaImage>, name: String },
}
impl Input {
    pub fn name(&self) -> String {
        match self {
            Self::File(path) => path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            Self::Opened { name, .. } => format!("{} · {}", name, crate::i18n::t("Opened image")),
        }
    }
    pub fn description(&self) -> String {
        match self {
            Self::File(path) => path.display().to_string(),
            _ => self.name(),
        }
    }
}

// Keep inputs and output together within a predictable memory budget.
const MAX_BYTES: u64 = 512 * 1024 * 1024;

pub fn create(files: &[Input], vertical: bool, gap: u32, color: [u8; 3]) -> backend::Result<RgbaImage> {
    if files.len() < 2 {
        return Err(Error::Message("Select at least two images."));
    }
    let mut images = Vec::new();
    let mut input_bytes = 0u64;
    for file in files {
        let pixels = match file {
            Input::File(path) => backend::load(path)?.pixels,
            Input::Opened { pixels, .. } => pixels.clone(),
        };
        input_bytes = input_bytes
            .checked_add(pixels.as_raw().len() as u64)
            .ok_or(Error::Message("The panorama is too large (512 MiB memory limit)."))?;
        if input_bytes > MAX_BYTES {
            return Err(Error::Message("The panorama is too large (512 MiB memory limit)."));
        }
        images.push(pixels);
    }
    let refs: Vec<_> = images.iter().map(|im| im.as_ref()).collect();
    compose(&refs, vertical, gap, color, input_bytes)
}

/// Layout mode of a photo collage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollageMode {
    Grid,
    VerticalStrips,
    HorizontalStrips,
}

/// Joins `files` into a collage using `mode`: a `columns` × `rows` grid with optional `gap`,
/// outer `margin` and `color` background, or a single row/column of up to 12 central strips
/// keeping `strip_percent` (5–100) of each image's center.
#[allow(clippy::too_many_arguments)]
pub fn create_collage(
    files: &[Input],
    mode: CollageMode,
    columns: u32,
    rows: u32,
    strip_percent: u32,
    gap: u32,
    margin: u32,
    color: [u8; 3],
    crop_to_fill: bool,
) -> backend::Result<RgbaImage> {
    let cols = columns.max(1);
    let rws = rows.max(1);
    let capacity = match mode {
        CollageMode::Grid => (cols as usize).saturating_mul(rws as usize),
        CollageMode::VerticalStrips | CollageMode::HorizontalStrips => 12,
    };
    if files.len() < 2 {
        return Err(Error::Message("Select at least two images."));
    }
    let mut images = Vec::new();
    let mut input_bytes = 0u64;
    for file in files.iter().take(capacity) {
        let pixels = match file {
            Input::File(path) => backend::load(path)?.pixels,
            Input::Opened { pixels, .. } => pixels.clone(),
        };
        input_bytes = input_bytes
            .checked_add(pixels.as_raw().len() as u64)
            .ok_or(Error::Message("The panorama is too large (512 MiB memory limit)."))?;
        if input_bytes > MAX_BYTES {
            return Err(Error::Message("The panorama is too large (512 MiB memory limit)."));
        }
        images.push(pixels);
    }
    let refs: Vec<_> = images.iter().map(|im| im.as_ref()).collect();
    match mode {
        CollageMode::Grid => {
            compose_collage(&refs, cols, rws, gap, margin, color, crop_to_fill, input_bytes)
        }
        CollageMode::VerticalStrips => {
            compose_strips(&refs, false, strip_percent, gap, margin, color, input_bytes)
        }
        CollageMode::HorizontalStrips => {
            compose_strips(&refs, true, strip_percent, gap, margin, color, input_bytes)
        }
    }
}

fn compose_strips(
    images: &[&RgbaImage],
    horizontal: bool,
    strip_percent: u32,
    gap: u32,
    margin: u32,
    color: [u8; 3],
    input_bytes: u64,
) -> backend::Result<RgbaImage> {
    if images.len() < 2 {
        return Err(Error::Message("Select at least two images."));
    }
    let used = &images[..images.len().min(12)];
    let pct = f64::from(strip_percent.clamp(5, 100)) / 100.0;

    let mut target_cross = 0u32;
    for image in used {
        let (w, h) = image.dimensions();
        if w == 0 || h == 0 {
            return Err(Error::Message("Invalid dimensions"));
        }
        target_cross = target_cross.max(if horizontal { w } else { h });
    }

    // Crop each image to the central `pct` along the stacking axis, then compute its scaled size.
    let mut slices: Vec<(u32, u32, u32, u32, u32, u32)> = Vec::with_capacity(used.len());
    let mut along_sum = 0u64;
    for image in used {
        let (w, h) = image.dimensions();
        let (cx, cy, cw, ch) = if horizontal {
            let ch = ((f64::from(h) * pct).round() as u32).clamp(1, h);
            (0, (h - ch) / 2, w, ch)
        } else {
            let cw = ((f64::from(w) * pct).round() as u32).clamp(1, w);
            ((w - cw) / 2, 0, cw, h)
        };
        let scaled_along = if horizontal {
            ((f64::from(ch) * f64::from(target_cross) / f64::from(cw)).round() as u32).max(1)
        } else {
            ((f64::from(cw) * f64::from(target_cross) / f64::from(ch)).round() as u32).max(1)
        };
        along_sum += u64::from(scaled_along);
        slices.push((cx, cy, cw, ch, scaled_along, target_cross));
    }

    let gap_pad = u64::from(gap)
        .checked_mul((used.len() - 1) as u64)
        .ok_or(Error::Message("The panorama is too large (512 MiB memory limit)."))?;
    let margin_pad = u64::from(margin)
        .checked_mul(2)
        .ok_or(Error::Message("The panorama is too large (512 MiB memory limit)."))?;
    let budget = MAX_BYTES.saturating_sub(input_bytes).min(256 * 1024 * 1024).max(4 * 1024 * 1024);

    let (raw_w, raw_h) = if horizontal {
        (margin_pad + u64::from(target_cross), margin_pad + gap_pad + along_sum)
    } else {
        (margin_pad + gap_pad + along_sum, margin_pad + u64::from(target_cross))
    };

    let mut scale = 1.0_f64;
    if raw_w.checked_mul(raw_h).and_then(|n| n.checked_mul(4)).is_none_or(|n| n > budget) {
        let denom = (u64::from(target_cross) as f64) * (along_sum as f64);
        if denom > 0.0 {
            scale = (((budget / 4) as f64) / denom).sqrt().min(1.0);
        }
    }

    if scale < 1.0 {
        target_cross = ((f64::from(target_cross) * scale).floor() as u32).max(1);
        along_sum = 0;
        for slice in &mut slices {
            slice.4 = ((f64::from(slice.4) * scale).floor() as u32).max(1);
            slice.5 = target_cross;
            along_sum += u64::from(slice.4);
        }
    }

    let w = u32::try_from(if horizontal {
        margin_pad + u64::from(target_cross)
    } else {
        margin_pad + gap_pad + along_sum
    })
    .map_err(|_| Error::Message("The panorama is too large (512 MiB memory limit)."))?;
    let h = u32::try_from(if horizontal {
        margin_pad + gap_pad + along_sum
    } else {
        margin_pad + u64::from(target_cross)
    })
    .map_err(|_| Error::Message("The panorama is too large (512 MiB memory limit)."))?;
    let out_bytes = u64::from(w)
        .checked_mul(u64::from(h))
        .and_then(|n| n.checked_mul(4))
        .ok_or(Error::Message("The panorama is too large (512 MiB memory limit)."))?;
    if out_bytes.checked_add(input_bytes).is_none_or(|n| n > MAX_BYTES) {
        return Err(Error::Message("The panorama is too large (512 MiB memory limit)."));
    }

    let mut output = RgbaImage::from_pixel(w, h, Rgba([color[0], color[1], color[2], 255]));
    let mut offset = margin;
    for (image, (cx, cy, cw, ch, along, cross)) in used.iter().zip(slices) {
        let cropped = image::imageops::crop_imm(*image, cx, cy, cw, ch).to_image();
        let (dst_w, dst_h) = if horizontal { (cross, along) } else { (along, cross) };
        let placed = if (cropped.width(), cropped.height()) == (dst_w, dst_h) {
            cropped
        } else {
            image::imageops::resize(&cropped, dst_w, dst_h, image::imageops::FilterType::Lanczos3)
        };
        let (x, y) = if horizontal { (margin, offset) } else { (offset, margin) };
        image::imageops::overlay(&mut output, &placed, i64::from(x), i64::from(y));
        offset = offset.saturating_add(along).saturating_add(gap);
    }
    Ok(output)
}

#[allow(clippy::too_many_arguments)]
fn compose_collage(
    images: &[&RgbaImage],
    columns: u32,
    rows: u32,
    gap: u32,
    margin: u32,
    color: [u8; 3],
    crop_to_fill: bool,
    input_bytes: u64,
) -> backend::Result<RgbaImage> {
    if images.len() < 2 {
        return Err(Error::Message("Select at least two images."));
    }
    let cols = columns.max(1);
    let rws = rows.max(1);
    let capacity = (cols as usize).saturating_mul(rws as usize);
    let used = &images[..images.len().min(capacity)];

    let mut cell_w = 0u32;
    let mut cell_h = 0u32;
    for image in used {
        let (w, h) = image.dimensions();
        if w == 0 || h == 0 {
            return Err(Error::Message("Invalid dimensions"));
        }
        cell_w = cell_w.max(w);
        cell_h = cell_h.max(h);
    }

    let pad_x = u64::from(margin)
        .checked_mul(2)
        .and_then(|n| n.checked_add(u64::from(gap).checked_mul(u64::from(cols - 1))?))
        .ok_or(Error::Message("The panorama is too large (512 MiB memory limit)."))?;
    let pad_y = u64::from(margin)
        .checked_mul(2)
        .and_then(|n| n.checked_add(u64::from(gap).checked_mul(u64::from(rws - 1))?))
        .ok_or(Error::Message("The panorama is too large (512 MiB memory limit)."))?;

    let budget = MAX_BYTES.saturating_sub(input_bytes).min(256 * 1024 * 1024).max(4 * 1024 * 1024);
    let raw_w = pad_x + u64::from(cols) * u64::from(cell_w);
    let raw_h = pad_y + u64::from(rws) * u64::from(cell_h);
    if raw_w.checked_mul(raw_h).and_then(|n| n.checked_mul(4)).is_none_or(|n| n > budget) {
        let max_px = (budget / 4) as f64;
        let denom = (u64::from(cols) * u64::from(cell_w)) as f64 * (u64::from(rws) * u64::from(cell_h)) as f64;
        if denom > 0.0 {
            let scale = (max_px / denom).sqrt().min(1.0);
            cell_w = ((cell_w as f64 * scale).floor() as u32).max(1);
            cell_h = ((cell_h as f64 * scale).floor() as u32).max(1);
        }
    }

    let w = u32::try_from(pad_x + u64::from(cols) * u64::from(cell_w))
        .map_err(|_| Error::Message("The panorama is too large (512 MiB memory limit)."))?;
    let h = u32::try_from(pad_y + u64::from(rws) * u64::from(cell_h))
        .map_err(|_| Error::Message("The panorama is too large (512 MiB memory limit)."))?;
    let out_bytes = u64::from(w)
        .checked_mul(u64::from(h))
        .and_then(|n| n.checked_mul(4))
        .ok_or(Error::Message("The panorama is too large (512 MiB memory limit)."))?;
    if out_bytes.checked_add(input_bytes).is_none_or(|n| n > MAX_BYTES) {
        return Err(Error::Message("The panorama is too large (512 MiB memory limit)."));
    }

    let mut output = RgbaImage::from_pixel(w, h, Rgba([color[0], color[1], color[2], 255]));
    for (index, image) in used.iter().enumerate() {
        let col = (index as u32) % cols;
        let row = (index as u32) / cols;
        let x = margin + col * (cell_w + gap);
        let y = margin + row * (cell_h + gap);
        let (iw, ih) = image.dimensions();
        if crop_to_fill {
            let placed = if iw == cell_w && ih == cell_h {
                (*image).clone()
            } else {
                let scale = (f64::from(cell_w) / f64::from(iw)).max(f64::from(cell_h) / f64::from(ih));
                let sw = ((f64::from(iw) * scale).round() as u32).max(cell_w);
                let sh = ((f64::from(ih) * scale).round() as u32).max(cell_h);
                let resized =
                    image::imageops::resize(*image, sw, sh, image::imageops::FilterType::Lanczos3);
                image::imageops::crop_imm(&resized, (sw - cell_w) / 2, (sh - cell_h) / 2, cell_w, cell_h)
                    .to_image()
            };
            image::imageops::overlay(&mut output, &placed, i64::from(x), i64::from(y));
        } else {
            let fitted = crate::pixels::fit_within(*image, cell_w, cell_h);
            let tx = x + (cell_w - fitted.width()) / 2;
            let ty = y + (cell_h - fitted.height()) / 2;
            image::imageops::overlay(&mut output, &fitted, i64::from(tx), i64::from(ty));
        }
    }
    Ok(output)
}

fn compose(
    images: &[&RgbaImage],
    vertical: bool,
    gap: u32,
    color: [u8; 3],
    input_bytes: u64,
) -> backend::Result<RgbaImage> {
    if images.len() < 2 {
        return Err(Error::Message("Select at least two images."));
    }
    let mut along = u64::from(gap)
        .checked_mul((images.len() - 1) as u64)
        .ok_or(Error::Message("The panorama is too large (512 MiB memory limit)."))?;
    let mut across = 0u32;
    for image in images {
        let (w, h) = image.dimensions();
        if w == 0 || h == 0 {
            return Err(Error::Message("Invalid dimensions"));
        }
        along = along
            .checked_add(u64::from(if vertical { h } else { w }))
            .ok_or(Error::Message("The panorama is too large (512 MiB memory limit)."))?;
        across = across.max(if vertical { w } else { h });
    }
    let along = u32::try_from(along)
        .map_err(|_| Error::Message("The panorama is too large (512 MiB memory limit)."))?;
    let (w, h) = if vertical { (across, along) } else { (along, across) };
    let bytes = u64::from(w)
        .checked_mul(u64::from(h))
        .and_then(|n| n.checked_mul(4))
        .ok_or(Error::Message("The panorama is too large (512 MiB memory limit)."))?;
    if bytes.checked_add(input_bytes).is_none_or(|n| n > MAX_BYTES) {
        return Err(Error::Message("The panorama is too large (512 MiB memory limit)."));
    }
    let mut output = RgbaImage::from_pixel(w, h, Rgba([color[0], color[1], color[2], 255]));
    let mut offset = 0u32;
    for (index, image) in images.iter().enumerate() {
        let (x, y) =
            if vertical { ((w - image.width()) / 2, offset) } else { (offset, (h - image.height()) / 2) };
        image::imageops::replace(&mut output, *image, i64::from(x), i64::from(y));
        if index + 1 < images.len() {
            offset += if vertical { image.height() } else { image.width() };
            offset += gap;
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_gap_and_alpha_preserve_pixels() {
        let a = RgbaImage::from_pixel(2, 2, Rgba([255, 0, 0, 80]));
        let b = RgbaImage::from_pixel(1, 4, Rgba([0, 255, 0, 255]));
        let out = compose(&[&a, &b], false, 1, [10, 20, 30], 0).unwrap();
        assert_eq!(out.dimensions(), (4, 4));
        assert_eq!(*out.get_pixel(0, 1), Rgba([255, 0, 0, 80]));
        assert_eq!(*out.get_pixel(2, 2), Rgba([10, 20, 30, 255]));
        assert_eq!(*out.get_pixel(3, 3), Rgba([0, 255, 0, 255]));
        let out = compose(&[&a, &b], true, 0, [0, 0, 0], 0).unwrap();
        assert_eq!(out.dimensions(), (2, 6));
        assert_eq!(*out.get_pixel(0, 2), Rgba([0, 255, 0, 255]));
    }
    #[test]
    fn opened_image_uses_current_pixels_without_a_disk_file() {
        let pixels = Arc::new(RgbaImage::from_pixel(2, 3, Rgba([12, 34, 56, 255])));
        let source = Input::Opened { pixels, name: "clipboard".into() };
        let output = create(&[source.clone(), source], false, 0, [0, 0, 0]).unwrap();
        assert_eq!(output.dimensions(), (4, 3));
        assert_eq!(*output.get_pixel(3, 2), Rgba([12, 34, 56, 255]));
    }
    #[test]
    fn rejects_huge_gap_and_missing_images() {
        let a = RgbaImage::new(2, 2);
        assert!(compose(&[&a, &a], false, u32::MAX, [0, 0, 0], 0).is_err());
        assert!(compose(&[&a], true, 0, [0, 0, 0], 0).is_err());
    }
    #[test]
    fn collage_builds_grid_with_gap_margin_and_fit_or_fill() {
        let a = RgbaImage::from_pixel(4, 2, Rgba([255, 0, 0, 255]));
        let b = RgbaImage::from_pixel(2, 4, Rgba([0, 255, 0, 255]));
        let c = RgbaImage::from_pixel(4, 4, Rgba([0, 0, 255, 255]));
        let out = compose_collage(&[&a, &b, &c], 2, 2, 2, 1, [10, 20, 30], true, 0).unwrap();
        assert_eq!(out.dimensions(), (12, 12));
        assert_eq!(*out.get_pixel(0, 0), Rgba([10, 20, 30, 255])); // outer margin
        assert_eq!(*out.get_pixel(5, 2), Rgba([10, 20, 30, 255])); // horizontal gap
        assert_eq!(*out.get_pixel(2, 2), Rgba([255, 0, 0, 255])); // cell (0,0)
        assert_eq!(*out.get_pixel(8, 2), Rgba([0, 255, 0, 255])); // cell (1,0)
        assert_eq!(*out.get_pixel(2, 8), Rgba([0, 0, 255, 255])); // cell (0,1)
        assert_eq!(*out.get_pixel(8, 8), Rgba([10, 20, 30, 255])); // empty cell (1,1)

        let fit = compose_collage(&[&a, &b], 2, 1, 0, 0, [5, 5, 5], false, 0).unwrap();
        assert_eq!(fit.dimensions(), (8, 4));
        assert_eq!(*fit.get_pixel(0, 0), Rgba([5, 5, 5, 255])); // letterbox above wide image
        assert_eq!(*fit.get_pixel(0, 2), Rgba([255, 0, 0, 255]));
    }
    #[test]
    fn collage_strips_take_central_percent_vertically_and_horizontally() {
        let wide = RgbaImage::from_fn(100, 20, |x, _| {
            if (31..69).contains(&x) { Rgba([255, 0, 0, 255]) } else { Rgba([0, 0, 0, 255]) }
        });
        let v = compose_strips(&[&wide, &wide], false, 38, 4, 2, [10, 20, 30], 0).unwrap();
        assert_eq!(v.dimensions(), (2 * 38 + 4 + 2 * 2, 20 + 2 * 2));
        assert_eq!(*v.get_pixel(2, 10), Rgba([255, 0, 0, 255]));
        assert_eq!(*v.get_pixel(40, 10), Rgba([10, 20, 30, 255]));

        let tall = RgbaImage::from_fn(20, 100, |_, y| {
            if (31..69).contains(&y) { Rgba([0, 255, 0, 255]) } else { Rgba([0, 0, 0, 255]) }
        });
        let h = compose_strips(&[&tall, &tall], true, 38, 4, 2, [10, 20, 30], 0).unwrap();
        assert_eq!(h.dimensions(), (20 + 2 * 2, 2 * 38 + 4 + 2 * 2));
        assert_eq!(*h.get_pixel(10, 2), Rgba([0, 255, 0, 255]));
        assert_eq!(*h.get_pixel(10, 40), Rgba([10, 20, 30, 255]));
    }
}
