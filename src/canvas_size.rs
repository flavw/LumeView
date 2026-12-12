use crate::{backend, error::Error, i18n::t, preferences};
use eframe::egui;
use image::RgbaImage;

const SCREEN_DPI: f64 = 96.0;
const CM_PER_INCH: f64 = 2.54;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Unit {
    Pixels,
    Percent,
    Inches,
    Centimeters,
}

impl Unit {
    const ALL: [Self; 4] = [Self::Pixels, Self::Percent, Self::Inches, Self::Centimeters];

    fn label(self) -> String {
        match self {
            Self::Pixels => t("Pixels"),
            Self::Percent => t("Percent"),
            Self::Inches => t("Inches"),
            Self::Centimeters => t("cm"),
        }
    }

    fn suffix(self) -> String {
        match self {
            Self::Pixels => "px".to_owned(),
            Self::Percent => "%".to_owned(),
            Self::Inches => t("Inches"),
            Self::Centimeters => "cm".to_owned(),
        }
    }

    fn from_pixels(self, pixels: f64, original: u32) -> f64 {
        match self {
            Self::Pixels => pixels,
            Self::Percent => pixels * 100.0 / f64::from(original.max(1)),
            Self::Inches => pixels / SCREEN_DPI,
            Self::Centimeters => pixels * CM_PER_INCH / SCREEN_DPI,
        }
    }

    fn to_pixels(self, value: f64, original: u32) -> f64 {
        match self {
            Self::Pixels => value,
            Self::Percent => value * f64::from(original) / 100.0,
            Self::Inches => value * SCREEN_DPI,
            Self::Centimeters => value * SCREEN_DPI / CM_PER_INCH,
        }
    }

