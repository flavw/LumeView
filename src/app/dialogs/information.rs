//! The image information dialog.

use super::Outcome;
use crate::{app::App, error::Error, i18n::t, information_panel};
use eframe::egui;

/// Shows the image metadata in a scroll area of at most `information_height` points.
pub(super) fn show(
    app: &mut App,
    ui: &mut egui::Ui,
    information_width: f32,
    information_height: f32,
) -> Outcome {
    crate::ui_fonts::ensure_cjk_fallback(ui.ctx());
    ui.set_width(information_width);
    if ui.button(t("Copy all")).clicked() {
        let text = app
            .document
            .image_info
            .iter()
            .map(|(key, value)| format!("{}:\n{}", t(key), information_panel::display_value(key, value)))
            .collect::<Vec<_>>()
            .join("\n\n");
        match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(text)) {
            Ok(()) => app.toast(t("Metadata copied.")),
            Err(e) => app.fail(Error::Other(e.to_string())),
        }
    }
    ui.separator();
    egui::ScrollArea::vertical().max_height(information_height).auto_shrink([false, true]).show(ui, |ui| {
        match information_panel::show(ui, &app.document.image_info, app.background.busy) {
            Some(information_panel::Action::Copy { text, notice }) => {
                match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(text)) {
                    Ok(()) => app.toast(t(notice)),
                    Err(e) => app.fail(Error::Other(e.to_string())),
                }
            }
            Some(information_panel::Action::OpenFolder(dir)) => {
                if let Err(e) = crate::platform::open_folder(&dir) {
                    app.fail(e);
                }
            }
            Some(information_panel::Action::SaveAiWebp) => app.export_ai_webp(),
            Some(information_panel::Action::RemoveAiMetadata { in_place }) => {
                app.remove_ai_metadata(in_place)
            }
            None => {}
        }
    });
    Outcome::Keep
}
