//! The New image dialog (Shift+N): an empty image of a chosen size and background.

use super::{Outcome, PendingAction};
use crate::{app::App, i18n::t};
use eframe::egui::{self, Key, Vec2};

const PRESETS: [(&str, u32, u32); 7] = [
    ("800 × 600", 800, 600),
    ("1024 × 768", 1024, 768),
    ("1280 × 720", 1280, 720),
    ("1920 × 1080", 1920, 1080),
    ("1080 × 1080", 1080, 1080),
    ("1080 × 1920", 1080, 1920),
    ("3840 × 2160", 3840, 2160),
];

/// State of the New image dialog.
pub(crate) struct NewImage {
    pub(crate) width: String,
    pub(crate) height: String,
    pub(crate) color: [u8; 3],
    pub(crate) transparent: bool,
}

impl NewImage {
    pub(crate) fn from_defaults(width: u32, height: u32, color: [u8; 3], transparent: bool) -> Self {
        Self { width: width.to_string(), height: height.to_string(), color, transparent }
    }
    fn size(&self) -> Option<(u32, u32)> {
        let parse = |s: &str| s.trim().parse::<u32>().ok().filter(|n| (1..=30_000).contains(n));
        let (w, h) = (parse(&self.width)?, parse(&self.height)?);
        (u64::from(w) * u64::from(h) <= 100_000_000).then_some((w, h))
    }
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

/// Creates the image on Apply; unsaved changes of the current image are confirmed first.
pub(super) fn show(app: &mut App, ui: &mut egui::Ui, state: &mut NewImage) -> Outcome {
    let size = state.size();

    ui.horizontal(|ui| {
        ui.label(t("Width"));
        ui.add(egui::TextEdit::singleline(&mut state.width).desired_width(80.0));
        if ui.small_button("↔").on_hover_text(t("Swap")).clicked() {
            std::mem::swap(&mut state.width, &mut state.height);
        }
        ui.label(t("Height"));
        ui.add(egui::TextEdit::singleline(&mut state.height).desired_width(80.0));
        ui.label("px");
    });
    if let Some((w, h)) = size {
        let g = gcd(w, h);
        let mp = (f64::from(w) * f64::from(h)) / 1_000_000.0;
        let summary = format!("{}:{}  ·  {:.2} MP", w / g, h / g, mp);
        ui.label(egui::RichText::new(summary).small().color(ui.visuals().weak_text_color()));
    } else {
        ui.label(
            egui::RichText::new(t("Use dimensions from 1 to 30,000 px and up to 100 megapixels."))
                .small()
                .color(ui.visuals().error_fg_color),
        );
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        for (label, w, h) in PRESETS {
            let active = size == Some((w, h));
            if ui.selectable_label(active, egui::RichText::new(label).small()).clicked() {
                (state.width, state.height) = (w.to_string(), h.to_string());
            }
        }
    });
    ui.separator();
    ui.checkbox(&mut state.transparent, t("Transparent background"));
    if !state.transparent {
        ui.horizontal(|ui| {
            ui.label(t("Background color"));
            ui.color_edit_button_srgb(&mut state.color);
            for (label, preset) in [("White", [255, 255, 255]), ("Black", [0, 0, 0]), ("Gray", [128, 128, 128])]
            {
                let selected = state.color == preset;
                if ui.selectable_label(selected, t(label)).clicked() {
                    state.color = preset;
                }
            }
        });
    }
    let enter = size.is_some() && ui.ctx().input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
    let create_button = egui::Button::new(egui::RichText::new(t("Create")).strong())
        .min_size(Vec2::new(100.0, 28.0));
    if ui.add_enabled(size.is_some(), create_button).clicked() || enter {
        if let Some((w, h)) = size {
            let [r, g, b] = state.color;
            app.settings.new_image = crate::app::settings::NewImageDefaults {
                width: w,
                height: h,
                color: state.color,
                transparent: state.transparent,
            };
            let color = if state.transparent { [0; 4] } else { [r, g, b, 255] };
            let ctx = ui.ctx().clone();
            if !app.confirm_abandon(PendingAction::NewImage(w, h, color)) {
                app.new_image(&ctx, w, h, color);
            }
            return Outcome::Close;
        }
    }
    Outcome::Keep
}