    fn format_value(self, value: f64) -> String {
        match self {
            Self::Pixels => format!("{}", value.round() as i64),
            Self::Percent | Self::Inches | Self::Centimeters => {
                let rounded = (value * 100.0).round() / 100.0;
                let text = format!("{rounded:.2}");
                let trimmed = text.trim_end_matches('0').trim_end_matches('.');
                if trimmed == "-0" { "0".to_owned() } else { trimmed.to_owned() }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ExtensionColor {
    Transparent,
    White,
    Black,
    Gray,
    Blurred,
    Other,
}

impl ExtensionColor {
    const ALL: [Self; 6] = [
        Self::Transparent,
        Self::White,
        Self::Black,
        Self::Gray,
        Self::Blurred,
        Self::Other,
    ];

    fn label(self) -> String {
        match self {
            Self::Transparent => t("Transparent"),
            Self::White => t("White"),
            Self::Black => t("Black"),
            Self::Gray => t("Gray"),
            Self::Blurred => t("Blurred image"),
            Self::Other => t("Other"),
        }
    }

    fn preset_rgb(self) -> Option<[u8; 3]> {
        match self {
            Self::White => Some([255, 255, 255]),
            Self::Black => Some([0, 0, 0]),
            Self::Gray => Some([128, 128, 128]),
            Self::Transparent | Self::Blurred | Self::Other => None,
        }
    }
}

pub struct Dialog {
    original: (u32, u32),
    width: String,
    height: String,
    width_unit: Unit,
    height_unit: Unit,
    relative: bool,
    anchor: [usize; 2],
    extension: ExtensionColor,
    color: [u8; 3],
}

pub struct Change {
    size: (u32, u32),
    anchor: [usize; 2],
    fill: [u8; 4],
    /// Fill the new area with a blurred copy of the image stretched over the whole canvas.
    blurred: bool,
}

pub enum Action {
    Apply(Change),
    Cancel,
}

impl Dialog {
    pub fn new(original: (u32, u32)) -> Self {
        Self {
            original,
            width: original.0.to_string(),
            height: original.1.to_string(),
            width_unit: Unit::Pixels,
            height_unit: Unit::Pixels,
            relative: false,
            anchor: [1, 1],
            extension: ExtensionColor::Transparent,
            color: [255; 3],
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        ui.set_width(430.0);
        let (orig_w, orig_h) = self.original;
        let current_size = self.dimensions();
        let valid_change = current_size.filter(|&size| size != self.original);
        let mut clicked_ok = false;
        let mut clicked_cancel = false;

        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(330.0);

                // Current Size section
                egui::Frame::group(ui.style()).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.strong(format!("{}: {}", t("Current size"), format_memory(orig_w, orig_h)));
                    ui.add_space(4.0);
                    egui::Grid::new("canvas_current_size")
                        .num_columns(2)
                        .spacing([10.0, 4.0])
                        .show(ui, |ui| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.set_min_width(72.0);
                                ui.label(format!("{}:", t("Width")));
                            });
                            let w_val = self.width_unit.from_pixels(f64::from(orig_w), orig_w);
                            ui.label(format!(
                                "{} {}",
                                self.width_unit.format_value(w_val),
                                self.width_unit.suffix()
                            ));
                            ui.end_row();

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.set_min_width(72.0);
                                ui.label(format!("{}:", t("Height")));
                            });
                            let h_val = self.height_unit.from_pixels(f64::from(orig_h), orig_h);
                            ui.label(format!(
                                "{} {}",
                                self.height_unit.format_value(h_val),
                                self.height_unit.suffix()
                            ));
                            ui.end_row();
                        });
                });

                ui.add_space(6.0);

                // New Size section
                egui::Frame::group(ui.style()).inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let new_mem = current_size
                        .map(|(w, h)| format_memory(w, h))
                        .unwrap_or_else(|| "—".to_owned());
                    ui.strong(format!("{}: {new_mem}", t("New size")));
                    ui.add_space(4.0);

                    let previous = self.dimensions().unwrap_or(self.original);
                    egui::Grid::new("canvas_new_size")
                        .num_columns(3)
                        .spacing([8.0, 6.0])
                        .show(ui, |ui| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.set_min_width(72.0);
                                ui.label(format!("{}:", t("Width")));
                            });
                            ui.add(egui::TextEdit::singleline(&mut self.width).desired_width(82.0));
                            let old_unit = self.width_unit;
                            egui::ComboBox::from_id_salt("canvas_width_unit")
                                .width(110.0)
                                .selected_text(self.width_unit.label())
                                .show_ui(ui, |ui| {
                                    for unit in Unit::ALL {
                                        ui.selectable_value(&mut self.width_unit, unit, unit.label());
                                    }
                                });
                            if self.width_unit != old_unit {
                                let px = if self.relative {
                                    f64::from(previous.0) - f64::from(orig_w)
                                } else {
                                    f64::from(previous.0)
                                };
                                let converted = self.width_unit.from_pixels(px, orig_w);
                                self.width = self.width_unit.format_value(converted);
                            }
                            ui.end_row();

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.set_min_width(72.0);
                                ui.label(format!("{}:", t("Height")));
                            });
                            ui.add(egui::TextEdit::singleline(&mut self.height).desired_width(82.0));
                            let old_unit = self.height_unit;
                            egui::ComboBox::from_id_salt("canvas_height_unit")
                                .width(110.0)
                                .selected_text(self.height_unit.label())
                                .show_ui(ui, |ui| {
                                    for unit in Unit::ALL {
                                        ui.selectable_value(&mut self.height_unit, unit, unit.label());
                                    }
                                });
                            if self.height_unit != old_unit {
                                let px = if self.relative {
                                    f64::from(previous.1) - f64::from(orig_h)
                                } else {
                                    f64::from(previous.1)
                                };
                                let converted = self.height_unit.from_pixels(px, orig_h);
                                self.height = self.height_unit.format_value(converted);
                            }
                            ui.end_row();

                            ui.label("");
                            if ui.checkbox(&mut self.relative, t("Relative")).changed() {
                                let w_px = if self.relative {
                                    f64::from(previous.0) - f64::from(orig_w)
                                } else {
                                    f64::from(previous.0)
                                };
                                let h_px = if self.relative {
                                    f64::from(previous.1) - f64::from(orig_h)
                                } else {
                                    f64::from(previous.1)
                                };
                                self.width =
                                    self.width_unit.format_value(self.width_unit.from_pixels(w_px, orig_w));
                                self.height =
                                    self.height_unit.format_value(self.height_unit.from_pixels(h_px, orig_h));
                            }
                            ui.label("");
                            ui.end_row();
                        });

                    ui.add_space(6.0);

                    let size = self.dimensions();
                    let direction = anchor_directions(self.original, size.unwrap_or(self.original));
                    let grid_side = 96.0_f32;
                    let anchor_text = format!("{}:", t("Anchor"));
                    let label_w = ui.fonts(|f| {
                        f.layout_no_wrap(
                            anchor_text.clone(),
                            egui::TextStyle::Body.resolve(ui.style()),
                            ui.visuals().text_color(),
                        )
                        .size()
                        .x
                    });
                    let gap = 8.0_f32;
                    let leading = ((ui.available_width() - (label_w + gap + grid_side)) * 0.5).max(0.0);
                    ui.horizontal_top(|ui| {
                        ui.add_space(leading);
                        ui.label(anchor_text);
                        ui.add_space(gap - ui.spacing().item_spacing.x);
                        self.anchor_grid(ui, direction);
                    });
                });
            });

            ui.add_space(8.0);

            // Right-side OK / Cancel column like Photoshop
            ui.vertical(|ui| {
                ui.add_space(4.0);
                let button_size = egui::vec2(84.0, 26.0);
                if ui.add_enabled(valid_change.is_some(), egui::Button::new(t("OK")).min_size(button_size)).clicked() {
                    clicked_ok = true;
                }
                ui.add_space(6.0);
                if ui.add(egui::Button::new(t("Cancel")).min_size(button_size)).clicked() {
                    clicked_cancel = true;
                }
            });
        });

        ui.add_space(8.0);

        // Bottom Canvas extension color row
        let grows = current_size.is_none_or(|(w, h)| w >= orig_w || h >= orig_h);
        ui.add_enabled_ui(grows, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("{}:", t("Canvas extension color")));
                let prev_ext = self.extension;
                egui::ComboBox::from_id_salt("canvas_extension_color")
                    .width(140.0)
                    .selected_text(self.extension.label())
                    .show_ui(ui, |ui| {
                        for preset in ExtensionColor::ALL {
                            ui.selectable_value(&mut self.extension, preset, preset.label());
                        }
                    });
                if self.extension != prev_ext {
                    if let Some(rgb) = self.extension.preset_rgb() {
                        self.color = rgb;
                    }
                }
                let before_color = self.color;
                let show_swatch = !matches!(self.extension, ExtensionColor::Transparent | ExtensionColor::Blurred);
                ui.add_enabled_ui(show_swatch, |ui| {
                    preferences::color_swatch(ui, "", &mut self.color);
                });
                if self.color != before_color {
                    self.extension = ExtensionColor::Other;
                }
            });
        });

        if current_size.is_some_and(|(w, h)| w < orig_w || h < orig_h) {
            ui.add_space(4.0);
            ui.small(t("Areas outside the new canvas will be cropped."));
        }
        if current_size.is_none() {
            ui.add_space(4.0);
            ui.small(t("Use dimensions from 1 to 30,000 px and up to 100 megapixels."));
        }

        if clicked_cancel {
            return Some(Action::Cancel);
        }
        if clicked_ok {
            let size = valid_change?;
            let blurred = self.extension == ExtensionColor::Blurred;
            let fill = match self.extension {
                ExtensionColor::Transparent | ExtensionColor::Blurred => [0; 4],
                ExtensionColor::White => [255, 255, 255, 255],
                ExtensionColor::Black => [0, 0, 0, 255],
                ExtensionColor::Gray => [128, 128, 128, 255],
                ExtensionColor::Other => [self.color[0], self.color[1], self.color[2], 255],
            };
            return Some(Action::Apply(Change { size, anchor: self.anchor, fill, blurred }));
        }
        None
    }

    fn anchor_grid(&mut self, ui: &mut egui::Ui, direction: egui::Vec2) -> egui::Rect {
        let cell_size = 32.0_f32;
        let total = egui::vec2(cell_size * 3.0, cell_size * 3.0);
        let columns = ["Left", "Center", "Right"];
        let rows = ["Top", "Middle", "Bottom"];
        let border = ui.visuals().widgets.noninteractive.bg_stroke.color;
        let grid_bg = ui.visuals().extreme_bg_color;
        let selected_bg = ui.visuals().selection.bg_fill;
        let hover_bg = ui.visuals().widgets.hovered.bg_fill;

        let (outer_rect, _) = ui.allocate_exact_size(total, egui::Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(outer_rect, 0.0, grid_bg);

        for (y, row) in rows.into_iter().enumerate() {
            for (x, column) in columns.into_iter().enumerate() {
                let position = format!("{} · {}", t(row), t(column));
                let selected = self.anchor == [x, y];
                let min = outer_rect.min + egui::vec2(x as f32 * cell_size, y as f32 * cell_size);
                let rect = egui::Rect::from_min_size(min, egui::vec2(cell_size, cell_size));
                let id = ui.id().with(("canvas_size_anchor", x, y));
                let response = ui.interact(rect, id, egui::Sense::click());
                let fill = if selected {
                    selected_bg
                } else if response.hovered() {
                    hover_bg
                } else {
                    grid_bg
                };
                painter.rect(
                    rect,
                    0.0,
                    fill,
                    egui::Stroke::new(1.0_f32, border),
                    egui::StrokeKind::Inside,
                );

                let center = rect.center();
                let fg = if selected {
                    ui.visuals().selection.stroke.color
                } else {
                    ui.visuals().text_color()
                };
                if selected {
                    painter.circle_filled(center, 4.5, fg);
                } else if let Some(vec) = anchor_cell_vector(self.anchor, [x, y], direction) {
                    draw_photoshop_arrow(painter, center, vec, fg);
                }

                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::Button,
                        ui.is_enabled(),
                        selected,
                        &position,
                    )
                });
                if response.on_hover_text(position).clicked() {
                    self.anchor = [x, y];
                }
            }
        }
        painter.rect_stroke(
            outer_rect,
            0.0,
            egui::Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
        outer_rect
    }

    fn dimensions(&self) -> Option<(u32, u32)> {
        let dimension = |text: &str, unit: Unit, original: u32| {
            let parsed = text.trim().replace(',', ".").parse::<f64>().ok()?;
            if !parsed.is_finite() {
                return None;
            }
            let delta_or_abs = unit.to_pixels(parsed, original);
            let pixels = if self.relative { f64::from(original) + delta_or_abs } else { delta_or_abs };
            let rounded = pixels.round() as i64;
            (1..=30_000).contains(&rounded).then_some(rounded as u32)
        };
        let width = dimension(&self.width, self.width_unit, self.original.0)?;
        let height = dimension(&self.height, self.height_unit, self.original.1)?;
        (u64::from(width) * u64::from(height) <= 100_000_000).then_some((width, height))
    }
}

