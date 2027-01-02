//! The photo collage dialog: arranges multiple images in a grid or as narrow vertical/horizontal
//! central strips with optional gap, margin and background color.

use super::Outcome;
use crate::{
    app::{messages::Message, App},
    i18n::t,
    icons, panorama, platform, preferences,
};
use eframe::egui;

/// State of the photo collage dialog.
pub(crate) struct Collage {
    pub(crate) files: Vec<panorama::Input>,
    pub(crate) mode: panorama::CollageMode,
    pub(crate) columns: u32,
    pub(crate) rows: u32,
    pub(crate) strip_percent: u32,
    pub(crate) gap: String,
    pub(crate) margin: String,
    pub(crate) color: [u8; 3],
    pub(crate) crop_to_fill: bool,
}

impl Default for Collage {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            mode: panorama::CollageMode::Grid,
            columns: 3,
            rows: 3,
            strip_percent: 38,
            gap: "8".into(),
            margin: "0".into(),
            color: [0, 0, 0],
            crop_to_fill: true,
        }
    }
}

pub(super) fn show(app: &mut App, ui: &mut egui::Ui, state: &mut Collage) -> Outcome {
    let Collage { files, mode, columns, rows, strip_percent, gap, margin, color, crop_to_fill } = state;
    let mut outcome = Outcome::Keep;
    ui.set_width(520.0);
    ui.horizontal(|ui| {
        if ui.button(t("Add images")).clicked() {
            if let Some(selected) = platform::file_dialog()
                .add_filter(
                    t("Images"),
                    &[
                        "jpg", "jpeg", "png", "webp", "avif", "gif", "bmp", "tif", "tiff", "heic", "ico",
                        "svg", "svgz",
                    ],
                )
                .pick_files()
            {
                files.extend(selected.into_iter().map(panorama::Input::File));
            }
        }
        if ui.add_enabled(app.document.image.is_some(), egui::Button::new(t("Add open image"))).clicked() {
            if let Some(pixels) = &app.document.image {
                files.push(panorama::Input::Opened {
                    pixels: pixels.clone(),
                    name: app
                        .document
                        .path
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| t("In-memory document")),
                });
            }
        }
        let capacity = match *mode {
            panorama::CollageMode::Grid => (*columns as usize) * (*rows as usize),
            panorama::CollageMode::VerticalStrips | panorama::CollageMode::HorizontalStrips => 12,
        };
        ui.label(format!("{} / {capacity}", files.len()));
    });
    ui.label(t("The order below defines the image sequence."));
    let mut change = None;
    egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
        for (index, path) in files.iter().enumerate() {
            ui.horizontal(|ui| {
                if icons::tool_button(ui, "Move up", index > 0) {
                    change = Some((index, 0));
                }
                if icons::tool_button(ui, "Move down", index + 1 < files.len()) {
                    change = Some((index, 1));
                }
                if icons::tool_button(ui, "Remove from list", true) {
                    change = Some((index, 2));
                }
                ui.label(path.name()).on_hover_text(path.description());
            });
        }
    });
    if let Some((index, action)) = change {
        match action {
            0 => files.swap(index, index - 1),
            1 => files.swap(index, index + 1),
            _ => {
                files.remove(index);
            }
        }
    }
    ui.separator();
    ui.horizontal(|ui| {
        ui.radio_value(mode, panorama::CollageMode::Grid, t("Grid"));
        ui.radio_value(mode, panorama::CollageMode::VerticalStrips, t("Vertical strips"));
        ui.radio_value(mode, panorama::CollageMode::HorizontalStrips, t("Horizontal strips"));
    });
    match *mode {
        panorama::CollageMode::Grid => {
            ui.add(egui::Slider::new(columns, 1..=12).text(t("Columns")));
            ui.add(egui::Slider::new(rows, 1..=12).text(t("Rows")));
            ui.horizontal(|ui| {
                ui.radio_value(crop_to_fill, true, t("Fill"));
                ui.radio_value(crop_to_fill, false, t("Fit"));
            });
        }
        panorama::CollageMode::VerticalStrips | panorama::CollageMode::HorizontalStrips => {
            ui.add(egui::Slider::new(strip_percent, 5..=100).suffix("%").text(t("Center (%)")));
        }
    }
    ui.horizontal(|ui| {
        ui.label(t("Gap (px)"));
        ui.add(egui::TextEdit::singleline(gap).desired_width(70.0));
        ui.add_space(12.0);
        ui.label(t("Margin (px)"));
        ui.add(egui::TextEdit::singleline(margin).desired_width(70.0));
    });
    preferences::color_button(ui, &t("Gap and background color"), color);
    let parsed_gap = gap.trim().parse::<u32>().ok().filter(|n| *n <= 1000);
    let parsed_margin = margin.trim().parse::<u32>().ok().filter(|n| *n <= 1000);
    let ready = files.len() >= 2 && parsed_gap.is_some() && parsed_margin.is_some();
    if ui.add_enabled(ready, egui::Button::new(t("Create collage"))).clicked() {
        let (files, mode, columns, rows, strip_percent, gap, margin, color, crop_to_fill) = (
            files.clone(),
            *mode,
            *columns,
            *rows,
            *strip_percent,
            parsed_gap.unwrap(),
            parsed_margin.unwrap(),
            *color,
            *crop_to_fill,
        );
        app.background.busy = true;
        app.background.jobs.spawn(move || {
            Message::Panorama(panorama::create_collage(
                &files,
                mode,
                columns,
                rows,
                strip_percent,
                gap,
                margin,
                color,
                crop_to_fill,
            ))
        });
        outcome = Outcome::Close;
    }
    outcome
}