fn format_memory(width: u32, height: u32) -> String {
    let bytes = u64::from(width) * u64::from(height) * 4;
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    }
}

/// Direction of the arrow drawn in `cell` relative to the selected `anchor`, or `None` when
/// `cell` is the anchor itself or is not adjacent to it (matching Photoshop's 3x3 anchor grid).
fn anchor_cell_vector(anchor: [usize; 2], cell: [usize; 2], directions: egui::Vec2) -> Option<egui::Vec2> {
    let dx = cell[0] as i32 - anchor[0] as i32;
    let dy = cell[1] as i32 - anchor[1] as i32;
    if (dx == 0 && dy == 0) || dx.abs() > 1 || dy.abs() > 1 {
        return None;
    }
    Some(egui::vec2(dx as f32 * directions.x, dy as f32 * directions.y))
}

/// Draws a Photoshop-style arrow with a straight shaft and a solid triangular head centered at `center`.
fn draw_photoshop_arrow(painter: &egui::Painter, center: egui::Pos2, vector: egui::Vec2, color: egui::Color32) {
    let dir = vector.normalized();
    let perp = egui::vec2(-dir.y, dir.x);
    let half_len = 8.5;
    let head_len = 5.5;
    let head_half_w = 3.5;

    let tail = center - dir * half_len;
    let tip = center + dir * half_len;
    let shaft_end = tip - dir * (head_len - 1.0);

    painter.line_segment([tail, shaft_end], egui::Stroke::new(1.8_f32, color));
    let head_base = tip - dir * head_len;
    painter.add(egui::Shape::convex_polygon(
        vec![tip, head_base + perp * head_half_w, head_base - perp * head_half_w],
        color,
        egui::Stroke::NONE,
    ));
}

fn anchor_directions(original: (u32, u32), size: (u32, u32)) -> egui::Vec2 {
    let (width, height) = size;
    let shrinks_only = size != original && width <= original.0 && height <= original.1;
    egui::vec2(
        if shrinks_only || width < original.0 { -1.0 } else { 1.0 },
        if shrinks_only || height < original.1 { -1.0 } else { 1.0 },
    )
}

impl Change {
    pub fn apply(self, source: &RgbaImage) -> backend::Result<RgbaImage> {
        let (width, height) = self.size;
        let (source_width, source_height) = source.dimensions();
        let (sx, dx, columns) = overlap(source_width, width, self.anchor[0]);
        let (sy, dy, rows) = overlap(source_height, height, self.anchor[1]);
        let len = width as usize * height as usize * 4;
        let mut data = Vec::new();
        data.try_reserve_exact(len)
            .map_err(|_| Error::Message("Could not allocate memory for the new canvas."))?;
        data.resize(len, 0);
        if self.blurred && (width > source_width || height > source_height) {
            let cover = image::imageops::resize(source, width, height, image::imageops::FilterType::Triangle);
            let sigma = width.max(height) as f32 / 40.0;
            data.copy_from_slice(crate::filters::blur(&cover, sigma).as_raw());
        } else if self.fill != [0; 4] {
            for pixel in data.as_chunks_mut::<4>().0 {
                pixel.copy_from_slice(&self.fill);
            }
        }
        let source_stride = source_width as usize * 4;
        let dest_stride = width as usize * 4;
        let row_bytes = columns * 4;
        for row in 0..rows {
            let src = (sy + row) * source_stride + sx * 4;
            let dst = (dy + row) * dest_stride + dx * 4;
            data[dst..dst + row_bytes].copy_from_slice(&source.as_raw()[src..src + row_bytes]);
        }
        Ok(RgbaImage::from_raw(width, height, data).expect("canvas buffer matches its dimensions"))
    }
}

fn overlap(source: u32, dest: u32, anchor: usize) -> (usize, usize, usize) {
    let gap = source.abs_diff(dest) as usize;
    let offset = match anchor {
        0 => 0,
        1 => gap / 2,
        _ => gap,
    };
    let (src, dst) = if source > dest { (offset, 0) } else { (0, offset) };
    (src, dst, source.min(dest) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn anchor_arrows_point_inward_for_reduction() {
        let original = (20, 30);
        assert_eq!(anchor_directions(original, original), egui::vec2(1.0, 1.0));
        assert_eq!(anchor_directions(original, (22, 35)), egui::vec2(1.0, 1.0));
        assert_eq!(anchor_directions(original, (19, 30)), egui::vec2(-1.0, -1.0));
        assert_eq!(anchor_directions(original, (19, 35)), egui::vec2(-1.0, 1.0));
    }

    #[test]
    fn anchor_arrows_follow_selected_anchor_like_photoshop() {
        let grow = egui::vec2(1.0, 1.0);
        // Center anchor: 8 surrounding arrows, none on center itself.
        assert_eq!(anchor_cell_vector([1, 1], [1, 1], grow), None);
        assert_eq!(anchor_cell_vector([1, 1], [0, 0], grow), Some(egui::vec2(-1.0, -1.0)));
        assert_eq!(anchor_cell_vector([1, 1], [2, 1], grow), Some(egui::vec2(1.0, 0.0)));

        // Top-left anchor: only 3 adjacent cells have arrows; distant cells are empty.
        assert_eq!(anchor_cell_vector([0, 0], [0, 0], grow), None);
        assert_eq!(anchor_cell_vector([0, 0], [1, 0], grow), Some(egui::vec2(1.0, 0.0)));
        assert_eq!(anchor_cell_vector([0, 0], [0, 1], grow), Some(egui::vec2(0.0, 1.0)));
        assert_eq!(anchor_cell_vector([0, 0], [1, 1], grow), Some(egui::vec2(1.0, 1.0)));
        assert_eq!(anchor_cell_vector([0, 0], [2, 0], grow), None);
        assert_eq!(anchor_cell_vector([0, 0], [2, 2], grow), None);

        // Shrinking reverses adjacent arrows to point toward the selected anchor.
        let shrink = egui::vec2(-1.0, -1.0);
        assert_eq!(anchor_cell_vector([0, 0], [1, 0], shrink), Some(egui::vec2(-1.0, 0.0)));
        assert_eq!(anchor_cell_vector([0, 0], [1, 1], shrink), Some(egui::vec2(-1.0, -1.0)));
    }

    #[test]
    fn unit_conversions_support_percent_inches_and_cm() {
        let mut dialog = Dialog::new((96, 192));
        dialog.width_unit = Unit::Percent;
        dialog.width = "150".into();
        dialog.height_unit = Unit::Inches;
        dialog.height = "1.5".into();
        assert_eq!(dialog.dimensions(), Some((144, 144)));

        dialog.width_unit = Unit::Centimeters;
        dialog.width = "2.54".into();
        assert_eq!(dialog.dimensions(), Some((96, 144)));
    }

    #[test]
    fn grows_and_crops_on_independent_axes_without_compositing_pixels() {
        let source = RgbaImage::from_fn(2, 3, |x, y| Rgba([x as u8, y as u8, 42, 0]));
        let result = Change { size: (4, 2), anchor: [2, 2], fill: [100, 50, 20, 255], blurred: false }
            .apply(&source)
            .unwrap();
        assert_eq!(result.dimensions(), (4, 2));
        assert_eq!(result.get_pixel(1, 0).0, [100, 50, 20, 255]);
        assert_eq!(result.get_pixel(2, 0), source.get_pixel(0, 1));
        assert_eq!(result.get_pixel(3, 1), source.get_pixel(1, 2));
    }

    #[test]
    fn centered_growth_keeps_pixels_and_leaves_transparent_padding() {
        let pixel = Rgba([10, 20, 30, 128]);
        let source = RgbaImage::from_pixel(1, 1, pixel);
        let result =
            Change { size: (4, 3), anchor: [1, 1], fill: [0; 4], blurred: false }.apply(&source).unwrap();
        assert_eq!(*result.get_pixel(1, 1), pixel);
        assert_eq!(result.pixels().filter(|pixel| pixel[3] == 0).count(), 11);
    }

    #[test]
    fn blurred_fill_surrounds_the_image_with_its_own_colours() {
        let source =
            RgbaImage::from_fn(
                4,
                4,
                |x, _| if x < 2 { Rgba([200, 0, 0, 255]) } else { Rgba([0, 0, 200, 255]) },
            );
        let result =
            Change { size: (12, 4), anchor: [1, 1], fill: [0; 4], blurred: true }.apply(&source).unwrap();
        assert_eq!(result.get_pixel(4, 0), source.get_pixel(0, 0));
        assert_eq!(result.get_pixel(0, 2)[3], 255);
        assert!(result.get_pixel(0, 2)[0] > result.get_pixel(0, 2)[2], "left padding takes the left colour");
        assert!(result.get_pixel(11, 2)[2] > result.get_pixel(11, 2)[0]);
    }

    #[test]
    fn relative_sizes_are_validated_before_allocation() {
        let mut dialog = Dialog::new((10, 20));
        dialog.relative = true;
        dialog.width = "+5".into();
        dialog.height = "-10".into();
        assert_eq!(dialog.dimensions(), Some((15, 10)));
        dialog.height = "-20".into();
        assert_eq!(dialog.dimensions(), None);
        dialog.width = "10000".into();
        dialog.height = "10000".into();
        assert_eq!(dialog.dimensions(), None);
    }
}
